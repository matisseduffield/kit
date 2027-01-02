//! Terrace, our own taskbar, made from Smooth: github.com/matisseduffield/terrace, GPL-3.0. Kit gets the file that's published there and lets
//! that put itself in place and take itself away again. Whoever has Smooth itself (github.com/fursonek/smooth) keeps it, under its own name.

use std::path::{Path, PathBuf};

pub const NAME: &str = "Terrace";
pub const DOES: &str = "Replaces the taskbar";
pub const CREDIT: &str = "Based on Smooth, GPL 3";
pub const PAGE: &str = "https://github.com/matisseduffield/terrace";
/// The one that ours is made from. It's only known, never offered.
pub const THEIRS: &str = "Smooth";
/// The first Windows it runs on: 11.
pub const NEEDS: u32 = 22_000;

/// The one that was looked at and that Kit gets. Nobody can put another in its place, not even on its page: this is what it adds up to.
pub const VERSION: (u32, u32, u32) = (1, 0, 1);
pub const SIZE: u64 = 5_570_560;
pub const SUM: &str = "20ff7966166ef0442c4581c58e1f1b34faf3e1d9b5c65e9b945562c13adda684";

pub fn version() -> String { format!("{}.{}.{}", VERSION.0, VERSION.1, VERSION.2) }

pub fn sum() -> [u8; 32] { std::array::from_fn(|n| u8::from_str_radix(&SUM[2 * n..2 * n + 2], 16).unwrap_or(0)) }

pub fn film() -> &'static [u8] { include_bytes!("../assets/clips/terrace.webp") }

fn is(path: &Path, file: &str) -> bool { path.file_name().is_some_and(|name| name.eq_ignore_ascii_case(file)) }
/// Whether a program is Terrace, or the one it's made from.
pub fn is_one(path: &Path) -> bool { is(path, "terrace.exe") || is(path, "smooth.exe") }
fn is_theirs(path: Option<&Path>) -> bool { path.is_some_and(|path| is(path, "smooth.exe")) }

/// What the one that's here is called, or the one that would come. Windows starts it under that name too.
pub fn name_of(path: Option<&Path>) -> &'static str { if is_theirs(path) { THEIRS } else { NAME } }
pub fn picture_of(path: Option<&Path>) -> &'static [u8] { if is_theirs(path) { include_bytes!("../assets/apps/smooth.png") } else { include_bytes!("../assets/apps/terrace.png") } }
pub fn credit_of(path: Option<&Path>) -> &'static str { if is_theirs(path) { "Made by the Smooth project, GPL 3" } else { CREDIT } }
pub fn page_of(path: Option<&Path>) -> &'static str { if is_theirs(path) { "https://github.com/fursonek/smooth" } else { PAGE } }

/// Where it puts itself, in the folder for someone's own programs.
pub fn home(programs: &Path) -> PathBuf { programs.join(NAME).join("terrace.exe") }
/// Where Smooth does. Kit got that one before there was Terrace.
pub fn their_home(programs: &Path) -> PathBuf { programs.join(THEIRS).join("smooth.exe") }
/// Only from there can one take itself away: one that someone keeps anywhere else is theirs, and stays where it is.
pub fn can_go(path: &Path, programs: &Path) -> bool { path == home(programs) || path == their_home(programs) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_goes_by_its_own_name() {
        let (ours, theirs) = (Path::new("a/Terrace.exe"), Path::new("a/smooth.exe"));
        assert!(is_one(ours) && is_one(theirs) && !is_one(Path::new("a/snap.exe")));
        assert_eq!([Some(ours), Some(theirs), None].map(name_of), [NAME, THEIRS, NAME]);
        assert_ne!(page_of(Some(ours)), page_of(Some(theirs)));
    }

    #[test]
    fn only_one_in_its_usual_place_can_go() {
        let programs = Path::new("programs");
        assert!(can_go(&home(programs), programs) && can_go(&their_home(programs), programs));
        assert!(!can_go(Path::new("documents/Terrace/terrace.exe"), programs));
    }

    #[test]
    fn the_sum_is_read_as_its_written() {
        assert_eq!(SUM.len(), 64);
        assert_eq!(sum().iter().map(|b| format!("{b:02x}")).collect::<String>(), SUM);
    }

    /// Both are filled in from the release itself: until then there's nothing to get.
    #[test]
    fn the_file_is_known() { assert!(SIZE > 1_000_000 && SUM.bytes().any(|b| b != b'0'), "fill in SIZE and SUM") }
}
