//! The PC, as far as the app needs it. There's the real one, and one that's made up for tests and pictures: its folders are real ones
//! in a temporary folder, so that copying and putting back is the real thing there too.

use crate::{apps::App, backup::Guard, moving, prefs::{Kind, Place}, sent::Sent, smooth};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;
use std::{collections::HashMap, fs, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed}}};

/// An app that's on the PC.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub exe: PathBuf,
    pub version: String,
    /// Whether it starts with Windows.
    pub along: bool,
}

/// A place where copies could go.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub kind: Kind,
    /// None if its own program isn't there.
    pub path: Option<PathBuf>,
    pub free: Option<u64>,
}

/// A newer version of an app.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Newer { pub version: String, pub says: String }

/// What getting says of an app whose newest version came out before they were signed.
pub const ELSEWHERE: &str = "It’s only on its web page for now";

/// How far getting something is, in thousandths.
#[derive(Default)]
pub struct Progress {
    pub part: AtomicU32,
    pub stop: AtomicBool,
    /// Whether nobody asked for it. Then an app that's in use by the time it would have to stop goes on as it is.
    pub unasked: bool,
}

/// What getting says of such an app.
pub const USED: &str = "It’s being used";

pub trait Machine: Guard + Send + Sync {
    /// What this PC is called.
    fn pc(&self) -> String;
    /// Where each app is, looking first where it was `seen` last.
    fn look(&self, seen: &HashMap<App, PathBuf>) -> HashMap<App, Found>;
    /// The folder where an app keeps its things.
    fn keeps(&self, app: App) -> PathBuf;
    fn offers(&self) -> Vec<Offer>;
    /// How much room there is around this folder.
    fn free(&self, at: &Path) -> Option<u64>;
    /// Whose program sends on what's put in this place. None if that's where it stays.
    fn sender(&self, place: &Place) -> Option<Kind> {
        match place.kind {
            Kind::Google | Kind::OneDrive => Some(place.kind),
            Kind::Drive(_) => None,
            Kind::Folder => self.offers().into_iter().find(|offer| matches!(offer.kind, Kind::Google | Kind::OneDrive) && offer.path.as_ref().is_some_and(|path| place.path.starts_with(path))).map(|offer| offer.kind),
        }
    }
    /// Whether that program has sent this file.
    fn sent(&self, by: Kind, file: &Path) -> Sent;
    /// Whether it's running at all.
    fn sends(&self, by: Kind) -> bool;
    fn pick_folder(&self) -> Option<PathBuf>;
    fn show(&self, path: &Path);
    /// A page on the web, or one of Windows' own.
    fn page(&self, address: &str);
    /// Starts an app. If it's running already then its popup opens.
    fn open(&self, exe: &Path, quietly: bool) -> Result<(), String>;
    /// Asks an app to stop, as its own menu does, and waits until it has. Gives back the program that was running, if one was: that may
    /// be another one than the one that's known, `exe`.
    fn stop(&self, app: App, exe: Option<&Path>) -> Result<Option<PathBuf>, String>;
    fn set_along(&self, app: App, exe: &Path, on: bool) -> Result<(), String>;
    fn recycle(&self, path: &Path) -> Result<(), String>;

    /// Whether new versions can be found and put in place from here.
    fn can_get(&self) -> bool { false }
    /// What's newest of each, and those that couldn't be asked about. An error if none could.
    fn newest(&self) -> Result<(HashMap<App, Newer>, Vec<App>), String> { Err("Not yet".into()) }
    /// Gets the newest version of an app, checks it, and puts it in the place of the one that's `there`, or else in this folder. A new app is
    /// started, and so is one that was running. If it doesn't start, the one from before is back. Gives back where it is.
    fn get(&self, _: App, _: Option<&Path>, _: &Path, _: &Progress) -> Result<PathBuf, String> { Err("Not yet".into()) }
    /// Whether an app would lose something if it stopped now: a window of it is open, it records, or it doesn't say that it's free.
    fn in_use(&self, _: App) -> bool { false }
    /// Whether something fills the whole screen, such as a game, so that nothing else should happen.
    fn is_busy(&self) -> bool { false }
    /// The usual folder for new apps.
    fn usual(&self) -> PathBuf;

    /// Whether Terrace can run here.
    fn takes_smooth(&self) -> bool { false }
    /// The Terrace that's on this PC, or the Smooth, whoever put it there.
    fn smooth(&self) -> Option<Found> { None }
    /// Gets Terrace, checks it, and lets it put itself in place. One that's there is left as it is. It's started, and gives back where it is.
    fn get_smooth(&self, _: &Progress) -> Result<PathBuf, String> { Err("Not yet".into()) }
    fn set_smooth_along(&self, _: &Path, _: bool) -> Result<(), String> { Err("Not yet".into()) }
    /// Lets it take itself away, which asks first by itself. False if that was a no.
    fn remove_smooth(&self, _: &Path) -> Result<bool, String> { Err("Not yet".into()) }

    /// How far the clock on the wall is ahead of UTC, in seconds.
    fn ahead(&self, _now: u64) -> i64 { 0 }
    /// Whether this app itself may be set to start with Windows. Not on a made-up PC.
    fn may_start_along(&self) -> bool { false }
    /// Whether nothing here is real, so that switches can be shown moving.
    fn pretends(&self) -> bool { false }
    /// Gives back memory that isn't needed any more.
    fn rest(&self) {}
}

/// Whether one version is newer than another. What isn't a version never is.
pub fn is_newer(new: &str, old: &str) -> bool {
    let parts = |words: &str| words.split('.').map(|part| part.parse::<u32>().ok()).collect::<Option<Vec<_>>>().filter(|parts| parts.len() == 3);
    match (parts(new), parts(old)) { (Some(new), Some(old)) => new > old, _ => false }
}

/// A made-up PC with a home of its own, which goes when it does.
pub struct MadeUp {
    pub home: PathBuf,
    pub now: u64,
    pub who: Mutex<String>,
    pub apps: Mutex<HashMap<App, Found>>,
    pub newest: Mutex<HashMap<App, Newer>>,
    pub running: Mutex<Vec<App>>,
    /// Those that someone's using.
    pub used: Mutex<Vec<App>>,
    /// Those that someone opens just when their new version is there.
    pub opens: Mutex<Vec<App>>,
    /// Those that can't be got yet.
    pub unsigned: Mutex<Vec<App>>,
    /// Those that can't be asked about.
    pub silent: Mutex<Vec<App>>,
    pub google: AtomicBool,
    /// What's said of every file.
    pub sent: Mutex<Sent>,
    /// How many seconds sending a file takes. None if it doesn't.
    pub takes: Option<u64>,
    /// Whether Google's and Microsoft's programs don't run.
    pub asleep: AtomicBool,
    /// Whether Kit can't get the apps here, as on Linux.
    pub gets_nothing: AtomicBool,
    /// Whether apps refuse to stop.
    pub stubborn: AtomicBool,
    /// Whether they take a while to.
    pub slow: AtomicBool,
    /// Whether their programs can't be taken away.
    pub fixed: AtomicBool,
    /// What was asked of it, in order.
    pub done: Mutex<Vec<String>>,
    pub picks: Mutex<Option<PathBuf>>,
    pub smooth: Mutex<Option<Found>>,
    /// Whether Windows is too old for Terrace.
    pub old: AtomicBool,
    /// What's answered when it asks whether it should go.
    pub goes: AtomicBool,
}

impl Default for MadeUp {
    fn default() -> Self {
        static MANY: AtomicUsize = AtomicUsize::new(0);
        let home = std::env::temp_dir().join(format!("kit-made-up-{}-{}", std::process::id(), MANY.fetch_add(1, Relaxed)));
        let pc = Self {
            now: 1_798_468_012, who: Mutex::new("sam".into()), apps: Default::default(), newest: Default::default(), running: Mutex::new(App::ALL.into()),
            google: true.into(), sent: Mutex::new(Sent::Yes), takes: None, asleep: false.into(), gets_nothing: false.into(), used: Default::default(), opens: Default::default(), unsigned: Default::default(), silent: Default::default(), stubborn: false.into(), slow: false.into(), fixed: false.into(), done: Default::default(), picks: Default::default(), smooth: Default::default(), old: false.into(), goes: true.into(), home,
        };
        let _ = fs::remove_dir_all(&pc.home);
        for folder in ["My Drive", "OneDrive", "D"] { fs::create_dir_all(pc.home.join(folder)).expect("a temporary folder") }
        for (app, version) in App::ALL.into_iter().zip(["1.1.2", "0.2.3", "0.3.2", "0.3.2", "0.2.7", "0.2.2", "0.4.2", "0.3.0"]) {
            let exe = pc.usual().join(app.name()).join(format!("{}.exe", app.name()));
            fs::create_dir_all(exe.parent().expect("it has a folder")).expect("a temporary folder");
            fs::write(&exe, app.name()).expect("a temporary file");
            pc.apps.lock().unwrap().insert(app, Found { exe, version: version.into(), along: true });
            pc.change(app, 1);
        }
        for (app, version, says) in [(App::Charge, "0.3.3", "Shows the battery of your keyboard too"), (App::Snap, "0.4.0", "Links to share")] {
            pc.newest.lock().unwrap().insert(app, Newer { version: version.into(), says: says.into() });
        }
        pc
    }
}

impl Drop for MadeUp { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.home); } }

impl MadeUp {
    /// Something is changed in an app, which has saved it.
    pub fn change(&self, app: App, what: u32) {
        let folder = self.keeps(app);
        let keeps = app.keeps();
        fs::create_dir_all(&folder).expect("a temporary folder");
        for name in keeps.files {
            let words = if name.ends_with(".json") { format!("{{\"made\":\"{}\",\"up\":{what}}}", "x".repeat(6000 + what as usize * 700)) } else { format!("locked {what} {}", "z".repeat(9000)) };
            let bytes = match (app, *name) {
                (App::Clips, "clips.dat") => moving::made_up_clips(&words, self),
                (App::Snap, "places.key") => self.lock_with(b"", words.as_bytes()).expect("it always locks"),
                _ => words.into_bytes(),
            };
            fs::write(folder.join(name), bytes).expect("a temporary file");
        }
        if let Some(pool) = keeps.pool {
            fs::create_dir_all(folder.join(pool)).expect("a temporary folder");
            fs::write(folder.join(pool).join(format!("{what:08x}")), format!("picture {what}").repeat(9000)).expect("a temporary file");
        }
    }

    pub fn google(&self) -> PathBuf { self.home.join("My Drive") }

    fn note(&self, what: String) { self.done.lock().unwrap().push(what) }

    fn name_of(&self, exe: &Path) -> String { exe.file_stem().unwrap_or_default().to_string_lossy().trim_end_matches(" (1)").to_owned() }
}

impl MadeUp {
    fn front(&self, word: &[u8]) -> Vec<u8> { [self.who.lock().unwrap().as_bytes(), b"|", word, if word.is_empty() { b"" } else { b"|" }].concat() }
}

/// It only says whose something is, and hides nothing.
impl Guard for MadeUp {
    fn lock_with(&self, word: &[u8], plain: &[u8]) -> Option<Vec<u8>> { Some([&self.front(word), plain].concat()) }
    fn unlock_with(&self, word: &[u8], locked: &[u8]) -> Option<Zeroizing<Vec<u8>>> { locked.strip_prefix(self.front(word).as_slice()).map(|plain| Zeroizing::new(plain.to_vec())) }
}

impl Machine for MadeUp {
    fn pc(&self) -> String { "DESKTOP".into() }
    fn look(&self, _: &HashMap<App, PathBuf>) -> HashMap<App, Found> { self.apps.lock().unwrap().clone() }
    fn keeps(&self, app: App) -> PathBuf { self.home.join("Roaming").join(app.name()) }
    fn usual(&self) -> PathBuf { self.home.join("Programs") }

    fn offers(&self) -> Vec<Offer> {
        vec![
            Offer { kind: Kind::Google, path: self.google.load(Relaxed).then(|| self.google()), free: Some(11 << 30) },
            Offer { kind: Kind::OneDrive, path: Some(self.home.join("OneDrive")), free: None },
            Offer { kind: Kind::Drive('D'), path: Some(self.home.join("D")), free: Some(809 << 30) },
        ]
    }

    fn free(&self, _: &Path) -> Option<u64> { Some(809 << 30) }
    fn sent(&self, _: Kind, file: &Path) -> Sent {
        let new = |takes| fs::metadata(file).and_then(|about| about.modified()).is_ok_and(|at| at.elapsed().is_ok_and(|gone| gone.as_secs() < takes));
        if self.takes.is_some_and(new) { Sent::No } else { *self.sent.lock().unwrap() }
    }
    fn sends(&self, _: Kind) -> bool { !self.asleep.load(Relaxed) }
    fn pick_folder(&self) -> Option<PathBuf> { self.picks.lock().unwrap().clone() }
    fn show(&self, path: &Path) { self.note(format!("show {}", path.file_name().unwrap_or_default().to_string_lossy())) }
    fn page(&self, address: &str) { self.note(format!("page {address}")) }

    fn open(&self, exe: &Path, quietly: bool) -> Result<(), String> {
        let name = self.name_of(exe);
        self.note(format!("{} {name}", if quietly { "start" } else { "open" }));
        self.running.lock().unwrap().extend(App::ALL.into_iter().filter(|app| app.name() == name));
        Ok(())
    }

    fn stop(&self, app: App, exe: Option<&Path>) -> Result<Option<PathBuf>, String> {
        if self.stubborn.load(Relaxed) { return Err(format!("Close {} first", app.name())) }
        if self.slow.load(Relaxed) { std::thread::sleep(std::time::Duration::from_millis(500)) }
        let mut running = self.running.lock().unwrap();
        let was = running.contains(&app);
        running.retain(|other| *other != app);
        self.note(format!("stop {}", app.name()));
        Ok(was.then(|| exe.map_or_else(|| self.home.join(format!("{} (1).exe", app.name())), PathBuf::from)))
    }

    fn set_along(&self, app: App, _: &Path, on: bool) -> Result<(), String> {
        if let Some(found) = self.apps.lock().unwrap().get_mut(&app) { found.along = on }
        Ok(())
    }

    fn recycle(&self, path: &Path) -> Result<(), String> {
        let name = self.name_of(path);
        if self.fixed.load(Relaxed) { return Err("Windows wouldn’t move that".into()) }
        self.apps.lock().unwrap().retain(|app, _| app.name() != name);
        self.note(format!("recycle {name}"));
        fs::remove_file(path).map_err(|why| why.to_string())
    }

    fn can_get(&self) -> bool { !self.gets_nothing.load(Relaxed) }
    fn in_use(&self, app: App) -> bool { self.used.lock().unwrap().contains(&app) }
    fn newest(&self) -> Result<(HashMap<App, Newer>, Vec<App>), String> {
        let silent = self.silent.lock().unwrap().clone();
        Ok((self.newest.lock().unwrap().clone().into_iter().filter(|(app, _)| !silent.contains(app)).collect(), silent))
    }

    fn get(&self, app: App, _: Option<&Path>, folder: &Path, progress: &Progress) -> Result<PathBuf, String> {
        if self.unsigned.lock().unwrap().contains(&app) { return Err(ELSEWHERE.into()) }
        if progress.unasked && self.opens.lock().unwrap().contains(&app) { return Err(USED.into()) }
        progress.part.store(1000, Relaxed);
        let mut apps = self.apps.lock().unwrap();
        let exe = apps.get(&app).map_or_else(|| folder.join(app.name()).join(format!("{}.exe", app.name())), |found| found.exe.clone());
        fs::create_dir_all(exe.parent().ok_or("no folder")?).and_then(|()| fs::write(&exe, app.name())).map_err(|why| why.to_string())?;
        let known = self.newest.lock().unwrap().get(&app).map(|newer| newer.version.clone());
        let version = known.or_else(|| Some(apps.get(&app)?.version.clone())).unwrap_or("1.0.0".into());
        let (along, new) = (apps.get(&app).is_some_and(|found| found.along), !apps.contains_key(&app));
        apps.insert(app, Found { exe: exe.clone(), version, along });
        self.note(format!("get {}", app.name()));
        if new || self.running.lock().unwrap().contains(&app) { self.open(&exe, true)? }
        Ok(exe)
    }

    fn takes_smooth(&self) -> bool { !self.old.load(Relaxed) }
    fn smooth(&self) -> Option<Found> { self.smooth.lock().unwrap().clone() }

    fn get_smooth(&self, progress: &Progress) -> Result<PathBuf, String> {
        if let Some(found) = self.smooth() { return Ok(found.exe) }
        if self.unsigned.lock().unwrap().len() == App::ALL.len() { return Err("No internet".into()) }
        progress.part.store(1000, Relaxed);
        let exe = smooth::home(&self.usual());
        *self.smooth.lock().unwrap() = Some(Found { exe: exe.clone(), version: smooth::version(), along: false });
        self.note("get Terrace".into());
        Ok(exe)
    }

    fn set_smooth_along(&self, _: &Path, on: bool) -> Result<(), String> {
        if let Some(found) = self.smooth.lock().unwrap().as_mut() { found.along = on }
        Ok(())
    }

    fn remove_smooth(&self, _: &Path) -> Result<bool, String> {
        let goes = self.goes.load(Relaxed);
        let name = smooth::name_of(self.smooth().as_ref().map(|found| found.exe.as_path()));
        if goes { *self.smooth.lock().unwrap() = None }
        self.note(format!("ask {name} to go"));
        Ok(goes)
    }

    fn pretends(&self) -> bool { true }
}

/// The folder in a place that's this PC's, and in it that of an app.
pub fn home_of(own: &Path, app: App) -> PathBuf { own.join(app.name()) }

/// The time by the clock on the wall.
pub fn wall(machine: &dyn Machine, now: u64) -> i64 { now as i64 + machine.ahead(now) }


/// What Windows knows this copy as. One for trying out has a name and settings of its own, so it can run beside the real one.
pub fn known_as() -> &'static str { if std::env::var_os("KIT_MADE_UP").is_some() { "Kit made up" } else { crate::NAME } }

/// `KIT_MADE_UP=1` for the made-up PC, and `KIT_SENDS_IN=12` if sending a copy should take that many seconds there.
pub fn find() -> Arc<dyn Machine> {
    #[cfg(windows)]
    use crate::win::Real;
    #[cfg(target_os = "linux")]
    use crate::linux::Real;
    // On Linux the tests have a made-up PC too.
    #[cfg(windows)]
    let real = true;
    #[cfg(not(windows))]
    let real = popup::platform::is_real();
    if std::env::var_os("KIT_MADE_UP").is_none() && real { return Arc::new(Real) }
    let takes = std::env::var("KIT_SENDS_IN").ok().and_then(|long| long.parse().ok());
    // It has something in its folder that goes when it does, so its parts can't be moved into another one.
    let mut pc = MadeUp::default();
    pc.takes = takes;
    Arc::new(pc)
}
