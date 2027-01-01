<p align="center"><img src=".github/bilder/kopf-en.webp" width="100%" alt="Lunox Capture. Screenshots, recordings and clips from games."></p>

<p align="center"><b>English</b> &nbsp;·&nbsp; <a href="README.de.md">Deutsch</a></p>

You just landed the shot of your life and nobody was recording? Press <kbd>Ctrl</kbd> <kbd>F9</kbd>. Capture keeps the last 30 seconds of your game ready and saves them as a clip. Part of the [Lunox family](https://github.com/LunoX-OS), works on its own.

<p><a href="https://github.com/LunoX-OS/.github/releases/latest/download/Lunox-Setup.exe"><img src=".github/bilder/laden-en.webp" height="44" alt="Download Lunox"></a></p>

The button downloads one setup for all Lunox apps. Open the file, tick Lunox Capture and whatever else you like. You can ignore the source code at the top of this page.

**First time here?** [Step by step from the download to the first start](https://github.com/LunoX-OS#how-to-get-lunox)

**Available for Windows 11, 64-bit (Intel or AMD).** Windows 10 is not tested. The app speaks German only for now. Free, no account, no ads.

## The keys

| Keys | What happens |
|---|---|
| <kbd>Ctrl</kbd> <kbd>F9</kbd> | Save the last 30 seconds |
| <kbd>Ctrl</kbd> <kbd>F10</kbd> | Start and stop a recording |
| <kbd>Ctrl</kbd> <kbd>PrtSc</kbd> | Cut out an area, draw on it, hide what is private |
| <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>PrtSc</kbd> | The whole screen |
| <kbd>Win</kbd> <kbd>Shift</kbd> <kbd>S</kbd> | Cut out an area, if you turn it on |

You can change the first four. Win Shift S normally belongs to the Snipping Tool: turn it on in Capture under “Tasten” (keys), then pick Capture once in the Windows settings. Videos and text recognition stay with the Snipping Tool.

## Edit and share

<img src=".github/bilder/schnitt.webp" width="100%" alt="Editing a clip from a made up racing game: trim, vertical format, hide spots, small enough for Discord.">

Trim your clip, turn it vertical for your phone, cover names and chats. One switch keeps the file under 10 MB, so it fits into Discord without Nitro. Your original stays as it is.

## Good to know

- Nothing is injected into your game. Capture records through the official Windows interface, and your graphics card does the math.
- Your microphone is off until you turn it on. Ask people before you record them.
- Ten looks to choose from, the same as in [Lunox Deck](https://github.com/LunoX-OS/deck). You do not need Deck for them.
- Everything stays on your PC. The only connection: at most once a day, Capture asks GitHub if there is a new version. GitHub sees your IP address and the name of the app. It never downloads or starts anything by itself. You can switch this check off in the settings.

## Tell me what you think

Lunox Capture is brand new. Tell me how you like it, bad news included. One sentence is enough.

**[Write a review](https://github.com/LunoX-OS/capture/issues/new?template=1-review.yml)** &nbsp;·&nbsp; **[Report a bug](https://github.com/LunoX-OS/capture/issues/new?template=2-bug.yml)** &nbsp;·&nbsp; **[Share an idea](https://github.com/LunoX-OS/capture/issues/new?template=3-idea.yml)**

You need a free GitHub account, and what you write there is public. No account? Leave a comment on [TikTok](https://www.tiktok.com/@lunox_os).

## Check your download

Edge may hold the download back at first and say the file “isn't commonly downloaded”. That happens to every new file that few people have downloaded yet. You can keep it with the three dots next to the entry in the download list.

Lunox Capture is not signed, because a certificate costs money every year. So Windows will probably say “Unknown publisher” or “Windows protected your PC”. Before you click on **More info** and **Run anyway**, check that you got the right file. Here is how: open your Downloads folder, right-click an empty spot and choose the entry with “Terminal”. Copy this line into the window that opens and press Enter. It changes nothing, it only works out a check number that practically only this one file has:

```powershell
Get-FileHash Lunox-Setup.exe
```

The result has to match the number in `SHA256SUMS.txt` on the [release page](https://github.com/LunoX-OS/.github/releases/latest). I build the setup on my own PC. If you would rather not rely on that, [build it yourself](#build-it-yourself) from this source code.

If your antivirus complains, don't switch it off. Check the number and [tell me what it said](https://github.com/LunoX-OS/capture/issues/new?template=2-bug.yml). If you are not sure, don't run it.

## Update and remove

Quit Lunox Capture, including the icon next to the clock if there is one. Then download the new setup and run it. Your settings stay.

After an update, your firewall may ask about Lunox Capture again and block it until you answer, because the file has changed. The Avira firewall did that when I tested Lunox Deck. Check the number of the new setup first, as described above, then decide for yourself.

To remove Lunox Capture, open “Installed apps” in Windows. Your settings stay in `%APPDATA%` in folders that start with “Lunox”. To get there, type `%APPDATA%` into the address bar of File Explorer and press Enter. Delete those folders too if you want everything gone.

## Build it yourself

You need 64-bit Windows, [Rust](https://rustup.rs) and the Visual Studio Build Tools:

```powershell
cargo build --release --locked
```

The setup is made with [Inno Setup 7](https://jrsoftware.org/isinfo.php) from the scripts in [setup](setup). The combined setup packs the setups of all apps together, [its script is here](https://github.com/LunoX-OS/.github/tree/main/setup).

## License

Copyright (C) 2026 Lutrix09

Lunox Capture is free software under the [GNU General Public License, version 3](LICENSE) (GPL-3.0-only). You may use, change and share it. If you share it, changed or not, the same license applies and the source code has to come with it. There is no warranty.

The name Lunox and the logos are not part of that. A changed version needs its own name and logo, has to say that it was changed, and has to name Lutrix09 as the author of the original. These are additional terms under section 7 of the GPL.

The 24 background images in res/hg are self-made, rendered with shader/bilder.wgsl. The same license applies to them.

Fonts, templates and packages by others keep their own licenses: [res/lizenzen/lunox-capture.txt](res/lizenzen/lunox-capture.txt). All pictures show made up data.
