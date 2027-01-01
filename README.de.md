<p align="center"><img src=".github/bilder/kopf-de.webp" width="100%" alt="Lunox Capture. Screenshots, Aufnahmen und Clips aus Spielen."></p>

<p align="center"><a href="README.md">English</a> &nbsp;·&nbsp; <b>Deutsch</b></p>

Der Schuss deines Lebens, und niemand hat aufgenommen? Drück <kbd>Strg</kbd> <kbd>F9</kbd>. Capture hält die letzten 30 Sekunden deines Spiels bereit und speichert sie als Clip. Gehört zur [Lunox-Familie](https://github.com/LunoX-OS), läuft aber auch allein.

<p><a href="https://github.com/LunoX-OS/.github/releases/latest/download/Lunox-Setup.exe"><img src=".github/bilder/laden-de.webp" height="44" alt="Lunox herunterladen"></a></p>

Der Knopf lädt ein Setup für alle Lunox-Programme. Öffne die Datei und kreuz Lunox Capture an, dazu, was du sonst noch magst. Um den Quelltext oben auf dieser Seite musst du dich nicht kümmern.

**Zum ersten Mal hier?** [Schritt für Schritt vom Herunterladen bis zum ersten Start](https://github.com/LunoX-OS/.github/blob/main/profile/README.de.md#so-kommst-du-an-lunox)

**Verfügbar für Windows 11 mit 64 Bit (Intel oder AMD).** Windows 10 ist nicht getestet. Kostenlos, ohne Konto, ohne Werbung.

## Die Tasten

| Tasten | Was passiert |
|---|---|
| <kbd>Strg</kbd> <kbd>F9</kbd> | Die letzten 30 Sekunden speichern |
| <kbd>Strg</kbd> <kbd>F10</kbd> | Aufnahme starten und stoppen |
| <kbd>Strg</kbd> <kbd>Druck</kbd> | Bereich ausschneiden, bemalen, Privates verdecken |
| <kbd>Strg</kbd> <kbd>Umschalt</kbd> <kbd>Druck</kbd> | Der ganze Bildschirm |
| <kbd>Win</kbd> <kbd>Umschalt</kbd> <kbd>S</kbd> | Bereich ausschneiden, wenn du es einschaltest |

Die ersten vier kannst du ändern. Win Umschalt S gehört sonst dem Snipping Tool: Schalte es in Capture unter „Tasten“ ein und wähle Capture dann einmal in den Windows-Einstellungen aus. Videos und Texterkennung bleiben beim Snipping Tool.

## Bearbeiten und teilen

<img src=".github/bilder/schnitt.webp" width="100%" alt="Clip aus einem erfundenen Rennspiel bearbeiten: kürzen, Hochformat, Stellen verdecken, klein genug für Discord.">

Kürz deinen Clip, bring ihn ins Hochformat, verdeck Namen und Chats. Ein Schalter hält die Datei unter 10 MB, dann passt sie ohne Nitro in Discord. Das Original bleibt, wie es ist.

## Gut zu wissen

- In dein Spiel wird nichts eingeschleust. Capture nimmt über die offizielle Schnittstelle von Windows auf, und deine Grafikkarte rechnet.
- Das Mikrofon ist aus, bis du es einschaltest. Bevor du andere aufnimmst, frag sie.
- Zehn Looks stehen zur Wahl, dieselben wie in [Lunox Deck](https://github.com/LunoX-OS/deck). Du brauchst Deck dafür nicht.
- Alles bleibt auf deinem PC. Ins Netz geht nur eins: Capture fragt höchstens einmal am Tag bei GitHub nach, ob es eine neue Version gibt. GitHub sieht dabei deine IP-Adresse und den Namen des Programms. Geladen oder gestartet wird dabei nichts. Die Nachfrage kannst du in den Einstellungen abschalten.

## Sag mir, wie du es findest

Lunox Capture ist ganz neu. Schreib mir, wie du es findest, auch wenn dich etwas nervt. Ein Satz reicht.

**[Meinung schreiben](https://github.com/LunoX-OS/capture/issues/new?template=1-review.yml)** &nbsp;·&nbsp; **[Fehler melden](https://github.com/LunoX-OS/capture/issues/new?template=2-bug.yml)** &nbsp;·&nbsp; **[Idee vorschlagen](https://github.com/LunoX-OS/capture/issues/new?template=3-idea.yml)**

Du brauchst dafür ein kostenloses GitHub-Konto, und was du dort schreibst, ist öffentlich. Kein Konto? Schreib einen Kommentar auf [TikTok](https://www.tiktok.com/@lunox_os).

## Download prüfen

Edge hält den Download vielleicht erst einmal zurück und sagt, die Datei werde „häufig nicht heruntergeladen“. So geht es jeder neuen Datei, die noch kaum jemand geladen hat. Über die drei Punkte neben dem Eintrag in der Download-Liste kannst du sie behalten.

Lunox Capture ist nicht signiert, denn ein Zertifikat kostet jedes Jahr Geld. Windows sagt deshalb wahrscheinlich „Unbekannter Herausgeber“ oder „Der Computer wurde durch Windows geschützt“. Bevor du auf **Weitere Informationen** und **Trotzdem ausführen** klickst, prüf, ob du die richtige Datei hast. So geht das: Öffne deinen Download-Ordner, klick mit der rechten Maustaste auf eine freie Stelle und wähle den Eintrag mit „Terminal“. In das Fenster, das aufgeht, kopierst du diese Zeile und drückst Enter. Sie ändert nichts, sie rechnet nur eine Prüfzahl aus, die praktisch nur diese eine Datei hat:

```powershell
Get-FileHash Lunox-Setup.exe
```

Das Ergebnis muss mit der Zahl in `SHA256SUMS.txt` auf der [Release-Seite](https://github.com/LunoX-OS/.github/releases/latest) übereinstimmen. Das Setup baue ich auf meinem eigenen PC. Willst du dich darauf nicht verlassen, kannst du es aus diesem Quelltext [selbst bauen](#selbst-bauen).

Schlägt dein Virenschutz an, schalte ihn nicht ab. Prüf die Zahl und [schreib mir, was gemeldet wurde](https://github.com/LunoX-OS/capture/issues/new?template=2-bug.yml). Wenn du unsicher bist, starte die Datei nicht.

## Aktualisieren und entfernen

Beende Lunox Capture ganz, auch neben der Uhr, falls dort ein Symbol ist. Dann lade das neue Setup und starte es, deine Einstellungen bleiben.

Nach einem Update kann deine Firewall noch einmal nach Lunox Capture fragen und das Programm so lange blockieren, weil sich die Datei geändert hat. Beim Testen von Lunox Deck hat die Firewall von Avira das getan. Prüf erst die Zahl vom neuen Setup, wie oben beschrieben, und entscheide dann selbst.

Los wirst du Lunox Capture in Windows unter „Installierte Apps“. Deine Einstellungen bleiben in `%APPDATA%` in Ordnern, die mit „Lunox“ anfangen. Dahin kommst du, wenn du `%APPDATA%` oben in die Adresszeile des Explorers schreibst und Enter drückst. Soll alles weg, lösch diese Ordner auch.

## Selbst bauen

Du brauchst Windows mit 64 Bit, [Rust](https://rustup.rs) und die Visual Studio Build Tools:

```powershell
cargo build --release --locked
```

Das Setup entsteht mit [Inno Setup 7](https://jrsoftware.org/isinfo.php) aus den Skripten in [setup](setup). Das gemeinsame Setup packt die Setups aller Programme zusammen, [sein Skript liegt hier](https://github.com/LunoX-OS/.github/tree/main/setup).

## Lizenz

Copyright (C) 2026 Lutrix09

Lunox Capture ist freie Software unter der [GNU General Public License, Version 3](LICENSE) (GPL-3.0-only). Du darfst es benutzen, verändern und weitergeben. Gibst du es weiter, auch verändert, gilt dafür dieselbe Lizenz, und der Quelltext gehört dazu. Es gibt keine Garantie.

Der Name Lunox und die Logos gehören nicht dazu. Eine veränderte Fassung braucht einen eigenen Namen und ein eigenes Logo, muss sagen, dass sie verändert wurde, und Lutrix09 als Urheber des Originals nennen. Das sind zusätzliche Bedingungen nach Abschnitt 7 der GPL.

Die 24 Hintergrundbilder in res/hg sind selbst gemacht, gerechnet mit shader/bilder.wgsl. Für sie gilt dieselbe Lizenz.

Schriften, Vorlagen und Pakete anderer behalten ihre eigenen Lizenzen: [res/lizenzen/lunox-capture.txt](res/lizenzen/lunox-capture.txt). Alle Bilder zeigen erfundene Daten.
