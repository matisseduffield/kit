//! Everything about the apps and their copies that can be tested without a window. Looking never changes anything: what changes
//! something goes through `machine::Machine`, and only after someone asked for it.

pub mod apps;
pub mod backup;
pub mod disk;
pub mod icons;
pub mod machine;
pub mod prefs;
pub mod smooth;
pub mod stamp;
#[cfg(windows)]
pub mod win;

pub const NAME: &str = "Kit";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
