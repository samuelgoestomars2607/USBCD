//! Helligkeitsregler direkt im nativen Tray-Untermenü.

use crate::{config, i18n::tr, state, win::wide};
use std::{
    cell::{Cell, RefCell},
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::*,
    System::Threading::GetCurrentThreadId,
    UI::{
        Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_CHECKED, ODS_SELECTED, ODT_MENU},
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::*,
    },
};

const NO_PREVIEW: u32 = u32::MAX;
static PREVIEW: AtomicU32 = AtomicU32::new(NO_PREVIEW);

#[derive(Default)]
struct Slider {
    owner: Cell<HWND>,
    menu: Cell<HMENU>,
    id: Cell<u32>,
    device_id: Cell<u32>,
    preset_base: Cell<u32>,
    hook: Cell<HHOOK>,
    font: Cell<HFONT>,
    background: Cell<HBRUSH>,
    dpi: Cell<u32>,
    value: Cell<u32>,
    dragging: Cell<bool>,
    editing: Cell<bool>,
    replace_text: Cell<bool>,
    text: RefCell<String>,
}

thread_local! { static SLIDER: Slider = Slider::default(); }

pub fn settings_override(cfg: &config::Config) -> f32 {
    match PREVIEW.load(Ordering::Relaxed) {
        NO_PREVIEW => cfg.brightness_override(),
        value => value as f32 / 100.0,
    }
}

fn parse_percent(text: &str) -> Option<u32> {
    text.parse::<u32>()
        .ok()
        .filter(|value| (5..=100).contains(value))
}

fn percent_at(x: i32, left: i32, right: i32) -> u32 {
    let span = (right - left).max(1);
    let offset = (x - left).clamp(0, span);
    (5 + (offset * 95 + span / 2) / span) as u32
}

fn px(slider: &Slider, value: i32) -> i32 {
    (value * slider.dpi.get() as i32 + 48) / 96
}

pub struct MenuSession;

pub fn active() -> bool {
    SLIDER.with(|slider| !slider.menu.get().is_null())
}

/// Der Hook gilt nur für die Menünschleife dieses Threads, nicht für andere Programme.
pub unsafe fn begin(
    owner: HWND,
    menu: HMENU,
    id: u32,
    device_id: u32,
    preset_base: u32,
) -> MenuSession {
    SLIDER.with(|slider| {
        slider.owner.set(owner);
        slider.menu.set(menu);
        let dark = crate::tray::system_uses_dark();
        let brush = GetSysColorBrush(COLOR_MENU);
        let mut info: MENUINFO = zeroed();
        info.cbSize = size_of::<MENUINFO>() as u32;
        info.fMask = MIM_BACKGROUND;
        info.hbrBack = brush;
        if dark {
            info.hbrBack = CreateSolidBrush(background(true, false));
            slider.background.set(info.hbrBack);
        }
        SetMenuInfo(menu, &info);
        slider.id.set(id);
        slider.device_id.set(device_id);
        slider.preset_base.set(preset_base);
        slider.dpi.set(GetDpiForWindow(owner).max(96));
        let saved = config::current().tablet_brightness;
        slider
            .value
            .set(if saved == 0 { 50 } else { saved.clamp(5, 100) });
        *slider.text.borrow_mut() = slider.value.get().to_string();
        slider.dragging.set(false);
        slider.editing.set(false);
        let mut metrics: NONCLIENTMETRICSW = zeroed();
        metrics.cbSize = size_of::<NONCLIENTMETRICSW>() as u32;
        if SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS,
            metrics.cbSize,
            &mut metrics as *mut _ as _,
            0,
        ) != 0
        {
            slider.font.set(CreateFontIndirectW(&metrics.lfMenuFont));
        }
        slider.hook.set(SetWindowsHookExW(
            WH_MSGFILTER,
            Some(menu_filter),
            null_mut(),
            GetCurrentThreadId(),
        ));
        if slider.hook.get().is_null() {
            crate::log!("Helligkeitsregler: Menü-Hook konnte nicht gesetzt werden");
        }
    });
    MenuSession
}

impl Drop for MenuSession {
    fn drop(&mut self) {
        SLIDER.with(|slider| unsafe {
            if !slider.hook.get().is_null() {
                UnhookWindowsHookEx(slider.hook.replace(null_mut()));
            }
            if !slider.font.get().is_null() {
                DeleteObject(slider.font.replace(null_mut()));
            }
            if !slider.background.get().is_null() {
                let mut info: MENUINFO = zeroed();
                info.cbSize = size_of::<MENUINFO>() as u32;
                info.fMask = MIM_BACKGROUND;
                info.hbrBack = GetSysColorBrush(COLOR_MENU);
                SetMenuInfo(slider.menu.get(), &info);
                DeleteObject(slider.background.replace(null_mut()));
            }
            slider.menu.set(null_mut());
            slider.dragging.set(false);
            slider.editing.set(false);
        });
        // Escape oder ein Klick außerhalb verwirft eine noch nicht bestätigte Texteingabe.
        PREVIEW.store(NO_PREVIEW, Ordering::Relaxed);
        state::mark_settings_dirty();
    }
}

pub unsafe fn append(menu: HMENU, id: u32) {
    AppendMenuW(menu, MF_OWNERDRAW, id as usize, null());
    let name = wide(tr("Benutzerdefinierte Helligkeit", "Custom brightness"));
    let mut info: MENUITEMINFOW = zeroed();
    info.cbSize = size_of::<MENUITEMINFOW>() as u32;
    info.fMask = MIIM_STRING;
    info.dwTypeData = name.as_ptr() as *mut _;
    SetMenuItemInfoW(menu, id, 0, &info);
}

pub unsafe fn append_row(menu: HMENU, id: usize, checked: bool, label: &str) {
    AppendMenuW(
        menu,
        MF_OWNERDRAW | if checked { MF_CHECKED } else { 0 },
        id,
        null(),
    );
    let label = wide(label);
    let mut info: MENUITEMINFOW = zeroed();
    info.cbSize = size_of::<MENUITEMINFOW>() as u32;
    info.fMask = MIIM_STRING;
    info.dwTypeData = label.as_ptr() as *mut _;
    SetMenuItemInfoW(menu, id as u32, 0, &info);
}

pub unsafe fn append_separator(menu: HMENU, id: usize) {
    AppendMenuW(menu, MF_OWNERDRAW | MF_DISABLED, id, 1usize as *const u16);
}

fn row_label(slider: &Slider, id: u32) -> Option<String> {
    if id == slider.device_id.get() {
        Some(tr("Gerätehelligkeit verwenden", "Use device brightness").into())
    } else {
        let index = id.checked_sub(slider.preset_base.get())? as usize;
        crate::tray::BRIGHTNESS
            .get(index)
            .map(|value| format!("{value} %"))
    }
}
/// WM_MEASUREITEM und WM_DRAWITEM gehen weiterhin an das bestehende Tray-Fenster.
pub unsafe fn handle_message(msg: u32, lp: LPARAM) -> Option<LRESULT> {
    SLIDER.with(|slider| {
        if slider.menu.get().is_null() || lp == 0 {
            return None;
        }
        match msg {
            WM_MEASUREITEM => {
                let item = &mut *(lp as *mut MEASUREITEMSTRUCT);
                if item.CtlType != ODT_MENU
                    || item.itemID != slider.id.get()
                        && item.itemData != 1
                        && row_label(slider, item.itemID).is_none()
                {
                    return None;
                }
                item.itemWidth = px(slider, 300) as u32;
                item.itemHeight = px(
                    slider,
                    if item.itemID == slider.id.get() {
                        96
                    } else if item.itemData == 1 {
                        8
                    } else {
                        22
                    },
                ) as u32;
                Some(1)
            }
            WM_DRAWITEM => {
                let item = &*(lp as *const DRAWITEMSTRUCT);
                if item.CtlType != ODT_MENU
                    || item.itemID != slider.id.get()
                        && item.itemData != 1
                        && row_label(slider, item.itemID).is_none()
                {
                    return None;
                }
                if item.itemID != slider.id.get() {
                    let dark = crate::tray::system_uses_dark();
                    let selected = item.itemState & ODS_SELECTED != 0;
                    let dc = item.hDC;
                    let rect = item.rcItem;
                    let saved = SaveDC(dc);
                    if !slider.font.get().is_null() {
                        SelectObject(dc, slider.font.get());
                    }
                    SetBkMode(dc, TRANSPARENT as i32);
                    fill(dc, rect, background(dark, selected));
                    if item.itemData == 1 {
                        let y = (rect.top + rect.bottom) / 2;
                        fill(
                            dc,
                            RECT {
                                left: rect.left + px(slider, 8),
                                right: rect.right - px(slider, 8),
                                top: y,
                                bottom: y + 1,
                            },
                            if dark { 0x434343 } else { 0xd0d0d0 },
                        );
                    } else if let Some(label) = row_label(slider, item.itemID) {
                        let color = if dark { 0xf5f5f5 } else { 0x202020 };
                        if item.itemState & ODS_CHECKED != 0 {
                            text(
                                dc,
                                RECT {
                                    left: rect.left + px(slider, 7),
                                    ..rect
                                },
                                "✓",
                                color,
                                DT_LEFT,
                            );
                        }
                        text(
                            dc,
                            RECT {
                                left: rect.left + px(slider, 25),
                                ..rect
                            },
                            &label,
                            color,
                            DT_LEFT,
                        );
                    }
                    RestoreDC(dc, saved);
                    return Some(1);
                }
                draw(
                    slider,
                    item.hDC,
                    item.rcItem,
                    item.itemState & ODS_SELECTED != 0,
                    crate::tray::system_uses_dark(),
                );
                Some(1)
            }
            _ => None,
        }
    })
}

unsafe fn row_rect(slider: &Slider) -> Option<RECT> {
    let mut rect = zeroed();
    let position = GetMenuItemCount(slider.menu.get()) - 1;
    (position >= 0
        && GetMenuItemRect(null_mut(), slider.menu.get(), position as u32, &mut rect) != 0)
        .then_some(rect)
}

fn inside(rect: RECT, point: POINT) -> bool {
    point.x >= rect.left && point.x < rect.right && point.y >= rect.top && point.y < rect.bottom
}

unsafe fn redraw(slider: &Slider) {
    if let Some(rect) = row_rect(slider) {
        let window = WindowFromPoint(POINT {
            x: (rect.left + rect.right) / 2,
            y: (rect.top + rect.bottom) / 2,
        });
        if !window.is_null() {
            RedrawWindow(window, null(), null_mut(), RDW_INVALIDATE | RDW_UPDATENOW);
        }
    }
}

fn preview(slider: &Slider, value: u32) {
    slider.value.set(value);
    PREVIEW.store(value, Ordering::Relaxed);
    state::mark_settings_dirty();
}

unsafe fn commit(slider: &Slider) {
    config::update(|cfg| cfg.tablet_brightness = slider.value.get());
    PREVIEW.store(NO_PREVIEW, Ordering::Relaxed);
    state::mark_settings_dirty();
    CheckMenuItem(
        slider.menu.get(),
        slider.device_id.get(),
        MF_BYCOMMAND | MF_UNCHECKED,
    );
    for (index, value) in crate::tray::BRIGHTNESS.into_iter().enumerate() {
        CheckMenuItem(
            slider.menu.get(),
            slider.preset_base.get() + index as u32,
            MF_BYCOMMAND
                | if value == slider.value.get() {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                },
        );
    }
    slider.editing.set(false);
    redraw(slider);
}

unsafe fn cancel_edit(slider: &Slider) {
    slider.editing.set(false);
    PREVIEW.store(NO_PREVIEW, Ordering::Relaxed);
    state::mark_settings_dirty();
    let saved = config::current().tablet_brightness;
    slider
        .value
        .set(if saved == 0 { 50 } else { saved.clamp(5, 100) });
    redraw(slider);
}

unsafe extern "system" fn menu_filter(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == MSGF_MENU as i32
        && l != 0
        && SLIDER.with(|slider| input(slider, &*(l as *const MSG)))
    {
        return 1;
    }
    CallNextHookEx(null_mut(), code, w, l)
}

unsafe fn input(slider: &Slider, message: &MSG) -> bool {
    if slider.menu.get().is_null() {
        return false;
    }
    let Some(rect) = row_rect(slider) else {
        return false;
    };
    let over = inside(rect, message.pt);
    let selected = GetMenuState(slider.menu.get(), slider.id.get(), MF_BYCOMMAND) & MF_HILITE != 0;
    match message.message {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if over => {
            HiliteMenuItem(
                slider.owner.get(),
                slider.menu.get(),
                slider.id.get(),
                MF_BYCOMMAND | MF_HILITE,
            );
            if message.pt.y < rect.top + px(slider, 38)
                && message.pt.x > rect.right - px(slider, 85)
            {
                slider.editing.set(true);
                slider.replace_text.set(true);
                *slider.text.borrow_mut() = slider.value.get().to_string();
                redraw(slider);
            } else if message.pt.y >= rect.top + px(slider, 38)
                && message.pt.y < rect.top + px(slider, 70)
            {
                slider.editing.set(false);
                slider.dragging.set(true);
                preview(
                    slider,
                    percent_at(
                        message.pt.x,
                        rect.left + px(slider, 24),
                        rect.right - px(slider, 24),
                    ),
                );
                redraw(slider);
            }
            true
        }
        WM_MOUSEMOVE if slider.dragging.get() => {
            preview(
                slider,
                percent_at(
                    message.pt.x,
                    rect.left + px(slider, 24),
                    rect.right - px(slider, 24),
                ),
            );
            redraw(slider);
            true
        }
        WM_MOUSEMOVE if !over && slider.editing.get() => {
            cancel_edit(slider);
            false
        }
        WM_LBUTTONUP if slider.dragging.replace(false) => {
            commit(slider);
            true
        }
        WM_LBUTTONUP if over => true,
        WM_KEYDOWN if selected || slider.editing.get() => {
            let key = message.wParam as u16;
            match key {
                VK_LEFT | VK_RIGHT | VK_HOME | VK_END if !slider.editing.get() => {
                    let value = match key {
                        VK_LEFT => slider.value.get().saturating_sub(1).max(5),
                        VK_RIGHT => (slider.value.get() + 1).min(100),
                        VK_HOME => 5,
                        _ => 100,
                    };
                    preview(slider, value);
                    commit(slider);
                    true
                }
                VK_RETURN | VK_SPACE if !slider.editing.get() => {
                    slider.editing.set(true);
                    slider.replace_text.set(true);
                    *slider.text.borrow_mut() = slider.value.get().to_string();
                    redraw(slider);
                    true
                }
                VK_RETURN if slider.editing.get() => {
                    let value = parse_percent(&slider.text.borrow());
                    if let Some(value) = value {
                        preview(slider, value);
                        commit(slider);
                    }
                    true
                }
                VK_ESCAPE if slider.editing.get() => {
                    cancel_edit(slider);
                    true
                }
                VK_UP | VK_DOWN | VK_TAB if slider.editing.get() => {
                    cancel_edit(slider);
                    false
                }
                VK_BACK if slider.editing.get() => {
                    if slider.replace_text.replace(false) {
                        slider.text.borrow_mut().clear();
                    } else {
                        slider.text.borrow_mut().pop();
                    }
                    typed(slider);
                    true
                }
                0x30..=0x39 | VK_NUMPAD0..=VK_NUMPAD9 => {
                    let starting = !slider.editing.replace(true);
                    let replacing = slider.replace_text.replace(false);
                    if starting || replacing {
                        slider.text.borrow_mut().clear();
                    }
                    let digit = if key >= VK_NUMPAD0 {
                        key - VK_NUMPAD0
                    } else {
                        key - 0x30
                    };
                    if slider.text.borrow().len() < 3 {
                        slider.text.borrow_mut().push((b'0' + digit as u8) as char);
                    }
                    typed(slider);
                    true
                }
                _ => false,
            }
        }
        WM_CHAR if selected || slider.editing.get() => true,
        _ => false,
    }
}

unsafe fn typed(slider: &Slider) {
    let value = parse_percent(&slider.text.borrow());
    if let Some(value) = value {
        preview(slider, value);
    }
    redraw(slider);
}

unsafe fn fill(dc: HDC, rect: RECT, color: u32) {
    let brush = CreateSolidBrush(color);
    FillRect(dc, &rect, brush);
    DeleteObject(brush);
}

unsafe fn text(dc: HDC, mut rect: RECT, label: &str, color: u32, flags: u32) {
    SetTextColor(dc, color);
    let label = wide(label);
    DrawTextW(
        dc,
        label.as_ptr(),
        -1,
        &mut rect,
        DT_SINGLELINE | DT_VCENTER | flags,
    );
}

fn background(dark: bool, selected: bool) -> u32 {
    match (dark, selected) {
        (true, true) => 0x363636,
        (true, false) => 0x292929,
        (false, true) => 0xe9e9e9,
        (false, false) => 0xf9f9f9,
    }
}

unsafe fn draw(slider: &Slider, dc: HDC, rect: RECT, selected: bool, dark: bool) {
    let saved = SaveDC(dc);
    let font = if slider.font.get().is_null() {
        GetStockObject(DEFAULT_GUI_FONT)
    } else {
        slider.font.get()
    };
    SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    let bg = background(dark, selected);
    let fg = if dark { 0xf5f5f5 } else { 0x202020 };
    let muted = if dark { 0xb5b5b5 } else { 0x606060 };
    let accent = GetSysColor(COLOR_HIGHLIGHT);
    fill(dc, rect, bg);
    let label = RECT {
        left: rect.left + px(slider, 24),
        top: rect.top + px(slider, 8),
        right: rect.right - px(slider, 94),
        bottom: rect.top + px(slider, 34),
    };
    text(
        dc,
        label,
        tr("Benutzerdefiniert", "Custom brightness"),
        fg,
        DT_LEFT,
    );
    let field = RECT {
        left: rect.right - px(slider, 82),
        top: label.top,
        right: rect.right - px(slider, 24),
        bottom: label.bottom,
    };
    let valid = !slider.editing.get() || parse_percent(&slider.text.borrow()).is_some();
    fill(
        dc,
        field,
        if slider.editing.get() {
            if valid {
                accent
            } else {
                0x3030b0
            }
        } else if dark {
            0x555555
        } else {
            0xb0b0b0
        },
    );
    fill(
        dc,
        RECT {
            left: field.left + 1,
            top: field.top + 1,
            right: field.right - 1,
            bottom: field.bottom - 1,
        },
        if dark { 0x292929 } else { 0xffffff },
    );
    let value = if slider.editing.get() {
        slider.text.borrow().clone()
    } else {
        slider.value.get().to_string()
    };
    text(dc, field, &format!("{value}%"), fg, DT_CENTER);
    if slider.editing.get() && slider.replace_text.get() {
        let selection = RECT {
            left: field.left + px(slider, 5),
            top: field.top + px(slider, 3),
            right: field.right - px(slider, 5),
            bottom: field.bottom - px(slider, 3),
        };
        fill(dc, selection, accent);
        text(dc, selection, &format!("{value}%"), 0xffffff, DT_CENTER);
    }
    let left = rect.left + px(slider, 24);
    let right = rect.right - px(slider, 24);
    let y = rect.top + px(slider, 55);
    let thumb = left + ((right - left) * (slider.value.get() as i32 - 5) + 47) / 95;
    let radius = px(slider, 7);
    fill(
        dc,
        RECT {
            left,
            top: y - px(slider, 2),
            right,
            bottom: y + px(slider, 2),
        },
        if dark { 0x707070 } else { 0xb0b0b0 },
    );
    fill(
        dc,
        RECT {
            left,
            top: y - px(slider, 2),
            right: thumb,
            bottom: y + px(slider, 2),
        },
        accent,
    );
    let brush = CreateSolidBrush(accent);
    let old_brush = SelectObject(dc, brush);
    let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
    Ellipse(dc, thumb - radius, y - radius, thumb + radius, y + radius);
    SelectObject(dc, old_brush);
    SelectObject(dc, old_pen);
    DeleteObject(brush);
    let hint = RECT {
        left,
        top: y + px(slider, 15),
        right,
        bottom: rect.bottom - px(slider, 5),
    };
    text(dc, hint, "5%", muted, DT_LEFT);
    text(
        dc,
        hint,
        if slider.editing.get() {
            if valid {
                tr("Enter: speichern", "Enter to save")
            } else {
                tr("5 bis 100 eingeben", "Enter 5 to 100")
            }
        } else {
            tr("Zahl anklicken zum Eingeben", "Click value to type")
        },
        muted,
        DT_CENTER,
    );
    text(dc, hint, "100%", muted, DT_RIGHT);
    RestoreDC(dc, saved);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

    static NATIVE_CHECKS: Mutex<Vec<bool>> = Mutex::new(Vec::new());

    unsafe extern "system" fn owner(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        handle_message(msg, l).unwrap_or_else(|| DefWindowProcW(hwnd, msg, w, l))
    }

    unsafe fn send(_slider: &Slider, message: u32, key: usize, point: POINT) -> bool {
        let mut msg: MSG = zeroed();
        msg.message = message;
        msg.wParam = key;
        msg.pt = point;
        CallMsgFilterW(&msg, MSGF_MENU as i32) != 0
    }

    unsafe extern "system" fn exercise(hwnd: HWND, _: u32, timer: usize, _: u32) {
        KillTimer(hwnd, timer);
        let checks = SLIDER.with(|slider| {
            let Some(rect) = row_rect(slider) else {
                return vec![false];
            };
            let mut checks = vec![rect.bottom - rect.top >= px(slider, 96)];
            checks.push(settings_override(&config::current()) == -1.0);
            let point = POINT {
                x: rect.left + px(slider, 24),
                y: rect.top + px(slider, 55),
            };
            checks.push(send(slider, WM_LBUTTONDOWN, 0, point));
            checks.push(settings_override(&config::current()) == 0.05);
            let outside = POINT {
                x: rect.right + 50,
                y: point.y,
            };
            checks.push(send(slider, WM_MOUSEMOVE, 0, outside));
            checks.push(settings_override(&config::current()) == 1.0);
            checks.push(config::current().tablet_brightness == 0);
            checks.push(send(slider, WM_LBUTTONUP, 0, outside));
            checks.push(config::current().tablet_brightness == 100);
            let field = POINT {
                x: rect.right - px(slider, 50),
                y: rect.top + px(slider, 20),
            };
            checks.push(send(slider, WM_LBUTTONDOWN, 0, field));
            checks.push(send(slider, WM_LBUTTONUP, 0, field));
            checks.push(send(slider, WM_KEYDOWN, b'3' as usize, field));
            checks.push(send(slider, WM_KEYDOWN, b'7' as usize, field));
            checks.push(slider.text.borrow().as_str() == "37");
            checks.push(settings_override(&config::current()) == 0.37);
            checks.push(send(slider, WM_KEYDOWN, VK_RETURN as usize, field));
            checks.push(config::current().tablet_brightness == 37);
            checks.push(send(slider, WM_LBUTTONDOWN, 0, field));
            for key in b"101" {
                checks.push(send(slider, WM_KEYDOWN, *key as usize, field));
            }
            checks.push(send(slider, WM_KEYDOWN, VK_RETURN as usize, field));
            checks.push(config::current().tablet_brightness == 37);
            checks.push(slider.editing.get());
            checks.push(send(slider, WM_KEYDOWN, VK_ESCAPE as usize, field));
            checks.push(settings_override(&config::current()) == 0.37);
            HiliteMenuItem(
                hwnd,
                slider.menu.get(),
                slider.id.get(),
                MF_BYCOMMAND | MF_HILITE,
            );
            checks.push(send(slider, WM_KEYDOWN, VK_LEFT as usize, field));
            checks.push(config::current().tablet_brightness == 36);
            checks.push(row_rect(slider).is_some());
            if let Some(dir) = std::env::var_os("USBCD_MENU_PREVIEW_DIR") {
                for dark in [false, true] {
                    save_preview(
                        slider,
                        dark,
                        &std::path::PathBuf::from(&dir).join(if dark {
                            "brightness-menu-dark.bmp"
                        } else {
                            "brightness-menu-light.bmp"
                        }),
                    );
                }
            }
            checks.push(send(slider, WM_LBUTTONDOWN, 0, field));
            checks.push(send(slider, WM_KEYDOWN, b'5' as usize, field));
            checks.push(settings_override(&config::current()) == 0.05);
            checks
        });
        *NATIVE_CHECKS.lock().unwrap() = checks;
        EndMenu();
    }

    unsafe fn save_preview(slider: &Slider, dark: bool, path: &std::path::Path) {
        let width = px(slider, 300);
        let height = px(slider, 96);
        let dc = CreateCompatibleDC(null_mut());
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut pixels = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
        if bitmap.is_null() {
            DeleteDC(dc);
            return;
        }
        let previous = SelectObject(dc, bitmap);
        draw(
            slider,
            dc,
            RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            },
            true,
            dark,
        );
        GdiFlush();
        let bytes = std::slice::from_raw_parts(pixels as *const u8, (width * height * 4) as usize);
        let mut bmp = Vec::new();
        bmp.extend(b"BM");
        bmp.extend((54 + bytes.len() as u32).to_le_bytes());
        bmp.extend([0u8; 4]);
        bmp.extend(54u32.to_le_bytes());
        bmp.extend(40u32.to_le_bytes());
        bmp.extend(width.to_le_bytes());
        bmp.extend((-height).to_le_bytes());
        bmp.extend(1u16.to_le_bytes());
        bmp.extend(32u16.to_le_bytes());
        bmp.extend([0u8; 24]);
        bmp.extend(bytes);
        let _ = std::fs::write(path, bmp);
        SelectObject(dc, previous);
        DeleteObject(bitmap);
        DeleteDC(dc);
    }

    /// Separater Desktop-Test mit isoliertem LOCALAPPDATA, nicht im parallelen CI-Lauf.
    #[test]
    #[ignore = "opens a native menu; requires USBCD_BRIGHTNESS_TEST_PROFILE=LOCALAPPDATA"]
    fn native_menu_drag_type_and_cancel() {
        assert_eq!(
            std::env::var_os("USBCD_BRIGHTNESS_TEST_PROFILE"),
            std::env::var_os("LOCALAPPDATA")
        );
        assert!(std::env::var_os("USBCD_BRIGHTNESS_TEST_PROFILE").is_some());
        config::set_current(config::Config::default());
        unsafe {
            let class = wide("USBCD_BrightnessTest");
            let mut wc: WNDCLASSW = zeroed();
            wc.lpfnWndProc = Some(owner);
            wc.hInstance = GetModuleHandleW(null());
            wc.lpszClassName = class.as_ptr();
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                wc.hInstance,
                null(),
            );
            assert!(!hwnd.is_null());
            let menu = CreatePopupMenu();
            append_row(menu, 36, true, "Use device brightness");
            append_separator(menu, 37);
            for (index, value) in crate::tray::BRIGHTNESS.into_iter().enumerate() {
                append_row(menu, 30 + index, false, &format!("{value}%"));
            }
            append_separator(menu, 38);
            append(menu, 35);
            let session = begin(hwnd, menu, 35, 36, 30);
            SetTimer(hwnd, 5, 100, Some(exercise));
            SetForegroundWindow(hwnd);
            TrackPopupMenu(menu, TPM_RIGHTBUTTON, 40, 40, 0, hwnd, null());
            drop(session);
            DestroyMenu(menu);
            DestroyWindow(hwnd);
        }
        let checks = NATIVE_CHECKS.lock().unwrap();
        assert!(checks.len() >= 30, "only {} checks", checks.len());
        for (index, passed) in checks.iter().enumerate() {
            assert!(*passed, "native check {index} failed: {checks:?}");
        }
        assert_eq!(config::current().tablet_brightness, 36);
        assert_eq!(settings_override(&config::current()), 0.36);
        let saved: config::Config = toml::from_str(
            &std::fs::read_to_string(config::data_dir().join("usbcd.toml")).unwrap(),
        )
        .unwrap();
        assert_eq!(saved.tablet_brightness, 36);
    }

    #[test]
    fn percentage_validation() {
        for value in ["", "4", "101", "-1", "35.5", "abc"] {
            assert_eq!(super::parse_percent(value), None);
        }
        for value in [5, 37, 100] {
            assert_eq!(super::parse_percent(&value.to_string()), Some(value));
        }
    }

    #[test]
    fn slider_position_rounding_and_bounds() {
        assert_eq!(super::percent_at(-10, 20, 210), 5);
        assert_eq!(super::percent_at(20, 20, 210), 5);
        assert_eq!(super::percent_at(84, 20, 210), 37);
        assert_eq!(super::percent_at(210, 20, 210), 100);
        assert_eq!(super::percent_at(250, 20, 210), 100);
    }
}
