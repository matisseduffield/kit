//! What lets the copies of Clips and Snap open on another PC.
//!
//! Windows locks the key of Clips' history, and the keys to Snap's places, to one person on one PC. Their copies are locked in the
//! same way, so on a new PC they'd be lost. Whoever sets a password for moving gets a second lock beside the first: nothing that
//! Windows locked is copied any more openly than before, and nothing of this is there without that password.
//!
//! - `moving.key`, once in the folder of each PC: a random key, locked with the password. Magic (8), id (16), salt (16), Argon2id
//!   memory, passes and lanes (4 each), nonce (24), XChaCha20-Poly1305 ciphertext. Everything before the nonce is authenticated too.
//! - `moving.dat`, in each copy of those two apps: the one small thing that opens it, locked with that random key. Magic (8), id
//!   (16), nonce (24), ciphertext, authenticated along with the app and what the file it opens adds up to. For Clips it's the key of
//!   the history, for Snap what's in `places.key`.
//! - `moving.key` in Kit's own folder: the random key once more, locked by Windows like the history itself. That's how each new copy
//!   gets its `moving.dat` without anyone typing the password again.
//!
//! The password itself is never written down. A new one locks the same random key again, so older copies open with it too.

use crate::{apps::App, backup::{self, Copy, Guard, sum}, disk, prefs::{First, Often, Prefs}};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::AeadInOut};
use serde::{Deserialize, Serialize};
use std::{fs, path::{Path, PathBuf}};
use zeroize::Zeroizing;

/// The one with the password on it.
pub const DOOR: &str = "moving.key";
/// The one in a copy.
const INSIDE: &str = "moving.dat";

const DOOR_MAGIC: &[u8; 8] = b"KITDOOR\x01";
const INSIDE_MAGIC: &[u8; 8] = b"KITMOVE\x01";
const HERE_MAGIC: &[u8; 8] = b"KITHERE\x01";
/// What Windows is told when it locks the key for this PC.
const HERE_WORD: &[u8] = b"Kit moving key, version 1";
const ID: usize = 16;
const SALT: usize = 16;
const NONCE: usize = 24;
const TAG: usize = 16;
const COSTS: usize = 8 + ID + SALT;
const HEAD: usize = COSTS + 12;
const WHOLE: usize = HEAD + NONCE + 32 + TAG;

/// Memory in KiB, passes, lanes. Four times what Stash asks for: this is typed once in years, and lies where others may get at it.
const COST: [u32; 3] = [256 * 1024, 3, 1];
/// Nobody else's file makes this PC work for longer than that.
const MOST: [u32; 3] = [1024 * 1024, 12, 8];

/// As Clips has it, from its `win.rs` and `vault.rs`.
const CLIPS_WORD: &[u8] = b"Clips history, version 1";
const CLIPS_MAGIC: &[u8; 8] = b"CLIPS\0\0\x01";
const CLIPS_LONGEST: usize = 8192;

type Secret = Zeroizing<Vec<u8>>;

/// The random key.
#[derive(Clone)]
pub struct Key { id: [u8; ID], key: Zeroizing<[u8; 32]> }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Closed {
    /// Or someone changed the file: that can't be told apart.
    Wrong,
    /// It isn't one of these files, or not a whole one.
    Damaged,
    /// From a later version of this program.
    Newer,
}

fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|why| why.to_string())?;
    Ok(bytes)
}

fn seal(key: &[u8; 32], about: &[u8], bound: &[u8], plain: &[u8]) -> Result<Vec<u8>, String> {
    let nonce = random::<NONCE>()?;
    // In a buffer that never has to grow, and that's wiped.
    let mut sealed = Zeroizing::new(Vec::with_capacity(plain.len() + TAG));
    sealed.extend_from_slice(plain);
    let failed = || "Something went wrong while encrypting, so nothing was saved".to_owned();
    XChaCha20Poly1305::new(key.into()).encrypt_in_place(&XNonce::from(nonce), &[about, &nonce, bound].concat(), &mut *sealed).map_err(|_| failed())?;
    let bytes = [about, &nonce, &sealed].concat();
    // Opened again before anyone relies on it.
    unseal(key, about.len(), bound, &bytes).filter(|again| again.as_slice() == plain).map(|_| bytes).ok_or_else(failed)
}

fn unseal(key: &[u8; 32], about: usize, bound: &[u8], bytes: &[u8]) -> Option<Secret> {
    let (known, sealed) = bytes.split_at_checked(about + NONCE)?;
    let nonce: [u8; NONCE] = known[about..].try_into().ok()?;
    let mut plain = Zeroizing::new(sealed.to_vec());
    XChaCha20Poly1305::new(key.into()).decrypt_in_place(&XNonce::from(nonce), &[known, bound].concat(), &mut *plain).ok()?;
    Some(plain)
}

fn derive(password: &str, salt: &[u8], [memory, passes, lanes]: [u32; 3]) -> Option<Zeroizing<[u8; 32]>> {
    let params = Params::new(memory, passes, lanes, Some(32)).ok()?;
    let mut key = Zeroizing::new([0; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params).hash_password_into(password.as_bytes(), salt, &mut *key).ok()?;
    Some(key)
}

// ------------------------------------------------------------ the password

/// A new random key.
pub fn new_key() -> Result<Key, String> { Ok(Key { id: random()?, key: Zeroizing::new(random()?) }) }

/// The file that opens a key with this password. Takes about a second, on purpose.
pub fn door(key: &Key, password: &str) -> Result<Vec<u8>, String> { door_at(key, password, COST) }

fn door_at(key: &Key, password: &str, cost: [u32; 3]) -> Result<Vec<u8>, String> {
    let salt = random::<SALT>()?;
    let mut head = [&DOOR_MAGIC[..], &key.id, &salt].concat();
    cost.iter().for_each(|n| head.extend_from_slice(&n.to_le_bytes()));
    let own = derive(password, &salt, cost).ok_or("There isn’t enough memory free just now")?;
    seal(&own, &head, b"", &*key.key)
}

/// Whether that's one of these files.
fn door_head(bytes: &[u8]) -> Result<[u32; 3], Closed> {
    if bytes.get(..7) != Some(&DOOR_MAGIC[..7]) { return Err(Closed::Damaged) }
    if bytes[7..].first().is_some_and(|version| *version > DOOR_MAGIC[7]) { return Err(Closed::Newer) }
    if bytes.len() != WHOLE || bytes[7] != DOOR_MAGIC[7] { return Err(Closed::Damaged) }
    let cost = [0, 1, 2].map(|n| u32::from_le_bytes(bytes[COSTS + n * 4..][..4].try_into().expect("four of them")));
    if cost.iter().zip(MOST).any(|(n, most)| *n > most) { return Err(Closed::Damaged) }
    Ok(cost)
}

pub fn open_door(bytes: &[u8], password: &str) -> Result<Key, Closed> {
    let cost = door_head(bytes)?;
    let own = derive(password, &bytes[8 + ID..COSTS], cost).ok_or(Closed::Damaged)?;
    let key = unseal(&own, HEAD, b"", bytes).ok_or(Closed::Wrong)?;
    Ok(Key { id: bytes[8..8 + ID].try_into().expect("so many"), key: Zeroizing::new(key.as_slice().try_into().map_err(|_| Closed::Damaged)?) })
}

/// The one in the folder of a PC, if there is one.
pub fn door_in(folder: &Path) -> Option<Vec<u8>> { backup::read(&folder.join(DOOR)).ok()?.filter(|bytes| door_head(bytes) != Err(Closed::Damaged)) }

// ------------------------------------------------------------ on this PC

/// What Kit itself keeps, so that nobody has to type the password for each copy.
#[derive(Clone)]
pub struct Here { pub door: Vec<u8>, pub key: Key }

impl Here {
    pub fn save(&self, file: &Path, guard: &dyn Guard) -> Result<(), String> {
        let locked = guard.lock_with(HERE_WORD, &*self.key.key).filter(|locked| guard.unlock_with(HERE_WORD, locked).is_some_and(|again| again.as_slice() == self.key.key.as_slice()));
        disk::write(file, &[&HERE_MAGIC[..], &self.door, &locked.ok_or(popup::here("Windows couldn’t lock the key", "The keyring couldn’t lock the key"))?].concat())
    }

    /// None if there's none, or if it's from another PC.
    pub fn load(file: &Path, guard: &dyn Guard) -> Option<Self> {
        let bytes = backup::read(file).ok()??;
        let (door, locked) = bytes.strip_prefix(HERE_MAGIC)?.split_at_checked(WHOLE)?;
        door_head(door).ok()?;
        let key = guard.unlock_with(HERE_WORD, locked)?;
        Some(Self { door: door.to_vec(), key: Key { id: door[8..8 + ID].try_into().ok()?, key: Zeroizing::new(key.as_slice().try_into().ok()?) } })
    }
}

/// The file of an app that Windows locked. None if any PC opens all of them.
pub fn tied(app: App) -> Option<&'static str> {
    match app { App::Clips => Some("clips.dat"), App::Snap => Some("places.key"), _ => None }
}

/// Puts what's needed beside the copies of an app that don't have it yet: only the newest, or `all` of them. Gives back whether the newest
/// can move now. True as well if there's nothing in it that was locked.
pub fn make_ready(app: App, home: &Path, here: &Here, guard: &dyn Guard, all: bool) -> bool {
    let Some(name) = tied(app) else { return true };
    let mut newest = None;
    for (copy, sum_then) in backup::with_file(home, name) {
        let ready = (|| {
            let own = copy.join(INSIDE);
            let head = [&INSIDE_MAGIC[..], &here.key.id].concat();
            if backup::read(&own).ok()?.is_some_and(|bytes| bytes.starts_with(&head)) { return Some(()) }
            let bytes = backup::read(&copy.join(name)).ok()??;
            if sum(&bytes) != sum_then { return None }
            let secret = unlocked(app, &bytes, guard)?;
            disk::write(&own, &seal(&here.key.key, &head, &bound(app, &sum_then), &secret).ok()?).ok()
        })().is_some();
        newest.get_or_insert(ready);
        if !all { break }
    }
    newest.unwrap_or(true)
}

/// So that what's beside one copy can't be put beside another.
fn bound(app: App, sum: &str) -> Vec<u8> { format!("{} {sum}", app.name()).into_bytes() }

// ------------------------------------------------------------ on the other one

/// What opens the locked file in this copy.
pub fn secret(app: App, copy: &Path, key: &Key) -> Option<Secret> {
    let bytes = backup::read(&copy.join(INSIDE)).ok()??;
    if !bytes.starts_with(&[&INSIDE_MAGIC[..], &key.id].concat()) { return None }
    let locked = backup::read(&copy.join(tied(app)?)).ok()??;
    unseal(&key.key, 8 + ID, &bound(app, &sum(&locked)), &bytes)
}

/// The same file, opened by this person on this PC from now on.
pub fn relock(app: App, bytes: &[u8], secret: &[u8], guard: &dyn Guard) -> Result<Vec<u8>, String> {
    let lock = |word: &[u8]| guard.lock_with(word, secret).filter(|locked| guard.unlock_with(word, locked).is_some_and(|again| again.as_slice() == secret)).ok_or(popup::here("Windows couldn’t lock the key", "The keyring couldn’t lock the key"));
    match app {
        App::Clips => {
            const DAMAGED: &str = "That copy is damaged";
            let key: Zeroizing<[u8; 32]> = Zeroizing::new(secret.try_into().map_err(|_| DAMAGED)?);
            let (head, _) = clips_head(bytes).ok_or(DAMAGED)?;
            // The history itself: its key stays the same, so the pictures do too, but the locked key is authenticated along with it.
            let plain = unseal(&key, head.len(), b"", bytes).ok_or(DAMAGED)?;
            seal(&key, &new_clips_head(&lock(CLIPS_WORD)?), b"", &plain)
        }
        _ => Ok(lock(b"")?),
    }
}

/// What Windows locked in a file of this PC.
fn unlocked(app: App, bytes: &[u8], guard: &dyn Guard) -> Option<Secret> {
    match app {
        App::Clips => {
            let (head, locked) = clips_head(bytes)?;
            let key = guard.unlock_with(CLIPS_WORD, locked)?;
            // Only if it's really the one.
            unseal(key.as_slice().try_into().ok()?, head.len(), b"", bytes).map(|_| key)
        }
        _ => guard.unlock_with(b"", bytes),
    }
}

/// What Clips' file starts with, and the locked key in it.
fn clips_head(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let long = u32::from_le_bytes(bytes.strip_prefix(CLIPS_MAGIC)?.get(..4)?.try_into().ok()?) as usize;
    if long > CLIPS_LONGEST { return None }
    Some((bytes.get(..12 + long)?, bytes.get(12..12 + long)?))
}

fn new_clips_head(locked: &[u8]) -> Vec<u8> { [&CLIPS_MAGIC[..], &(locked.len() as u32).to_le_bytes(), locked].concat() }

/// A history for the made-up PC, with a key that's always the same one there.
pub fn made_up_clips(words: &str, guard: &dyn Guard) -> Vec<u8> {
    let key = [7; 32];
    seal(&key, &new_clips_head(&guard.lock_with(CLIPS_WORD, &key).expect("it always locks")), b"", words.as_bytes()).expect("it always seals")
}

/// What's in it.
pub fn read_made_up_clips(bytes: &[u8], guard: &dyn Guard) -> Option<String> {
    let (head, locked) = clips_head(bytes)?;
    let key = guard.unlock_with(CLIPS_WORD, locked)?;
    String::from_utf8(unseal(key.as_slice().try_into().ok()?, head.len(), b"", bytes)?.to_vec()).ok()
}

// ------------------------------------------------------------ the old PC

/// What isn't in any copy: which apps started with Windows, and how Kit itself was set.
const NOTE: &str = "kit.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    /// The apps that started with Windows.
    along: Vec<App>, left_out: Vec<App>, often: Often, days: u32, tell: bool, check: bool, first: First, sounds: u8, still: bool,
    /// There's nothing hidden any more, but an older Kit can't read it without this.
    #[serde(default)]
    advanced: bool,
    /// Whether Kit did.
    itself: bool,
    /// Older ones don't say.
    #[serde(default)]
    renew: bool,
}

impl Note {
    pub fn of(prefs: &Prefs, along: Vec<App>, itself: bool) -> Self {
        Self { along, itself, left_out: prefs.left_out.clone(), often: prefs.often, days: prefs.days, tell: prefs.tell, check: prefs.check, first: prefs.first, sounds: prefs.sounds, advanced: false, still: prefs.still, renew: prefs.renew }
    }

    /// For a Kit that hasn't been set up yet.
    pub fn put_in(&self, prefs: &mut Prefs) {
        (prefs.left_out, prefs.often, prefs.days, prefs.tell, prefs.check) = (self.left_out.clone(), self.often, self.days, self.tell, self.check);
        (prefs.first, prefs.sounds, prefs.still, prefs.renew) = (self.first, self.sounds.min(100), self.still, self.renew);
    }

    pub fn starts(&self) -> bool { self.itself }

    /// Only written if something's different.
    pub fn save(&self, folder: &Path) -> Result<(), String> {
        if Self::load(folder).as_ref() == Some(self) { return Ok(()) }
        disk::write(&folder.join(NOTE), &serde_json::to_vec_pretty(self).map_err(|why| why.to_string())?)
    }

    fn load(folder: &Path) -> Option<Self> { serde_json::from_slice(&backup::read(&folder.join(NOTE)).ok()??).ok() }
}

/// Another PC whose copies are here.
#[derive(Clone, Debug, PartialEq)]
pub struct Old {
    pub name: String,
    pub folder: PathBuf,
    /// The newest copy of all, by the clock on the wall.
    pub at: i64,
    /// Those that there are copies of.
    pub apps: Vec<App>,
    /// Those of them whose copies need more than that: they were locked to that PC.
    pub locked: Vec<App>,
    /// What the password opens. Without it, those stay behind.
    pub door: Option<Vec<u8>>,
    pub note: Option<Note>,
}

impl Old {
    /// The copies of an app, the best first: one that was made before going back is how it was not wanted.
    pub fn copies(&self, app: App) -> Vec<Copy> {
        let mut all = backup::copies(&self.folder.join(app.name()), Some(&self.name));
        all.sort_by_key(|copy| copy.before);
        all
    }

    /// Those that wait for the password.
    pub fn waiting(&self) -> &[App] { if self.door.is_some() { &self.locked } else { &[] } }

    pub fn along(&self, app: App) -> bool { self.note.as_ref().is_none_or(|note| note.along.contains(&app)) }
}

/// All other PCs in a place that anything can come back from, the one that was used last first.
pub fn olds(place: &Path, own: Option<&Path>) -> Vec<Old> {
    let mut all: Vec<Old> = backup::others(place, own).into_iter().filter_map(|(name, folder)| {
        let mut old = Old { door: door_in(&folder), note: Note::load(&folder), name, folder, at: i64::MIN, apps: vec![], locked: vec![] };
        for app in App::ALL {
            let copies = old.copies(app);
            let Some(best) = copies.first() else { continue };
            old.at = copies.iter().map(|copy| copy.at).fold(old.at, i64::max);
            old.apps.push(app);
            if tied(app).is_some_and(|name| best.path.join(name).is_file()) { old.locked.push(app) }
        }
        (!old.apps.is_empty()).then_some(old)
    }).collect();
    all.sort_by_key(|old| std::cmp::Reverse(old.at));
    all
}

/// Nobody can open what's beside the copies any more, as the only two ways to its key are gone.
pub fn close(folder: &Path) -> Result<(), String> {
    match disk::patiently(|| fs::remove_file(folder.join(DOOR))) {
        Err(why) if why.kind() != std::io::ErrorKind::NotFound => Err(why.to_string()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUICK: [u32; 3] = [64, 1, 1];

    #[test]
    fn only_the_password_opens_it_and_a_changed_file_never_does() {
        let key = new_key().unwrap();
        let door = door_at(&key, "tall green kettle, 41", QUICK).unwrap();
        assert_eq!((door.len(), open_door(&door, "tall green kettle, 41").unwrap().key), (WHOLE, key.key.clone()));
        assert_eq!(open_door(&door, "tall green kettle, 42").err(), Some(Closed::Wrong));
        for at in 0..door.len() {
            // What it costs may only go down here, or this would take all day.
            let mut other = door.clone();
            other[at] ^= if (COSTS + 1..COSTS + 12).contains(&at) { 0x80 } else { 1 };
            assert!(open_door(&other, "tall green kettle, 41").is_err(), "{at}");
        }
        assert_eq!(open_door(&door[..door.len() - 1], "tall green kettle, 41").err(), Some(Closed::Damaged));
        let mut newer = door;
        newer[7] = 2;
        assert_eq!(open_door(&newer, "tall green kettle, 41").err(), Some(Closed::Newer));
    }

    #[test]
    fn neither_the_password_nor_the_key_is_in_the_file() {
        let key = new_key().unwrap();
        let door = door_at(&key, "tall green kettle, 41", QUICK).unwrap();
        let has = |part: &[u8]| door.windows(part.len()).any(|here| here == part);
        assert!(!has(b"kettle") && !has(&key.key[..8]));
        assert_ne!(door, door_at(&key, "tall green kettle, 41", QUICK).unwrap(), "never the same twice");
    }

    /// What it really asks for.
    #[test]
    fn guessing_is_slow() {
        let door = door(&new_key().unwrap(), "tall green kettle, 41").unwrap();
        assert_eq!(door_head(&door), Ok(COST));
        assert!(COST[0] >= 256 * 1024 && COST[1] >= 3);
    }
}
