//! Everything about the apps and their copies that can be tested without a window. Looking never changes anything: what changes
//! something goes through `machine::Machine`, and only after someone asked for it.

pub mod apps;
pub mod backup;
pub mod disk;
pub mod icons;
pub mod machine;
pub mod moving;
pub mod prefs;
pub mod sent;
pub mod smooth;
pub mod stamp;
pub mod strength;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(windows)]
pub mod win;

pub const NAME: &str = "Kit";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// What each version brought. The newest is on the About page.
pub const CHANGELOG: &str = include_str!("../CHANGELOG.md");
