//! The eight apps: what they're called, and which of their files are worth a copy.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum App { Stash, Swap, Charge, Mixer, Clips, Scenes, Tidy, Snap }

/// Who can open a copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lock {
    /// Nothing in it is secret.
    None,
    /// Only whoever knows the master password, on any PC.
    Password,
    /// Windows locked it to this person on this PC.
    Here,
}

/// What an app keeps in its folder. Anything else that's in there isn't copied, and some of it must not be: `this-pc.key` of Stash
/// opens its codes without a password.
pub struct Keeps {
    /// The first is the one that matters most: if that's gone, something's wrong and there's no new copy.
    pub files: &'static [&'static str],
    /// A folder with many files that never change once they're there.
    pub pool: Option<&'static str>,
    /// Those of the above that only open for this person on this PC, the folder too.
    pub tied: &'static [&'static str],
    /// One that has to be from the same moment as the first. If a copy has none, the present one goes when that copy is put back:
    /// `step.dat` is what Stash and a phone both know, and with a newer one Stash would undo the going back.
    pub pair: Option<&'static str>,
}

impl App {
    pub const ALL: [Self; 8] = [Self::Stash, Self::Swap, Self::Charge, Self::Mixer, Self::Clips, Self::Scenes, Self::Tidy, Self::Snap];

    /// Also what its program, its folder and its window are called.
    pub fn name(self) -> &'static str {
        ["Stash", "Swap", "Charge", "Mixer", "Clips", "Scenes", "Tidy", "Snap"][self as usize]
    }

    pub fn does(self) -> &'static str {
        ["Passwords", "Steam accounts", "Battery", "Sound", "Copied things", "Play, Work, Night", "Drives, clean up", "Screenshots"][self as usize]
    }

    /// Where it is on GitHub.
    pub fn repo(self) -> String { format!("matisseduffield/{}", self.name().to_lowercase()) }

    pub fn page(self) -> String { format!("https://github.com/{}/releases/latest", self.repo()) }

    /// The colour of its tile, from the top left to the bottom right.
    pub fn colours(self) -> ([u8; 3], [u8; 3]) {
        [
            ([0x6B, 0x52, 0x20], [0x2B, 0x26, 0x18]),
            ([0x4B, 0x3F, 0x8C], [0x23, 0x21, 0x3A]),
            ([0x1F, 0x6A, 0x45], [0x1B, 0x2C, 0x25]),
            ([0x24, 0x50, 0x8F], [0x1C, 0x28, 0x38]),
            ([0x2C, 0x5F, 0x9E], [0x1B, 0x2A, 0x3C]),
            ([0x80, 0x51, 0x1F], [0x2F, 0x26, 0x20]),
            ([0x1F, 0x6D, 0x6A], [0x1B, 0x2C, 0x2D]),
            ([0x6A, 0x3D, 0x86], [0x2A, 0x22, 0x33]),
        ][self as usize]
    }

    /// It at work: a short film that starts over.
    pub fn film(self) -> &'static [u8] {
        match self {
            Self::Stash => include_bytes!("../assets/clips/stash.webp"),
            Self::Swap => include_bytes!("../assets/clips/swap.webp"),
            Self::Charge => include_bytes!("../assets/clips/charge.webp"),
            Self::Mixer => include_bytes!("../assets/clips/mixer.webp"),
            Self::Clips => include_bytes!("../assets/clips/clips.webp"),
            Self::Scenes => include_bytes!("../assets/clips/scenes.webp"),
            Self::Tidy => include_bytes!("../assets/clips/tidy.webp"),
            Self::Snap => include_bytes!("../assets/clips/snap.webp"),
        }
    }

    pub fn picture(self) -> &'static [u8] {
        match self {
            Self::Stash => include_bytes!("../assets/apps/stash.png"),
            Self::Swap => include_bytes!("../assets/apps/swap.png"),
            Self::Charge => include_bytes!("../assets/apps/charge.png"),
            Self::Mixer => include_bytes!("../assets/apps/mixer.png"),
            Self::Clips => include_bytes!("../assets/apps/clips.png"),
            Self::Scenes => include_bytes!("../assets/apps/scenes.png"),
            Self::Tidy => include_bytes!("../assets/apps/tidy.png"),
            Self::Snap => include_bytes!("../assets/apps/snap.png"),
        }
    }

    pub fn keeps(self) -> Keeps {
        let plain = |files| Keeps { files, pool: None, tied: &[], pair: None };
        match self {
            Self::Stash => Keeps { pair: Some("step.dat"), ..plain(&["vault.dat", "step.dat", "settings.json"]) },
            Self::Swap => plain(&["accounts.dat", "settings.json"]),
            Self::Charge => plain(&["charge.json", "settings.json"]),
            Self::Mixer => plain(&["mixer.json"]),
            Self::Clips => Keeps { files: &["clips.dat", "settings.json"], pool: Some("pictures"), tied: &["clips.dat", "pictures"], pair: None },
            Self::Scenes => plain(&["scenes.json"]),
            Self::Tidy => plain(&["settings.json", "backup.json"]),
            Self::Snap => Keeps { files: &["settings.json", "shots.json", "places.key"], pool: None, tied: &["places.key"], pair: None },
        }
    }

    pub fn lock(self) -> Lock {
        match self {
            Self::Stash | Self::Swap => Lock::Password,
            Self::Clips => Lock::Here,
            _ => Lock::None,
        }
    }
}
