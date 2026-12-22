# USBCD — 通过 USB-C 将 Android 平板用作 Windows 11 的第二台显示器

[English](https://github.com/samuelgoestomars2607/USBCD/blob/main/README.md) · [Deutsch](https://github.com/samuelgoestomars2607/USBCD/blob/main/README.de.md)

USBCD 可将画面和声音通过 USB 数据线传到平板，也支持触控、手写笔，以及将平板相机用作 Windows 的网络摄像头。拔下线缆后，虚拟显示器会从 Windows 桌面移除。

## 系统要求

- 64 位 Windows 11。
- Android 8.0 或更新版本，以及支持数据传输的 USB-C 线缆。
- 建议使用支持硬件视频编码的 NVIDIA、AMD 或 Intel 显卡。没有硬件编码器时，USBCD 会使用软件编码，占用更多 CPU 资源。

## 安装与连接

1. 从 [GitHub Releases](https://github.com/samuelgoestomars2607/USBCD/releases) 获取安装程序。
2. 运行安装程序。虚拟显示器驱动用于传输画面。需要把声音传到平板时，可以一并安装 VB-CABLE。
3. 在平板的系统设置中连续点按“版本号”七次，开启开发者选项，然后打开“USB 调试”。请只向你信任的电脑授予调试权限。
4. 接上 USB 数据线，在平板上确认调试请求。在电脑任务栏通知区域的 USBCD 菜单中，打开“设备”并允许将该平板用作屏幕。安装包自带的平板应用会在连接时安装或更新。

## 显示、声音和输入

- **扩展桌面**：按 Windows 键 + P 并选择“扩展”。在 Windows 的“设置 → 系统 → 屏幕”中选中平板对应的显示器，再调整分辨率、缩放比例或摆放位置。Galaxy Tab S9 的原生分辨率为 2560 × 1600。
- **复制桌面**：按 Windows 键 + P 并选择“复制”。当两块屏幕的宽高比不同时，平板上可能留有黑边。触控和手写笔按可见画面定位。
- **音频输出**：在 Windows 声音设置中选择 **USBCD Tablet Speakers**。USBCD 不会自动更改系统默认音频输出。
- **触控和手写笔**：用托盘菜单中的“平板上的触控与手写笔”开关控制输入。菜单还提供压感和侧键设置。
- **网络摄像头**：在托盘菜单中启用“将平板相机用作网络摄像头”，按平板提示授权，然后在视频应用中选择 **USBCD Tablet Webcam**。

如果画面播放吃力，可以在 Windows 显示设置里为平板选用较低分辨率，或在 USBCD 菜单中降低画质。若问题仍然存在，从托盘菜单选择“打开设置和日志”，查看 usbcd.log。报告问题时，可从 [Issues](https://github.com/samuelgoestomars2607/USBCD/issues) 选择适当的模板。

项目使用 GPL-3.0 或更高版本。完整功能、已测试设备和源码构建说明请参阅英文或德文文档。
