//! Someone who presses anything, in any order, while the PC changes under their hands. Nothing may fall over, what's written down has to
//! be what's shown, no app may lose anything, and everything has to come to rest again. `MONKEYS=500 cargo test monkey` for a long one.

use super::tests::{Screen, kept};
use super::*;
use eframe::egui::Event as E;
use std::{collections::BTreeMap, fs, sync::{Mutex, atomic::AtomicU64}};
use window::{Section, View};

/// Quit is pressed as well, and would end the test itself.
pub static STAYS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Small, and the same for the same start.
struct Dice(u64);

impl Dice {
    fn at(start: u64) -> Self { Self(start.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1) }

    fn roll(&mut self, below: usize) -> usize {
        (self.0 ^= self.0 << 13, self.0 ^= self.0 >> 7, self.0 ^= self.0 << 17);
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % below.max(1)
    }

    fn one<'a, T>(&mut self, of: &'a [T]) -> &'a T { &of[self.roll(of.len())] }
}

/// Says what was done if it ends badly.
struct Diary(u64, Vec<String>);

impl Drop for Diary {
    fn drop(&mut self) { if std::thread::panicking() { println!("start {}: {}", self.0, self.1.join(" | ")) } }
}

/// Every state that an app's files were ever in.
type Ever = HashMap<Tool, Vec<BTreeMap<String, Vec<u8>>>>;

fn files(screen: &Screen, tool: Tool) -> BTreeMap<String, Vec<u8>> {
    let folder = screen.pc.keeps(tool);
    tool.keeps().files.iter().filter_map(|name| Some(((*name).to_owned(), fs::read(folder.join(name)).ok()?))).collect()
}

fn button(at: Pos2, button: PointerButton, pressed: bool) -> E { E::PointerButton { pos: at, button, pressed, modifiers: Default::default() } }

fn press(screen: &mut Screen, at: Pos2, which: PointerButton) {
    screen.frame(vec![E::PointerMoved(at)]);
    screen.frame(vec![E::PointerMoved(at), button(at, which, true)]);
    screen.frame(vec![button(at, which, false)]);
}

/// Something else happens on the PC.
fn change(screen: &mut Screen, dice: &mut Dice, ever: &mut Ever) -> String {
    let (what, tool) = (dice.roll(14), *dice.one(&Tool::ALL));
    let pc = screen.pc.clone();
    match what {
        0 | 1 => {
            // Not while it's being put back, or that's what was lost.
            if screen.app.busy.load(Relaxed) == 0 {
                pc.change(tool, 100 + dice.roll(1000) as u32);
                ever.entry(tool).or_default().push(files(screen, tool));
            }
        }
        2 => {
            let (there, gone) = (pc.google(), pc.home.join("gone"));
            let _ = if there.exists() { fs::rename(there, gone) } else { fs::rename(gone, there) };
        }
        3 => _ = pc.stubborn.fetch_xor(true, Relaxed),
        4 => _ = pc.fixed.fetch_xor(true, Relaxed),
        5 | 6 => {
            let later = *dice.one(&[60, 600, 3700, 90_000, 5 * DAY]);
            screen.app.frozen = screen.app.frozen.map(|now| now + later);
        }
        7 => { let mut used = pc.used.lock().unwrap(); if used.contains(&tool) { used.retain(|other| *other != tool) } else { used.push(tool) } }
        8 => _ = pc.newest.lock().unwrap().insert(tool, Newer { version: format!("{}.{}.0", 1 + dice.roll(3), dice.roll(30)), says: "Something new".into() }),
        9 => { let mut off = pc.unsigned.lock().unwrap(); if off.is_empty() { off.push(tool) } else { off.clear() } }
        10 => { let mut off = pc.silent.lock().unwrap(); if off.is_empty() { off.push(tool) } else { off.clear() } }
        12 => {
            *pc.sent.lock().unwrap() = *dice.one(&[kit::sent::Sent::Yes, kit::sent::Sent::No, kit::sent::Sent::Unsure]);
            pc.asleep.fetch_xor(dice.roll(2) == 0, Relaxed);
        }
        11 => { let mut runs = pc.running.lock().unwrap(); if runs.contains(&tool) { runs.retain(|other| *other != tool) } else { runs.push(tool) } }
        _ => { let mut picks = pc.picks.lock().unwrap(); *picks = if picks.is_none() { Some(pc.home.join("D")) } else { None } }
    }
    format!("the PC {what} {}", tool.name())
}

/// One of many things someone may do.
fn act(screen: &mut Screen, dice: &mut Dice, ever: &mut Ever) -> String {
    let size = screen.size();
    let anywhere = pos2(dice.roll(size.x as usize) as f32, dice.roll(size.y as usize) as f32);
    match dice.roll(32) {
        0..=10 => {
            if screen.texts.is_empty() { return "nothing to press".into() }
            let (word, place) = dice.one(&screen.texts).clone();
            // The buttons stand at the end of what they're about.
            let at = if dice.roll(3) == 0 { pos2(size.x - 40.0, place.center().y) } else { place.center() };
            let times = 1 + dice.roll(2);
            for _ in 0..times {
                press(screen, at, PointerButton::Primary);
                screen.wait(dice.roll(12) as f32 / 60.0);
            }
            format!("press {word:?} at {at:?}, {times} times")
        }
        // What asks first, or changes more than a switch does. The second press answers.
        22..=25 => {
            const DEEDS: [&str; 22] = ["Go back", "Remove from this PC", "Remove", "Update", "Update all", "Get", "Back up", "Copy now", "Check for updates", "Reset", "Turn on", "Turn off", "Change", "Choose", "Try again", "Show", "Not now", "Done", "Bring it all back", "Coming from another PC?", "Use Google Drive", "Keep the old one"];
            let there: Vec<_> = screen.texts.iter().filter(|(words, _)| DEEDS.contains(&words.as_str())).cloned().collect();
            if there.is_empty() { return "nothing to do".into() }
            let (word, place) = dice.one(&there).clone();
            for _ in 0..2 {
                press(screen, place.center(), PointerButton::Primary);
                screen.wait(dice.roll(20) as f32 / 60.0);
            }
            format!("do {word:?} at {:?}", place.center())
        }
        11..=12 => {
            let which = *dice.one(&[PointerButton::Primary, PointerButton::Primary, PointerButton::Secondary]);
            press(screen, anywhere, which);
            format!("press {anywhere:?}")
        }
        13 => {
            let lines = dice.roll(61) as f32 - 30.0;
            screen.frame(vec![E::PointerMoved(anywhere)]);
            screen.frame(vec![E::MouseWheel { source: egui::MouseWheelSource::Wheel, unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, lines), phase: egui::TouchPhase::Move, modifiers: Default::default() }]);
            format!("wheel {lines}")
        }
        14..=15 => {
            let key = *dice.one(&[Key::Tab, Key::Tab, Key::Tab, Key::Enter, Key::Space, Key::Escape, Key::ArrowDown, Key::ArrowUp, Key::ArrowLeft, Key::ArrowRight, Key::Backspace]);
            for pressed in [true, false] { screen.frame(vec![E::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }]) }
            format!("key {key:?}")
        }
        16 => {
            let text = *dice.one(&["correct horse battery staple 9", "7", "Zoë’s 夜", "", " "]);
            screen.frame(vec![E::Text(text.into())]);
            format!("type {text:?}")
        }
        17 => {
            let menu = dice.roll(3) == 0;
            screen.tell(Event::Opened { menu });
            screen.frame(Vec::new());
            screen.tell(Event::Shown);
            format!("open, menu {menu}")
        }
        18 => {
            let event = *dice.one(&[Event::Beside, Event::Closed, Event::Middle]);
            screen.tell(event);
            format!("{event:?}")
        }
        19 => {
            let tool = *dice.one(&Tool::ALL);
            let (section, view) = *dice.one(&[(Section::Apps, View::All), (Section::Apps, View::One(tool)), (Section::Apps, View::Smooth), (Section::Backup, View::All), (Section::Backup, View::Copies(tool)), (Section::Backup, View::Copies(tool)), (Section::Backup, View::Ready), (Section::Backup, View::Where), (Section::Settings, View::All), (Section::About, View::All)]);
            screen.app.open_window(section, view);
            format!("window {} {}", section as u8, tool.name())
        }
        20..=21 => {
            screen.tell(Event::Due);
            "an hour later".into()
        }
        _ => change(screen, dice, ever),
    }
}

fn whole(screen: &Screen, ever: &Ever, diary: &Diary) {
    let last = diary.1.last();
    for tool in Tool::ALL {
        let now = files(screen, tool);
        assert!(ever[&tool].contains(&now), "{} has something it never had, after {last:?}", tool.name());
    }
    let prefs = &screen.app.prefs;
    for (all, what) in [(&prefs.left_out, "left out"), (&prefs.stays, "staying"), (&prefs.fresh, "fresh")] {
        assert_eq!(all.iter().collect::<HashSet<_>>().len(), all.len(), "twice {what}, after {last:?}");
    }
    assert!(card::THERE.with_borrow(|said| said.is_none() || prefs.told), "a card about what isn't so, after {last:?}");
}

fn run(start: u64, long: usize) {
    let dice = &mut Dice::at(start);
    let mut diary = Diary(start, Vec::new());
    let scale = *dice.one(&[1.0, 1.25, 1.5, 2.0]);
    let mut screen = if dice.roll(4) == 0 { Screen::new(scale) } else { kept(scale, 3) };
    card::take_back();
    screen.app.prefs.renew = dice.roll(3) == 0;
    let mut ever: Ever = Tool::ALL.into_iter().map(|tool| (tool, vec![files(&screen, tool)])).collect();
    // What's in the copies made before counts too.
    if let Some(place) = screen.app.prefs.place.clone() {
        let own = backup::own(&place.path, "DESKTOP", &*screen.pc, false).unwrap();
        for tool in Tool::ALL {
            for copy in backup::copies(&home_of(&own, tool), None) {
                let to = screen.pc.home.join("unpacked");
                backup::put_back(tool, &copy, &to, None).unwrap();
                ever.get_mut(&tool).unwrap().push(tool.keeps().files.iter().filter_map(|name| Some(((*name).to_owned(), fs::read(to.join(name)).ok()?))).collect());
                fs::remove_dir_all(to).unwrap();
            }
        }
    }
    screen.open(false);
    for _ in 0..long {
        let did = act(&mut screen, dice, &mut ever);
        diary.1.push(did);
        // Sometimes the next one comes before the last has settled.
        if dice.roll(3) == 0 {
            screen.settle();
            whole(&screen, &ever, &diary);
        } else { screen.wait(dice.roll(20) as f32 / 60.0) }
    }
    diary.1.push("the end".into());
    screen.settle();
    screen.app.close();
    screen.tell(Event::Closed);
    screen.frame(vec![E::PointerGone]);
    screen.settle();
    whole(&screen, &ever, &diary);
    let app = &screen.app;
    assert!(app.getting.is_empty() && app.removing.is_empty() && app.keeping.copying.is_none() && app.keeping.going_back.is_none(), "something never ended");
    let gone = Instant::now();
    while screen.delay < Duration::from_secs(1) {
        screen.wait(0.5);
        std::thread::sleep(Duration::from_millis(50));
        assert!(gone.elapsed() < Duration::from_secs(20), "it never rests: {:?} because of {:?}", screen.words(), screen.ctx.repaint_causes());
    }
    // What's written down is what's shown.
    let file = screen.folder.join("settings.json");
    if file.exists() {
        let (saved, app) = (Prefs::load(&file).unwrap(), &screen.app);
        let part = |prefs: &Prefs| Prefs { seen: HashMap::new(), anchor: None, started: true, renew: false, ..prefs.clone() };
        assert_eq!(part(&saved), part(&app.prefs), "what's written down is what's shown");
    }
}

#[test]
fn a_monkey_breaks_nothing() {
    STAYS.store(true, Relaxed);
    let number = |name: &str, usual: u64| std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(usual);
    let (many, first) = (number("MONKEYS", 4), number("MONKEY", 1));
    let (next, fell) = (AtomicU64::new(first), Mutex::new(Vec::new()));
    std::thread::scope(|all| {
        for _ in 0..4 {
            all.spawn(|| loop {
                let start = next.fetch_add(1, Relaxed);
                if start >= first + many { return }
                if std::panic::catch_unwind(|| run(start, 60)).is_err() { fell.lock().unwrap().push(start) }
            });
        }
    });
    assert!(fell.lock().unwrap().is_empty(), "these fell, try each with MONKEY=<start> MONKEYS=1: {fell:?}");
}

/// Any place in it, somewhere deep.
fn spoil(value: &mut serde_json::Value, dice: &mut Dice) {
    use serde_json::{Value, json};
    let deeper = dice.roll(5) > 0;
    match value {
        Value::Array(all) if deeper && !all.is_empty() => { let at = dice.roll(all.len()); spoil(&mut all[at], dice) }
        Value::Object(all) if deeper && !all.is_empty() => { let at = dice.roll(all.len()); spoil(all.values_mut().nth(at).unwrap(), dice) }
        _ => *value = dice.one(&[json!(null), json!(-1), json!(1e300), json!(65535), json!(255), json!(0), json!("x"), json!(""), json!([]), json!({}), json!(true), json!([1, 2]), json!("Charge"), json!(["Snap", "Snap"]), json!(u64::MAX), json!(i64::MAX), json!("\u{0}/..\\:*")]).clone(),
    }
}

/// Someone wrote in the file, or half of it is from another version.
#[test]
fn settings_with_nonsense_in_them_never_stop_it() {
    let mut screen = kept(1.0, 2);
    screen.app.prefs.newest.insert(Tool::Charge, Newer { version: "9.0.0".into(), says: "Something".into() });
    (screen.app.prefs.left_out, screen.app.prefs.stays, screen.app.prefs.fresh) = (vec![Tool::Clips], vec![Tool::Snap], vec![Tool::Charge]);
    (screen.app.prefs.anchor, screen.app.prefs.checked, screen.app.prefs.renew) = (Some((400, 1040)), screen.pc.now, true);
    let good = serde_json::to_value(&screen.app.prefs).unwrap();
    let many = std::env::var("MONKEYS").ok().and_then(|n| n.parse().ok()).unwrap_or(40u64);
    for start in 1..=many {
        let dice = &mut Dice::at(start);
        let mut prefs = good.clone();
        for _ in 0..=dice.roll(4) { spoil(&mut prefs, dice) }
        let _diary = Diary(start, vec![prefs.to_string()]);
        let folder = screen.folder.join(format!("nonsense {start}"));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("settings.json"), prefs.to_string()).unwrap();
        screen.app = App::with(screen.ctx.clone(), screen.app.window, folder.clone(), screen.pc.clone(), mpsc::channel().1);
        screen.app.frozen = Some(screen.pc.now);
        screen.settle();
        for (section, view) in [(Section::Apps, View::All), (Section::Apps, View::One(Tool::Charge)), (Section::Backup, View::All), (Section::Backup, View::Copies(Tool::Snap)), (Section::Settings, View::All)] {
            screen.app.open_window(section, view);
            screen.wait(0.1);
        }
        screen.app.copy_if_due();
        screen.app.looked_after();
        screen.app.next_look();
        screen.settle();
        // What's written then can be read, and is the same.
        screen.app.keep_prefs();
        assert_eq!(Prefs::load(&folder.join("settings.json")).unwrap(), Prefs { damaged: false, ..screen.app.prefs.clone() });
    }
}
