//! What's remembered between two starts.

use crate::{apps::App, backup::Trouble, disk, machine::Newer, sent::Sent};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{collections::HashMap, io, path::{Path, PathBuf}};

/// How often copies are made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Often { ByHand, #[default] Hourly, Daily }

/// Which page the window opens on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum First { #[default] Apps, Backup }

/// What a place for copies is, which says how it's called and drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind { Google, OneDrive, Drive(char), Folder }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place { pub kind: Kind, pub path: PathBuf }

impl Place {
    pub fn name(&self) -> String {
        match self.kind {
            Kind::Google => "Google Drive".into(),
            Kind::OneDrive => "OneDrive".into(),
            // On Linux a drive is a folder, and has that one's name.
            Kind::Drive(_) if popup::here("letter", "name") == "name" => self.path.file_name().map_or_else(|| "Drive".into(), |name| name.to_string_lossy().into_owned()),
            Kind::Drive(letter) => format!("{letter}:"),
            Kind::Folder => self.path.file_name().map_or_else(|| self.path.to_string_lossy().trim_end_matches(['/', '\\']).to_owned(), |name| name.to_string_lossy().into_owned()),
        }
    }
}

/// How the copies of one app are doing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// When it was last made sure that the newest copy is up to date, in seconds since 1970.
    pub sure: u64,
    /// When it first didn't work, if there was no copy yet.
    pub since: u64,
    pub copies: usize,
    pub trouble: Option<Trouble>,
    /// Whether the newest copy has left this PC, where it should.
    pub sent: Sent,
    /// Since when there's something that hasn't. 0 if there's nothing.
    pub waits: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub anchor: Option<(i32, i32)>,
    /// Whether the first pages have been gone through.
    pub started: bool,
    /// Where each app was last seen.
    pub seen: HashMap<App, PathBuf>,

    pub place: Option<Place>,
    pub often: Often,
    /// After how many days an old copy goes. 0 for never.
    pub days: u32,
    /// Those that aren't copied.
    pub left_out: Vec<App>,
    pub states: HashMap<App, State>,
    pub tell: bool,
    pub told: bool,
    /// The PC that everything came from, if what was locked there still waits for its password.
    pub waits: Option<String>,

    /// Those that stay as they are: no newer version is offered or got.
    pub stays: Vec<App>,
    /// Looks for new versions once a day. Only this and the next go online by themselves, so they're off until someone wants them.
    pub check: bool,
    /// The same, and what it finds is put in place too, once nobody's using that app. Also what's new of Kit itself.
    pub renew: bool,
    /// Whether that's the only reason why Kit asks about itself.
    pub own: bool,
    /// Those that got newer by themselves, until someone has seen the list.
    pub fresh: Vec<App>,
    pub checked: u64,
    /// What was newest of each then.
    pub newest: HashMap<App, Newer>,

    pub first: First,
    /// How loud its sounds are, in percent. 0 for none.
    pub sounds: u8,
    pub still: bool,
    /// Where new apps go. None for the usual place.
    pub install: Option<PathBuf>,

    /// There were some, and nothing of them could be read.
    #[serde(skip)]
    pub damaged: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            anchor: None, started: false, seen: HashMap::new(),
            place: None, often: Often::Hourly, days: 90, left_out: vec![], states: HashMap::new(), tell: true, told: false, waits: None,
            stays: vec![], check: false, renew: false, own: false, fresh: vec![], checked: 0, newest: HashMap::new(),
            first: First::Apps, sounds: 0, still: false, install: None, damaged: false,
        }
    }
}

impl Prefs {
    /// An error if they're there but can't be read just now. Those that make no sense are the usual ones.
    pub fn load(path: &Path) -> io::Result<Self> {
        match disk::load(path) {
            Err(why) if why.kind() != io::ErrorKind::InvalidData => Err(why),
            Err(_) => Ok(Self { damaged: true, ..Self::default() }),
            Ok(read) => Ok(read.map(Self::understood).unwrap_or_default()),
        }
    }

    /// What isn't known, such as from a newer version, is left out, and everything else counts.
    fn understood(all: Map<String, Value>) -> Self {
        let fits = |name: &str, value: Value| serde_json::from_value::<Self>(Value::Object([(name.to_owned(), value)].into_iter().collect())).is_ok();
        let known = all.into_iter().filter_map(|(name, value)| {
            if fits(&name, value.clone()) { return Some((name, value)) }
            let some = match value {
                Value::Array(all) => Value::Array(all.into_iter().filter(|one| fits(&name, vec![one.clone()].into())).collect()),
                Value::Object(all) => Value::Object(all.into_iter().filter(|(key, one)| fits(&name, Value::Object([(key.clone(), one.clone())].into_iter().collect()))).collect()),
                _ => return None,
            };
            fits(&name, some.clone()).then_some((name, some))
        });
        serde_json::from_value(Value::Object(known.collect())).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> { disk::write(path, &serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?) }

    pub fn looks(&self) -> bool { self.check || self.renew }

    pub fn copies(&self, app: App) -> bool { !self.left_out.contains(&app) }

    /// The way it came. Where the apps and the copies are isn't a setting that anyone wants to lose.
    pub fn reset(&mut self) {
        *self = Self { anchor: self.anchor, started: self.started, seen: std::mem::take(&mut self.seen), place: self.place.take(), waits: self.waits.take(), states: std::mem::take(&mut self.states), stays: std::mem::take(&mut self.stays), checked: self.checked, newest: std::mem::take(&mut self.newest), ..Self::default() };
    }
}
