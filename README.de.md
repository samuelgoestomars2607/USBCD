<p align="center">
  <img src="installer/USBCD-logo.png" width="128" height="128" alt="USBCD-Logo">
</p>

# USBCD – Android-Tablet als zweiter Monitor mit Lautsprechern und Webcam (USB-C, Windows 11)

*English version: [README.md](README.md)*

<p align="center">
  <a href="https://buymeacoffee.com/unusual_paper97"><img src="https://img.shields.io/badge/Buy%20me%20a%20coffee-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" height="44" alt="Kaffee spendieren"></a>
</p>

Tablet per USB-C anstecken → Windows bekommt einen **neuen Monitor** mit der nativen Auflösung und der höchsten
Bildrate des Tablets. Dazu gibt es einen Ausgang **„USBCD Tablet Lautsprecher“**, den du in Windows wählen kannst.
Beim Abziehen verschwindet der Monitor wieder.

In den Windows-Anzeigeeinstellungen stehen zusätzlich kleinere Auflösungen im Seitenverhältnis des Tablets
(beim Tab S6 Lite 1600 × 960, 1280 × 768, 1000 × 600). Sie werden in dieser Größe übertragen und erst vom Tablet
hochgerechnet – das entlastet schwächere PCs. Schafft der Decoder des Tablets bei voller Auflösung nicht die volle
Bildwiederholrate (z. B. Xiaomi Pad 7 mit 144 Hz), bringt eine kleinere Auflösung auch mehr Bilder pro Sekunde.
Für größere Schrift bleibt die Skalierung die schärfere Wahl.

Spiegelt Windows die Anzeige („Duplizieren“), zeigt das Tablet dasselbe wie der PC-Bildschirm. Hat dieser ein anderes
Seitenverhältnis, bleibt auf dem Tablet ein schwarzer Rand; Touch und Stift treffen trotzdem genau. Für einen eigenen,
zweiten Bildschirm: Windows-Taste + P → *Erweitern*. Mit *Nur PC-Bildschirm* geht das Tablet-Display aus, bis
Windows den Tablet-Monitor wieder anzeigt.

<p align="center">
  <img src="docs/usbcd-connect.gif" width="100%" alt="Tablet anstecken: Windows meldet es als verbunden, ein Fenster wird auf den Tablet-Bildschirm gezogen">
</p>

Sprache: Deutsch oder Englisch – Setup, Windows-Programm und Tablet-App richten sich nach der jeweiligen Systemsprache.

## Voraussetzungen

* Windows 11 (64 Bit). Linux-Unterstützung ist geplant, einen Termin gibt es noch nicht.
* Android-Tablet ab Android 8.0 und ein USB-C-Datenkabel – entwickelt und getestet mit dem Samsung Galaxy Tab S6 Lite
  (siehe [Getestete Tablets](#getestete-tablets)). Auch schwächere Tablets gehen: USBCD passt Auflösung und
  Bildrate an das an, was ihr Chip schafft.
* Empfohlen: Grafikkarte mit Hardware-Encoder (NVIDIA, AMD oder Intel). Ohne läuft es per Software, aber langsamer.

### Getestete Tablets

| Tablet | Modell | Ergebnis |
|---|---|---|
| Samsung Galaxy Tab S6 Lite | SM-P620 | alles geht (Bild, Touch, S Pen mit Druck und Seitentaste, Ton, Lautstärketasten, Webcam) |
| Samsung Galaxy Tab S9 | SM-X710 | alles geht, Bild mit 2560×1600 und 120 Hz (Bericht eines Nutzers) |
| Xiaomi Pad 7 | 2410CRP4CG | Bild in 3200×2136 mit 77 Hz (bei 1600×1068 bis 144 Hz), Touch, Ton, Lautstärketasten und Webcam funktionieren; Stift nicht getestet (Bericht eines Nutzers) |

USBCD nutzt nur die üblichen Schnittstellen von Android und sollte deshalb auch mit anderen Tablets laufen.
Ausprobiert sind die meisten aber noch nicht.

**Läuft USBCD gut auf einem Tablet, das hier noch fehlt?** Dann nehme ich es gern in die Tabelle auf. So schickst
du es mir:

1. Das [Formular für Geräteberichte](../../issues/new?template=geraetebericht.yml) hier auf GitHub öffnen (*Issues* → *New issue* → *Gerätebericht / Device
   report*). Dafür brauchst du ein kostenloses GitHub-Konto.
2. Den Log öffnen: USBCD-Menü → *Einstellungen und Log öffnen* → `usbcd.log`.
3. Die Zeilen, nach denen das Formular fragt (Zeilen „Tablet:“ und „PC:“ und den Block „Tablet-Selbsttest“), ins
   Log-Feld kopieren und ankreuzen, was funktioniert. Bitte nicht den ganzen Log hochladen – das Formular braucht nur
   diese Zeilen, und darin stehen keine Seriennummern oder anderen persönlichen Angaben.

Berichte über Tablets, auf denen es nicht geht, helfen genauso.

## Wie es funktioniert

Ein Android-Tablet kann sich am USB-C-Port technisch nicht als Monitor ausgeben: Der Port arbeitet nur als
USB-*Gerät* (MTP, ADB …) und hat keinen Bildeingang. Deshalb gibt es zwei Teile:

* **Windows (Rust, Symbol in der Taskleiste):** erkennt das Tablet, startet die App, legt einen echten virtuellen
  Monitor an ([Virtual Display Driver](https://github.com/VirtualDrivers/Virtual-Display-Driver)) mit Auflösung und
  Bildrate des Tablets, nimmt ihn mit FFmpeg auf und kodiert auf der Grafikkarte (NVENC / AMF / QSV). Ton, der über
  „USBCD Tablet Lautsprecher“ (VB-CABLE) läuft, wird abgegriffen und unkomprimiert gesendet.
* **Tablet-App (Kotlin):** wählt den höchsten Display-Modus, meldet Auflösung und was jeder Decoder bei welcher
  Größe schafft, dekodiert in Hardware mit niedriger Latenz, spielt den Ton ab.
* **Verbindung:** ADB über das USB-Kabel – kein WLAN nötig.

Schafft ein Tablet die volle Auflösung nicht (z. B. Chips, die nur bis 1080p dekodieren), überträgt USBCD in der
größten Stufe, die es schafft, und das Tablet rechnet sie auf sein Display hoch; Windows behält die volle Auflösung.
Vorrang hat: Hardware-Decoder vor Software, volle Bildrate bei höchstens etwa 80 % der Kantenlänge, sonst die höchste
Auflösung mit mindestens 30 Bildern/s, sonst, was eben geht. Scheitert eine Stufe im Betrieb, nimmt USBCD sofort die
nächste und merkt sich das für dieses Tablet.

Der Standard-Ausgang für Ton wird **nicht** umgestellt. Für Ton übers Tablet in Windows „USBCD Tablet Lautsprecher“ wählen.

## Vergleich mit anderen Programmen

Alle Angaben zu den anderen Programmen stammen aus deren eigener Beschreibung (Website, App-Store-Eintrag oder
Quellcode-Seite), Stand 27.11.2026. Jeder Eintrag ist mit der Stelle verlinkt, die ihn belegt. **?** heißt: Dort
steht nichts dazu – das Programm kann es trotzdem können. Fehler gefunden? Bitte als Issue melden.

|  | USBCD | SuperDisplay | spacedesk | Duet Display | Deskreen | Samsung Second Screen |
|---|---|---|---|---|---|---|
| **Preis** | kostenlos, Open Source (GPL-3.0) | [kostenpflichtig, 3 Tage kostenlos testbar](https://superdisplay.app/#:~:text=3%2Dday%20trial) | [privat kostenlos, Lizenz für Firmen](https://www.spacedesk.net/#:~:text=Commercial%20Business%20License) | [Abo, ab 2,99 $/Monat (jährlich)](https://www.duetdisplay.com/inapp/android-pricing) | [kostenlos, Open Source (AGPL-3.0)](https://www.deskreen.com#:~:text=open%20source%20and%20free%20to%20use); Pro-Version | [Funktion der Galaxy Tabs](https://www.samsung.com/ae/support/mobile-devices/extend-your-pc-screen-to-your-galaxy-tablet/) |
| **Windows** | 11 | [10](https://play.google.com/store/apps/details?id=com.kelocube.mirrorclient#:~:text=Windows%2010) | [8.1, 10, 11](https://apps.apple.com/us/app/-/id1069217220#:~:text=Windows%2011%2C%20Windows%2010%20or%20Windows%208.1) | [Windows und Mac](https://www.duetdisplay.com/inapp/android-pricing#:~:text=Works%20with%20Windows%20and%20Mac) | [Windows, macOS, Linux](https://github.com/pavlobu/deskreen#:~:text=MacOS%2C%20Windows%20and%20Linux) | [10 ab 2004 mit Wireless Display](https://www.samsung.com/ae/support/mobile-devices/extend-your-pc-screen-to-your-galaxy-tablet/#:~:text=Wireless%20Display) |
| **Tablet** | Android 8+ (getestet: Galaxy Tab S6 Lite, Tab S9, Xiaomi Pad 7) | [Android](https://play.google.com/store/apps/details?id=com.kelocube.mirrorclient) | [Android, iPad, iPhone](https://apps.apple.com/us/app/-/id1069217220#:~:text=iPad%2C%20iPhone) | [Android, iPad, iPhone](https://www.duetdisplay.com/inapp/android-pricing#:~:text=iPad%2C%20iPhone%20or%20Android) | [jedes Gerät mit Browser](https://github.com/pavlobu/deskreen#:~:text=any%20device%20with%20a%20web%20browser) | [Galaxy Tab S7 und neuer](https://www.samsung.com/ae/support/mobile-devices/extend-your-pc-screen-to-your-galaxy-tablet/#:~:text=Galaxy%20Tab%20S7) |
| **Verbindung** | nur USB | [USB oder WLAN](https://play.google.com/store/apps/details?id=com.kelocube.mirrorclient#:~:text=via%20USB%20or%20Wi%2DFi) | [USB, WLAN, LAN](https://www.spacedesk.net/#:~:text=USB%20link%2C%20WiFi%20and%20LAN) | [USB; WLAN im Air-Abo](https://www.duetdisplay.com/inapp/android-pricing#:~:text=wired%20or%20wireless%20second%20display) | [WLAN](https://www.deskreen.com#:~:text=share%20screen%20video%20over%20WiFi) | [WLAN (Wireless Display)](https://www.samsung.com/ae/support/mobile-devices/extend-your-pc-screen-to-your-galaxy-tablet/#:~:text=Wireless%20Display) |
| **Touch** | ja | ? | [ja](https://www.spacedesk.net/#:~:text=touchscreen%20%2F%20touchpad) | [Gesten](https://www.duetdisplay.com/inapp/android-pricing#:~:text=Gesture%20support) | ? | [ja](https://www.samsung.com/ca/support/mobile-devices/how-to-use-a-second-screen-on-your-tablet/#:~:text=tablet%27s%20touch%20screen) |
| **Stift mit Druckstufen** | ja (S Pen) | [ja](https://play.google.com/store/apps/details?id=com.kelocube.mirrorclient#:~:text=pressure%2Dsensitive%20styluses) | [ja](https://www.spacedesk.net/#:~:text=pressure%20sensitive%20stylus%20pen) | ? | ? | ? ([Stifteingabe ja](https://apps.microsoft.com/detail/9pltxw5dx5kb)) |
| **Ton aufs Tablet** | ja | ? | [ja](https://www.spacedesk.net/#:~:text=audio%20%2F%20sound) | ? | ? | ? |
| **Tablet-Kamera als Webcam** | ja (Front- oder Rückkamera) | ? | [nein, geplant](https://www.spacedesk.net/#:~:text=webcam%20support) | ? | ? | ? |
| **Verbindung abgesichert** | gegenseitige Anmeldung; nur über das USB-Kabel, nicht verschlüsselt | ? | [Verschlüsselung nur in der Business-Version, nur im Netzwerk](https://www.spacedesk.net/#:~:text=password%20protection%20and%20encryption) | ? | [Ende-zu-Ende-Verschlüsselung](https://www.deskreen.com#:~:text=End%2Dto%2Dend%20encryption) | ? |

Zur Fairness: USBCD kann kein WLAN und läuft nur unter Windows 11. Wer das braucht, ist mit spacedesk oder
SuperDisplay besser bedient. Nicht in der Tabelle ist OpenDisplay, ebenfalls Open Source, weil es
[den Mac als Sender](https://github.com/peetzweg/opendisplay/blob/main/PROTOCOL.md#:~:text=the%20Mac%20app%20today) braucht.

## Sicherheit

* **USBCD läuft ohne Administratorrechte**, auch der Autostart (eine Aufgabe in der Aufgabenplanung mit deinen
  normalen Rechten). Was Rechte braucht – den virtuellen Monitor ein-/ausschalten, seinen Modus und seine Größe
  eintragen, den Lautsprecher benennen –, erledigt der Windows-Dienst **„USBCD Helper“**. Er nimmt über die lokale
  Leitung `\\.\pipe\USBCD-Helper` nur fest eingebaute Befehle mit geprüften Werten an. Keine Pfade, keine Skripte,
  kein PowerShell. Außerdem prüft er, ob der Aufrufer die installierte `USBCD.exe` ist (über ihren Programmpfad). Das
  hält andere Programme fern, ist aber keine harte Grenze gegen Schadsoftware, die schon unter deinem Konto läuft –
  deshalb können die Befehle nicht mehr, als den virtuellen Monitor zu schalten und den Tablet-Lautsprecher
  einzurichten.
* **Treiber-Herausgeber:** Der Monitor-Treiber (Virtual Display Driver) ist von der SignPath Foundation signiert,
  VB-CABLE von VB-Audio – beide nicht von Microsoft. Damit Windows bei der Installation nicht nachfragt (und stille
  Installationen wie über winget funktionieren), prüft das Setup jeweils die Signatur, trägt den Herausgeber nur für
  die Dauer der Treiberinstallation als vertrauenswürdig ein und entfernt den Eintrag danach wieder. War er bei dir
  schon eingetragen, bleibt das so.
* **Gegenseitige Anmeldung PC ↔ Tablet:** Beim Start bekommt die App über adb ein zufälliges Geheimnis
  (nur im Arbeitsspeicher, gültig solange USBCD läuft). Jede Verbindung beginnt mit einem HMAC-SHA256-
  Challenge-Response in beide Richtungen. Eine fremde App, die den USBCD-Anschluss auf dem Tablet belegt,
  bekommt so kein Bild, und niemand kann der App ein falsches Bild unterschieben. Das Geheimnis nimmt die App
  nur über den Einstieg `.Connect` an, den allein die adb-Shell öffnen darf.
* **Abgesicherte Ordner:** `C:\VirtualDisplayDriver` (Treiber-Einstellungen) und `C:\ProgramData\USBCD`
  (Logs von Dienst und Setup) dürfen nur Administratoren ändern.
* **Geprüfte Downloads:** Das Setup prüft die Signatur von VB-CABLE (VB-Audio) vor dem Start. Der Build prüft
  die Signaturen von adb (Google) und Monitor-Treiber und merkt sich SHA-256-Prüfsummen in
  `installer\deps.lock.json` – ändert sich eine Datei unbemerkt, bricht der Build ab.
* **Tablet-App** mit eigenem Release-Schlüssel signiert (`installer\keys\`, beim ersten Bauen angelegt – **sichern
  und nicht weitergeben**). Eine anders signierte Fassung (z. B. aus Android Studio) ersetzt USBCD beim Anstecken.
* **Code-Signatur (optional):** Mit `USBCD_SIGN_CERT_THUMBPRINT` (Fingerabdruck eines Code-Signing-Zertifikats im
  Zertifikatspeicher) signiert der Build `USBCD.exe`, Setup und Deinstallation.
* **Updates nur vom Herausgeber:** USBCD installiert ein Update nur, wenn das Setup mit dem Update-Schlüssel des
  Projektinhabers unterschrieben ist (ECDSA P-256, geprüft von Windows selbst). Der öffentliche Teil ist in
  `USBCD.exe` eingebaut (`host/assets/update-key.pub`), der private liegt nur beim Herausgeber. Ein gefälschtes oder
  verändertes Setup – auch eins, das im GitHub-Projekt auftaucht – wird gelöscht statt gestartet.
* **USB-Debugging** gibt dem verbundenen PC weitreichenden Zugriff auf das Tablet. Nur an eigenen PCs
  „Immer zulassen“ wählen; fremde Freigaben unter *Entwickleroptionen → USB-Debugging-Autorisierungen aufheben*
  löschen.

### Warum USB-Debugging?

USBCD muss Bild, Ton, Touch und Stift ohne spürbare Verzögerung über das USB-Kabel schicken und seine App selbst
aufs Tablet bringen und aktuell halten. Dafür wurden diese Wege abgewogen:

| Weg | Vorteil | Nachteil |
|---|---|---|
| **adb (USB-Debugging) – gewählt** | Gibt es auf jedem Android-Tablet ab Android 8. Windows braucht ab Android 10 keinen eigenen Treiber. Der PC kann die App selbst installieren und aktualisieren. Lange erprobt (auch scrcpy nutzt adb). | Die Entwickleroptionen müssen an bleiben. Programme, die schon unter deinem Windows-Konto laufen, könnten den adb-Schlüssel nutzen. |
| Android Open Accessory | Kein USB-Debugging nötig. | Die App muss man selbst installieren und aktuell halten. Windows braucht für diesen Modus womöglich einen eigenen Treiber. Kaum erprobt. |
| USB-Tethering | Kein USB-Debugging nötig. | Das Tablet wird zur Netzwerkkarte von Windows und ändert dessen Netzwerk. Nicht jedes Tablet bietet es. |
| WLAN | Kein Kabel. | Die Verzögerung schwankt – genau das soll USBCD vermeiden. |

**Was USBCD tut, um das Risiko klein zu halten:** kein Netzwerk-Port, die App lauscht nur auf `127.0.0.1` und ist
nur über das USB-Kabel erreichbar, beide Seiten melden sich gegenseitig an (siehe oben), und das Geheimnis dafür
gibt es nur über den adb-Einstieg der App.

**Was bleibt:** Wer schon Programme unter deinem Windows-Konto ausführen kann, kann über adb auch das Tablet
steuern. Tipp: USB-Debugging ausschalten, wenn du USBCD länger nicht brauchst, und Freigaben fremder PCs aufheben.

## Datenschutz

USBCD sammelt keine Daten und schickt nichts an den Herausgeber oder an Dritte. Es gibt keine Telemetrie, keine Werbung und kein
Konto.

* **Bild, Ton, Touch, Stift und Webcam** laufen nur über das USB-Kabel zwischen PC und Tablet (über adb, auf beiden
  Seiten nur an `127.0.0.1`). Nichts davon geht ins Internet, nichts wird aufgezeichnet.
* **Einzige Verbindung ins Internet** ist die [Update-Prüfung](#updates) bei GitHub. GitHub sieht dabei wie bei
  jedem Webseitenaufruf deine IP-Adresse; dafür gilt die Datenschutzerklärung von GitHub. Ausschalten: Menü →
  *Automatisch nach Updates suchen*.
* **Webcam:** nur, wenn du *Kamera des Tablets als Webcam* einschaltest, und nur die Kamera, die du gewählt hast –
  die Frontkamera, außer du wählst unter *Kamera für die Webcam* eine andere. Die Bilder bekommt nur die App, in der
  du „USBCD Tablet Webcam“ auswählst.
* **Einstellungen und Log** (`usbcd.toml`, `usbcd.log`, `diagnose.txt`) liegen nur auf deinem PC unter
  `%LOCALAPPDATA%\USBCD`. Sie verlassen ihn nur, wenn du sie selbst weitergibst, z. B. in einem Issue.

## Einrichtung

### Tablet (einmalig)
1. Entwickleroptionen freischalten: 7× auf *Buildnummer* tippen, bis „Du bist jetzt Entwickler“ erscheint.
   * Samsung: Einstellungen → Tabletinfo → Softwareinformationen → *Buildnummer*
   * Die meisten anderen Tablets: Einstellungen → Über das Tablet → *Build-Nummer*
   * Nicht gefunden? In der Suche der Einstellungen „Build“ eingeben.
2. Einstellungen → Entwickleroptionen (bei vielen Tablets unter *System*) → **USB-Debugging** einschalten.
3. Samsung ab One UI 6: **Auto Blocker** ausschalten (Einstellungen > Sicherheit und Datenschutz > Auto Blocker).
   Solange er an ist, blockiert das Tablet Befehle über USB, und USBCD kann seine App weder installieren noch starten.
   Ab One UI 8.5 auf derselben Seite auch das automatische Wiedereinschalten ausschalten, sonst ist der Auto Blocker
   nach 30 Minuten wieder an.

### Installieren
1. Die neueste **`USBCD-Setup-<version>.exe`** unter [Releases](../../releases/latest) herunterladen und ausführen.
   Das Setup erklärt vorab, was passiert; Windows fragt bis zu zweimal nach Treiber-Software
   (Monitor, VB-CABLE) – jeweils *Installieren*. Nach der ersten VB-CABLE-Installation einmal neu starten.
2. Tablet anstecken und „USB-Debugging zulassen?“ mit **„Immer von diesem Computer zulassen“** bestätigen.
   **Die App wird automatisch auf das Tablet übertragen** und bei neuen Versionen aktualisiert.

Läuft? Dann viel Spaß damit. Wenn du Danke sagen möchtest, kannst du mir [einen Kaffee spendieren](https://buymeacoffee.com/unusual_paper97).

Wer das Setup selbst bauen möchte: siehe [Selbst bauen](#selbst-bauen).

## Bedienung

USBCD läuft als **Symbol im Infobereich der Taskleiste** (ggf. unter ^). Klick darauf öffnet das Menü:

<p align="center">
  <img src="docs/usbcd-tray.gif" width="100%" alt="Das USBCD-Menü im Infobereich: Kamera des Tablets als Webcam einschalten">
</p>

| Menüpunkt | Wirkung |
|---|---|
| Status | z. B. „Verbunden: Galaxy Tab S6 Lite · 2000×1200 · 60 Hz“ |
| Auf dem Tablet anzeigen | App öffnen, nachdem sie auf dem Tablet geschlossen wurde |
| Geräte | alle bekannten Geräte; Haken = als Bildschirm verwenden, Klick schaltet um. Neue Geräte stehen hier mit „Neu: … – als Bildschirm verwenden“ |
| Ton zum Tablet übertragen | Ton-Übertragung ein/aus |
| Touch und Stift am Tablet | Finger und S Pen bedienen Windows auf dem Tablet-Monitor (Standard: an) |
| Stiftdruck | Weich (wenig Kraft nötig) · Linear (Standard) · Hart (feiner bei leichtem Druck) |
| Seitentaste des Stifts | Rechtsklick (Standard, auch per Klick in der Luft) · Radierer, solange gedrückt |
| Info-Anzeige auf dem Tablet | Bilder/s, Datenrate, Dekodierzeit und USB-Laufzeit oben links (Standard: aus) |
| Tablet mit dem PC-Bildschirm aus- und einschalten | Geht der PC-Bildschirm aus oder wird der PC gesperrt, geht auch das Tablet-Display aus – und wieder an (Standard: an) |
| Kamera des Tablets als Webcam | legt in Windows die Kamera „USBCD Tablet Webcam“ an (Standard: aus) – siehe unten |
| Kamera für die Webcam | nur, wenn das Tablet mehr als eine passende Kamera hat: Frontkamera (Standard), Rückkamera, andere Brennweiten – wird je Tablet gemerkt |
| „Nicht stören“ auf dem Tablet, solange es Monitor ist | keine Benachrichtigungen über dem Bild; danach wie vorher. Braucht einmal die Erlaubnis auf dem Tablet (Standard: aus) |
| Lautstärketasten des Tablets regeln den Tablet-Lautsprecher | die Tasten am Tablet stellen „USBCD Tablet Lautsprecher“ in Windows lauter/leiser, mit Anzeige auf dem Tablet (Standard: an) |
| Tablet ausschalten (Bild und Ton) | Tablet-Monitor weg, Tablet-Display aus, ohne das Kabel zu ziehen; derselbe Menüpunkt schaltet wieder ein |
| Bildqualität | Sparsam (10 Mbit/s) · Standard (automatisch) · Hoch (40 Mbit/s) · Maximal (gleichbleibende Qualität) – dazu *Standbilder verlustfrei*, siehe [Farbtreue](#farbtreue) |
| Tablet-Helligkeit | Gerätehelligkeit verwenden · 100 % · 75 % · 50 % · 25 % · 10 % – wirkt sofort |
| Soundeinstellungen / Anzeigeeinstellungen | öffnet die Windows-Einstellungen |
| Einstellungen und Log öffnen | Ordner mit `usbcd.toml` und `usbcd.log` |
| Beim Anmelden automatisch starten | Autostart ein/aus |
| Update auf … installieren | erscheint, sobald es eine neue Version gibt – siehe [Updates](#updates) |
| Automatisch nach Updates suchen | sieht kurz nach dem Start und danach täglich bei GitHub nach (Standard: an) |
| USBCD unterstützen | öffnet meine Buy-Me-a-Coffee-Seite im Browser – ganz freiwillig |
| Über USBCD … | Version, Lizenz und Gewährleistungsausschluss; öffnet auf Wunsch die Lizenztexte |
| USBCD beenden | |

**Verhalten:**
* **Neues Gerät:** USBCD installiert oder startet nichts ungefragt. Es erscheint die Benachrichtigung „Neues Gerät
  erkannt“ mit *Als Bildschirm verwenden* und *Nie für dieses Gerät*. Ignorierst du sie, passiert nichts. Die Antwort
  gilt dauerhaft für dieses Gerät und ist im Menü unter *Geräte* änderbar. Geräte, auf denen die USBCD-App schon
  installiert ist, gelten als zugelassen. Emulatoren und WLAN-Debugging werden nie angefasst.
* Bei zugelassenen Geräten öffnet sich die App beim Anstecken automatisch; Windows meldet „Tablet verbunden“.
* Benachrichtigungen kommen von „USBCD“ mit Logo; Statusmeldungen leise, Fehler mit Ton und „Log öffnen“.
* **Skalierung:** USBCD meldet Windows die echte Größe des Tablet-Displays (aus der Pixeldichte, die das Tablet
  kennt). Windows wählt daraus selbst die empfohlene Skalierung, wie bei einem echten Monitor; ändern lässt sie sich
  wie gewohnt unter *Einstellungen → System → Anzeige*, Windows merkt sich das je Tablet. Meldet ein Tablet
  unplausible Werte, bleibt es bei 100 % (steht im Log). Hat der PC keinen Hardware-Encoder (dann rechnet der
  Prozessor jedes Bild), empfiehlt Windows die nächstkleinere Auflösung, z. B. 1600 × 960 statt 2000 × 1200 – das
  läuft flüssiger, das Tablet rechnet hoch. Wählbar bleibt jede Auflösung.
* **Autostart:** USBCD startet über die Aufgabenplanung direkt bei der Anmeldung. Windows bremst normale
  Autostart-Programme sonst um rund 10 Sekunden aus. Ein- und ausschalten im Menü; in *Task-Manager → Autostart*
  taucht USBCD deshalb nicht auf. Klappt die Aufgabe nicht, nimmt USBCD den üblichen Autostart-Eintrag.
* **Hintergrundbild:** Windows verliert beim Hinzufügen/Entfernen virtueller Monitore gern das Hintergrundbild
  (schwarzer Desktop). USBCD merkt sich vorher das Bild jedes Bildschirms und setzt es danach wieder; der
  Tablet-Monitor bekommt das Bild des Hauptbildschirms. Diashow, Windows-Blickpunkt und einfarbige Hintergründe
  bleiben unangetastet.
* Schließt du die App, bleibt sie zu – fortsetzen über *Auf dem Tablet anzeigen* oder die App selbst öffnen.
* Kurze USB-Aussetzer werden in ~2 s still überbrückt; der Monitor bleibt bestehen.
* Ohne Verbindung zeigt das Tablet einen ruhigen, animierten Hintergrund mit Status – nie das eingefrorene letzte Bild.
* Probleme (USB-Debugging nicht erlaubt, App fehlt, Übertragungsfehler) meldet Windows mit dem nächsten Schritt.
* Die Lautstärke des Tablets wird nicht verändert.

<p align="center">
  <img src="docs/usbcd-pen.gif" width="100%" alt="Der S Pen auf dem Tablet: Linie mit Druckstufen, Klick auf die Seitentaste öffnet das Rechtsklick-Menü, Radierer bei gehaltener Taste">
</p>

**Touch und S Pen:** Der Stift kommt in Windows als echter Stift an – mit Druckstufen, Schweben (der Mauszeiger
folgt dem Stift, ohne zu klicken), Seitentaste und, falls der Stift sie meldet, Neigung. Das gilt für
alle Programme, die Windows-Stifteingabe („Windows Ink“) nutzen, z. B. Affinity, Krita, Photoshop, OneNote, Browser.
Finger tippen, ziehen und scrollen wie auf einem Touch-Bildschirm. Liegt beim Zeichnen der Handballen auf, werden
Finger bis kurz nach dem Absetzen des Stifts ignoriert.
* Programme, die nur den alten WinTab-Treiber kennen, bekommen keinen Druck (dafür bräuchte es einen Treiber).
* Fenster, die mit Administratorrechten laufen, lassen sich von Windows aus Sicherheitsgründen nicht per Touch/Stift
  bedienen (z. B. Benutzerkontensteuerung).
* Was die Seitentaste macht, stellst du unter *Seitentaste des Stifts* ein:
  * **Rechtsklick** (Standard): Taste halten und tippen, wie unter Windows üblich, oder einfach klicken, während der
    Stift schwebt.
  * **Radierer, solange gedrückt**: Mit gehaltener Taste radiert der Stift, wie das Radierer-Ende am Surface Pen.
    Umgeschaltet wird beim Schweben, nie mitten im Strich.
* Samsung öffnet beim Drücken der S-Pen-Taste im Schweben „Air Command“. Soll die Taste nur in Windows wirken,
  schaltest du das unter *Einstellungen → Erweiterte Funktionen → S Pen → Air Command* ab.

**Webcam:** Mit *Kamera des Tablets als Webcam* erscheint in Windows 11 die Kamera „USBCD Tablet Webcam“. Du
wählst sie in der jeweiligen App selbst aus (Teams, Discord, Zoom, Browser, Windows-Kamera-App) – USBCD macht sie nie
zur Standardkamera.
* Welche Kamera: die Frontkamera, außer du wählst unter *Kamera für die Webcam* eine andere (erscheint nur, wenn das
  Tablet mehr als eine hat). USBCD merkt sich die Wahl je Tablet. Infrarot-, Tiefen- und Schwarzweiß-Kameras stehen
  nicht in der Liste. Viele Geräte bieten Apps nur eine Rückkamera an, auch wenn sie mehrere Objektive haben.
* Auch die Webcam selbst bleibt eingestellt: einmal einschalten, dann ist sie bei jedem Anstecken wieder da.
* Die Kamera des Tablets läuft nur, während eine App die Webcam wirklich benutzt (Android zeigt dann den grünen
  Kamera-Punkt). Sonst ist sie aus.
* Beim ersten Einschalten fragt das Tablet einmal „Kamerazugriff erlauben?“.
* Ohne Bild (Tablet nicht verbunden, ausgeschaltet, Zugriff verweigert) zeigt die Webcam ein Hinweisbild.
* Bild: 1280×720, bis 30 Bilder/s. Die Kamera existiert nur, solange USBCD läuft, und nur für deinen Windows-Benutzer.
* Microsoft Teams ist bei virtuellen Kameras allgemein wählerisch (auch bei OBS & Co.). Klappt es dort nicht, liegt
  das an Teams; in Discord, Zoom und im Browser sollte die Webcam normal laufen.

**Tablet-Display mit dem PC:** Das Display geht wirklich aus (nicht nur dunkel) und kommt beim Aufwecken bzw.
Entsperren des PCs von selbst wieder. Bild und Ton laufen in der Zeit weiter; der Tablet-Monitor bleibt in Windows,
deine Fenster bleiben also, wo sie sind. Ist am Tablet eine Displaysperre eingerichtet, erscheint USBCD trotzdem
direkt über dem Sperrbildschirm.

## Updates

USBCD sieht kurz nach dem Start und danach einmal täglich im GitHub-Projekt nach, ob es eine neue Version gibt.
Wenn ja, erscheint eine Benachrichtigung mit **Jetzt aktualisieren**, **Was ist neu?** (öffnet die Release-Seite mit allen Änderungen) und
**Version überspringen**. Im Menü steht dann **Update auf … installieren** – auch wenn die Benachrichtigung
übersprungen wurde. **Was ist neu in …?** im Menü zeigt die Änderungen der installierten Version.

<p align="center">
  <img src="docs/usbcd-update.gif" width="100%" alt="Update-Hinweis, Download und die Prüfungen, die USBCD vor dem Start des Setups macht">
</p>

* Installiert wird nur nach deinem Klick. USBCD lädt das Setup und seine Signaturdatei, prüft die Unterschrift und
  startet erst dann das Setup; Windows fragt wie bei jeder Installation nach Administratorrechten. Programm und
  Tablet-App werden aktualisiert, deine Einstellungen bleiben.
* Gesendet wird nichts außer der Anfrage selbst – GitHub sieht wie bei jedem Webseitenaufruf deine IP-Adresse.
  Ausschalten: Menü → *Automatisch nach Updates suchen*.
* Vorabversionen (z. B. `build-deps-…` mit den Dateien zum Bauen) werden nie angeboten.

## Weitere Einstellungen

`%LOCALAPPDATA%\USBCD\usbcd.toml` (Menü → *Einstellungen und Log öffnen*). Die wichtigsten Werte stellt das Menü ein.

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `encoder` | `"auto"` | `nvenc` / `amf` / `qsv` / `software` |
| `codec` | `"auto"` | `hevc` / `avc` |
| `bitrate_mbps` | `0` | 0 = automatisch (20–80 Mbit/s) |
| `max_fps` | `0` | 0 = Tablet-Maximum |
| `tablet_brightness` | `100` | Helligkeit des Tablets in % (`0` = Gerätehelligkeit verwenden; ältere App-Versionen unter 30 nutzen `100` %) |
| `audio_enabled` | `true` | Ton übertragen |
| `audio_device_rename` | `"USBCD Tablet Lautsprecher"` | Name des Lautsprechers in Windows (englisches Windows: „USBCD Tablet Speakers“) |
| `auto_switch_audio` | `false` | Tablet-Lautsprecher beim Anstecken automatisch zum Standard machen |
| `volume_mode` | `"auto"` | `manual` / `off`, falls die Windows-Lautstärke doppelt bzw. gar nicht wirkt |
| `hide_cable_output` | `true` | Aufnahmeseite „CABLE Output“ ausblenden (Programme können den Tablet-Ton dann nicht als Mikrofon aufnehmen) |
| `display_position` | – | Wird automatisch gemerkt, wenn du den Tablet-Monitor in den Windows-Anzeigeeinstellungen verschiebst; Zeile löschen = wieder „rechts neben dem Hauptbildschirm“ |
| `tablet_input` | `true` | Touch und S Pen steuern Windows (auch im Menü) |
| `pen_pressure` | `"linear"` | Druckkurve des S Pen: `soft` / `linear` / `hard` (auch im Menü) |
| `pen_button` | `"right_click"` | Seitentaste des S Pen: `right_click` / `eraser` (auch im Menü) |
| `show_stats` | `false` | Info-Anzeige auf dem Tablet (auch im Menü) |
| `follow_pc_power` | `true` | Tablet-Display mit dem PC-Bildschirm aus/an (auch im Menü) |
| `webcam` | `false` | Kamera des Tablets als Webcam (auch im Menü) |
| `webcam_camera` | – | je Tablet unter `[devices.…]`: Kamera für die Webcam (wird im Menü gewählt); Zeile löschen = Frontkamera |
| `tablet_dnd` | `false` | „Nicht stören“ auf dem Tablet, solange es Monitor ist (auch im Menü) |
| `tablet_volume_keys` | `true` | Lautstärketasten des Tablets regeln den Tablet-Lautsprecher (auch im Menü) |
| `sparse_frames` | `true` | Bilder nur bei Änderungen senden – nur bei Tablets, deren Dekoder jedes Bild sofort ausgibt (prüft die App selbst); spart Grafikkarte, USB und Tablet-Akku |
| `quality_max` | `false` | Bildqualität *Maximal* (auch im Menü) |
| `lossless_stills` | `false` | Standbilder verlustfrei (auch im Menü) |
| `stream_priority` | `true` | Vorrang für die Bildübertragung: Grafikchip „hoch“, CPU „höher als normal“ für FFmpeg; `false`, falls ein anderes Programm (z. B. ein Spiel oder Parsec) darunter leidet |
| `update_check` | `true` | Kurz nach dem Start und täglich nach einer neuen Version sehen (auch im Menü) |
| `update_skip` | `""` | Diese Version nicht mehr per Benachrichtigung anbieten (wird von „Version überspringen“ gesetzt) |

## Farbtreue

Für Gestaltungsarbeit zählt vor allem, wie genau die Farben ankommen:

* **Farbumrechnung:** USBCD rechnet das Bild mit einer festen Farbmatrix um und vermerkt sie im
  Video – das Tablet dekodiert die Farben so, wie sie gemeint sind.
* **Bildqualität → Maximal:** gleichbleibende Qualität statt gleichbleibender Datenrate (NVIDIA;
  andere Grafikchips nutzen die höchste Datenrate). Braucht mehr Daten – über USB kein Problem – und
  bei großen Änderungen wenige Millisekunden mehr Verzögerung. Gedacht für starke PCs.
* **Standbilder verlustfrei** (Menü *Bildqualität*): Steht das Bild kurz still, schickt USBCD ein
  pixelgenaues Bild hinterher – exakte Farbwerte, volle Farbauflösung (kein Farbsaum an roter oder
  blauer Schrift), keine Kompressionsspuren. Sobald sich etwas bewegt, übernimmt wieder das normale
  Video. Nur, wenn der Tablet-Monitor in der nativen Auflösung des Tablets läuft. Blinkt etwas
  dauerhaft (z. B. ein Text-Cursor), pausieren die Standbilder, damit das Bild nicht ständig zwischen
  scharf und weich wechselt. Kostet am PC etwas Rechenzeit – gedacht für starke PCs.
* **Farbprofil:** Das Panel des Tablets ist ab Werk nicht kalibriert. Mit einem Messgerät lässt es
  sich vermessen (z. B. mit [DisplayCAL](https://displaycal.net/)) und das Profil in Windows dem
  Tablet-Monitor zuordnen (*Farbverwaltung*). Farbverwaltete Programme (Photoshop, Affinity, Krita,
  Browser) zeigen dann genaue Farben. **Nur ein Profil** erstellen, ohne Kalibrierkurven – die wendet
  Windows auf einem virtuellen Monitor möglicherweise nicht an. Die Zuordnung bleibt, weil der
  Tablet-Monitor jedes Mal mit derselben Kennung erscheint.
* Am Tablet für Farbarbeit Blaulichtfilter ausschalten (Samsung: *Augenkomfort* bzw. *Blaulichtfilter*).

## Tipps für schwache Laptops

Laptops ohne eigene Grafikkarte teilen einen Grafikchip zwischen Desktop, Browser, Aufnahme und
Kodierung. USBCD gibt seiner Übertragung selbst Vorrang (`stream_priority`). Außerdem hilft:

* **Netzteil anschließen.** Auf dem Akku laufen Windows und der Grafikchip langsamer. Einstellungen →
  System → Energie → *Energiemodus: Beste Leistung*.
* **Intel-Grafik:** Im Intel Graphics Command Center (Intel Graphics Software) gibt es getrennte
  Energiepläne für Akku und Netzbetrieb.
* **Kleinere Auflösung** für den Tablet-Monitor in den Windows-Anzeigeeinstellungen (z. B. 1600 × 960)
  – das Tablet rechnet sie hoch.
* **Weniger Effekte:** Transparenzeffekte und Animationen in Windows kosten ebenfalls Grafikleistung
  (Einstellungen → Barrierefreiheit → Visuelle Effekte).

## Fehlersuche

Alles steht in `usbcd.log` (Menü → *Einstellungen und Log öffnen*). Bei jedem Verbinden schreibt die App dort
einen **Tablet-Selbsttest** hinein: Android-Version, Chip, Decoder, Ton, Kamera, Stift und – falls es einen gab –
den letzten Absturz der App. Die Zeile **„PC:“** daneben nennt Prozessor, Arbeitsspeicher, Grafikchip, Encoder und
Akku- oder Netzbetrieb. Startmenü → **USBCD – Diagnose** sammelt alle wichtigen Angaben in `diagnose.txt`. Dienst und Setup protokollieren nach `C:\ProgramData\USBCD`.

* **„Hilfsdienst fehlt“:** Setup erneut ausführen (*Dienste* → „USBCD Helper“ muss *Wird ausgeführt* zeigen).
* **„Sicherheitswarnung: Eine andere App … gibt sich als USBCD aus“:** Unbekannte Apps auf dem Tablet prüfen und
  das Tablet neu starten. Das Tablet zeigt in diesem Fall „Verbindung blockiert“.

* **Bild kommt nicht / bricht ab:** Menü → *Bildqualität → Sparsam* testen. Startet der Hardware-Encoder immer
  wieder nicht, wechselt USBCD von selbst zum Software-Encoder (bei `encoder = "auto"`); erzwingen lässt er sich mit
  `encoder = "software"` in `usbcd.toml`.
* **Monitor erscheint nicht:** Im Geräte-Manager unter *Grafikkarten* muss „Virtual Display Driver“ stehen
  (ohne Tablet absichtlich deaktiviert).
* **Kein Ton:** Ist in Windows „USBCD Tablet Lautsprecher“ gewählt und *Ton zum Tablet übertragen* an?
* **App lässt sich nicht installieren:** Meldung beachten, sie nennt den nächsten Schritt passend zum Hersteller.
  Oft wartet auf dem Tablet eine Abfrage, die man bestätigen muss. Antwortet das Tablet 5 Minuten lang nicht,
  bricht USBCD die Installation ab; danach das Tablet neu anstecken. Passt die vorhandene App nicht, sie auf dem
  Tablet deinstallieren.
* **Tablet wird gar nicht erkannt (kein Samsung):** Ab Android 10 braucht Windows keinen eigenen Treiber. Ältere
  Tablets (Android 8 und 9) und Amazon-Fire-Tablets brauchen unter Umständen den USB-Treiber ihres Herstellers.
* **Tablet zeigt „Bild wird nicht unterstützt“:** Kein Decoder des Tablets konnte das Bild dekodieren, auch nicht
  in der kleinsten Stufe. Welche Stufen probiert wurden, steht im Log (Zeilen „Übertragungsstufen“ und „Tablet kann …
  nicht anzeigen“) – gern als Issue melden.
* **Bild kleiner als das Display:** Steht im Log „Gemerkt: bessere Stufen scheiterten“, beginnt USBCD bei diesem
  Tablet mit einer kleineren Stufe. Neu probieren: in `usbcd.toml` beim Gerät die Zeile `stream_fallback` löschen
  (passiert auch von selbst nach 14 Tagen oder einem App-/Android-Update).
* **Samsung-Tablet wird nicht erkannt oder die App startet nicht:** Prüfen, ob Auto Blocker an ist
  (Einstellungen > Sicherheit und Datenschutz > Auto Blocker). Er blockiert Befehle über USB, also ausschalten.
  Geht es nach etwa 30 Minuten plötzlich nicht mehr: Ab One UI 8.5 schaltet er sich von selbst wieder ein, wenn das
  automatische Wiedereinschalten auf derselben Seite an ist.
* **Signal (oder eine andere App) bleibt auf dem Tablet schwarz oder leer:** Signal Desktop schaltet unter Windows 11
  von sich aus die *Bildschirmsicherheit* ein. Signal markiert sein Fenster dabei mit einer Windows-Funktion
  (`SetWindowDisplayAffinity`, dieselbe Art Schutz, mit der Streaming-Apps Screenshots verhindern), und Windows lässt
  das Fenster dann bei jeder Bildschirmaufnahme weg – bei Screenshots, Bildschirmaufzeichnungen und Microsoft Recall.
  Ein echter Monitor bekommt sein Bild direkt von der Grafikkarte, dort erscheint Signal ganz normal. Beim Tablet ist
  das anders: USBCD muss das Bild des virtuellen Monitors aufnehmen (Windows Graphics Capture), kodieren und übers
  Kabel schicken – und auch bei dieser Aufnahme blendet Windows geschützte Fenster aus. USBCD versucht nicht, das zu
  umgehen. Entweder Signal auf dem PC-Bildschirm lassen oder den Schutz in Signal unter *Einstellungen → Datenschutz
  → Bildschirmsicherheit* ausschalten (Signal warnt vorher; danach können Screenshot-Programme und Recall Signal wieder
  aufnehmen). Andere Apps, die Screenshots sperren, verhalten sich genauso.

**Deinstallieren:** *Einstellungen → Apps → USBCD*. Entfernt Programm, Hilfsdienst, Monitor-Gerät samt
Treiberpaket, Autostart, Startmenü-Einträge, Einstellungen, Logs (`%LOCALAPPDATA%\USBCD`, `C:\ProgramData\USBCD`)
und `C:\VirtualDisplayDriver`. Es fragt, ob auch VB-CABLE und die App auf dem angeschlossenen Tablet weg sollen;
bleibt VB-CABLE, wird es auf den Auslieferungszustand zurückgesetzt. Parsec und andere virtuelle Monitore bleiben
unberührt. Bewusst erhalten bleiben: der adb-Schlüssel `%USERPROFILE%\.android` (teilt sich USBCD mit Android
Studio) und der Quellcode-Ordner samt `installer\keys\`.

## Grenzen

* USB-Debugging muss an bleiben.
* Bei Xiaomi, Redmi und POCO lässt sich „Über USB installieren“ nur mit Xiaomi-Konto (bei Geräten mit SIM-Fach auch
  mit SIM-Karte) einschalten. Ohne kann USBCD seine App nicht installieren, damit läuft es (getestet mit dem Xiaomi Pad 7).
* Latenz typisch 1–3 Bilder – gut für Büro, Video und die meisten Spiele.
* Ein Tablet gleichzeitig; Druckstufen nur in Programmen mit Windows-Stifteingabe (nicht WinTab).
* Apps, die Bildschirmaufnahmen sperren (z. B. Signal mit *Bildschirmsicherheit*), bleiben auf dem Tablet schwarz oder
  leer – siehe [Fehlersuche](#fehlersuche).
* Windows-Menüs und -Benachrichtigungen verwenden die Systemschrift (Space Grotesk nur in der Tablet-App).

## Selbst bauen

**Benötigt:**
* [Rust](https://rustup.rs) (stable) – samt „Visual Studio C++ Build Tools“, deren Installation der Rust-Installer anbietet.
* [Android Studio](https://developer.android.com/studio) – bringt Android-SDK und Java 17 mit. Den Ordner `android` einmal öffnen und synchronisieren.
* [Inno Setup](https://jrsoftware.org/isinfo.php) 6.6 oder neuer – fehlt es, installiert das Build-Skript es per winget.

**Bauen:**
1. Im Ordner `installer` auf **`Setup bauen.cmd`** doppelklicken. Das Skript baut das Windows-Programm **und die
   Tablet-App**, lädt beim ersten Mal FFmpeg, adb und den Monitor-Treiber und erzeugt
   **`installer\Output\USBCD-Setup-<version>.exe`**. Bei Fehlern bleibt das Fenster offen (Protokoll: `installer\build.log`).
   Wurde das Projekt als ZIP heruntergeladen, fragt Windows eventuell einmal, ob das Skript trotzdem ausgeführt werden
   soll – das ist bei heruntergeladenen Skripten normal.
2. Beim ersten Bauen entsteht in `installer\keys\` ein eigener Signaturschlüssel für die Tablet-App. **Sichern und nie
   hochladen** (steht in `.gitignore`). Selbst gebaute Apps sind damit anders signiert als die aus den Releases; beim
   Wechsel ersetzt USBCD die App auf dem Tablet.
3. **Updates signieren kann nur der Projektinhaber.** Ohne seinen Update-Schlüssel entsteht ein Setup ohne
   Signaturdatei – es lässt sich normal installieren, wird aber nie als Update angeboten. Wer eine eigene Fassung mit
   eigenen Updates verteilen möchte, schreibt `none` in `host\assets\update-key.pub`; der nächste Build legt dann
   einen eigenen Update-Schlüssel an (Sicherung: `installer\keys\update-signing-backup.txt` – in einen
   Passwortmanager übernehmen und die Datei löschen). Zu jedem Release gehören dann Setup **und** `.sig`-Datei.

Die Fremdprogramme (FFmpeg, adb, Monitor-Treiber) liegen nicht im Repository. Das Build-Skript lädt sie in festen
Versionen – FFmpeg und adb aus dem Release [build-deps-1](../../releases/tag/build-deps-1), den Monitor-Treiber aus
seinem eigenen Projekt –, prüft ihre Signaturen und vergleicht sie mit den Prüfsummen in `installer\deps.lock.json`.
So baut jeder mit exakt denselben Dateien.
Fehlt Android Studio oder wurde der Ordner `android` nie synchronisiert, entsteht das Setup trotzdem, aber **ohne
Tablet-App** – das Skript warnt dann. Die Tablet-App lässt sich auch direkt über Android Studio installieren
(Ordner `android` öffnen → ▶ Run).

## Aufbau

```
docs/       Animationen für diese README
android/    Android-Studio-Projekt (Kotlin, keine Fremdbibliotheken in der App)
            MainActivity (Verbindung, Helligkeit), LoadingScreen (Ladebildschirm), LoaderState,
            Knot, KnotView, LoaderViews (Lade-Animation), Fonts, DisplayInfo, StreamServer,
            VideoDecoder, AudioPlayer (mit Ausgleich der Ton-Takte), Proto, Auth, InputForwarder,
            InputQueue, SelfTest (Selbsttest und letzter Absturz fürs PC-Log)
            src/test: Tests ohne Tablet (gradlew test)
            res/values (Englisch), res/values-de (Deutsch), adaptives Icon mit Monochrom-Ebene
host/       Rust: main (Start, Setup-Befehle), devices (Geräte-Erkennung, App-Installation),
            tray (Menü), session (eine Verbindung), helper (Dienst und Zugang), auth (Anmeldung),
            vdd, edid (Displaygröße für Windows), display, driver, video, still (verlustfreie
            Standbilder), nal, audio, autostart, pcinfo, i18n, config, proto, adb, log, process, state, win (Windows-Bausteine)
installer/  Setup bauen.cmd · build-installer.ps1 · USBCD.iss (de/en) · setup-helper.ps1 · diagnose.ps1
            · deps.lock.json (Prüfsummen) · Erklärseiten · THIRD-PARTY.txt
.github/    Automatische Prüfungen (Tests, clippy, App-Build), Vorlage für Geräteberichte und Spenden-Link
```

## Mitmachen

Fehler und Ideen gern als [Issue](../../issues). Hast du USBCD mit einem anderen Tablet ausprobiert: Für einen
[Gerätebericht](../../issues/new?template=geraetebericht.yml) gibt es eine Vorlage. Bei Fehlern hilft die Datei
`diagnose.txt` (Startmenü → **USBCD – Diagnose**) oder `usbcd.log` – vor dem Hochladen kurz durchsehen, ob etwas Persönliches drinsteht.
Pull Requests sind willkommen; alle sichtbaren Texte gibt es auf Deutsch und Englisch.

Wenn dir USBCD nützt und du Danke sagen möchtest, kannst du mir [einen Kaffee spendieren](https://buymeacoffee.com/unusual_paper97).
Ganz freiwillig – Fehlerberichte und Geräteberichte helfen genauso.

## Lizenz

Copyright © 2026 Samuel E. Ramirez. USBCD ist freie Software unter der
[GNU General Public License v3.0 oder später](LICENSE) und wird ohne jede Gewährleistung bereitgestellt, soweit das
Gesetz es zulässt. Zustimmen musst du der Lizenz nicht, um USBCD zu benutzen. Fremdkomponenten (FFmpeg, adb, Virtual Display Driver,
Space Grotesk, VB-CABLE, Rust-Bibliotheken) und ihre Lizenzen: [installer/THIRD-PARTY.txt](installer/THIRD-PARTY.txt).

Samsung, Galaxy, Android, Windows und weitere genannte Namen sind Marken ihrer Inhaber. USBCD ist ein unabhängiges
Projekt und steht in keiner Verbindung zu diesen Unternehmen.
