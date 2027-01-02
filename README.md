<p align="center"><img src="docs/banner.webp" alt="Kit: gets, updates and backs up all eight apps"></p>

<p align="center"><a href="https://github.com/matisseduffield/kit/releases/latest/download/Kit.exe"><img src="docs/download.webp" width="260" alt="Download for Windows"></a><br>
<sub>One small program that gets the other eight for you. No account. Online only when it gets apps or looks for new versions.</sub></p>

- **Get** all eight apps, or just the ones you want, in one go.
- **Update** them from one list, or switch on automatic updates. Every download is checked first, and the old one comes back if the new one doesn't start.
- **Back up** what they keep, every hour, to Google Drive, OneDrive, another drive or any folder. Kit checks that they were really sent, and tells you if not.
- **Go back** to an older copy when something went wrong. How it is now is copied first.
- **Move** to a new PC: get Kit there, and it brings back your apps, with your passwords and scenes.

<p align="center"><img src="docs/moving.webp" width="100%" align="top" alt="Kit moving: two apps get updated, then the copies of all eight"><img src="docs/first.webp" width="100%" align="top" alt="Pick your apps: See each one at work, then pick the ones you want"><img src="docs/apps.webp" width="100%" align="top" alt="Get and update: All eight in one list, each checked before it runs"><img src="docs/backup.webp" width="100%" align="top" alt="Backed up: Every hour, to Google Drive, OneDrive or any drive"><img src="docs/back.webp" width="100%" align="top" alt="Go back: To how an app was yesterday, or weeks ago"><img src="docs/newpc.webp" width="100%" align="top" alt="A new PC: Your eight apps, back in one go"></p>

## Built in Rust

All nine are written in Rust. Each is one file of 7 to 17 MB: no browser hidden inside, and nothing extra to install.

<p align="center"><img src="docs/side.webp" width="100%" alt="At rest, with room on the disk. Charge: 6 MB of RAM, 0.03 s of processor in 10 minutes, 7 MB. G HUB and NGENUITY: 118 MB, 5.7 s, 1.2 GB. Mixer: 8 MB, 0 s, 7 MB. SteelSeries GG: 209 MB, 62 s, 1.3 GB. Snap: 6 MB, 0 s, 10 MB. ShareX: 16 MB, 0.06 s, 563 MB"></p>

<p align="center"><sub><a href="docs/notes.md#how-light-they-are">How it was measured</a></sub></p>

> [!NOTE]
> Copies of Stash and Swap open on any PC with their own master password. Copies of Clips, and of the keys to Snap's upload places, open on a new PC with a moving password that you pick in Kit. [More about copies](docs/notes.md#backup)

For Google Drive or OneDrive, their own program has to be on your PC. Kit puts the copies in its folder and never signs in anywhere.

Kit can also get [Terrace](https://github.com/matisseduffield/terrace), our own taskbar for Windows 11, based on Smooth.

Windows may warn the first time, because the program isn't signed: choose **More info**, then **Run anyway**.

**On Linux?** There's a [version for Linux](https://github.com/matisseduffield/kit/releases/tag/linux-v0.8.2) too. It's new: tried on virtual desktops, but not on a real Linux PC yet.

## What's new

[Every version, newest first](CHANGELOG.md).

## Build it yourself

With Rust 1.95 or newer: `cargo build --release`. More in the [notes](docs/notes.md).

## Licence

[MIT](LICENSE). The logos of Google Drive, OneDrive, Smooth, HyperX, SteelSeries and ShareX belong to their owners. Terrace is a program of its own under the GPL-3.0, made from [Smooth](https://github.com/fursonek/smooth). Other people's code is listed in [THIRD-PARTY.txt](THIRD-PARTY.txt).

<br>

<p align="center"><sub><a href="https://taskbar.cc">The eight apps</a></sub><br>
<a href="https://github.com/matisseduffield/stash"><img src="https://raw.githubusercontent.com/matisseduffield/stash/main/assets/icon.png" width="48" title="Stash" alt="Stash: passwords and codes"></a>
<a href="https://github.com/matisseduffield/charge"><img src="https://raw.githubusercontent.com/matisseduffield/charge/main/assets/icon.png" width="48" title="Charge" alt="Charge: battery levels"></a>
<a href="https://github.com/matisseduffield/mixer"><img src="https://raw.githubusercontent.com/matisseduffield/mixer/main/assets/icon.png" width="48" title="Mixer" alt="Mixer: volume for each app"></a>
<a href="https://github.com/matisseduffield/swap"><img src="https://raw.githubusercontent.com/matisseduffield/swap/main/assets/icon.png" width="48" title="Swap" alt="Swap: Steam accounts"></a>
<a href="https://github.com/matisseduffield/clips"><img src="https://raw.githubusercontent.com/matisseduffield/clips/main/assets/icon.png" width="48" title="Clips" alt="Clips: clipboard history"></a>
<a href="https://github.com/matisseduffield/scenes"><img src="https://raw.githubusercontent.com/matisseduffield/scenes/main/assets/icon.png" width="48" title="Scenes" alt="Scenes: sound, screens and apps"></a>
<a href="https://github.com/matisseduffield/tidy"><img src="https://raw.githubusercontent.com/matisseduffield/tidy/main/assets/icon.png" width="48" title="Tidy" alt="Tidy: drives and startup"></a>
<a href="https://github.com/matisseduffield/snap"><img src="https://raw.githubusercontent.com/matisseduffield/snap/main/assets/icon.png" width="48" title="Snap" alt="Snap: screenshots"></a></p>