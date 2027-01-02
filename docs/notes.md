# Notes on Kit

Gets, updates and backs up the eight small taskbar apps. Windows, Rust, eframe/egui 0.38.

- `src/*.rs` is everything that can be tested without a window: the apps and which of their files are worth a copy (`apps`), copying, thinning out and putting back (`backup`), the names of copies and which can go (`stamp`), what's remembered (`prefs`), writing files so that there's always a whole one (`disk`).
- `moving.rs` is what lets the copies of Clips and Snap open on another PC, with a password. `strength.rs` says how hard one is to guess, and is Stash's.
- `sent.rs` reads whether a file has really gone to Google Drive.
- `machine.rs` is the PC as the app sees it. `win.rs` is the real one, and the only file that starts, stops, gets or removes an app.
- `smooth.rs` says which Terrace is got, and what it has to be.
- `src/app` is what's seen: `popup_page.rs`, `window.rs`, `apps_page.rs`, `smooth_page.rs`, `backup_page.rs`, `move_page.rs`, `first_page.rs`, `settings.rs`. `keeping.rs` says when copies are made.
- `popup/` has the shared parts for the icon, the popup and how things move. The window is drawn with Direct3D 11 (`run.rs`, `d3d.rs`), and the graphics card is let go of 20 seconds after it closed, which is most of the memory. `renew/` gets new versions and checks them. Both are the same in the other apps, apart from what only they need.

## Backup

A copy is made every hour if something changed, every day, or only by hand. They're ordinary files:

    <the place you chose>\Kit Backup\<this PC>\<app>\<date and time>

Kit signs in nowhere. For Google Drive and OneDrive it writes to the folder that Google's or Microsoft's own program keeps in step, so one of those has to be set up on the PC. Another drive, a USB stick or any other folder works too. Nothing is copied until a place was chosen.

All copies of the last two days stay, then one a day for a month, then one a week. After 90 days, or as long as you choose, they go, at most two with each new copy, but the newest three never do. If an app's file is suddenly gone or damaged, there's no new copy and the older ones stay.

**Whether they were sent.** With Google Drive and OneDrive, "Your apps are safe" is only said once their program has sent every file of each app's newest copy. Nothing goes online for that. Google's says it beside each file on its drive, as text called `user.drive.itemprotostr`: a file that wasn't sent has a `local-` id, and one that was changed since says `local-content-size` (`src/sent.rs`, seen with version 135 of its program). Google promises nothing about that text, so whatever isn't understood counts as "Can't see if it was sent", never as safe. That's also what it says if Google Drive keeps its files in an ordinary folder instead of a drive of its own. For OneDrive it's what Windows knows of each file. It's asked every few seconds after a copy, then less and less often, and once an hour when all is well. After an hour of waiting it turns orange, and after three days the small card says so.

If the last good copies are three days old because something is in the way, a small card by the clock says so, once. It waits while something fills the screen, takes no keyboard, stays until someone was there to see it, and goes by itself when copying works again. If the PC was switched off before that, it comes again after the next start. It's Kit's own (`popup/src/card.rs`, look in `src/app/card.rs`), as Windows' messages don't pop up on every PC.

Going back always asks. It stops the app, copies how it is now, checks the older copy as a whole, puts it back, and starts the app again if it was running.

**What opens on another PC:** copies of Stash and Swap stay locked with their own master password and open anywhere with it. What Clips keeps, and the keys to Snap's upload places, are locked by Windows to you on this PC. Those copies don't open on another PC, or after Windows was set up anew, unless there's a moving password. All the rest does.

Stash can keep its codes unlocked on one PC with a file called `this-pc.key`. Kit never copies that one.

Once a phone is linked, Stash has a second locked file, `step.dat`, with what both know. It's copied and put back together with `vault.dat`. If an older copy has none, the present one goes (it's in the copy of how it is now), as Stash would undo the going back with it. Then the phone has to be linked again.

## Moving to a new PC

On the old one, **Backup > Moving to a new PC** asks for a moving password. On the new one Kit finds the copies on its first page, in Google Drive, OneDrive or on another drive, or where someone points it. **Bring it all back** puts back what each app kept, gets the app, and lets it start with Windows if it did before. Stash and Swap come first, and the moving password is asked for last, so it can be kept in Stash. Without it everything else still comes, and Clips' history can follow later. Whatever is on the new PC already is copied before anything takes its place, and nothing is taken off the old one.

How it's locked, in short (the details are on top of `src/moving.rs`):

- A random key opens the copies of Clips' history and of `places.key`. It lies in the folder with the copies as `moving.key`, locked with the password: Argon2id (256 MiB, 3 passes), then XChaCha20-Poly1305. Whoever has the folder can guess at it, so Kit only takes a password that's hard to guess.
- The same key is kept in Kit's own folder, locked by Windows, the way Clips keeps its own. That's how later copies are made ready without asking.
- The history itself isn't locked anew for each copy: `moving.dat` beside it holds only its key. On the new PC Kit locks that key with the new Windows, and Clips opens it as its own. Kit reads and writes version 1 of `clips.dat` for that. If Clips gets another version of that file, `moving.rs` has to follow.
- A new password locks the same key again, so older copies open with it too. The old password still opens a `moving.key` from before that someone kept, such as in Google Drive's own history. **Turn off** takes `moving.key` away, and with it the only way in.
- The password is never written down. Memory is wiped as it's given back.
- It can be pasted from another program, but never copied or cut out of its box.

## Getting and updating

Kit goes online only for **Check for updates**, **Get** and **Update**, and once a day if "Automatic updates" is switched on, or "Look for new ones every day". Both are off at first: a card above the popup asks once, after the first pages, and until there's an answer nothing is looked for. That answer goes for all of the apps, which then don't ask one by one. It only talks to GitHub, which sees an address and which app was asked about, as with any download.

- Beside each release there's a small text, `update.txt`, with the version, the size and the SHA-256 of the program. It's signed (ECDSA, P-256, by Windows' own code). The public half of the key is `KEYS` in `renew/src/lib.rs`. Another app's text, an older version, or a program with one bit changed is refused before anything is run. Windows' virus scanner sees it too.
- A new app goes to `%LOCALAPPDATA%\Programs\<app>`, or to a folder you choose. One that's there already is updated where it is.
- The new program is put beside the old one and the two change names. If the new one doesn't start, the old one and its files come back. Otherwise the old one stays as `<app> (previous).exe`.
- "Offer new versions", on an app's page, leaves that app the way it is.
- **Remove** moves only the program to the Recycle Bin. What the app keeps stays on the PC.

New versions of Kit itself are off until someone switches on "Tell me about new versions" on its About page, or "Automatic updates". Then it asks once a day, and shows a badge on the popup's corner, as the other apps do. It replaces itself in the same way, but never while it's getting, removing or copying something.

With "Automatic updates" switched on, Kit also puts in place what it found: the same checked download, only for apps without a visible window (Snap has one for as long as it records), for Stash and Swap only while they say that nothing would be lost (a window property `Free` on the window of their icon), not while something fills the screen, and not while Kit itself is open or copying. Each version is tried once that way, and Kit itself comes last. A blue dot in the list shows which ones are new, until the list was seen.

## How light they are

Measured on one Windows 11 PC on 30 December 2026, everything at the same moment, for 10 minutes in which nobody touched it. Every program was at rest, with its window closed.

| | RAM | Processor, in 10 minutes | Room on the disk |
|---|---|---|---|
| **Charge** 0.7.0 | 5.7 MB | 0.03 s | 6.6 MB |
| Logitech G HUB 2026.8 | 94.1 MB | 1.2 s | 648 MB |
| HyperX NGENUITY 2.38 | 23.8 MB | 4.5 s | 567 MB |
| **Mixer** 0.6.2 | 7.7 MB | 0 s | 7.0 MB |
| SteelSeries GG 126 | 208.7 MB | 61.5 s | 1,258 MB |
| **Snap** 0.6.2 | 5.6 MB | 0 s | 10.1 MB |
| ShareX 22.5 | 16.4 MB | 0.06 s | 563 MB |

- RAM is what Task Manager shows, the middle of 21 readings, with every helper and service that belongs to a program.
- 0 s means that Windows counted nothing in those 10 minutes.
- The room on the disk is the program file for the apps, which is all there is. For the others it's the folder they're installed in, without what they keep elsewhere, and without the 28 MB log that SteelSeries GG's installer left there. About 5 MB of ShareX's folder is left over from older versions.
- Most of ShareX's 563 MB is what it brings along: its own copy of .NET (166 MB), ffmpeg for recording (161 MB), and AI models for reading text (66 MB). ShareX itself is about 35 MB. Snap leaves recording and reading text to Windows.
- Charge is beside two programs, because it took both to see the battery of a Logitech mouse and a HyperX headset.
- SteelSeries GG had Sonar on, its part for the sound of each app.
- The others also do things these apps don't, such as setting up a mouse. What's compared is the everyday job.

## Terrace

[Terrace](https://github.com/matisseduffield/terrace) is our own taskbar, made from [Smooth](https://github.com/fursonek/smooth) and under the GPL 3 like it. It's offered on Windows 11 only, below the apps, and never ticked by itself.

- **Get** fetches one fixed version from Terrace's own release. Its size and SHA-256 are in `src/smooth.rs`, and anything else is refused before it's run. For another version, change those there after comparing them with the release's `SHA256SUMS.txt`.
- Terrace then puts itself in place (`--install`). It looks for its own new versions once someone switches that on in its settings. Kit doesn't offer any.
- **Remove** runs Terrace's own `--uninstall`, which asks about its settings itself. Kit offers that only for the copy in `%LOCALAPPDATA%\Programs\Terrace`. One that somebody put elsewhere can be opened and started with Windows, nothing more.
- Whoever has Smooth itself keeps it, under its own name. Up to 0.7.3 Kit got that one: it can still be removed here, and then Terrace is offered.
- Kit never writes to the settings of either, and doesn't back them up.

## Trying it safely

- `KIT_MADE_UP=1` starts it on a PC that isn't there, `KIT_DIR=<folder>` keeps its settings somewhere else, and with `KIT_SENDS_IN=12` sending a copy takes 12 seconds there.
- `cargo test --workspace` for the tests. `KIT_PICTURES=<folder> cargo test pictures -- --ignored` draws every page.
- `tests/getting.rs` gets and updates with the real code from a made-up GitHub, `docs/trial.py`. It starts programs and writes to the registry, so only run it on a PC where nothing matters. `tests/terrace.rs` with `docs/terrace.py` does the same with Terrace's real file, and changes the taskbar.

Tried so far: all eight apps were got and updated from their real releases on a test bench (Wine). On a real Windows only backing up has been in daily use yet.

In the moving picture on the page, the app's own code drew its windows, with made-up content. The desktop, pointer and captions were drawn around them, and some waits are shorter than in real life. It isn't a recording of a screen.

## Windows' own taskbar, and others

`popup/src/taskbar.rs` finds out whose bar is in use. With Windows' own the popup stays 8 px from it, also on a small screen, from under the ^ arrow, and with a bar that hides by itself or sits on another edge. White parts of the icon turn dark on a light bar. If the icon is under the ^ arrow, one message says so, once ever. With another bar, such as Smooth, none of that counts: the popup stands on the bar and the icon stays as it was.

## What's new

`CHANGELOG.md` has every version, newest first. It's written once and used three times: About shows the line below the newest heading,
GitHub's release has the whole entry, and `update.txt` gets its short lines from it.

- The heading is `## 0.0.0 · 1 January 2027`, and the line below it says the main thing in at most 60 characters, without markdown.
- Then what someone notices, a line each, about five at most. New things first.
- Small faults aren't listed one by one: "Bug fixes and improvements" covers them. One gets its own line only if people ran into it, or have to do something.

## A release

1. A tag such as `v0.2.1` makes GitHub test, build and put up a draft, which nobody else sees. The build's log has the SHA-256 of `Kit.exe`.
2. On the PC with the key, `Kit.exe` from the draft is compared with that and signed, which makes `update.txt`. That goes on the draft.
3. Only then the draft becomes the latest release.

## The links in About

Below the version are the app's page on taskbar.cc, its source code and an address to write to (`popup/src/links.rs`, the same file in every app).
The app itself doesn't go online for them: a press hands the address to the browser, or to whatever someone writes mail with. As not every
PC has that, the button then shows the address for a few seconds.

The row below them says what the newest version brought: the first line of `CHANGELOG.md`, which is built into the program. A press
opens the whole list on GitHub. A test holds that the list starts with the version in `Cargo.toml`. While a new version waits, its card
has that place.

## Linux

- `popup/src/linux` is the part all the apps share (the icon, the window, keys, the clipboard, the keyring), and `src/linux.rs` is this app's own. Windows' code is as it was: everything else sits behind `cfg`. Words that differ go through `here(windows, linux)`, and the tests see those of Windows.
- The window goes through X11, also on Wayland: only there may a program put its popup beside the bar. Started once more, the app opens its popup, so any desktop can put it on a key.
- Keys are locked with the desktop's keyring (Secret Service). Without one nothing secret is written.
- `linux/pack.py` makes the `.deb` and the `.tar.gz`, `linux/try.sh` installs one and starts it, and `linux/THIRD-PARTY.txt` lists what's built into the program there.
- A release has a tag of its own, `linux-v` and the version, and is never marked as the latest: that's where the apps on Windows look for theirs. GitHub makes a draft with the text in `linux/news.md`. The link in the README goes to that release, so it changes along.

### New versions on Linux

The card, the switches and the code are the same as on Windows, and so is the key. What's different is in `renew/src/linux`:
- On Linux Kit only keeps itself up to date, as each app there asks by itself and sees to its own new versions.

- The signed text is in this repository: `linux/new/deb.txt` for the package and `linux/new/tar.txt` for the archive. It's only put there
  once the release is public. Without it nobody is told anything.
- Each text names what it's for, "Kit for Linux" or "Kit for Linux, deb", so none of them goes for the other, for another app or for Windows.
- Unpacked somewhere you may write, Kit swaps its own program, as on Windows. The old one stays beside it as `kit (previous)`.
- The `.deb` is the system's. It brings a small program, `renew-kit`, which the system runs as its administrator through `pkexec`. That
  one trusts nothing it's handed: it checks the signature and the sum once more, takes only this app's package and nothing older than
  what's there, and lets `apt-get` install it. As it can do nothing else, whoever sits at the computer isn't asked for a password
  (`allow_active` in the rule that `linux/pack.py` writes). Anyone else is.
- A copy that came some other way, such as a package somebody else made, has neither card nor switches.
- By itself it only happens while nothing of Kit can be seen, nothing fills the screen, and what was copied here last isn't needed anymore.

A release for Linux: the draft's two files are compared with the build's log and signed, each for its own name:
`sign "Kit for Linux" 0.8.4 Kit-0.8.4-linux.tar.gz` and `sign "Kit for Linux, deb" 0.8.4 Kit-0.8.4.deb`. Publish the release, never as the
latest, and only then commit the two texts to `linux/new`.
