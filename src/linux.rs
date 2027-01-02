//! The real computer, on Linux.

use crate::{apps::App, backup::Guard, machine::{Found, Machine, Offer}, prefs::Kind, sent::Sent};
use popup::around;
use std::{collections::HashMap, fs, path::{Path, PathBuf}, process::{Command, Stdio}, time::{Duration, Instant}};
use zeroize::Zeroizing;

pub struct Real;

/// How long an app has to stop. Mostly it takes a tenth of a second.
const PATIENCE: Duration = Duration::from_secs(8);
/// Where the packages put the apps. Not among everyone's programs, as some names there are taken: Ubuntu has a `snap` of its own.
const PACKAGED: &str = "/usr/lib/taskbar-apps";

fn file_name(app: App) -> String { app.name().to_lowercase() }

/// What a program says it is. One that's only called the same is somebody else's, and is never more than asked.
fn version(app: App, exe: &Path) -> Option<String> {
    use std::{collections::HashMap, sync::Mutex, time::SystemTime};
    type Known = HashMap<PathBuf, (SystemTime, u64, Option<String>)>;
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let about = fs::metadata(exe).ok().filter(|about| about.is_file())?;
    let (when, size) = (about.modified().ok()?, about.len());
    if let Some((at, long, says)) = KNOWN.lock().unwrap().get_or_insert_default().get(exe) && (*at, *long) == (when, size) { return says.clone() }
    let mut child = Command::new(exe).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let since = Instant::now();
    while child.try_wait().ok()?.is_none() {
        if since.elapsed() > Duration::from_secs(3) { let _ = child.kill(); let _ = child.wait(); return None }
        std::thread::sleep(Duration::from_millis(10));
    }
    let said = child.wait_with_output().ok().map(|end| String::from_utf8_lossy(&end.stdout).trim().to_owned()).unwrap_or_default();
    let says = said.strip_prefix(app.name()).map(|rest| rest.trim().to_owned()).filter(|rest| rest.split('.').count() == 3 && rest.split('.').all(|part| part.parse::<u32>().is_ok()));
    KNOWN.lock().unwrap().get_or_insert_default().insert(exe.to_owned(), (when, size, says.clone()));
    says
}

fn entry(app: App) -> PathBuf { around::config().join("autostart").join(format!("{}.desktop", file_name(app))) }

/// The program that starts along, and whether it does.
fn along(app: App) -> Option<(PathBuf, bool)> {
    let one = around::launcher(&entry(app))?;
    Some((around::program(&one.exec)?, !one.off))
}

fn running(app: App) -> Option<around::Running> {
    around::running().into_iter().find(|one| one.program.file_name().is_some_and(|name| name.to_string_lossy() == file_name(app)) && version(app, &one.program).is_some())
}

fn program(app: App, seen: Option<&Path>) -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|own| own.canonicalize().ok()).and_then(|own| own.parent().map(|at| at.join(file_name(app))));
    let usual = Real.usual().join(file_name(app));
    let all = [seen.map(PathBuf::from), running(app).map(|one| one.program), along(app).map(|(exe, _)| exe), beside, Some(usual), Some(Path::new(PACKAGED).join(file_name(app)))];
    all.into_iter().flatten().find(|exe| version(app, exe).is_some())
}

/// The folders that programs for the cloud keep in step here. Neither Google nor Microsoft makes one for Linux, others do.
fn cloud(names: &[&str]) -> Option<PathBuf> { names.iter().map(|name| around::home().join(name)).find(|path| path.is_dir()) }

impl Guard for Real {
    fn lock_with(&self, word: &[u8], plain: &[u8]) -> Option<Vec<u8>> { popup::guard::lock(word, plain) }
    fn unlock_with(&self, word: &[u8], locked: &[u8]) -> Option<Zeroizing<Vec<u8>>> { popup::guard::unlock(word, locked) }
}

impl Machine for Real {
    fn pc(&self) -> String { fs::read_to_string("/proc/sys/kernel/hostname").ok().map(|name| name.trim().to_owned()).filter(|name| !name.is_empty()).unwrap_or_else(|| "PC".into()) }

    fn look(&self, seen: &HashMap<App, PathBuf>) -> HashMap<App, Found> {
        App::ALL.into_iter().filter_map(|app| {
            let exe = program(app, seen.get(&app).map(PathBuf::as_path))?;
            let along = along(app).is_some_and(|(at, on)| on && at == exe.canonicalize().unwrap_or_else(|_| exe.clone()));
            Some((app, Found { version: version(app, &exe)?, along, exe }))
        }).collect()
    }

    fn keeps(&self, app: App) -> PathBuf { around::data().join(app.name()) }

    fn offers(&self) -> Vec<Offer> {
        let free = |path: &Path| around::space(path).map(|(free, _)| free);
        let mut all = vec![];
        if let Some(path) = cloud(&["Google Drive", "GoogleDrive", "google-drive", "Insync"]) { all.push(Offer { kind: Kind::Google, free: free(&path), path: Some(path) }) }
        if let Some(path) = cloud(&["OneDrive"]) { all.push(Offer { kind: Kind::OneDrive, free: None, path: Some(path) }) }
        let mut more: Vec<around::Disk> = around::disks().into_iter().filter(|disk| disk.at != Path::new("/") && !around::home().starts_with(&disk.at) && is_open(&disk.at)).collect();
        more.sort_by_key(|disk| (disk.loose, std::cmp::Reverse(disk.free)));
        all.extend(more.into_iter().zip('D'..='Z').map(|(disk, letter)| Offer { kind: Kind::Drive(letter), free: Some(disk.free), path: Some(disk.at) }));
        all
    }

    fn free(&self, at: &Path) -> Option<u64> { at.ancestors().find(|at| at.is_dir()).and_then(around::space).map(|(free, _)| free) }
    // Nobody here says what has been sent.
    fn sent(&self, _: Kind, _: &Path) -> Sent { Sent::Unsure }
    fn sends(&self, _: Kind) -> bool { true }
    fn pick_folder(&self) -> Option<PathBuf> { around::pick("Pick a folder", true, &[]) }
    fn show(&self, path: &Path) { popup::platform::show_in_folder(path) }
    fn page(&self, address: &str) { popup::platform::open_page(address) }

    fn open(&self, exe: &Path, quietly: bool) -> Result<(), String> {
        let words: Vec<String> = [Some(exe.to_string_lossy().into_owned()), quietly.then(|| "--minimized".to_owned())].into_iter().flatten().collect();
        around::start(&words, exe.parent()).map(|_| ()).map_err(|_| "That couldn’t be opened".into())
    }

    fn stop(&self, app: App, _: Option<&Path>) -> Result<Option<PathBuf>, String> {
        let Some(one) = running(app) else { return Ok(None) };
        let why = || format!("Close {} first", app.name());
        Command::new(&one.program).arg("--quit").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map_err(|_| why())?;
        let since = Instant::now();
        while around::running().iter().any(|other| other.number == one.number && other.program == one.program) {
            if since.elapsed() > PATIENCE { return Err(why()) }
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(Some(one.program))
    }

    fn set_along(&self, app: App, exe: &Path, on: bool) -> Result<(), String> { popup::platform::starts_along(app.name(), exe, on) }
    fn recycle(&self, path: &Path) -> Result<(), String> { around::throw_away(path).map_err(|_| "It wouldn’t go to the trash".into()) }
    fn usual(&self) -> PathBuf { around::home().join(".local/lib/taskbar-apps") }
    fn ahead(&self, now: u64) -> i64 { popup::careful::ahead_of_utc(now) }
    fn may_start_along(&self) -> bool { true }
    fn rest(&self) { popup::platform::give_memory_back() }
}

/// Whether this person can put something there.
fn is_open(at: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::CString::new(at.as_os_str().as_bytes()).is_ok_and(|path| around::may_write(&path))
}
