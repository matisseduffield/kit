<p align="center"><img src="docs/banner.webp" alt="Kit: gets, updates and backs up all eight apps"></p>

<div align="center">

[<img src="docs/get-windows.webp" width="276" alt="Download for Windows 10 and 11">](https://github.com/matisseduffield/kit/releases/latest/download/Kit.exe)[<img src="docs/get-linux.webp" width="276" alt="Get it for Linux. New">](https://github.com/matisseduffield/kit/releases/tag/linux-v0.8.4)

</div>

Pick the apps you want and Kit gets them in one go. After that it keeps them new, and keeps copies of what they hold.

<p align="center"><img src="docs/moving.webp" width="100%" alt="Kit moving: two apps get updated, then the copies of all eight"></p>

<p align="center"><img src="docs/apps.webp" width="415" align="top" alt="Get and update: All eight in one list."><img src="docs/first.webp" width="415" align="top" alt="Pick your apps: See each one at work first."><img src="docs/backup.webp" width="415" align="top" alt="Backed up every hour: To Google Drive, OneDrive, another drive or a folder."><img src="docs/back.webp" width="415" align="top" alt="Go back: To how an app was yesterday, or weeks ago."><img src="docs/newpc.webp" width="415" align="top" alt="A new PC: Your apps, passwords and scenes, back in one go."><img src="docs/terrace.webp" width="415" align="top" alt="And Terrace: Our own taskbar for Windows 11, if you want it."></p>

## And also

- **Checks every download** before it runs. If a new version doesn't start, the old one comes back.
- **Updates by themselves,** if you switch that on.
- **Makes sure copies arrived** in Google Drive or OneDrive, and tells you if not.
- **Keeps how it is now** before it goes back to an older copy.
- **Gets [Terrace](https://github.com/matisseduffield/terrace) too,** our own taskbar for Windows 11.
- **Any size.** Pull an edge of the popup and it shows more at once. Two clicks on the edge bring it back.

## Small and light

All of them are written in Rust. Each is one file of 7 to 17 MB: no browser hidden inside, and nothing extra to install.

<p align="center"><img src="docs/side.webp" width="100%" alt="At rest, with room on the disk. Charge: 6 MB of RAM, 0.03 s of processor in 10 minutes, 7 MB. G HUB and NGENUITY: 118 MB, 5.7 s, 1.2 GB. Mixer: 8 MB, 0 s, 7 MB. SteelSeries GG: 209 MB, 62 s, 1.3 GB. Snap: 6 MB, 0 s, 10 MB. ShareX: 16 MB, 0.06 s, 563 MB"></p>

<p align="center"><sub><a href="docs/notes.md#how-light-they-are">How it was measured</a></sub></p>

## Downloads

| | File | Works on |
|---|---|---|
| **Windows** | [Kit.exe](https://github.com/matisseduffield/kit/releases/latest/download/Kit.exe) | Windows 10 and 11. One file, nothing to install |
| **Linux** | [Kit-0.8.4.deb](https://github.com/matisseduffield/kit/releases/download/linux-v0.8.4/Kit-0.8.4.deb) | Ubuntu 22.04, Mint 21, Debian 12 and newer, on a 64-bit PC |
| | [Kit-0.8.4-linux.tar.gz](https://github.com/matisseduffield/kit/releases/download/linux-v0.8.4/Kit-0.8.4-linux.tar.gz) | Other Linux, 64-bit. Unpack it and start `kit` |

**Linux is new.** It was tried on virtual desktops, but not on a real Linux PC yet. Kit opens, starts and backs up your apps there. You get each app by hand, and it then asks how you'd like its updates. [More about it](https://github.com/matisseduffield/kit/releases/tag/linux-v0.8.4)

## Good to know

- **Copies of Stash and Swap** open on any PC with their own master password. Those of Clips, and the keys to Snap's upload places, need a moving password that you pick in Kit. [More about copies](docs/notes.md#backup)
- **For Google Drive or OneDrive** their own program has to be on your PC. Kit puts the copies in its folder and never signs in anywhere.
- **Windows may warn you** the first time, as the program isn't signed: press **More info**, then **Run anyway**.
- **Online only** when it gets apps or looks for new versions.

## More

[What's new](CHANGELOG.md) · [Notes](docs/notes.md) · [Something wrong?](https://github.com/matisseduffield/kit/issues) · Build it yourself with Rust 1.95 or newer: `cargo build --release`

<sub>[MIT licence](LICENSE). The logos of Google Drive, OneDrive, Smooth, HyperX, SteelSeries and ShareX belong to their owners. Terrace is a program of its own under the GPL-3.0, made from [Smooth](https://github.com/fursonek/smooth). Other people's code is listed in [THIRD-PARTY.txt](THIRD-PARTY.txt).</sub>

<br>

<p align="center"><sub><a href="https://taskbar.cc">More small apps</a></sub><br>
<a href="https://github.com/matisseduffield/stash"><img src="https://raw.githubusercontent.com/matisseduffield/stash/main/assets/icon.png" width="44" title="Stash" alt="Stash: passwords and codes"></a>
<a href="https://github.com/matisseduffield/swap"><img src="https://raw.githubusercontent.com/matisseduffield/swap/main/assets/icon.png" width="44" title="Swap" alt="Swap: Steam accounts"></a>
<a href="https://github.com/matisseduffield/clips"><img src="https://raw.githubusercontent.com/matisseduffield/clips/main/assets/icon.png" width="44" title="Clips" alt="Clips: clipboard history"></a>
<a href="https://github.com/matisseduffield/snap"><img src="https://raw.githubusercontent.com/matisseduffield/snap/main/assets/icon.png" width="44" title="Snap" alt="Snap: screenshots"></a>
<a href="https://github.com/matisseduffield/mixer"><img src="https://raw.githubusercontent.com/matisseduffield/mixer/main/assets/icon.png" width="44" title="Mixer" alt="Mixer: volume for each app"></a>
<a href="https://github.com/matisseduffield/charge"><img src="https://raw.githubusercontent.com/matisseduffield/charge/main/assets/icon.png" width="44" title="Charge" alt="Charge: battery levels"></a>
<a href="https://github.com/matisseduffield/scenes"><img src="https://raw.githubusercontent.com/matisseduffield/scenes/main/assets/icon.png" width="44" title="Scenes" alt="Scenes: sound, screens and apps"></a>
<a href="https://github.com/matisseduffield/tidy"><img src="https://raw.githubusercontent.com/matisseduffield/tidy/main/assets/icon.png" width="44" title="Tidy" alt="Tidy: drives and startup"></a>
<a href="https://github.com/matisseduffield/terrace"><img src="https://raw.githubusercontent.com/matisseduffield/terrace/main/docs/images/logo.png" width="44" title="Terrace" alt="Terrace: a taskbar for Windows 11"></a></p>
