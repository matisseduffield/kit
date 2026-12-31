use kit::{apps::App, backup::{self, Back, Copy, Done, Guard, Moving, Trouble}, machine::{Machine, MadeUp, home_of, is_newer}, moving::{self, Here}, prefs::{Kind, Place, Prefs, State}, sent::Sent, stamp::{read_stamp, stamp, too_many}};
use std::{fs, path::{Path, PathBuf}, sync::atomic::Ordering::Relaxed};

const NOW: i64 = 1_798_300_012;
const HOUR: i64 = 3600;

struct Bench { pc: MadeUp, own: PathBuf }

impl Bench {
    fn new() -> Self {
        let pc = MadeUp::default();
        let own = backup::own(&pc.google(), "DESKTOP", &pc, true).unwrap();
        Self { pc, own }
    }
    fn home(&self, app: App) -> PathBuf { home_of(&self.own, app) }
    fn copy_with(&self, app: App, now: i64, days: Option<u32>) -> Result<Done, Trouble> { backup::copy(app, &self.pc.keeps(app), &self.home(app), now, days, Some(1 << 40), false) }
    fn copy(&self, app: App, now: i64) -> Result<Done, Trouble> { self.copy_with(app, now, Some(90)) }
    fn copies(&self, app: App) -> Vec<Copy> { backup::copies(&self.home(app), None) }
    fn file(&self, app: App, name: &str) -> PathBuf { self.pc.keeps(app).join(name) }
}

fn below(folder: &Path) -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    all.sort();
    all
}

#[test]
fn only_what_changed_is_copied_and_each_copy_is_whole() {
    let bench = Bench::new();
    for app in App::ALL {
        let first = bench.copy(app, NOW).unwrap();
        assert!(first.new && first.copies == 1 && first.size > 0, "{app:?}");
        assert_eq!(bench.copy(app, NOW + HOUR).unwrap(), Done { new: false, copies: 1, size: first.size });
        bench.pc.change(app, 2);
        assert_eq!(bench.copy(app, NOW + 2 * HOUR).unwrap().copies, 2);
        let copies = bench.copies(app);
        assert_eq!((copies[0].at, copies[1].at), (NOW + 2 * HOUR, NOW));
        for name in app.keeps().files { assert_eq!(fs::read(copies[0].path.join(name)).unwrap(), fs::read(bench.file(app, name)).unwrap()) }
    }
    assert!(!bench.own.join("Stash").join(stamp(NOW)).join("this-pc.key").exists());
}

#[test]
fn the_key_that_opens_stash_without_a_password_is_never_copied() {
    let bench = Bench::new();
    fs::write(bench.file(App::Stash, "this-pc.key"), "secret").unwrap();
    bench.copy(App::Stash, NOW).unwrap();
    assert_eq!(below(&bench.copies(App::Stash)[0].path), ["copy.json", "settings.json", "step.dat", "vault.dat"]);
}

#[test]
fn what_changed_comes_back_and_nothing_else_is_touched() {
    let bench = Bench::new();
    for app in App::ALL {
        let was: Vec<_> = app.keeps().files.iter().map(|name| fs::read(bench.file(app, name)).unwrap()).collect();
        bench.copy(app, NOW).unwrap();
        bench.pc.change(app, 5);
        fs::write(bench.file(app, "something else"), "stays").unwrap();
        assert_eq!(backup::put_back(app, &bench.copies(app)[0], &bench.pc.keeps(app), None), Ok(Back::default()));
        for (name, was) in app.keeps().files.iter().zip(was) { assert_eq!(fs::read(bench.file(app, name)).unwrap(), was, "{app:?} {name}") }
        assert_eq!(fs::read_to_string(bench.file(app, "something else")).unwrap(), "stays");
    }
}

#[test]
fn pictures_are_there_once_and_come_back() {
    let bench = Bench::new();
    bench.copy(App::Clips, NOW).unwrap();
    bench.pc.change(App::Clips, 2);
    bench.copy(App::Clips, NOW + HOUR).unwrap();
    let pictures = bench.home(App::Clips).join("pictures");
    assert_eq!(below(&pictures), ["00000001", "00000002"]);
    let own = bench.file(App::Clips, "pictures");
    let whole = fs::read(own.join("00000002")).unwrap();
    fs::remove_dir_all(&own).unwrap();
    assert_eq!(backup::put_back(App::Clips, &bench.copies(App::Clips)[0], &bench.pc.keeps(App::Clips), None), Ok(Back::default()));
    assert_eq!(fs::read(own.join("00000002")).unwrap(), whole);
    // One that's damaged in the copy is left out, and said.
    fs::remove_dir_all(&own).unwrap();
    fs::write(pictures.join("00000001"), "short").unwrap();
    assert_eq!(backup::put_back(App::Clips, &bench.copies(App::Clips)[0], &bench.pc.keeps(App::Clips), None).unwrap().missed, 1);
    // The next copy makes it whole again.
    bench.pc.change(App::Clips, 1);
    bench.pc.change(App::Clips, 3);
    bench.copy(App::Clips, NOW + 2 * HOUR).unwrap();
    assert_eq!(fs::read(pictures.join("00000001")).unwrap(), fs::read(own.join("00000001")).unwrap());
}

#[test]
fn pictures_go_with_the_last_copy_that_needs_them() {
    let bench = Bench::new();
    let day = 86_400;
    for at in 0..6 {
        let _ = fs::remove_dir_all(bench.file(App::Clips, "pictures"));
        bench.pc.change(App::Clips, at);
        bench.copy(App::Clips, NOW + i64::from(at) * 100 * day).unwrap();
    }
    assert_eq!(bench.copies(App::Clips).len(), 3, "the newest three always stay");
    assert_eq!(below(&bench.home(App::Clips).join("pictures")), ["00000003", "00000004", "00000005"]);
    // If a copy can't say what it needs, nothing goes.
    fs::write(bench.copies(App::Clips)[0].path.join("copy.json"), "?").unwrap();
    bench.pc.change(App::Clips, 9);
    bench.copy(App::Clips, NOW + 700 * day).unwrap();
    assert!(below(&bench.home(App::Clips).join("pictures")).contains(&"00000003".to_owned()));
}

#[test]
fn a_wrong_clock_takes_no_history_away() {
    let bench = Bench::new();
    let day = 86_400;
    for at in 0..20 { bench.pc.change(App::Swap, at); bench.copy(App::Swap, NOW + i64::from(at) * day).unwrap(); }
    let before = bench.copies(App::Swap).len();
    // For one hour it's a year later.
    bench.pc.change(App::Swap, 50);
    bench.copy(App::Swap, NOW + 385 * day).unwrap();
    assert!(bench.copies(App::Swap).len() + 1 >= before, "{before} {}", bench.copies(App::Swap).len());
    // What's from then isn't what's newest.
    bench.pc.change(App::Swap, 51);
    assert!(bench.copy(App::Swap, NOW + 20 * day).unwrap().new);
    assert!(!bench.copy(App::Swap, NOW + 20 * day + HOUR).unwrap().new);
    // And what there's too much of goes bit by bit.
    for at in 0..20 { bench.pc.change(App::Swap, 60 + at); bench.copy(App::Swap, NOW + 400 * day + i64::from(at)).unwrap(); }
    assert_eq!(bench.copies(App::Swap).iter().filter(|copy| copy.at < NOW + 21 * day).count(), 0);
}

#[test]
fn a_lost_or_damaged_file_never_pushes_out_good_copies() {
    let bench = Bench::new();
    bench.copy(App::Stash, NOW).unwrap();
    let vault = bench.file(App::Stash, "vault.dat");
    for (words, trouble) in [("", Trouble::Damaged), ("\0\0\0\0", Trouble::Damaged)] {
        fs::write(&vault, words).unwrap();
        assert_eq!(bench.copy(App::Stash, NOW + HOUR), Err(trouble));
    }
    fs::remove_file(&vault).unwrap();
    assert_eq!(bench.copy(App::Stash, NOW + HOUR), Err(Trouble::Gone));
    fs::write(bench.file(App::Charge, "charge.json"), "{\"half\":").unwrap();
    assert_eq!(bench.copy(App::Charge, NOW), Err(Trouble::Damaged));
    fs::remove_dir_all(bench.pc.keeps(App::Mixer)).unwrap();
    assert_eq!(bench.copy(App::Mixer, NOW), Err(Trouble::Nothing));
    assert_eq!(bench.copies(App::Stash).len(), 1);
}

#[test]
fn a_damaged_copy_is_never_put_back() {
    let bench = Bench::new();
    bench.copy(App::Swap, NOW).unwrap();
    bench.pc.change(App::Swap, 2);
    let now = fs::read(bench.file(App::Swap, "accounts.dat")).unwrap();
    let copy = bench.copies(App::Swap).remove(0);
    fs::write(copy.path.join("settings.json"), "{}").unwrap();
    assert!(backup::put_back(App::Swap, &copy, &bench.pc.keeps(App::Swap), None).unwrap_err().contains("damaged"));
    assert_eq!(fs::read(bench.file(App::Swap, "accounts.dat")).unwrap(), now, "nothing was written before all of it was checked");
    // A copy that isn't whole any more isn't taken for the newest either.
    fs::remove_file(copy.path.join("settings.json")).unwrap();
    bench.pc.change(App::Swap, 1);
    assert!(bench.copy(App::Swap, NOW + HOUR).unwrap().new);
}

#[test]
fn a_copy_cannot_write_anywhere_else() {
    let bench = Bench::new();
    bench.copy(App::Clips, NOW).unwrap();
    let copy = bench.copies(App::Clips).remove(0);
    let list = copy.path.join("copy.json");
    let bad = fs::read_to_string(&list).unwrap().replace("\"settings.json\"", "\"../evil.json\"").replace("\"00000001\"", "\"../../evil\"");
    fs::write(&list, bad).unwrap();
    backup::put_back(App::Clips, &copy, &bench.pc.keeps(App::Clips), None).unwrap();
    assert!(!bench.pc.keeps(App::Swap).parent().unwrap().join("evil.json").exists() && !bench.pc.home.join("evil").exists() && !bench.pc.home.join("Roaming/evil").exists());
}

#[test]
fn if_one_file_cannot_be_written_the_others_are_as_they_were() {
    let bench = Bench::new();
    bench.copy(App::Swap, NOW).unwrap();
    bench.pc.change(App::Swap, 2);
    let was = fs::read(bench.file(App::Swap, "accounts.dat")).unwrap();
    // Nothing can be written beside the settings, as there's a folder with that name.
    fs::create_dir_all(bench.file(App::Swap, "settings.json.tmp/full")).unwrap();
    assert!(backup::put_back(App::Swap, &bench.copies(App::Swap)[0], &bench.pc.keeps(App::Swap), None).is_err());
    assert_eq!(fs::read(bench.file(App::Swap, "accounts.dat")).unwrap(), was);
}

#[test]
fn each_pc_and_person_has_a_folder_of_their_own() {
    let bench = Bench::new();
    bench.copy(App::Clips, NOW).unwrap();
    let place = bench.pc.google();
    assert_eq!(backup::own(&place, "DESKTOP", &bench.pc, true).unwrap(), bench.own, "the same one again");
    // Windows was set up anew: the same name, and yet the old copies can't be opened.
    *bench.pc.who.lock().unwrap() = "sam again".into();
    assert_eq!(backup::find_own(&place, "DESKTOP", &bench.pc), Ok(None));
    let new = backup::own(&place, "DESKTOP", &bench.pc, true).unwrap();
    assert_eq!(new.file_name().unwrap(), "DESKTOP 2");
    let others = backup::others(&place, Some(&new));
    assert_eq!(others, [("DESKTOP".to_owned(), bench.own.clone())]);
    let old = backup::copies(&home_of(&others[0].1, App::Clips), Some("DESKTOP")).remove(0);
    // Its settings come along, and the history that wouldn't open stays away.
    bench.pc.change(App::Clips, 7);
    let history = fs::read(bench.file(App::Clips, "clips.dat")).unwrap();
    assert_eq!(backup::put_back(App::Clips, &old, &bench.pc.keeps(App::Clips), None), Ok(Back { missed: 0, left_out: true }));
    assert_eq!(fs::read(bench.file(App::Clips, "clips.dat")).unwrap(), history);
    assert!(fs::read_to_string(bench.file(App::Clips, "settings.json")).unwrap().contains("\"up\":1"));
    *bench.pc.who.lock().unwrap() = "bob".into();
    assert_eq!(backup::own(&place, "a/b: c", &bench.pc, true).unwrap().file_name().unwrap(), "a-b- c");
}

#[test]
fn a_renamed_pc_keeps_its_folder() {
    let bench = Bench::new();
    let place = bench.pc.google();
    assert_eq!(backup::find_own(&place, "LAPTOP", &bench.pc), Ok(Some(bench.own.clone())));
    // Someone else's is left alone, and one that can't be read may be ours: then there's none for now.
    let theirs = place.join(backup::PLACE).join("ANOTHER");
    fs::create_dir_all(&theirs).unwrap();
    fs::write(theirs.join("this-pc"), "bob|Kit made these copies here").unwrap();
    assert_eq!(backup::find_own(&place, "ANOTHER", &bench.pc), Ok(Some(bench.own.clone())));
    fs::remove_file(theirs.join("this-pc")).unwrap();
    fs::create_dir_all(theirs.join("this-pc")).unwrap();
    assert_eq!(backup::find_own(&place, "LAPTOP", &bench.pc), Ok(Some(bench.own.clone())));
    fs::remove_dir_all(&bench.own).unwrap();
    assert_eq!(backup::find_own(&place, "LAPTOP", &bench.pc), Err(Trouble::Away));
    // A gap in the numbers is no end.
    fs::remove_dir_all(&theirs).unwrap();
    let second = place.join(backup::PLACE).join("DESKTOP 2");
    fs::create_dir_all(&second).unwrap();
    fs::write(second.join("this-pc"), "sam|Kit made these copies here").unwrap();
    assert_eq!(backup::own(&place, "DESKTOP", &bench.pc, true), Ok(second));
}

#[test]
fn a_place_that_is_away_is_not_made_anew() {
    let bench = Bench::new();
    let gone = bench.pc.home.join("E");
    assert_eq!(backup::own(&gone, "DESKTOP", &bench.pc, true), Err(Trouble::Away));
    assert!(!gone.exists());
}

#[test]
fn a_full_place_is_said_and_leaves_nothing_half() {
    let bench = Bench::new();
    let end = backup::copy(App::Tidy, &bench.pc.keeps(App::Tidy), &bench.home(App::Tidy), NOW, Some(90), Some(1000), false);
    assert_eq!((end, bench.copies(App::Tidy).len()), (Err(Trouble::Full), 0));
    // What a crash left half done isn't a copy, and goes with the next one.
    let half = bench.home(App::Tidy).join(format!("{}.partial", stamp(NOW - 9)));
    fs::create_dir_all(&half).unwrap();
    assert!(bench.copies(App::Tidy).is_empty());
    bench.copy(App::Tidy, NOW).unwrap();
    assert!(!half.exists());
}

#[test]
fn a_copy_before_going_back_keeps_all_others() {
    let bench = Bench::new();
    let day = 86_400;
    for at in 0..5 { bench.pc.change(App::Snap, at); bench.copy_with(App::Snap, NOW + i64::from(at), None).unwrap(); }
    bench.pc.change(App::Snap, 8);
    backup::copy(App::Snap, &bench.pc.keeps(App::Snap), &bench.home(App::Snap), NOW + 400 * day, None, None, true).unwrap();
    let copies = bench.copies(App::Snap);
    assert!(copies.len() == 6 && copies[0].before && !copies[1].before);
}

#[test]
fn one_odd_value_loses_only_itself() {
    let place = Some(Place { kind: Kind::Drive('D'), path: "/d".into() });
    let state = |trouble| State { sure: 7, trouble, ..Default::default() };
    let all = Prefs { place: place.clone(), stays: vec![App::Stash], left_out: vec![App::Snap], days: 30, states: [(App::Tidy, state(None)), (App::Swap, state(Some(Trouble::Full)))].into(), seen: [(App::Tidy, "/tidy".into())].into(), ..Default::default() };
    let pc = MadeUp::default();
    let path = pc.home.join("settings.json");
    all.save(&path).unwrap();
    assert_eq!(Prefs::load(&path).unwrap(), all);
    let words = fs::read_to_string(&path).unwrap();
    // As a newer Kit might have written it, or someone by hand.
    for (from, to) in [("\"Hourly\"", "\"Weekly\""), ("\"sounds\": 0", "\"sounds\": 300"), ("\"Full\"", "\"Offline\""), ("\"seen\": {", "\"seen\": {\"Notes\": \"/notes\","), ("\"stays\": [", "\"stays\": [\"Notes\",")] {
        assert!(words.contains(from), "{from} {words}");
        fs::write(&path, words.replace(from, to)).unwrap();
        let read = Prefs::load(&path).unwrap();
        assert!(read.place == place && read.stays == [App::Stash] && read.left_out == [App::Snap] && read.days == 30 && read.seen == all.seen && read.states[&App::Tidy].sure == 7, "{to} {read:?}");
    }
    for (bad, damaged) in [("{\"place\": 1}", false), ("[]", true), ("?", true)] {
        fs::write(&path, bad).unwrap();
        assert_eq!(Prefs::load(&path).unwrap(), Prefs { damaged, ..Default::default() });
    }
}

#[test]
fn a_copy_that_went_bad_is_not_what_an_undo_relies_on() {
    let bench = Bench::new();
    bench.copy(App::Stash, NOW).unwrap();
    let vault = fs::read(bench.file(App::Stash, "vault.dat")).unwrap();
    let kept = bench.copies(App::Stash)[0].path.join("vault.dat");
    let before = |at| backup::copy(App::Stash, &bench.pc.keeps(App::Stash), &bench.home(App::Stash), at, None, None, true).unwrap();
    assert!(!before(NOW + HOUR).new, "it's there already");
    // As long as before, but not the same.
    let mut bytes = vault.clone();
    bytes[100] ^= 1;
    fs::write(&kept, bytes).unwrap();
    assert!(before(NOW + 2 * HOUR).new);
    assert_eq!(fs::read(bench.copies(App::Stash)[0].path.join("vault.dat")).unwrap(), vault);
}

#[test]
fn what_stash_shares_with_a_phone_is_from_the_same_moment() {
    let bench = Bench::new();
    let (vault, step) = (bench.file(App::Stash, "vault.dat"), bench.file(App::Stash, "step.dat"));
    let linked = fs::read(&step).unwrap();
    // The first copy is from before there was a phone.
    fs::remove_file(&step).unwrap();
    bench.copy(App::Stash, NOW).unwrap();
    let old = fs::read(&vault).unwrap();
    bench.pc.change(App::Stash, 5);
    fs::write(&step, &linked).unwrap();
    bench.copy(App::Stash, NOW + HOUR).unwrap();
    let copies = bench.copies(App::Stash);
    backup::put_back(App::Stash, &copies[1], &bench.pc.keeps(App::Stash), None).unwrap();
    assert!(fs::read(&vault).unwrap() == old && !step.exists());
    // And forward again.
    backup::put_back(App::Stash, &copies[0], &bench.pc.keeps(App::Stash), None).unwrap();
    assert!(fs::read(&vault).unwrap() != old && fs::read(&step).unwrap() == linked);
}

#[test]
fn stamps_and_versions_are_read() {
    assert_eq!(stamp(NOW), "2026-12-26 15.46.52");
    assert_eq!(read_stamp(&stamp(NOW)), Some(NOW));
    for wrong in ["2026-02-31 10.00.00", "2026-12-26 15.46.5", "copy.json", ""] { assert_eq!(read_stamp(wrong), None) }
    let days: Vec<i64> = (0..100).map(|at| NOW - at * 86_400).collect();
    let going = too_many(&days, NOW, 90);
    assert!(!going.contains(&days[20]) && going.contains(&days[95]) && going.len() > 50);
    assert!(is_newer("0.10.0", "0.9.9") && is_newer("1.0.0", "0.9.9") && !is_newer("0.3.2", "0.3.2") && !is_newer("0.3", "0.2.0") && !is_newer("x", "0.1.0"));
    let pc = MadeUp::default();
    pc.stubborn.store(true, Relaxed);
    assert!(pc.stop(App::Snap, None).is_err());
}

// ------------------------------------------------------------ to another PC

/// Another PC with its own Windows, which sees the same place.
fn other_pc() -> MadeUp {
    let pc = MadeUp::default();
    *pc.who.lock().unwrap() = "someone on the new one".into();
    pc
}

fn ready(bench: &Bench, password: &str) -> Here {
    let key = moving::new_key().unwrap();
    let here = Here { door: moving::door(&key, password).unwrap(), key };
    for app in App::ALL { assert!(moving::make_ready(app, &bench.home(app), &here, &bench.pc, true)) }
    fs::write(bench.own.join(moving::DOOR), &here.door).unwrap();
    here
}

#[test]
fn with_the_password_everything_opens_on_another_pc() {
    let bench = Bench::new();
    // The first was copied long before there was a password.
    for app in App::ALL { bench.copy(app, NOW).unwrap(); bench.pc.change(app, 4); bench.copy(app, NOW + HOUR).unwrap(); }
    ready(&bench, "tall green kettle, 41");
    let new = other_pc();
    let olds = moving::olds(&bench.pc.google(), None);
    let [old] = olds.as_slice() else { panic!("{olds:?}") };
    assert_eq!((old.name.as_str(), old.apps.as_slice(), old.waiting(), old.at), ("DESKTOP", &App::ALL[..], &[App::Clips, App::Snap][..], NOW + HOUR));
    assert_eq!(moving::open_door(old.door.as_ref().unwrap(), "tall green kettle 41").err(), Some(moving::Closed::Wrong));
    let key = moving::open_door(old.door.as_ref().unwrap(), "tall green kettle, 41").unwrap();
    for app in App::ALL {
        for (n, copy) in old.copies(app).iter().enumerate() {
            let _ = fs::remove_dir_all(new.keeps(app));
            assert_eq!(backup::put_back(app, copy, &new.keeps(app), Some(&Moving { key: &key, guard: &new, only: false })), Ok(Back::default()), "{app:?} {n}");
            // The older copy knows one picture, the newest knows both.
            if app == App::Clips { assert_eq!(below(&new.keeps(app).join("pictures")), ["00000001", "00000004"][..2 - n]) }
            if n > 0 { continue }
            for name in app.keeps().files {
                let (was, is) = (fs::read(bench.file(app, name)).unwrap(), fs::read(new.keeps(app).join(name)).unwrap());
                match (app, *name) {
                    (App::Clips, "clips.dat") => {
                        assert!(is != was && moving::read_made_up_clips(&is, &bench.pc).is_none(), "it's this PC's now");
                        assert_eq!(moving::read_made_up_clips(&is, &new).unwrap(), moving::read_made_up_clips(&was, &bench.pc).unwrap());
                    }
                    (App::Snap, "places.key") => assert_eq!(new.unlock_with(b"", &is).unwrap(), bench.pc.unlock_with(b"", &was).unwrap()),
                    _ => assert_eq!(is, was, "{app:?} {name}"),
                }
            }
        }
    }
}

#[test]
fn without_the_password_the_copies_give_nothing_away() {
    let bench = Bench::new();
    for app in [App::Clips, App::Snap] { bench.copy(app, NOW).unwrap(); }
    ready(&bench, "tall green kettle, 41");
    let new = other_pc();
    let copy = moving::olds(&bench.pc.google(), None)[0].copies(App::Clips).remove(0);
    // Whoever has the folder has all of this.
    let mut all = vec![];
    fn every(folder: &Path, all: &mut Vec<Vec<u8>>) { for entry in fs::read_dir(folder).unwrap().flatten() { if entry.path().is_dir() { every(&entry.path(), all) } else { all.push(fs::read(entry.path()).unwrap()) } } }
    every(&bench.pc.google(), &mut all);
    let opened = bench.pc.unlock_with(b"", &fs::read(bench.file(App::Snap, "places.key")).unwrap()).unwrap();
    // The made-up Windows doesn't hide what it locks, so what it locked doesn't count.
    let ours: Vec<_> = all.iter().filter(|bytes| bytes.starts_with(b"KIT")).collect();
    assert_eq!(ours.len(), 3);
    assert!(ours.iter().all(|bytes| !bytes.windows(12).any(|part| part == &opened[..12] || part == [7; 12] || part == b"green kettle")));
    let back = backup::put_back(App::Clips, &copy, &new.keeps(App::Clips), None).unwrap();
    assert!(back.left_out);
    // Nor does the key of someone else.
    let other = moving::new_key().unwrap();
    assert!(backup::put_back(App::Clips, &copy, &new.keeps(App::Clips), Some(&Moving { key: &other, guard: &new, only: false })).unwrap().left_out);
}

#[test]
fn a_new_password_opens_older_copies_too_and_the_old_one_nothing() {
    let bench = Bench::new();
    bench.copy(App::Clips, NOW).unwrap();
    let here = ready(&bench, "tall green kettle, 41");
    let door = moving::door(&here.key, "nine loud herons / 8").unwrap();
    let new = other_pc();
    assert_eq!(moving::open_door(&door, "tall green kettle, 41").err(), Some(moving::Closed::Wrong));
    let key = moving::open_door(&door, "nine loud herons / 8").unwrap();
    let copy = moving::olds(&bench.pc.google(), None)[0].copies(App::Clips).remove(0);
    assert_eq!(backup::put_back(App::Clips, &copy, &new.keeps(App::Clips), Some(&Moving { key: &key, guard: &new, only: false })), Ok(Back::default()));
}

#[test]
fn what_opens_one_copy_cannot_be_put_beside_another() {
    let bench = Bench::new();
    bench.copy(App::Snap, NOW).unwrap();
    bench.pc.change(App::Snap, 3);
    bench.copy(App::Snap, NOW + HOUR).unwrap();
    let here = ready(&bench, "tall green kettle, 41");
    let new = other_pc();
    let copies = moving::olds(&bench.pc.google(), None)[0].copies(App::Snap);
    fs::copy(copies[1].path.join("moving.dat"), copies[0].path.join("moving.dat")).unwrap();
    assert!(backup::put_back(App::Snap, &copies[0], &new.keeps(App::Snap), Some(&Moving { key: &here.key, guard: &new, only: false })).unwrap().left_out);
}

#[test]
fn the_key_kept_on_this_pc_opens_only_here() {
    let bench = Bench::new();
    let key = moving::new_key().unwrap();
    let here = Here { door: moving::door(&key, "tall green kettle, 41").unwrap(), key };
    let file = bench.pc.home.join("moving.key");
    here.save(&file, &bench.pc).unwrap();
    assert_eq!(Here::load(&file, &bench.pc).unwrap().door, here.door);
    assert!(Here::load(&file, &other_pc()).is_none());
    fs::write(&file, "short").unwrap();
    assert!(Here::load(&file, &bench.pc).is_none());
}

#[test]
fn later_only_what_was_locked_comes_back() {
    let bench = Bench::new();
    bench.copy(App::Snap, NOW).unwrap();
    let here = ready(&bench, "tall green kettle, 41");
    let new = other_pc();
    new.change(App::Snap, 9);
    let changed = fs::read(new.keeps(App::Snap).join("settings.json")).unwrap();
    let copy = moving::olds(&bench.pc.google(), None)[0].copies(App::Snap).remove(0);
    assert_eq!(backup::put_back(App::Snap, &copy, &new.keeps(App::Snap), Some(&Moving { key: &here.key, guard: &new, only: true })), Ok(Back::default()));
    assert_eq!(fs::read(new.keeps(App::Snap).join("settings.json")).unwrap(), changed);
    assert_eq!(new.unlock_with(b"", &fs::read(new.keeps(App::Snap).join("places.key")).unwrap()), bench.pc.unlock_with(b"", &fs::read(bench.file(App::Snap, "places.key")).unwrap()));
}

#[test]
fn what_was_chosen_in_charge_comes_back_with_the_levels() {
    let bench = Bench::new();
    let (levels, chosen) = (bench.file(App::Charge, "charge.json"), bench.file(App::Charge, "settings.json"));
    fs::write(&levels, r#"{"mouse":72}"#).unwrap();
    // Copies from before Kit 0.5.1 have only the levels.
    fs::remove_file(&chosen).unwrap();
    bench.copy(App::Charge, NOW).unwrap();
    fs::write(&chosen, r#"{"low_at":30}"#).unwrap();
    assert!(bench.copy(App::Charge, NOW + HOUR).unwrap().new, "a choice alone is worth a copy");
    fs::write(&chosen, r#"{"low_at":10}"#).unwrap();
    let copies = bench.copies(App::Charge);
    let find = |at: i64| copies.iter().find(|copy| copy.at == at).unwrap();
    backup::put_back(App::Charge, find(NOW), &bench.pc.keeps(App::Charge), None).unwrap();
    assert_eq!(fs::read_to_string(&chosen).unwrap(), r#"{"low_at":10}"#, "an older copy says nothing about it, so it stays");
    backup::put_back(App::Charge, find(NOW + HOUR), &bench.pc.keeps(App::Charge), None).unwrap();
    assert_eq!(fs::read_to_string(&chosen).unwrap(), r#"{"low_at":30}"#);
    // And on another PC.
    let new = other_pc();
    let copy = moving::olds(&bench.pc.google(), None)[0].copies(App::Charge).remove(0);
    backup::put_back(App::Charge, &copy, &new.keeps(App::Charge), None).unwrap();
    assert_eq!(fs::read_to_string(new.keeps(App::Charge).join("settings.json")).unwrap(), r#"{"low_at":30}"#);
}

#[test]
fn a_copy_is_only_sent_with_everything_it_needs() {
    let bench = Bench::new();
    let mine = Here::load(&bench.pc.home.join("none"), &bench.pc);
    assert!(mine.is_none());
    let sent = |app: App, but: &str| backup::is_sent(app, &bench.own, &bench.home(app), NOW + HOUR, &|path| if !but.is_empty() && path.to_string_lossy().replace('\\', "/").ends_with(but) { Sent::No } else { Sent::Yes });
    assert_eq!(sent(App::Clips, ""), Sent::Unasked, "there's none yet");
    for app in App::ALL { bench.copy(app, NOW).unwrap(); }
    for app in App::ALL {
        assert_eq!(sent(app, ""), Sent::Yes);
        for file in app.keeps().files.iter().chain(&["copy.json"]) { assert_eq!(sent(app, file), Sent::No, "{app:?} {file}") }
    }
    assert_eq!(sent(App::Clips, "pictures/00000001"), Sent::No);
    // An older one doesn't matter any more.
    bench.pc.change(App::Clips, 2);
    bench.copy(App::Clips, NOW + HOUR).unwrap();
    assert_eq!(sent(App::Clips, &format!("{}/copy.json", stamp(NOW))), Sent::Yes);
    assert_eq!(sent(App::Clips, &format!("{}/copy.json", stamp(NOW + HOUR))), Sent::No);
    // What another PC needs belongs to it, for those that have something locked to this one.
    fs::write(bench.own.join(moving::DOOR), "a door").unwrap();
    assert_eq!((sent(App::Clips, moving::DOOR), sent(App::Mixer, moving::DOOR)), (Sent::No, Sent::Yes));
    fs::write(bench.home(App::Clips).join(stamp(NOW + HOUR)).join("moving.dat"), "locked").unwrap();
    assert_eq!(sent(App::Clips, "moving.dat"), Sent::No);
    // One that can't be asked about makes the rest no surer, and a place that sends nothing has nothing to wait for.
    for says in [Sent::Unsure, Sent::Here] { assert_eq!(backup::is_sent(App::Clips, &bench.own, &bench.home(App::Clips), NOW, &|_| says), says) }
}
