//! Copies of what the apps keep, in one place that someone chose. That may be a folder that Google Drive or OneDrive sends on, so
//! every copy is a few ordinary files, each written once and never changed.
//!
//! `Kit Backup\<this PC>\<app>\<when>` holds the files as they were, and `copy.json` that says how big each is and what it adds up
//! to. Pictures of Clips never change, so all of its copies share one folder of them.
//!
//! Only `moving` opens what's locked, and only for whoever set a password for it. Nothing changes what an app keeps, except `put_back`.

use crate::{apps::{App, Keeps}, disk, moving, sent::Sent, stamp::{read_stamp, stamp, too_many}};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::{HashMap, HashSet}, fs, io, path::{Path, PathBuf}};
use zeroize::Zeroizing;

/// The folder that all copies are in.
pub const PLACE: &str = "Kit Backup";
const ABOUT: &str = "copy.json";
const HALF: &str = ".partial";
/// Says which folder is this PC's. Only this person on this PC can open it.
const MINE: &str = "this-pc";
const WORD: &[u8] = b"Kit made these copies here";
/// Always left free.
const SPARE: u64 = 64 << 20;
/// How many old copies go at a time. The clock may be wrong just now, and that mustn't clear them all.
const AT_ONCE: usize = 2;
/// A copy that's further ahead than this, in seconds, is from when the clock was wrong. Up to that it may be summer time, or a journey.
const AHEAD: i64 = 86_400;

/// Why something couldn't be copied.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Trouble {
    /// The place for the copies isn't there.
    Away,
    /// The app has nothing yet.
    Nothing,
    /// The file that matters most was there at the last copy, and isn't any more. The copies stay.
    Gone,
    /// It's empty, or doesn't make sense.
    Damaged,
    /// Something else had a file open.
    Busy,
    Full,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Part { name: String, size: u64, sum: String }

/// What `copy.json` says.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct About {
    files: Vec<Part>,
    #[serde(default)]
    pool: Vec<Part>,
    /// Made because an older one was about to be put back.
    #[serde(default)]
    before: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Copy {
    /// In seconds since 1970 as the clock on the wall goes.
    pub at: i64,
    pub path: PathBuf,
    pub size: u64,
    pub before: bool,
    /// The other PC that it's from.
    pub from: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Done { pub new: bool, pub copies: usize, pub size: u64 }

/// Windows' own lock for this person on this PC.
pub trait Guard {
    /// `word` has to be the same for unlocking. Each app has its own, or none.
    fn lock_with(&self, word: &[u8], plain: &[u8]) -> Option<Vec<u8>>;
    fn unlock_with(&self, word: &[u8], locked: &[u8]) -> Option<Zeroizing<Vec<u8>>>;
}

pub(crate) fn sum(bytes: &[u8]) -> String { Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect() }

fn trouble(why: io::Error) -> Trouble {
    match why.raw_os_error() {
        // The disk is full, in two ways. The same numbers mean something else where there's no Windows.
        Some(39 | 112) if cfg!(windows) => Trouble::Full,
        Some(32 | 33) if cfg!(windows) => Trouble::Busy,
        _ if why.kind() == io::ErrorKind::StorageFull => Trouble::Full,
        _ => Trouble::Failed(why.to_string()),
    }
}

/// Everything in the copy is locked by another PC's Windows.
pub const ELSEWHERE: &str = "That only opens on the PC it’s from";

/// None if it isn't there.
pub(crate) fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match disk::patiently(|| fs::read(path)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(why) => Err(why),
    }
}

/// `write` already read it back. A full disk is told apart from the rest, as that can be helped.
fn write(path: &Path, bytes: &[u8]) -> Result<(), Trouble> {
    if let Some(folder) = path.parent() { fs::create_dir_all(folder).map_err(trouble)? }
    disk::write(path, bytes).map_err(|why| if ["os error 112", "os error 39", "os error 28"].iter().any(|full| why.contains(full)) { Trouble::Full } else { Trouble::Failed(why) })
}

// ------------------------------------------------------------ whose copies are where

/// This PC's own folder in a place. None if there isn't one, or if Windows was set up anew: what's there then belongs to the old one.
/// What it's called doesn't matter, as a PC can get another name, but those with its name come first.
pub fn find_own(place: &Path, pc: &str, guard: &dyn Guard) -> Result<Option<PathBuf>, Trouble> {
    if fs::read_dir(place.join(PLACE)).is_err_and(|why| why.kind() != io::ErrorKind::NotFound) { return Err(Trouble::Away) }
    let names: Vec<String> = names(pc).collect();
    let mut all = others(place, None);
    all.sort_by_key(|(name, _)| names.iter().position(|own| own == name).unwrap_or(names.len()));
    let mut unsure = false;
    for (_, folder) in all {
        match read(&folder.join(MINE)) {
            Ok(mine) => if mine.is_some_and(|locked| guard.unlock_with(b"", &locked).is_some_and(|word| word.as_slice() == WORD)) { return Ok(Some(folder)) },
            // If it can't be read just now, that's no reason to start another one.
            Err(_) => unsure = true,
        }
    }
    if unsure { Err(Trouble::Away) } else { Ok(None) }
}

fn names(pc: &str) -> impl Iterator<Item = String> {
    let clean: String = pc.chars().map(|c| if c.is_control() || r#"<>:"/\|?*."#.contains(c) { '-' } else { c }).take(40).collect();
    let clean = if clean.trim().is_empty() { "PC".to_owned() } else { clean.trim().to_owned() };
    (1..100).map(move |n| if n == 1 { clean.clone() } else { format!("{clean} {n}") })
}

/// The same, making one if there isn't and `make` says so. Otherwise it's not the place that it was, such as another stick.
pub fn own(place: &Path, pc: &str, guard: &dyn Guard, make: bool) -> Result<PathBuf, Trouble> {
    // A drive or a stick that was taken out, or a cloud folder whose program isn't running.
    if !place.is_dir() { return Err(Trouble::Away) }
    if let Some(folder) = find_own(place, pc, guard)? { return Ok(folder) }
    if !make { return Err(Trouble::Away) }
    let locked = guard.lock_with(b"", WORD).ok_or_else(|| Trouble::Failed(popup::here("Windows couldn’t lock the key", "The keyring couldn’t lock the key").into()))?;
    let folder = names(pc).map(|name| place.join(PLACE).join(name)).find(|folder| !folder.exists()).ok_or(Trouble::Away)?;
    write(&folder.join(MINE), &locked)?;
    Ok(folder)
}

/// Folders of other PCs in the same place, with their names.
pub fn others(place: &Path, own: Option<&Path>) -> Vec<(String, PathBuf)> {
    let mut all: Vec<_> = fs::read_dir(place.join(PLACE)).into_iter().flatten().flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()) && Some(entry.path().as_path()) != own)
        .map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path())).collect();
    all.sort();
    all
}

// ------------------------------------------------------------ what there is

fn about(copy: &Path) -> Option<About> { serde_json::from_slice(&read(&copy.join(ABOUT)).ok()??).ok() }

/// Every folder that's a whole copy, the newest first.
fn stamps(home: &Path) -> Vec<(i64, PathBuf)> {
    let mut all: Vec<_> = fs::read_dir(home).into_iter().flatten().flatten().filter_map(|entry| Some((read_stamp(&entry.file_name().to_string_lossy())?, entry.path()))).collect();
    all.sort_unstable_by(|a, b| b.cmp(a));
    all
}

/// What can be put back, the newest first. `home` is the app's folder in that of a PC.
pub fn copies(home: &Path, from: Option<&str>) -> Vec<Copy> {
    stamps(home).into_iter().filter_map(|(at, path)| {
        let about = about(&path)?;
        let size = about.files.iter().chain(&about.pool).map(|part| part.size).sum();
        Some(Copy { at, path, size, before: about.before, from: from.map(str::to_owned) })
    }).collect()
}

/// The newest that can be read, but for those from when the clock was wrong.
fn newest(all: &[(i64, PathBuf)], now: i64) -> Option<(About, &PathBuf)> {
    all.iter().filter(|(at, _)| *at <= now + AHEAD).chain(all).find_map(|(_, path)| Some((about(path)?, path)))
}

/// Whether everything that the newest copy of an app needs has left this PC. `asks` says it of one file.
pub fn is_sent(app: App, own: &Path, home: &Path, now: i64, asks: &dyn Fn(&Path) -> Sent) -> Sent {
    let all = stamps(home);
    let Some((about, copy)) = newest(&all, now) else { return Sent::Unasked };
    // All that's in there, and not only what it says it has: `moving` puts something beside it.
    let Ok(files) = fs::read_dir(copy).and_then(|all| all.map(|entry| Ok(entry?.path())).collect::<io::Result<Vec<_>>>()) else { return Sent::Unsure };
    let Keeps { pool: shared, tied, .. } = app.keeps();
    let door = Some(own.join(moving::DOOR)).filter(|door| !tied.is_empty() && door.exists());
    // Those that came last are the likeliest to be on their way.
    let pictures = shared.into_iter().flat_map(|name| about.pool.iter().rev().map(move |part| home.join(name).join(&part.name)));
    let mut sent = Sent::Here;
    for path in files.into_iter().chain(door).chain(pictures) {
        match asks(&path) {
            Sent::Yes => sent = Sent::Yes,
            Sent::Here => return Sent::Here,
            other => return other,
        }
    }
    sent
}

/// The names and sizes of what's in a pool.
fn pool(folder: &Path) -> io::Result<HashMap<String, u64>> {
    let all = match fs::read_dir(folder) {
        Ok(all) => all,
        Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(why) => return Err(why),
    };
    let mut found = HashMap::new();
    for entry in all {
        let (entry, name) = entry.map(|entry| { let name = entry.file_name().to_string_lossy().into_owned(); (entry, name) })?;
        let Ok(about) = entry.metadata() else { continue };
        if about.is_file() && !name.ends_with(".tmp") && is_name(&name) { found.insert(name, about.len()); }
    }
    Ok(found)
}

/// Only a name, that doesn't lead anywhere else.
fn is_name(name: &str) -> bool {
    !name.is_empty() && name.len() < 200 && !name.starts_with('.') && !name.ends_with(['.', ' ']) && !name.chars().any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
}

/// Whether everything of a copy is there, as far as that shows without reading it all.
fn is_whole(copy: &Path, about: &About, shared: &HashMap<String, u64>) -> bool {
    about.files.iter().all(|part| fs::metadata(copy.join(&part.name)).is_ok_and(|file| file.len() == part.size)) && about.pool.iter().all(|part| shared.get(&part.name) == Some(&part.size))
}

/// Whether an app's own files in a copy are what they were, read as a whole. Before going back that has to be sure.
fn is_right(copy: &Path, about: &About) -> bool {
    about.files.iter().all(|part| read(&copy.join(&part.name)).ok().flatten().is_some_and(|bytes| sum(&bytes) == part.sum))
}

/// The copies in an app's folder that have this file, with what it adds up to. The newest first.
pub(crate) fn with_file(home: &Path, name: &str) -> Vec<(PathBuf, String)> {
    stamps(home).into_iter().filter_map(|(_, path)| {
        let part = about(&path)?.files.into_iter().find(|part| part.name == name)?;
        Some((path, part.sum))
    }).collect()
}

// ------------------------------------------------------------ copying

/// After losing its power a PC can leave a file that's only noughts.
fn makes_sense(name: &str, bytes: &[u8]) -> bool {
    bytes.iter().any(|b| *b != 0) && (!name.ends_with(".json") || serde_json::from_slice::<serde_json::Value>(bytes).is_ok())
}

/// Makes a copy of what an app keeps in `from`, if something changed since the last one, and takes away older ones that aren't needed
/// any more. Those stay without `days`, and with 0 of them only the ones of the same day go.
pub fn copy(app: App, from: &Path, home: &Path, now: i64, days: Option<u32>, free: Option<u64>, before: bool) -> Result<Done, Trouble> {
    let Keeps { files, pool: shared, .. } = app.keeps();
    let mut read_now = vec![];
    for name in files {
        let bytes = read(&from.join(name)).map_err(|_| Trouble::Busy)?;
        if let Some(bytes) = bytes {
            // Before going back it's kept however it is: that may be the very reason for going back.
            if !before && !makes_sense(name, &bytes) { return Err(Trouble::Damaged) }
            read_now.push((*name, bytes));
        }
    }
    let all = stamps(home);
    let newest = newest(&all, now);
    let has = |name: &str| read_now.iter().any(|(own, _)| *own == name);
    if newest.as_ref().is_some_and(|(about, _)| about.files.iter().any(|part| part.name == files[0])) && !has(files[0]) && !before { return Err(Trouble::Gone) }
    if read_now.is_empty() { return Err(Trouble::Nothing) }

    let own = shared.map(|name| pool(&from.join(name)).map_err(|_| Trouble::Busy)).transpose()?.unwrap_or_default();
    let there = shared.map(|name| pool(&home.join(name)).map_err(trouble)).transpose()?.unwrap_or_default();
    let parts: Vec<Part> = read_now.iter().map(|(name, bytes)| Part { name: (*name).into(), size: bytes.len() as u64, sum: sum(bytes) }).collect();
    let size = parts.iter().map(|part| part.size).chain(own.values().copied()).sum();
    if let Some((last, path)) = &newest {
        let same = last.files == parts && last.pool.len() == own.len() && last.pool.iter().all(|part| own.get(&part.name) == Some(&part.size));
        if same && is_whole(path, last, &there) && (!before || is_right(path, last)) { return Ok(Done { new: false, copies: all.len(), size }) }
    }

    clear_halves(home);
    let fresh: u64 = parts.iter().map(|part| part.size).sum::<u64>() + own.iter().filter(|(name, size)| there.get(*name) != Some(*size)).map(|(_, size)| size).sum::<u64>();
    if free.is_some_and(|free| free < fresh + SPARE) { return Err(Trouble::Full) }

    let known: HashMap<String, String> = newest.map(|(last, _)| last.pool.into_iter().map(|part| (part.name, part.sum)).collect()).unwrap_or_default();
    let mut pooled = vec![];
    if let Some(folder) = shared {
        let mut own: Vec<_> = own.into_iter().collect();
        own.sort_unstable();
        for (name, size) in own {
            let safe = there.get(&name) == Some(&size);
            if let Some(sum) = known.get(&name).filter(|_| safe) {
                pooled.push(Part { sum: sum.clone(), name, size });
                continue;
            }
            // It may have been taken away since, along with what it belongs to.
            let Some(bytes) = read(&from.join(folder).join(&name)).map_err(|_| Trouble::Busy)? else { continue };
            write(&home.join(folder).join(&name), &bytes)?;
            pooled.push(Part { size: bytes.len() as u64, sum: sum(&bytes), name });
        }
    }

    let at = (now..).find(|at| !home.join(stamp(*at)).exists()).expect("there's always a later second");
    let half = home.join(format!("{}{HALF}", stamp(at)));
    let made = (|| {
        for (name, bytes) in &read_now { write(&half.join(name), bytes)? }
        write(&half.join(ABOUT), &serde_json::to_vec_pretty(&About { files: parts, pool: pooled, before }).map_err(|why| Trouble::Failed(why.to_string()))?)?;
        disk::patiently(|| fs::rename(&half, home.join(stamp(at)))).map_err(trouble)
    })();
    if made.is_err() { let _ = fs::remove_dir_all(&half); }
    made?;
    if let Some(days) = days { thin(app, home, at, days) }
    Ok(Done { new: true, copies: stamps(home).len(), size })
}

/// What a crash or a shutdown left half done.
fn clear_halves(home: &Path) {
    for entry in fs::read_dir(home).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().strip_suffix(HALF).is_some_and(|name| read_stamp(name).is_some()) { let _ = fs::remove_dir_all(entry.path()); }
    }
}

/// Takes away the oldest of the copies that can go, and then the pictures that belong to none of the others. One that's half gone never passes
/// for a whole one.
fn thin(app: App, home: &Path, now: i64, days: u32) {
    let all: Vec<i64> = stamps(home).iter().map(|(at, _)| *at).collect();
    for name in too_many(&all, now, days).into_iter().rev().take(AT_ONCE).map(stamp) {
        let going = home.join(format!("{name}{HALF}"));
        if fs::rename(home.join(name), &going).is_ok() { let _ = fs::remove_dir_all(&going); }
    }
    let Some(shared) = app.keeps().pool.map(|name| home.join(name)) else { return };
    let mut unwanted: HashSet<String> = pool(&shared).unwrap_or_default().into_keys().collect();
    // The newest first, as those have nearly all of them. The older ones needn't be read then, which a cloud folder may have to fetch.
    for (_, path) in stamps(home) {
        if unwanted.is_empty() { return }
        // If even one can't say what it needs, everything stays.
        let Some(about) = about(&path) else { return };
        for part in about.pool { unwanted.remove(&part.name); }
    }
    for name in unwanted { let _ = fs::remove_file(shared.join(name)); }
}

// ------------------------------------------------------------ putting back

/// What's needed for a copy from another PC, whose key was opened with its password.
pub struct Moving<'a> {
    pub key: &'a moving::Key,
    pub guard: &'a dyn Guard,
    /// Only what was locked: the rest came back before.
    pub only: bool,
}

/// What came back, and what didn't.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Back {
    /// Pictures that weren't whole in the copy.
    pub missed: usize,
    /// Whether something was left out that only opens on the PC it came from.
    pub left_out: bool,
}

/// Puts a copy back in `to`. The app must not be running, and a copy of how it is now must have been made. Everything's read and
/// checked before anything's written, and if writing one file fails then the others are as they were. Whatever else is in that
/// folder stays. With the key of the PC that a copy is from, what was locked to that one is locked to this one instead.
pub fn put_back(app: App, copy: &Copy, to: &Path, moving: Option<&Moving>) -> Result<Back, String> {
    let Keeps { files, pool: shared, tied, pair } = app.keeps();
    let about = about(&copy.path).ok_or("That copy can’t be read")?;
    let secret = moving.filter(|_| copy.from.is_some()).and_then(|with| Some((moving::secret(app, &copy.path, with.key)?, with.guard)));
    let opens = |name: &str| copy.from.is_none() || !tied.contains(&name) || secret.is_some();
    let mut back = Back::default();
    let mut ready = vec![];
    for part in &about.files {
        // Whatever the copy says, only the app's own files are written.
        let Some(name) = files.iter().find(|name| **name == part.name) else { continue };
        if !opens(name) { back.left_out = true; continue }
        if moving.is_some_and(|with| with.only) && !tied.contains(name) { continue }
        let bytes = read(&copy.path.join(name)).ok().flatten().ok_or("That copy can’t be read")?;
        if sum(&bytes) != part.sum { return Err("That copy is damaged".into()) }
        let bytes = match &secret {
            Some((secret, guard)) if tied.contains(name) => moving::relock(app, &bytes, secret, *guard)?,
            _ => bytes,
        };
        ready.push((to.join(name), bytes));
    }
    if ready.is_empty() { return Err(if back.left_out { ELSEWHERE } else { "That copy is empty" }.into()) }
    if let (Some(shared), Some(home)) = (shared.filter(|name| opens(name)), copy.path.parent()) {
        for part in about.pool.iter().filter(|part| is_name(&part.name)) {
            let target = to.join(shared).join(&part.name);
            if fs::metadata(&target).is_ok_and(|file| file.len() == part.size) { continue }
            match read(&home.join(shared).join(&part.name)) {
                // These are only added, so it's no harm if a file later on can't be written.
                Ok(Some(bytes)) if sum(&bytes) == part.sum => disk::write(&target, &bytes)?,
                _ => back.missed += 1,
            }
        }
    }
    // How it is now was copied before this, that one too.
    let leaves = pair.filter(|name| about.files.iter().any(|part| part.name == files[0]) && !about.files.iter().any(|part| part.name == **name)).map(|name| to.join(name)).filter(|path| path.exists());
    let mut before: Vec<(PathBuf, Option<Vec<u8>>)> = vec![];
    for path in ready.iter().map(|(path, _)| path.clone()).chain(leaves.clone()) {
        let was = read(&path).map_err(|_| format!("Close {} first", app.name()))?;
        before.push((path, was));
    }
    let ready: Vec<_> = ready.into_iter().map(|(path, bytes)| (path, Some(bytes))).chain(leaves.map(|path| (path, None))).collect();
    for (at, (path, bytes)) in ready.iter().enumerate() {
        let done = match bytes { Some(bytes) => disk::write(path, bytes), None => fs::remove_file(path).map_err(|_| format!("Close {} first", app.name())) };
        if let Err(why) = done {
            for (path, was) in &before[..at] {
                let _ = match was { Some(was) => disk::write(path, was), None => fs::remove_file(path).map_err(|why| why.to_string()) };
            }
            return Err(why);
        }
    }
    Ok(back)
}
