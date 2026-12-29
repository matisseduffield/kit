//! Smooth, a taskbar that others make: github.com/fursonek/smooth, GPL-3.0. Kit gets the file they published and lets that put itself in
//! place and take itself away again. It keeps itself up to date too, so here it's only ever got where there's none.

use std::path::{Path, PathBuf};

pub const NAME: &str = "Smooth";
pub const DOES: &str = "Replaces the taskbar";
pub const CREDIT: &str = "Made by the Smooth project, GPL 3";
pub const PAGE: &str = "https://github.com/fursonek/smooth";
/// The first Windows it runs on: 11.
pub const NEEDS: u32 = 22_000;

/// The one that was looked at and that Kit gets. Nobody can put another in its place, not even on their page: this is what it adds up to.
pub const VERSION: (u32, u32, u32) = (0, 6, 0);
pub const SIZE: u64 = 4_145_664;
pub const SUM: &str = "bf679294d0c67624f6a3b18cb7696f0d0abe8dab573194613a09f0adfe42cfc8";

pub fn version() -> String { format!("{}.{}.{}", VERSION.0, VERSION.1, VERSION.2) }

pub fn sum() -> [u8; 32] { std::array::from_fn(|n| u8::from_str_radix(&SUM[2 * n..2 * n + 2], 16).unwrap_or(0)) }

pub fn picture() -> &'static [u8] { include_bytes!("../assets/apps/smooth.png") }
pub fn film() -> &'static [u8] { include_bytes!("../assets/clips/smooth.webp") }

/// Where it puts itself, in the folder for someone's own programs. Only that one can take itself away: one that someone keeps anywhere
/// else is theirs, and stays where it is.
pub fn home(programs: &Path) -> PathBuf { programs.join(NAME).join("smooth.exe") }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sum_is_read_as_its_written() {
        assert_eq!(SUM.len(), 64);
        assert_eq!(sum().iter().map(|b| format!("{b:02x}")).collect::<String>(), SUM);
    }
}
