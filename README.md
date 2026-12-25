# Lunox Capture

Screenshots, recordings and clips from games.

[Deutsch weiter unten](#deutsch)

Part of Lunox, a family of apps for your Windows PC, written in Rust. Free, no account, no ads. **The app itself is in German only for now.**

## Download

You'll find the finished app under “Releases”, together with its checksum. It is not code signed, so Windows shows a warning on first start. Compare the checksum before you run it:

```
Get-FileHash Lunox-Capture.exe
```

You can also check with the [GitHub CLI](https://cli.github.com) that the file was built from this repository: `gh attestation verify Lunox-Capture.exe --repo LunoX-OS/capture`

## Build it yourself

You need 64-bit Windows and [Rust](https://rustup.rs), then run `cargo build --release --locked`.

## License

Copyright (C) 2026 Lutrix09

Lunox Capture is free software under the [GNU General Public License, version 3](LICENSE) (GPL-3.0-only). You may use, change and share it. If you share it, changed or not, the same license applies and the source code has to come with it. There is no warranty.

The 24 background images in res/hg are self-made, rendered with shader/bilder.wgsl. The same license applies to them.

Fonts, templates and packages by others keep their own licenses: [res/lizenzen/lunox-capture.txt](res/lizenzen/lunox-capture.txt).

---

## Deutsch

Screenshots, Aufnahmen und Clips aus Spielen.

Gehört zu Lunox, einer Reihe von Programmen für den Windows-PC, geschrieben in Rust. Kostenlos, ohne Konto, ohne Werbung. Das Programm selbst gibt es bisher nur auf Deutsch.

### Herunterladen

Das fertige Programm liegt unter „Releases“, zusammen mit seiner Prüfsumme. Es ist nicht signiert, deshalb warnt Windows beim ersten Start. Vergleiche vorher die Prüfsumme:

```
Get-FileHash Lunox-Capture.exe
```

Dass die Datei aus diesem Repo gebaut wurde, kannst du mit der [GitHub CLI](https://cli.github.com) nachprüfen: `gh attestation verify Lunox-Capture.exe --repo LunoX-OS/capture`

### Selbst bauen

Du brauchst Windows mit 64 Bit und [Rust](https://rustup.rs), dann `cargo build --release --locked`.

### Lizenz

Copyright (C) 2026 Lutrix09

Lunox Capture ist freie Software unter der [GNU General Public License, Version 3](LICENSE) (GPL-3.0-only). Du darfst es benutzen, verändern und weitergeben. Gibst du es weiter, auch verändert, gilt dafür dieselbe Lizenz, und der Quelltext gehört dazu. Es gibt keine Garantie.

Die 24 Hintergrundbilder in res/hg sind selbst gemacht, gerechnet mit shader/bilder.wgsl. Für sie gilt dieselbe Lizenz.

Schriften, Vorlagen und Pakete anderer behalten ihre eigenen Lizenzen: [res/lizenzen/lunox-capture.txt](res/lizenzen/lunox-capture.txt).
