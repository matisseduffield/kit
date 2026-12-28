//! The windows without a window: frames are run by hand on a made-up PC, and what's drawn is read back.

use super::pictures::Paper;
use super::*;
use eframe::egui::{Event as E, RawInput, Shape};
use kit::machine::MadeUp;
use std::fs;
use window::{Section, View};

pub struct Screen {
    pub ctx: egui::Context,
    pub app: App,
    pub pc: Arc<MadeUp>,
    tell: mpsc::Sender<Event>,
    time: f64,
    pub texts: Vec<(String, Rect)>,
    pub paper: Paper,
    delay: Duration,
    folder: PathBuf,
}

impl Screen {
    pub fn new(scale: f32) -> Self {
        static MANY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let folder = std::env::temp_dir().join(format!("kit-app-{}-{}", std::process::id(), MANY.fetch_add(1, Relaxed)));
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        look::style(&ctx);
        ctx.options_mut(|o| o.warn_on_id_clash = true);
        let (tell, events) = mpsc::channel();
        let window = Window::of(&eframe::CreationContext::_new_kittest(ctx.clone()));
        let pc = Arc::new(MadeUp::default());
        let mut app = App::with(ctx.clone(), window, folder.clone(), pc.clone(), events);
        app.frozen = Some(pc.now);
        app.prefs.started = true;
        Self { ctx, app, pc, tell, time: 0.0, texts: Vec::new(), paper: Paper::default(), delay: Duration::MAX, folder }
    }

    pub fn open(&mut self, menu: bool) {
        self.tell.send(Event::Opened { menu }).unwrap();
        self.frame(Vec::new());
        self.tell.send(Event::Shown).unwrap();
        self.settle();
    }

    /// Until what's done on the side is done, and nothing moves. What's done may lead to more, and all of it writes real files, which
    /// takes its time when everything's tested at once.
    pub fn settle(&mut self) {
        let since = Instant::now();
        loop {
            self.wait(0.1);
            if self.app.busy.load(Relaxed) == 0 {
                self.wait(0.7);
                if self.app.busy.load(Relaxed) == 0 { break }
            }
            assert!(since.elapsed() < Duration::from_secs(60), "something's still being done");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn window(&mut self, section: Section, view: View) {
        self.open(false);
        self.app.open_window(section, view);
        self.settle();
    }

    pub fn size(&self) -> Vec2 {
        if self.app.panel.is_some() { WINDOW } else { self.app.whole() }
    }

    pub fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            self.frame(Vec::new());
        }
    }

    pub fn frame(&mut self, events: Vec<E>) {
        self.time += 1.0 / 60.0;
        let mut input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size())), time: Some(self.time), events, focused: true, ..Default::default() };
        input.viewports.entry(input.viewport_id).or_default().focused = Some(true);
        self.app.take_events();
        let out = self.ctx.clone().run_ui(input, |ui| self.app.draw(ui));
        self.delay = out.viewport_output.values().map(|v| v.repaint_delay).min().unwrap_or(Duration::MAX);
        self.texts.clear();
        fn read(shape: &Shape, clip: Rect, texts: &mut Vec<(String, Rect)>) {
            match shape {
                Shape::Vec(all) => all.iter().for_each(|s| read(s, clip, texts)),
                Shape::Text(t) if !t.galley.text().is_empty() && t.opacity_factor > 0.05 && clip.intersects(t.visual_bounding_rect()) => texts.push((t.galley.text().to_owned(), t.visual_bounding_rect())),
                _ => {}
            }
        }
        for shape in &out.shapes {
            read(&shape.shape, shape.clip_rect, &mut self.texts);
        }
        self.paper.take(out.textures_delta, out.shapes);
        assert!(!self.texts.iter().any(|(t, _)| t.contains('🔥') || t.contains("use of")), "two things share an id: {:?}", self.words());
    }

    pub fn point(&mut self, at: Pos2) {
        self.frame(vec![E::PointerMoved(at)]);
        self.wait(0.4);
    }

    pub fn click(&mut self, at: Pos2) {
        self.point(at);
        for pressed in [true, false] {
            self.frame(vec![E::PointerMoved(at), E::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
        self.settle();
    }

    /// The last one that says so: a page is drawn after the sidebar.
    pub fn place(&self, words: &str) -> Pos2 {
        self.texts.iter().rfind(|(t, _)| t == words).unwrap_or_else(|| panic!("{words} isn't in {:?}", self.words())).1.center()
    }

    pub fn press(&mut self, words: &str) {
        self.click(self.place(words));
    }

    pub fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.frame(vec![E::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }]);
        }
        self.wait(0.4);
    }

    pub fn words(&self) -> Vec<&str> {
        self.texts.iter().map(|(t, _)| t.as_str()).collect()
    }

    pub fn has(&self, words: &str) -> bool {
        self.words().contains(&words)
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}


/// A PC whose copies go to Google Drive, with this many of each so far.
pub fn kept(scale: f32, many: u32) -> Screen {
    let mut screen = Screen::new(scale);
    let place = Place { kind: Spot::Google, path: screen.pc.google() };
    let own = backup::own(&place.path, "DESKTOP", &*screen.pc).unwrap();
    // The last of them was twenty minutes ago, and before that about one a day.
    let at = |n: u32| screen.pc.now as i64 - 1200 - [0, 66_000, 160_000, 243_000, 331_000, 420_000][n.min(5) as usize] - i64::from(n.saturating_sub(5)) * 91_300;
    for tool in Tool::ALL {
        for n in (0..many).rev() {
            screen.pc.change(tool, many - n);
            backup::copy(tool, &screen.pc.keeps(tool), &home_of(&own, tool), at(n), None, None, false).unwrap();
        }
        screen.app.prefs.states.insert(tool, kit::prefs::State { sure: screen.pc.now - 1200, copies: many as usize, trouble: None });
    }
    screen.app.prefs.place = Some(place);
    screen
}

fn popup() -> Screen {
    let mut screen = kept(1.0, 2);
    screen.open(false);
    screen
}

fn window(section: Section, view: View) -> Screen {
    let mut screen = kept(1.0, 3);
    screen.window(section, view);
    screen
}

fn done(screen: &Screen) -> Vec<String> { screen.pc.done.lock().unwrap().clone() }

fn file(screen: &Screen, tool: Tool, name: &str) -> Vec<u8> { fs::read(screen.pc.keeps(tool).join(name)).unwrap() }

#[test]
fn the_popup_says_what_matters() {
    let mut screen = popup();
    for words in ["Everything is safe", "20 minutes ago", "All apps"] { assert!(screen.has(words), "{words} isn't in {:?}", screen.words()) }
    let sheet = Rect::from_min_size(Pos2::ZERO, screen.size()).shrink(ROOM);
    assert!(screen.texts.iter().all(|(_, r)| r.left() >= sheet.left() && r.right() <= sheet.right()));
    assert!(!screen.has("Update"), "nothing's known about new versions until someone asks");
    screen.app.check(true);
    screen.settle();
    assert!(screen.has("Charge") && screen.has("Snap") && screen.has("Update") && !screen.has("Mixer"));
}

#[test]
fn nothing_moves_once_it_has_settled() {
    for screen in [popup(), window(Section::Apps, View::All), window(Section::Backup, View::All), window(Section::Settings, View::All), window(Section::About, View::All), window(Section::Apps, View::One(Tool::Snap)), window(Section::Backup, View::Copies(Tool::Clips)), window(Section::Backup, View::Where), window(Section::Apps, View::Welcome)] {
        assert!(screen.delay > Duration::from_secs(60), "{:?} {:?}", screen.delay, screen.words());
    }
}

#[test]
fn nothing_is_copied_until_a_place_was_chosen() {
    let mut screen = Screen::new(1.0);
    screen.open(false);
    assert!(screen.has("Pick where copies go"));
    screen.app.copy_if_due();
    screen.settle();
    assert!(!screen.pc.google().join(backup::PLACE).exists());
    screen.press("Keep them safe");
    assert!(screen.has("Where should copies go?") && screen.has("809 GB free"));
    screen.press("D:");
    screen.press("Use D:");
    assert!(screen.has("Everything is safe") && screen.has("D:, just now"), "{:?}", screen.words());
    assert!(screen.pc.home.join("D").join(backup::PLACE).join("DESKTOP/Stash").is_dir() && !screen.pc.google().join(backup::PLACE).exists());
}

#[test]
fn the_first_time_goes_from_the_apps_to_the_place() {
    let mut screen = Screen::new(1.0);
    screen.app.prefs.started = false;
    for tool in [Tool::Scenes, Tool::Swap, Tool::Charge] { screen.pc.apps.lock().unwrap().remove(&tool); }
    screen.app.welcome = true;
    screen.open(false);
    screen.settle();
    assert!(screen.has("Pick your apps") && screen.has("Get 3 apps"), "{:?}", screen.words());
    screen.press("Swap");
    // One that's here already stays.
    screen.press("Stash");
    screen.press("Get 2 apps");
    assert!(screen.has("Where should copies go?") && screen.has("Use Google Drive"));
    assert!(screen.app.is_here(Tool::Scenes) && !screen.app.is_here(Tool::Swap));
    assert!(screen.pc.apps.lock().unwrap()[&Tool::Scenes].along);
    screen.press("Not now");
    assert!(screen.has("Apps") && screen.app.prefs.started && screen.app.prefs.place.is_none());
    screen.app.close();
    screen.open(false);
    assert!(screen.has("Keep them safe"), "it doesn't start over");
}

#[test]
fn with_all_apps_there_the_first_page_is_the_place() {
    let mut screen = Screen::new(1.0);
    (screen.app.prefs.started, screen.app.welcome) = (false, true);
    screen.open(false);
    screen.settle();
    assert!(screen.has("Where should copies go?") && !screen.has("Pick your apps"));
}

#[test]
fn google_drive_without_its_program_leads_to_it() {
    let mut screen = Screen::new(1.0);
    screen.pc.google.store(false, Relaxed);
    screen.window(Section::Backup, View::Where);
    assert!(screen.has("Needs Google’s own app") && screen.has("Use D:"));
    screen.press("Google Drive");
    assert!(done(&screen)[0].starts_with("page https://www.google.com/drive") && screen.has("Use D:"));
}

#[test]
fn another_folder_can_be_picked_but_not_an_apps_own() {
    let mut screen = Screen::new(1.0);
    screen.window(Section::Backup, View::Where);
    *screen.pc.picks.lock().unwrap() = Some(screen.pc.keeps(Tool::Stash));
    screen.press("Another folder");
    assert!(screen.has("That’s where the app itself keeps it") && screen.has("Use Google Drive"));
    let own = screen.pc.home.join("Stick");
    fs::create_dir_all(own.join(backup::PLACE)).unwrap();
    *screen.pc.picks.lock().unwrap() = Some(own.join(backup::PLACE));
    screen.press("Another folder");
    screen.press("Use Stick");
    assert_eq!(screen.app.prefs.place, Some(Place { kind: Spot::Folder, path: own.clone() }));
    assert!(own.join(backup::PLACE).join("DESKTOP").is_dir());
}

#[test]
fn moving_the_copies_leaves_the_old_ones() {
    let mut screen = window(Section::Backup, View::All);
    let old = screen.pc.google().join(backup::PLACE).join("DESKTOP/Mixer");
    let many = fs::read_dir(&old).unwrap().count();
    screen.press("Change");
    screen.press("D:");
    assert!(screen.has("The old copies stay where they are"));
    screen.press("Use D:");
    assert!(screen.has("D:, just now") && screen.has("1 copy"));
    assert_eq!(fs::read_dir(old).unwrap().count(), many);
}

#[test]
fn a_new_version_is_only_got_when_its_asked_for() {
    let mut screen = window(Section::Apps, View::All);
    screen.press("Check for updates");
    assert!(done(&screen).is_empty() && screen.has("Update all") && screen.has("2"));
    screen.press("Update all");
    let done = done(&screen);
    for wanted in ["get Charge", "start Charge", "get Snap", "start Snap"] { assert!(done.contains(&wanted.to_owned()), "{done:?}") }
    assert!(!screen.has("Update") && screen.has("0.4.0") && screen.has("0.3.3"));
    screen.press("Check for updates");
    assert!(screen.has("Everything is up to date"));
}

#[test]
fn an_app_can_be_left_as_it_is() {
    let mut screen = window(Section::Apps, View::One(Tool::Charge));
    assert!(!screen.has("Offer new versions"), "it's a rare thing to want");
    screen.app.prefs.advanced = true;
    screen.settle();
    screen.press("Offer new versions");
    assert_eq!(screen.app.prefs.stays, [Tool::Charge]);
    // Nor is that lost with the settings.
    screen.app.prefs.reset();
    screen.settle();
    assert!(screen.has("Offer new versions"));
    screen.window(Section::Apps, View::All);
    screen.press("Check for updates");
    assert_eq!(screen.app.updates(), [Tool::Snap]);
    screen.app.fetch_all();
    screen.settle();
    assert!(!done(&screen).iter().any(|done| done.contains("Charge")), "{:?}", done(&screen));
}

#[test]
fn nothing_signed_is_no_trouble() {
    let mut screen = window(Section::Apps, View::All);
    screen.pc.newest.lock().unwrap().clear();
    screen.press("Check for updates");
    assert!(screen.has("No updates yet") && !screen.has("Update all"), "{:?}", screen.words());
}

#[test]
fn what_isnt_signed_yet_opens_one_page_at_most() {
    let mut screen = window(Section::Apps, View::All);
    *screen.pc.unsigned.lock().unwrap() = vec![Tool::Charge, Tool::Snap];
    screen.press("Check for updates");
    screen.press("Update all");
    let done = done(&screen);
    assert!(done.len() == 1 && done[0].starts_with("page https://github.com/matisseduffield/"), "{done:?}");
    assert!(screen.words().iter().any(|words| words.ends_with("It’s only on its web page for now")), "{:?}", screen.words());
}

#[test]
fn the_page_of_an_app_does_what_it_says() {
    let mut screen = window(Section::Apps, View::All);
    screen.press("Scenes");
    assert!(screen.has("Version 0.2.2") && screen.has("3 copies, 20 minutes ago"));
    screen.press("Start with Windows");
    assert!(!screen.pc.apps.lock().unwrap()[&Tool::Scenes].along);
    screen.press("Back up");
    assert_eq!(screen.app.prefs.left_out, [Tool::Scenes]);
    screen.press("Back up");
    screen.press("Remove");
    assert!(screen.has("Remove Scenes?") && screen.has("What it keeps stays on this PC"));
    screen.press("Cancel");
    assert!(!done(&screen).contains(&"recycle Scenes".to_owned()));
    screen.press("Remove");
    screen.press("Remove");
    assert!(done(&screen).contains(&"recycle Scenes".to_owned()) && screen.has("Get") && screen.pc.keeps(Tool::Scenes).join("scenes.json").exists());
    screen.press("Stash");
    screen.press("Open");
    assert_eq!(done(&screen).last().unwrap(), "open Stash");
    assert!(screen.app.panel.is_none(), "it makes room for the app");
}

#[test]
fn going_back_asks_keeps_what_was_there_and_starts_the_app_again() {
    let mut screen = window(Section::Backup, View::All);
    screen.pc.change(Tool::Stash, 9);
    let now = file(&screen, Tool::Stash, "vault.dat");
    screen.press("Stash");
    assert!(screen.has("3 copies") && screen.has("Today, 2:06 pm"), "{:?}", screen.words());
    let old = screen.app.keeping.copies.as_ref().unwrap().1[1].clone();
    screen.press(&keeping::when(old.at, screen.pc.now as i64));
    screen.press("Go back");
    assert!(screen.has("How it is now is copied first") && screen.has("It opens with the password it had then"));
    screen.press("Cancel");
    assert_eq!(file(&screen, Tool::Stash, "vault.dat"), now);
    screen.press("Go back");
    screen.press("Go back");
    assert_eq!(file(&screen, Tool::Stash, "vault.dat"), fs::read(old.path.join("vault.dat")).unwrap());
    assert_eq!(done(&screen), ["stop Stash", "start Stash"]);
    assert!(screen.has("It’s back"));
    // And that can be undone.
    let copies = screen.app.keeping.copies.clone().unwrap().1;
    assert!(copies.len() == 4 && copies[0].before);
    assert_eq!(fs::read(copies[0].path.join("vault.dat")).unwrap(), now);
}

#[test]
fn an_app_that_wont_stop_is_left_as_it_is() {
    let mut screen = window(Section::Backup, View::Copies(Tool::Swap));
    screen.pc.change(Tool::Swap, 9);
    let now = file(&screen, Tool::Swap, "accounts.dat");
    screen.pc.stubborn.store(true, Relaxed);
    screen.press("Go back");
    screen.press("Go back");
    assert!(screen.has("Close Swap first"));
    assert_eq!(file(&screen, Tool::Swap, "accounts.dat"), now);
}

#[test]
fn nothing_goes_back_if_how_it_is_now_cant_be_copied() {
    let mut screen = window(Section::Backup, View::Copies(Tool::Mixer));
    screen.pc.change(Tool::Mixer, 9);
    let now = file(&screen, Tool::Mixer, "mixer.json");
    // The place goes away just before.
    fs::rename(screen.pc.google(), screen.pc.home.join("gone")).unwrap();
    screen.press("Go back");
    screen.press("Go back");
    assert!(screen.has("Google Drive isn’t there"), "{:?}", screen.words());
    assert_eq!(file(&screen, Tool::Mixer, "mixer.json"), now);
    assert_eq!(done(&screen), ["stop Mixer", "start Mixer"]);
}

#[test]
fn it_says_what_is_wrong_and_once_that_copying_stopped() {
    let mut screen = window(Section::Backup, View::All);
    fs::write(screen.pc.keeps(Tool::Charge).join("charge.json"), "").unwrap();
    screen.press("Copy now");
    assert!(screen.has("Charge needs a look") && screen.has("Its file is damaged, the copies aren’t"), "{:?}", screen.words());
    fs::rename(screen.pc.google(), screen.pc.home.join("gone")).unwrap();
    screen.press("Copy now");
    assert!(screen.has("Google Drive isn’t there"));
    screen.app.frozen = Some(screen.pc.now + 4 * DAY);
    screen.app.copy_if_due();
    screen.settle();
    assert!(screen.app.prefs.told);
    fs::rename(screen.pc.home.join("gone"), screen.pc.google()).unwrap();
    screen.pc.change(Tool::Charge, 4);
    screen.app.copy_if_due();
    screen.settle();
    assert!(!screen.app.prefs.told && screen.has("Everything is safe"));
}

#[test]
fn copies_are_made_when_theyre_due() {
    let mut screen = popup();
    let sure = |screen: &Screen| screen.app.prefs.states[&Tool::Tidy].sure;
    let before = sure(&screen);
    screen.app.copy_if_due();
    screen.settle();
    assert_eq!(sure(&screen), before, "twenty minutes isn't an hour");
    screen.app.frozen = Some(screen.pc.now + 3600);
    screen.app.prefs.often = Often::ByHand;
    screen.app.copy_if_due();
    screen.settle();
    assert_eq!(sure(&screen), before);
    screen.app.prefs.often = Often::Daily;
    screen.app.copy_if_due();
    screen.settle();
    assert_eq!(sure(&screen), before);
    screen.app.prefs.often = Often::Hourly;
    screen.app.copy_if_due();
    screen.settle();
    assert_eq!(sure(&screen), screen.pc.now + 3600);
}

#[test]
fn copies_from_another_pc_say_so() {
    let mut screen = window(Section::Backup, View::All);
    *screen.pc.who.lock().unwrap() = "new windows".into();
    screen.press("Clips");
    assert!(screen.words().iter().any(|words| words.starts_with("DESKTOP, ")), "{:?}", screen.words());
    screen.press("Go back");
    assert!(screen.has("Only its settings. The rest opens on its own PC"));
    let history = file(&screen, Tool::Clips, "clips.dat");
    screen.press("Go back");
    assert!(screen.has("Its settings are back"));
    assert_eq!(file(&screen, Tool::Clips, "clips.dat"), history);
}

#[test]
fn settings_do_what_they_say_and_are_kept() {
    let mut screen = window(Section::Settings, View::All);
    assert!(!screen.app.prefs.check, "it goes online only if someone wants that");
    screen.press("Every day");
    screen.press("1 year");
    screen.press("Look for new versions every day");
    screen.press("Soft");
    let kept = Prefs::load(&screen.app.folder.join("settings.json"));
    assert!(kept.often == Often::Daily && kept.days == 365 && kept.check && kept.sounds == 35);
    assert_eq!(kept, screen.app.prefs);
    screen.press("Advanced options");
    screen.press("Animations");
    assert!(screen.app.prefs.still);
    screen.press("Reset");
    screen.press("Cancel");
    assert!(screen.app.prefs.still);
    screen.press("Reset");
    screen.press("Reset");
    assert!(!screen.app.prefs.still && screen.app.prefs.place.is_some() && screen.app.prefs.often == Often::Hourly && !screen.app.prefs.check);
}

#[test]
fn escape_goes_back_one_step_at_a_time() {
    let mut screen = window(Section::Backup, View::Copies(Tool::Snap));
    screen.press("Go back");
    screen.key(Key::Escape);
    assert!(!screen.app.panel.as_ref().unwrap().sure);
    screen.key(Key::Escape);
    assert_eq!(screen.app.panel.as_ref().unwrap().view, View::All);
    screen.key(Key::Escape);
    assert!(screen.app.panel.is_none());
}

#[test]
fn everything_fits_its_page() {
    for (section, view) in [(Section::Apps, View::All), (Section::Backup, View::All), (Section::Settings, View::All), (Section::Apps, View::One(Tool::Scenes)), (Section::Backup, View::Copies(Tool::Scenes)), (Section::Backup, View::Where), (Section::Apps, View::Welcome)] {
        let screen = window(section, view);
        for (words, rect) in &screen.texts { assert!(rect.right() <= WINDOW.x - 8.0 && rect.left() >= 8.0, "{words} {rect:?}") }
    }
}

#[test]
fn what_tidy_keeps_is_only_read() {
    let mut screen = kept(1.0, 1);
    let folder = screen.pc.keeps(Tool::Tidy);
    fs::write(folder.join("backup.json"), r#"{"items":[{},{},{},{},{}]}"#).unwrap();
    fs::write(folder.join("settings.json"), r#"{"copy_to":"D"}"#).unwrap();
    screen.window(Section::Backup, View::All);
    assert!(screen.has("5 things from Tidy") && screen.has("D:"));
    // When it follows the place that's chosen here, or a drive that is.
    for (words, name) in [(r#"{"copy_to":null,"copy_kit":{"Folder":{"name":"Google Drive","path":"G:/My Drive"}}}"#, "Google Drive"), (r#"{"copy_kit":{"Drive":"E"}}"#, "E:")] {
        fs::write(folder.join("settings.json"), words).unwrap();
        assert_eq!(games(&*screen.pc).unwrap().to.as_deref(), Some(name));
    }
    screen.press("Games and folders");
    assert_eq!(done(&screen), ["open Tidy"]);
}

#[test]
fn sounds_are_off_until_they_are_wanted() {
    let mut screen = window(Section::Apps, View::All);
    screen.press("Backup");
    assert!(screen.app.heard.borrow().is_empty());
    screen.app.prefs.sounds = 35;
    screen.press("Apps");
    assert_eq!(*screen.app.heard.borrow(), [Sound::Page]);
}

#[test]
fn times_are_said_the_way_people_do() {
    let now = 1_798_468_012;
    assert_eq!(keeping::when(now, now), "Today, 2:26 pm");
    assert_eq!(keeping::when(now - 86_400, now), "Yesterday, 2:26 pm");
    let copy = |at| backup::Copy { at, path: PathBuf::new(), size: 0, before: false, from: None };
    let all = [copy(now), copy(now - 1), copy(now - 600)];
    let words: Vec<_> = (0..3).map(|n| keeping::when_among(&all, n, now)).collect();
    assert!(words[0].starts_with("Today, 2:26:") && words[0] != words[1] && words[2] == "Today, 2:16 pm", "{words:?}");
    assert_eq!(keeping::when(now - 400 * 86_400, now), "23 November 2025, 2:26 pm");
    assert_eq!(["just now", "2 minutes ago", "1 hour ago", "3 days ago"], [60, 150, 3700, 3 * 86_400 + 5].map(|gone| keeping::ago(now as u64 - gone, now as u64)).each_ref().map(String::as_str));
    assert_eq!([500, 14_000, 3 << 20, 5 << 30].map(keeping::sized), ["1 KB", "14 KB", "3 MB", "5 GB"]);
}
