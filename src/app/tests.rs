//! The windows without a window: frames are run by hand on a made-up PC, and what's drawn is read back.

use super::pictures::Paper;
use super::*;
use eframe::egui::{Event as E, RawInput, Shape};
use kit::sent::Sent;
use kit::machine::MadeUp;
use std::fs;
use kit::smooth;
use super::film::Pick;
use window::{Section, View};

pub struct Screen {
    pub ctx: egui::Context,
    pub app: App,
    pub pc: Arc<MadeUp>,
    tell: mpsc::Sender<Event>,
    time: f64,
    pub texts: Vec<(String, Rect)>,
    pub paper: Paper,
    pub delay: Duration,
    pub folder: PathBuf,
    scale: f32,
}

impl Screen {
    pub fn new(scale: f32) -> Self {
        static MANY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let folder = std::env::temp_dir().join(format!("kit-app-{}-{}", std::process::id(), MANY.fetch_add(1, Relaxed)));
        let ctx = egui::Context::default();
        look::style(&ctx);
        ctx.options_mut(|o| o.warn_on_id_clash = true);
        let (tell, events) = mpsc::channel();
        let window = Window::of(&eframe::CreationContext::_new_kittest(ctx.clone()));
        let pc = Arc::new(MadeUp::default());
        let mut app = App::with(ctx.clone(), window, folder.clone(), pc.clone(), events);
        app.frozen = Some(pc.now);
        (app.prefs.started, app.along) = (true, true);
        Self { ctx, app, pc, tell, time: 0.0, texts: Vec::new(), paper: Paper::default(), delay: Duration::MAX, folder, scale }
    }

    pub fn tell(&self, event: Event) { self.tell.send(event).unwrap() }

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
        if self.app.panel.is_some() { WINDOW } else { self.app.whole() + vec2(0.0, self.app.extra()) }
    }

    pub fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            self.frame(Vec::new());
        }
    }

    pub fn frame(&mut self, events: Vec<E>) {
        self.time += 1.0 / 60.0;
        let mut input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size())), time: Some(self.time), events, focused: false, ..Default::default() };
        let view = input.viewports.entry(input.viewport_id).or_default();
        (view.focused, view.native_pixels_per_point) = (Some(true), Some(self.scale));
        eframe::App::raw_input_hook(&mut self.app, &self.ctx.clone(), &mut input);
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

    /// Until what's said for a moment is gone.
    pub fn hush(&mut self) {
        while let Some(toast) = &self.app.toast {
            assert!(toast.since.is_some_and(|since| since.elapsed() < Duration::from_secs(20)), "it stays: {}", toast.words);
            std::thread::sleep(Duration::from_millis(50));
            self.frame(Vec::new());
        }
        self.settle();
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
    let own = backup::own(&place.path, "DESKTOP", &*screen.pc, true).unwrap();
    // The last of them was twenty minutes ago, and before that about one a day.
    let at = |n: u32| screen.pc.now as i64 - 1200 - [0, 66_000, 160_000, 243_000, 331_000, 420_000][n.min(5) as usize] - i64::from(n.saturating_sub(5)) * 91_300;
    for tool in Tool::ALL {
        for n in (0..many).rev() {
            screen.pc.change(tool, many - n);
            backup::copy(tool, &screen.pc.keeps(tool), &home_of(&own, tool), at(n), None, None, false).unwrap();
        }
        screen.app.prefs.states.insert(tool, kit::prefs::State { sure: screen.pc.now - 1200, copies: many as usize, ..Default::default() });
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
    for words in ["Your apps are safe", "20 minutes ago", "All apps"] { assert!(screen.has(words), "{words} isn't in {:?}", screen.words()) }
    let sheet = Rect::from_min_size(Pos2::ZERO, screen.size()).shrink(ROOM);
    assert!(screen.texts.iter().all(|(_, r)| r.left() >= sheet.left() && r.right() <= sheet.right()));
    assert!(!screen.has("Update"), "nothing's known about new versions until someone asks");
    screen.app.check(true);
    screen.settle();
    assert!(screen.has("Charge") && screen.has("Snap") && screen.has("Update") && !screen.has("Mixer"));
}

#[test]
fn nothing_moves_once_it_has_settled() {
    for screen in [popup(), window(Section::Apps, View::All), window(Section::Backup, View::All), window(Section::Settings, View::All), window(Section::About, View::All), window(Section::Apps, View::One(Tool::Snap)), window(Section::Backup, View::Copies(Tool::Clips)), window(Section::Backup, View::Where), smooth_there()] {
        assert!(screen.delay > Duration::from_secs(60), "{:?} {:?}", screen.delay, screen.words());
    }
}

fn film(screen: &Screen) -> Pick { screen.app.first.film.as_ref().unwrap().of }

#[test]
fn the_first_page_plays_the_app_thats_pointed_at() {
    let mut screen = window(Section::Apps, View::Welcome);
    assert!(film(&screen) == Pick::App(Tool::Stash) && screen.delay < Duration::from_millis(900));
    screen.point(screen.place("Scenes"));
    assert!(film(&screen) == Pick::App(Tool::Scenes));
    // It starts over for as long as it's pointed at. Without that, the next one follows.
    screen.wait(12.0);
    assert!(film(&screen) == Pick::App(Tool::Scenes));
    screen.point(pos2(600.0, 100.0));
    screen.wait(9.0);
    assert!(film(&screen) == Pick::App(Tool::Tidy));
    screen.app.close();
    assert!(screen.app.first.film.is_none());
}

#[test]
fn the_film_follows_the_pointer_also_with_the_keyboard_elsewhere() {
    let mut screen = window(Section::Apps, View::Welcome);
    for _ in 0..8 { screen.key(Key::Tab); }
    assert!(film(&screen) != Pick::App(Tool::Swap) && film(&screen) != Pick::App(Tool::Stash));
    screen.point(screen.place("Swap"));
    assert!(film(&screen) == Pick::App(Tool::Swap));
}

#[test]
fn a_film_stands_still_where_nothing_should_move() {
    let mut screen = Screen::new(1.0);
    screen.app.prefs.still = true;
    screen.window(Section::Apps, View::Welcome);
    screen.wait(12.0);
    assert!(film(&screen) == Pick::App(Tool::Stash) && screen.delay > Duration::from_secs(60), "{:?}", screen.delay);
}

#[test]
fn where_the_icon_was_pressed_is_written_down_once_it_closes() {
    let mut screen = popup();
    screen.app.close();
    let path = screen.folder.join("settings.json");
    // It was pressed there before, and here nobody knows where it is.
    screen.app.prefs.anchor = Some((7, 9));
    screen.app.keep_prefs();
    let before = fs::read(&path).unwrap();
    screen.open(false);
    assert!(screen.app.elsewhere && fs::read(&path).unwrap() == before, "the popup doesn't wait for that");
    screen.app.close();
    assert!(!screen.app.elsewhere && Prefs::load(&path).unwrap().anchor.is_none());
}

#[test]
fn every_app_has_a_film() {
    for (tool, film) in Tool::ALL.into_iter().map(|tool| (tool.name(), tool.film())).chain([(smooth::NAME, smooth::film())]) {
        let mut film = image_webp::WebPDecoder::new(std::io::Cursor::new(film)).unwrap();
        let (many, mut room) = (film.num_frames(), vec![0; 760 * 432 * 4]);
        assert!(film.dimensions() == (760, 432) && film.output_buffer_size() == Some(room.len()), "{tool:?}");
        let long: f64 = (0..many).map(|_| f64::from(film.read_frame(&mut room).unwrap()) / 1000.0).sum();
        assert!(many > 60 && (6.0..17.0).contains(&long) && room.chunks(4).all(|dot| dot[3] == 255), "{tool:?} {many} {long}");
    }
}

#[test]
fn another_stick_in_the_same_place_gets_nothing_by_itself() {
    let mut screen = kept(1.0, 2);
    let d = screen.pc.home.join("D");
    screen.open(false);
    screen.app.move_to(Place { kind: Spot::Drive('D'), path: d.clone() });
    screen.settle();
    assert!(d.join(backup::PLACE).join("DESKTOP/Stash").is_dir());
    fs::rename(&d, screen.pc.home.join("in a drawer")).unwrap();
    fs::create_dir_all(d.join("Someone's pictures")).unwrap();
    screen.app.frozen = Some(screen.pc.now + 3600);
    screen.app.copy_if_due();
    screen.settle();
    assert!(!d.join(backup::PLACE).exists() && screen.has("D: isn’t there"), "{:?}", screen.words());
    // Unless someone wants that.
    screen.app.copy_all(true);
    screen.settle();
    assert!(d.join(backup::PLACE).join("DESKTOP/Stash").is_dir() && screen.has("Your apps are safe"));
}

#[test]
fn google_drive_under_another_letter_is_still_the_place() {
    let mut screen = kept(1.0, 2);
    // Its drive was here the last time.
    screen.app.prefs.place = Some(Place { kind: Spot::Google, path: screen.pc.home.join("G/My Drive") });
    screen.window(Section::Backup, View::Copies(Tool::Stash));
    assert!(screen.has("2 copies"), "{:?}", screen.words());
    screen.app.prefs.place = Some(Place { kind: Spot::Google, path: screen.pc.home.join("G/My Drive") });
    screen.app.frozen = Some(screen.pc.now + 3600);
    screen.app.copy_if_due();
    screen.settle();
    assert_eq!(screen.app.prefs.place.as_ref().unwrap().path, screen.pc.google());
    assert!(screen.app.prefs.states[&Tool::Stash] == kit::prefs::State { sure: screen.pc.now + 3600, copies: 2, sent: kit::sent::Sent::Yes, ..Default::default() });
    // A place where nothing of this PC's is yet isn't taken without asking.
    fs::remove_dir_all(screen.pc.google().join(backup::PLACE)).unwrap();
    screen.app.prefs.place = Some(Place { kind: Spot::Google, path: screen.pc.home.join("G/My Drive") });
    screen.app.copy_all(true);
    screen.settle();
    assert!(!screen.pc.google().join(backup::PLACE).exists() && screen.app.prefs.place.as_ref().unwrap().path != screen.pc.google());
}

#[test]
fn a_place_thats_away_doesnt_mean_that_there_are_no_copies() {
    let mut screen = kept(1.0, 3);
    fs::rename(screen.pc.google(), screen.pc.home.join("gone")).unwrap();
    screen.window(Section::Backup, View::Copies(Tool::Stash));
    assert!(!screen.has("No copies yet") && !screen.has("Not copied yet") && screen.has("Google Drive isn’t there"), "{:?}", screen.words());
    fs::rename(screen.pc.home.join("gone"), screen.pc.google()).unwrap();
    screen.press("Look again");
    assert!(screen.has("3 copies"));
}

#[cfg(target_os = "linux")]
#[test]
fn a_reason_from_linux_is_said_in_a_few_words() {
    let screen = Screen::new(1.0);
    let why = |number: u32| screen.app.why(&Trouble::Failed(format!("Couldn’t save: what Linux says (os error {number})")));
    assert_eq!([why(13), why(2), why(17), why(5)], ["Windows doesn’t let Kit write there", "That folder is gone", "A file is in the way there", "That drive doesn’t work right"]);
}

#[cfg(windows)]
#[test]
fn a_reason_from_windows_is_said_in_a_few_words() {
    let screen = Screen::new(1.0);
    let why = |words: &str| screen.app.why(&Trouble::Failed(words.into()));
    assert_eq!(why("Couldn’t save: Access is denied. (os error 5)"), "Windows doesn’t let Kit write there");
    assert_eq!(why("Couldn’t save: The system cannot find the path specified. (os error 3)"), "That folder is gone");
    assert_eq!(why("Cannot create a file when that file already exists. (os error 183)"), "A file is in the way there");
    assert_eq!(why("Couldn’t save: Een heel lange zin van Windows zelf. (os error 1450)"), "Windows couldn’t write it (1450)");
    assert_eq!(why("Couldn’t save: it reads back differently"), "it reads back differently");
}

#[test]
fn nothing_is_copied_until_a_place_was_chosen() {
    let mut screen = Screen::new(1.0);
    screen.open(false);
    assert!(screen.has("Pick where copies go"));
    screen.app.copy_if_due();
    screen.settle();
    assert!(!screen.pc.google().join(backup::PLACE).exists());
    screen.press("Keep your apps safe");
    assert!(screen.has("Where should copies go?") && screen.has("809 GB free"));
    screen.press("D:");
    screen.press("Use D:");
    assert!(screen.has("Your apps are safe") && screen.has("D:, just now"), "{:?}", screen.words());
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
    assert!(screen.has("Keep your apps safe"), "it doesn't start over");
}

#[test]
fn kit_starts_with_windows_too_if_thats_what_was_picked() {
    for (wanted, place) in [(true, true), (false, true), (true, false)] {
        let mut screen = Screen::new(1.0);
        screen.pc.apps.lock().unwrap().remove(&Tool::Swap);
        (screen.app.prefs.started, screen.app.welcome, screen.app.along) = (false, true, false);
        screen.open(false);
        screen.settle();
        if !wanted { screen.press("Start with Windows") }
        screen.press("Get 1 app");
        screen.press(if place { "Use Google Drive" } else { "Not now" });
        assert_eq!(screen.app.along, wanted && place);
        if place { assert_eq!(screen.has("Kit doesn’t start with Windows yet"), !wanted, "{:?}", screen.words()) }
    }
    // With all of them there nobody was asked, so it's said.
    let mut screen = Screen::new(1.0);
    (screen.app.prefs.started, screen.app.welcome, screen.app.along) = (false, true, false);
    screen.open(false);
    screen.settle();
    screen.press("Use Google Drive");
    assert!(!screen.app.along && screen.has("Your apps are safe") && screen.has("Kit doesn’t start with Windows yet"));
    screen.app.prefs.often = Often::ByHand;
    screen.settle();
    assert!(!screen.has("Kit doesn’t start with Windows yet"));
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
    screen.hush();
    screen.press("Check for updates");
    assert!(screen.has("Everything is up to date"));
}

#[test]
fn what_came_of_checking_is_said_by_the_button_and_nowhere_else() {
    let mut screen = window(Section::Apps, View::All);
    for newer in screen.pc.newest.lock().unwrap().values_mut() { newer.version = "0.0.1".into() }
    let right = |screen: &Screen, words: &str| screen.texts.iter().filter(|(t, _)| t == words).map(|(_, at)| at.right()).collect::<Vec<_>>();
    let button = right(&screen, "Check for updates");
    screen.press("Check for updates");
    assert!(screen.app.updates().is_empty());
    assert!(screen.has("Everything is up to date") && !screen.has("Check for updates"), "{:?}", screen.words());
    // Once, and where the button was.
    let said = right(&screen, "Everything is up to date");
    assert!(said.len() == 1 && (said[0] - button[0]).abs() < 1.5, "{said:?} {button:?}");
    // It's no button while it says so.
    let at = screen.place("Everything is up to date");
    screen.click(at);
    assert!(!screen.app.checking && screen.has("Everything is up to date"));
    screen.hush();
    assert!(screen.has("Check for updates") && !screen.has("Everything is up to date") && right(&screen, "Check for updates") == button);
    assert!(screen.delay > Duration::from_secs(60), "and then nothing moves");
}

#[test]
fn checking_asks_about_kit_too_and_shows_a_new_one_in_the_list() {
    use renew::Stage;
    let mut screen = window(Section::Apps, View::All);
    for newer in screen.pc.newest.lock().unwrap().values_mut() { newer.version = "0.0.1".into() }
    let inside = |screen: &Screen| screen.texts.iter().all(|(_, at)| at.bottom() < WINDOW.y - 20.0 || at.right() < window::SIDE);
    // It's only asked about when someone presses.
    screen.app.updates.pretend_next(Ok(Some("9.8.7")));
    screen.app.check(false);
    screen.settle();
    assert!(!screen.app.own_newer() && !screen.has(apps_page::OWN), "{:?}", screen.words());
    screen.press("Check for updates");
    assert!(screen.has(apps_page::OWN) && screen.has(kit::VERSION) && screen.has("Update") && screen.has("Update all") && screen.has("1"), "{:?}", screen.words());
    assert!(!screen.has("Everything is up to date") && !screen.app.updates.on() && inside(&screen), "{:?}", screen.words());
    // Its row leads to what's new in it, its button gets it.
    screen.press(apps_page::OWN);
    assert_eq!(screen.app.panel.as_ref().unwrap().section, Section::About);
    screen.press("Apps");
    screen.press("Update");
    assert_eq!(screen.app.updates.stage(), Stage::Getting(0));
    assert!(!screen.has("Update") && !screen.has("Update all"), "{:?}", screen.words());
    found(&screen, Stage::Trouble("No internet".into()));
    screen.settle();
    screen.press("Again");
    assert_eq!(screen.app.updates.stage(), Stage::Getting(0));
}

#[test]
fn update_all_takes_kit_along() {
    let mut screen = window(Section::Apps, View::All);
    screen.app.updates.pretend_next(Ok(Some("9.8.7")));
    screen.press("Check for updates");
    assert!(screen.has("3"), "{:?}", screen.words());
    screen.press("Update all");
    assert!(done(&screen).contains(&"get Snap".to_owned()) && screen.app.updates.stage() == renew::Stage::Getting(0));
}

#[test]
fn a_kit_that_couldnt_be_checked_isnt_up_to_date() {
    let mut screen = window(Section::Apps, View::All);
    for newer in screen.pc.newest.lock().unwrap().values_mut() { newer.version = "0.0.1".into() }
    screen.app.updates.pretend_next(Err("No internet"));
    screen.press("Check for updates");
    assert!(screen.has("Kit couldn’t be checked") && !screen.has("Everything is up to date"), "{:?}", screen.words());
    screen.hush();
    // Later leaves it in the list, but the button looks again.
    screen.app.updates.pretend_next(Ok(Some("9.8.7")));
    screen.press("Check for updates");
    screen.app.updates.not_now();
    screen.settle();
    assert!(screen.has(apps_page::OWN) && screen.has("Check for updates") && !screen.has("Update all"), "{:?}", screen.words());
}

#[test]
fn update_all_isnt_pressed_by_a_second_click_on_checking() {
    let mut screen = window(Section::Apps, View::All);
    let at = screen.place("Check for updates");
    screen.point(at);
    let press = |screen: &mut Screen| for pressed in [true, false] {
        screen.frame(vec![E::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() }]);
    };
    press(&mut screen);
    while screen.app.checking { screen.frame(Vec::new()); }
    press(&mut screen);
    screen.settle();
    assert!(done(&screen).is_empty() && screen.has("Update all"), "{:?}", done(&screen));
}

#[test]
fn what_couldnt_be_checked_is_said_and_not_forgotten() {
    let mut screen = window(Section::Apps, View::All);
    screen.press("Check for updates");
    let checked = screen.app.prefs.checked;
    screen.app.frozen = Some(screen.pc.now + 100);
    *screen.pc.silent.lock().unwrap() = vec![Tool::Charge, Tool::Mixer];
    screen.app.check(true);
    screen.settle();
    assert!(screen.has("2 apps couldn’t be checked") && !screen.has("Update all"), "{:?}", screen.words());
    screen.hush();
    assert!(screen.has("Update all"));
    assert_eq!((screen.app.updates(), screen.app.prefs.checked), (vec![Tool::Charge, Tool::Snap], checked));
}

#[test]
fn a_new_version_that_was_taken_back_isnt_offered_for_ever() {
    let mut screen = window(Section::Apps, View::All);
    screen.press("Check for updates");
    let _ = screen.pc.newest.lock().unwrap().remove(&Tool::Charge);
    screen.app.fetch(Tool::Charge, None);
    screen.settle();
    assert_eq!(screen.app.updates(), [Tool::Snap]);
}

/// Closed, with new versions of Charge and Snap out, and wanted by themselves.
fn by_itself() -> Screen {
    let mut screen = kept(1.0, 2);
    screen.app.prefs.renew = true;
    screen
}

#[test]
fn new_versions_come_by_themselves_only_if_wanted() {
    for (check, renew) in [(true, false), (false, true), (true, true)] {
        let mut screen = by_itself();
        (screen.app.prefs.check, screen.app.prefs.renew) = (check, renew);
        screen.app.check(false);
        screen.settle();
        let got = done(&screen).iter().filter(|what| what.starts_with("get ")).count();
        assert_eq!(got, if renew { 2 } else { 0 }, "{:?}", done(&screen));
        assert!(screen.app.toast.is_none(), "nobody asked, so nothing is said");
    }
}

#[test]
fn kit_itself_comes_last() {
    let mut screen = by_itself();
    found(&screen, renew::Stage::Found);
    screen.open(false);
    screen.app.check(false);
    screen.settle();
    assert!(done(&screen).is_empty() && screen.app.updates.stage() == renew::Stage::Found, "not while someone's looking");
    screen.app.close();
    // One that's open the whole time doesn't hold it up.
    *screen.pc.used.lock().unwrap() = vec![Tool::Snap];
    let since = Instant::now();
    screen.app.renew();
    while screen.app.updates.stage() == renew::Stage::Found {
        screen.wait(0.1);
        assert!(since.elapsed() < Duration::from_secs(20));
    }
    assert!(done(&screen).contains(&"get Charge".into()) && screen.app.getting.is_empty(), "{:?}", done(&screen));
    assert_eq!(screen.app.updates.stage(), renew::Stage::Getting(0));
}

#[test]
fn what_was_switched_on_only_for_that_goes_off_with_it() {
    for before in [false, true] {
        let mut screen = window(Section::Settings, View::All);
        if before { screen.app.updates.turn(true) }
        screen.press("Automatic updates");
        assert!(screen.app.updates.on() && screen.app.prefs.renew);
        screen.press("Automatic updates");
        assert_eq!((screen.app.updates.on(), screen.app.prefs.looks()), (before, false));
        // Not looking also means that nothing comes.
        screen.press("Automatic updates");
        screen.press("Look for new ones every day");
        assert_eq!((screen.app.updates.on(), screen.app.prefs.looks()), (before, false));
        screen.press("Look for new ones every day");
        assert!(screen.app.prefs.check && !screen.app.prefs.renew);
    }
}

#[test]
fn an_app_in_use_gets_its_new_version_later() {
    let mut screen = by_itself();
    *screen.pc.used.lock().unwrap() = vec![Tool::Snap];
    screen.app.check(false);
    screen.settle();
    assert_eq!(screen.app.updates(), [Tool::Snap]);
    screen.app.renew();
    screen.settle();
    assert_eq!(screen.app.updates(), [Tool::Snap]);
    screen.pc.used.lock().unwrap().clear();
    screen.app.renew();
    screen.settle();
    assert!(screen.app.updates().is_empty() && screen.app.unasked.is_empty());
    // The list shows which are new until it was seen.
    assert_eq!(screen.app.prefs.fresh, [Tool::Charge, Tool::Snap]);
    screen.window(Section::Apps, View::All);
    screen.app.close();
    assert!(screen.app.prefs.fresh.is_empty());
}

#[test]
fn an_app_thats_opened_meanwhile_goes_on() {
    let mut screen = by_itself();
    *screen.pc.opens.lock().unwrap() = vec![Tool::Snap];
    screen.app.check(false);
    screen.settle();
    assert_eq!(screen.app.updates(), [Tool::Snap]);
    assert!(screen.app.toast.is_none() && screen.app.getting.is_empty());
    // It isn't given up. And whoever presses Update means it.
    screen.pc.opens.lock().unwrap().clear();
    screen.app.renew();
    screen.settle();
    assert!(screen.app.updates().is_empty());
    let mut screen = popup();
    *screen.pc.opens.lock().unwrap() = Tool::ALL.into();
    screen.app.check(false);
    screen.settle();
    screen.press("Update");
    assert!(done(&screen).iter().any(|what| what.starts_with("get ")), "{:?}", done(&screen));
}

#[test]
fn the_menu_takes_the_place_of_the_window() {
    let mut screen = window(Section::Settings, View::All);
    screen.open(true);
    assert!(screen.app.panel.is_none());
    assert_eq!(screen.words(), ["Settings", "Quit"]);
}

#[test]
fn nothing_comes_by_itself_while_kit_is_open_or_if_an_app_stays() {
    let mut screen = by_itself();
    screen.app.prefs.stays = vec![Tool::Charge];
    screen.open(false);
    screen.app.check(false);
    screen.settle();
    assert!(done(&screen).is_empty(), "{:?}", done(&screen));
    screen.app.open_window(Section::Apps, View::All);
    screen.app.renew();
    screen.settle();
    assert!(done(&screen).is_empty(), "{:?}", done(&screen));
    screen.app.put_away();
    screen.app.panel = None;
    screen.app.renew();
    screen.settle();
    assert_eq!(done(&screen).iter().filter(|what| what.starts_with("get ")).collect::<Vec<_>>(), ["get Snap"]);
}

#[test]
fn what_didnt_work_by_itself_isnt_tried_over_and_over() {
    let mut screen = by_itself();
    *screen.pc.unsigned.lock().unwrap() = vec![Tool::Charge, Tool::Snap];
    screen.app.check(false);
    screen.settle();
    assert!(screen.app.toast.is_none() && screen.app.updates().len() == 2);
    screen.pc.unsigned.lock().unwrap().clear();
    screen.app.renew();
    screen.settle();
    assert!(done(&screen).is_empty(), "{:?}", done(&screen));
    // An even newer one is.
    screen.app.prefs.newest.get_mut(&Tool::Snap).unwrap().version = "0.4.1".into();
    screen.app.renew();
    screen.settle();
    assert!(done(&screen).contains(&"get Snap".into()));
}

#[test]
fn a_new_version_is_still_known_after_a_restart() {
    let mut screen = popup();
    screen.app.check(false);
    screen.settle();
    let window = Window::of(&eframe::CreationContext::_new_kittest(screen.ctx.clone()));
    let mut again = App::with(screen.ctx.clone(), window, screen.app.folder.clone(), screen.pc.clone(), mpsc::channel().1);
    again.looked(screen.pc.look(&HashMap::new()));
    assert_eq!(again.updates(), [Tool::Charge, Tool::Snap]);
    // And nothing's offered that was got since.
    screen.app.fetch_all();
    screen.settle();
    assert!(Prefs::load(&screen.app.folder.join("settings.json")).unwrap().newest.is_empty());
}

#[test]
fn a_failure_isnt_covered_by_the_next_one_that_works() {
    let mut screen = window(Section::Apps, View::All);
    for tool in [Tool::Charge, Tool::Snap] { screen.app.getting.insert(tool, Default::default()); }
    screen.app.tell.send(News::Got(Tool::Charge, Err("It didn’t start".into()))).unwrap();
    screen.app.tell.send(News::Got(Tool::Snap, Ok(PathBuf::new()))).unwrap();
    screen.settle();
    assert!(screen.has("Charge: It didn’t start"), "{:?}", screen.words());
}

#[test]
fn a_failure_is_said_also_if_the_window_was_closed_meanwhile() {
    let mut screen = window(Section::Backup, View::Copies(Tool::Swap));
    screen.pc.stubborn.store(true, Relaxed);
    let copy = screen.app.keeping.copies.as_ref().unwrap().1[0].clone();
    screen.app.go_back(Tool::Swap, copy);
    screen.app.close();
    while screen.app.busy.load(Relaxed) > 0 { std::thread::sleep(Duration::from_millis(1)); }
    screen.app.take_events();
    screen.open(false);
    assert!(screen.has("Close Swap first"), "{:?}", screen.words());
    // Once is enough.
    screen.app.close();
    screen.open(false);
    assert!(!screen.has("Close Swap first"));
}

#[test]
fn an_app_can_be_left_as_it_is() {
    let mut screen = window(Section::Apps, View::One(Tool::Charge));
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
    screen.window(Section::Apps, View::One(Tool::Charge));
    screen.press("Offer new versions");
    assert!(screen.app.prefs.stays.is_empty());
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
    assert!(screen.has("Version 0.2.2") && screen.has("3 copies") && screen.has("20 minutes ago"));
    screen.press("Start with Windows");
    assert!(!screen.pc.apps.lock().unwrap()[&Tool::Scenes].along);
    screen.press("Back up");
    assert_eq!(screen.app.prefs.left_out, [Tool::Scenes]);
    screen.press("Back up");
    screen.press("Remove");
    assert!(screen.has("Remove Scenes?") && screen.has("What you saved in it stays"));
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
fn an_app_that_cant_be_removed_is_as_it_was() {
    let mut screen = window(Section::Apps, View::One(Tool::Scenes));
    screen.pc.fixed.store(true, Relaxed);
    screen.press("Remove");
    screen.press("Remove");
    assert!(screen.has("Windows wouldn’t move that") && screen.pc.apps.lock().unwrap()[&Tool::Scenes].along);
    assert_eq!(done(&screen), ["stop Scenes", "start Scenes"]);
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

/// Quitting ends the whole program, so this one runs in a program of its own.
#[test]
fn quitting_waits_until_an_app_is_back() {
    const INSIDE: &str = "KIT_TEST_OF_QUITTING";
    if std::env::var_os(INSIDE).is_some() {
        let mut screen = window(Section::Backup, View::Copies(Tool::Mixer));
        screen.pc.slow.store(true, Relaxed);
        let old = screen.app.keeping.copies.as_ref().unwrap().1[2].clone();
        screen.app.go_back(Tool::Mixer, old);
        // By now it has asked the app to stop.
        std::thread::sleep(Duration::from_millis(200));
        screen.app.quit();
        std::thread::sleep(Duration::from_secs(20));
        panic!("it never stopped");
    }
    let folder = std::env::temp_dir().join(format!("kit-quitting-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let mut inside = std::process::Command::new(std::env::current_exe().unwrap());
    for name in ["TMPDIR", "TMP", "TEMP"] { inside.env(name, &folder); }
    assert!(inside.env(INSIDE, "1").args(["--exact", "app::tests::quitting_waits_until_an_app_is_back"]).output().unwrap().status.success());
    let pc = fs::read_dir(&folder).unwrap().flatten().find(|entry| entry.file_name().to_string_lossy().starts_with("kit-made-up")).unwrap().path();
    let now = fs::read_to_string(pc.join("Roaming/Mixer/mixer.json")).unwrap();
    let _ = fs::remove_dir_all(&folder);
    assert!(now.ends_with("\"up\":1}"), "it was left halfway");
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
fn an_app_thats_running_unknown_to_kit_is_stopped_too() {
    let mut screen = kept(1.0, 3);
    screen.pc.apps.lock().unwrap().remove(&Tool::Stash);
    screen.window(Section::Backup, View::Copies(Tool::Stash));
    screen.pc.stubborn.store(true, Relaxed);
    screen.pc.change(Tool::Stash, 9);
    let now = file(&screen, Tool::Stash, "vault.dat");
    screen.press("Go back");
    screen.press("Go back");
    assert!(screen.has("Close Stash first") && file(&screen, Tool::Stash, "vault.dat") == now, "{:?}", screen.words());
    screen.pc.stubborn.store(false, Relaxed);
    screen.press("Go back");
    screen.press("Go back");
    assert!(screen.has("It’s back") && file(&screen, Tool::Stash, "vault.dat") != now);
    assert_eq!(done(&screen), ["stop Stash", "start Stash"]);
}

#[test]
fn one_thing_at_a_time_is_done_to_an_app() {
    let mut screen = window(Section::Backup, View::Copies(Tool::Stash));
    let old = screen.app.keeping.copies.as_ref().unwrap().1[1].clone();
    // It's being updated.
    screen.app.getting.insert(Tool::Stash, Default::default());
    screen.press("Go back");
    screen.app.go_back(Tool::Stash, old.clone());
    screen.app.remove(Tool::Stash);
    screen.settle();
    assert!(done(&screen).is_empty(), "{:?}", done(&screen));
    screen.app.getting.clear();
    // It's going back.
    screen.pc.slow.store(true, Relaxed);
    screen.app.go_back(Tool::Stash, old.clone());
    screen.app.fetch(Tool::Stash, None);
    screen.app.remove(Tool::Stash);
    screen.app.start(Tool::Stash);
    assert!(screen.app.panel.is_some());
    screen.settle();
    assert_eq!(done(&screen), ["stop Stash", "start Stash"]);
    // It's being removed.
    screen.app.remove(Tool::Stash);
    screen.app.fetch(Tool::Stash, None);
    screen.app.go_back(Tool::Stash, old);
    screen.settle();
    assert_eq!(done(&screen)[2..], ["stop Stash", "recycle Stash"]);
}

#[test]
fn every_copy_can_be_reached_with_the_keyboard() {
    let mut screen = kept(1.0, 20);
    screen.window(Section::Backup, View::Copies(Tool::Mixer));
    let last = Id::unique(("copy", &screen.app.keeping.copies.as_ref().unwrap().1[19].path));
    let there = |screen: &Screen| screen.ctx.memory(|m| m.has_focus(last));
    for _ in 0..40 { if !there(&screen) { screen.key(Key::Tab) } }
    assert!(there(&screen));
    screen.key(Key::Enter);
    assert_eq!(screen.app.keeping.chosen, 19);
    let place = screen.ctx.read_response(last).unwrap().rect;
    assert!(place.bottom() <= WINDOW.y - 24.0, "it's in view: {place:?}");
    // Nor is anything pressed on the page with the settings that can't be seen.
    screen.window(Section::Settings, View::All);
    screen.app.panel.as_mut().unwrap().scroll = 0.0;
    screen.settle();
    for _ in 0..40 {
        screen.key(Key::Tab);
        let Some(on) = screen.ctx.memory(|m| m.focused()).and_then(|id| screen.ctx.read_response(id)) else { continue };
        assert!(on.rect.top() >= 0.0 && on.rect.bottom() <= WINDOW.y, "{:?}", on.rect);
    }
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
    until_told(&mut screen);
    fs::rename(screen.pc.home.join("gone"), screen.pc.google()).unwrap();
    screen.pc.change(Tool::Charge, 4);
    screen.app.copy_if_due();
    screen.settle();
    assert!(!screen.app.prefs.told && screen.has("Your apps are safe"));
}

#[test]
fn a_clock_that_was_ahead_for_a_moment_stops_no_copies() {
    let mut screen = popup();
    let now = screen.pc.now;
    screen.app.frozen = Some(now + 365 * DAY);
    screen.app.copy_if_due();
    screen.settle();
    // It's right again.
    screen.app.frozen = Some(now + 3600);
    screen.settle();
    assert!(!screen.has("Your apps are safe"), "nobody knows that by now");
    screen.app.copy_if_due();
    screen.settle();
    assert_eq!(screen.app.prefs.states[&Tool::Mixer].sure, now + 3600, "{:?}", screen.words());
    screen.app.prefs.check = true;
    screen.app.prefs.checked = now + 365 * DAY;
    screen.tell.send(Event::Due).unwrap();
    screen.settle();
    assert_eq!(screen.app.prefs.checked, now + 3600);
}

#[test]
fn an_app_that_comes_later_is_copied_without_opening_the_popup() {
    let mut screen = kept(1.0, 2);
    let snap = screen.pc.apps.lock().unwrap().remove(&Tool::Snap).unwrap();
    screen.app.prefs.states.remove(&Tool::Snap);
    screen.app.copy_if_due();
    screen.pc.apps.lock().unwrap().insert(Tool::Snap, snap);
    screen.app.frozen = Some(screen.pc.now + 3600);
    screen.app.copy_if_due();
    screen.settle();
    assert!(screen.app.prefs.states.contains_key(&Tool::Snap) && screen.app.prefs.seen.contains_key(&Tool::Snap));
}

#[test]
fn a_new_app_is_no_reason_to_say_that_copying_stopped() {
    let mut screen = kept(1.0, 2);
    screen.app.prefs.states.remove(&Tool::Snap);
    screen.window(Section::Apps, View::One(Tool::Charge));
    screen.press("Back up");
    screen.press("Back up");
    assert!(!screen.app.prefs.told);
    // Nor is a new place that isn't there for a moment. After some days it is.
    screen.app.prefs.states.clear();
    fs::rename(screen.pc.google(), screen.pc.home.join("gone")).unwrap();
    for gone in [3600, 2 * DAY] {
        screen.app.frozen = Some(screen.pc.now + gone);
        for _ in 0..5 {
            screen.app.copy_if_due();
            screen.settle();
        }
        assert!(!screen.app.prefs.told, "{gone}");
    }
    screen.app.frozen = Some(screen.pc.now + 4 * DAY);
    screen.app.copy_if_due();
    screen.settle();
    assert!(screen.app.prefs.told);
}

/// Tries for about half an hour, as something that's only starting along with Windows takes a while.
fn until_told(screen: &mut Screen) {
    let mut minutes = 0;
    loop {
        screen.app.copy_if_due();
        screen.settle();
        if screen.app.prefs.told { break }
        let next = screen.app.next_look() / 60_000;
        assert!((2..60).contains(&next) && minutes < 60, "{next} {minutes}");
        minutes += next;
        screen.app.frozen = screen.app.frozen.map(|now| now + u64::from(next) * 60);
    }
    assert!((25..40).contains(&minutes), "{minutes}");
}

/// Such as when a game filled the screen until the PC was switched off.
#[test]
fn a_warning_that_nobody_saw_is_said_again() {
    let mut screen = kept(1.0, 2);
    screen.app.frozen = Some(screen.pc.now + 5 * DAY);
    for tool in Tool::ALL { fs::write(screen.pc.keeps(tool).join("extra"), "new").unwrap() }
    let own = backup::own(&screen.pc.google(), "DESKTOP", &*screen.pc, true).unwrap();
    fs::rename(home_of(&own, Tool::Charge), screen.pc.home.join("away")).unwrap();
    fs::write(home_of(&own, Tool::Charge), "in the way").unwrap();
    let look = |screen: &mut Screen| {
        screen.app.copy_if_due();
        screen.settle();
        card::THERE.take().map(|said| said.why)
    };
    card::HIDDEN.set(true);
    assert_eq!(look(&mut screen).as_deref(), Some("Charge needs a look"));
    assert_eq!(look(&mut screen), None, "it still waits");
    assert!(!screen.app.prefs.told);
    // The next start.
    screen.app.keeping.said = false;
    card::HIDDEN.set(false);
    assert_eq!(look(&mut screen).as_deref(), Some("Charge needs a look"));
    assert!(screen.app.prefs.told);
    screen.app.keeping.said = false;
    assert_eq!(look(&mut screen), None, "once is enough");
}

#[test]
fn a_place_that_never_answers_is_said() {
    let mut screen = popup();
    screen.app.frozen = Some(screen.pc.now + 5 * DAY);
    // Google's drive holds on to it: nothing comes back.
    screen.app.keeping.copying = Some(Tool::Mixer);
    let look = |screen: &mut Screen| {
        screen.tell.send(Event::Due).unwrap();
        screen.settle();
    };
    look(&mut screen);
    assert!(screen.has("Copying Mixer") && !screen.app.prefs.told, "the PC may only have been asleep");
    look(&mut screen);
    assert!(screen.has("Google Drive doesn’t answer") && screen.has("Last copied 5 days ago") && screen.app.prefs.told, "{:?}", screen.words());
    assert_eq!(card::THERE.with_borrow(|said| said.as_ref().map(card::Said::all)).as_deref(), Some("Copying has stopped. Google Drive doesn’t answer."));
    assert_eq!(screen.app.next_look(), HOUR);
    // One that goes on after all is fine again.
    screen.app.copied_all(false);
    look(&mut screen);
    assert!(screen.has("Your apps are safe") && !screen.app.prefs.told, "{:?}", screen.words());
    assert!(card::THERE.with_borrow(Option::is_none), "it isn't so any more");
}

#[test]
fn a_place_that_comes_a_little_later_is_tried_again_soon() {
    let mut screen = popup();
    // The PC was off for some days, and Google's program is still starting.
    fs::rename(screen.pc.google(), screen.pc.home.join("gone")).unwrap();
    screen.app.frozen = Some(screen.pc.now + 5 * DAY);
    screen.app.copy_if_due();
    screen.settle();
    assert!(screen.has("Google Drive isn’t there") && !screen.app.prefs.told, "nobody has to be told of that yet");
    assert_eq!(screen.app.next_look(), 120_000);
    fs::rename(screen.pc.home.join("gone"), screen.pc.google()).unwrap();
    screen.app.frozen = Some(screen.pc.now + 5 * DAY + 120);
    screen.app.copy_if_due();
    screen.settle();
    assert!(screen.has("Your apps are safe") && !screen.app.prefs.told);
    assert_eq!(screen.app.next_look(), 50 * 60_000);
    // One that never comes is tried less and less.
    fs::rename(screen.pc.google(), screen.pc.home.join("gone")).unwrap();
    let waits: Vec<u32> = (1..8).map(|n| {
        screen.app.frozen = Some(screen.pc.now + 5 * DAY + n * 3600);
        screen.app.copy_if_due();
        screen.settle();
        screen.app.next_look() / 60_000
    }).collect();
    assert_eq!(waits, [2, 4, 8, 16, 32, 60, 60]);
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
fn it_wakes_up_when_the_next_copy_is_due() {
    let mut screen = kept(1.0, 2);
    const SOON: u32 = 90_000;
    // Right after a start nobody knows yet which apps are there.
    assert_eq!(screen.app.next_look(), SOON);
    screen.open(false);
    let after = |screen: &mut Screen, minutes: u64| { screen.app.frozen = Some(screen.pc.now - 1200 + minutes * 60); screen.app.next_look() };
    // The last copies were made at minute 0.
    assert_eq!(after(&mut screen, 37), 13 * 60_000);
    assert_eq!(after(&mut screen, 120), SOON);
    assert_eq!(after(&mut screen, 0), 50 * 60_000);
    // One that doesn't work isn't tried all the time.
    for state in screen.app.prefs.states.values_mut() { state.trouble = Some(Trouble::Away) }
    assert_eq!(after(&mut screen, 120), HOUR);
    screen.app.prefs.place = None;
    screen.app.prefs.check = true;
    screen.app.prefs.checked = screen.pc.now - DAY + 1800;
    assert_eq!(after(&mut screen, 20), 30 * 60_000);
    // While it's looking there's nothing to wake up for soon.
    screen.app.prefs.checked = 0;
    screen.app.checking = true;
    assert_eq!(after(&mut screen, 20), HOUR);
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
    screen.press("Automatic updates");
    screen.press("Soft");
    let kept = Prefs::load(&screen.app.folder.join("settings.json")).unwrap();
    assert!(kept.often == Often::Daily && kept.days == 365 && kept.renew && !kept.check && kept.sounds == 35);
    assert_eq!(kept, screen.app.prefs);
    screen.press("Animations");
    assert!(screen.app.prefs.still);
    screen.press("Reset settings");
    screen.press("Cancel");
    assert!(screen.app.prefs.still);
    screen.press("Reset settings");
    screen.press("Reset");
    assert!(!screen.app.prefs.still && screen.app.prefs.place.is_some() && screen.app.prefs.often == Often::Hourly && !screen.app.prefs.check);
}

#[test]
fn settings_that_cant_be_read_just_now_are_not_written_over() {
    let screen = kept(1.0, 1);
    let path = screen.app.folder.join("settings.json");
    let real = Prefs { stays: vec![Tool::Stash], ..screen.app.prefs.clone() };
    // Something that's there and can't be read as a file.
    fs::create_dir_all(&path).unwrap();
    let window = Window::of(&eframe::CreationContext::_new_kittest(screen.ctx.clone()));
    let (tell, events) = mpsc::channel();
    let mut app = App::with(screen.ctx.clone(), window, screen.app.folder.clone(), screen.pc.clone(), events);
    app.frozen = Some(screen.pc.now);
    assert!(app.is_watching(), "it's tried again");
    fs::remove_dir(&path).unwrap();
    real.save(&path).unwrap();
    // It notes where the apps are.
    app.looked(screen.pc.look(&HashMap::new()));
    assert!(Prefs::load(&path).unwrap().stays == [Tool::Stash] && app.prefs.stays == [Tool::Stash] && app.prefs.place == real.place);
    app.looked(screen.pc.look(&HashMap::new()));
    assert_eq!(Prefs::load(&path).unwrap().seen.len(), 8);
    // The same without anything to write.
    (app.unread, app.prefs) = (true, Prefs::default());
    tell.send(Event::Due).unwrap();
    app.take_events();
    assert!(app.prefs.place == real.place && !app.unread);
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
    for (section, view) in [(Section::Apps, View::All), (Section::Backup, View::All), (Section::Settings, View::All), (Section::Apps, View::One(Tool::Scenes)), (Section::Backup, View::Copies(Tool::Scenes)), (Section::Backup, View::Where), (Section::Apps, View::Welcome), (Section::Apps, View::Smooth)] {
        let screen = window(section, view);
        for (words, rect) in &screen.texts { assert!(rect.right() <= WINDOW.x - 8.0 && rect.left() >= 8.0, "{words} {rect:?}") }
    }
}

#[test]
fn the_window_is_smaller_where_theres_less_room() {
    let mut screen = kept(2.0, 1);
    // What a bar leaves of 1080 at 200%.
    screen.app.room = Some((1920, 984));
    screen.window(Section::Apps, View::All);
    let size = |screen: &Screen| (WINDOW * screen.ctx.pixels_per_point()).round();
    assert_eq!(size(&screen).y, 984.0);
    screen.app.close();
    screen.open(false);
    assert_eq!(screen.ctx.pixels_per_point(), 2.0, "the popup fits as it is");
    screen.app.close();
    screen.app.room = Some((3840, 2000));
    screen.window(Section::Apps, View::All);
    assert_eq!(size(&screen), WINDOW * 2.0);
}

#[test]
fn what_tidy_keeps_is_only_read() {
    let mut screen = kept(1.0, 1);
    let folder = screen.pc.keeps(Tool::Tidy);
    fs::write(folder.join("backup.json"), r#"{"items":[{},{},{},{},{}]}"#).unwrap();
    fs::write(folder.join("settings.json"), r#"{"copy_to":"D"}"#).unwrap();
    screen.window(Section::Backup, View::All);
    assert!(screen.has("5 things from Tidy, on D:"));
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

/// A new version of Kit itself, as if it had been found.
pub fn found(s: &Screen, stage: renew::Stage) { s.app.updates.pretend("9.8.7", &["Copies go twice as fast", "More places to pick from"], stage) }

#[test]
fn a_new_version_of_kit_is_told_about_on_the_corner() {
    use renew::Stage;
    let mut s = popup();
    let (words, size) = (s.words().len(), s.size());
    found(&s, Stage::Found);
    s.wait(0.5);
    // Only the badge: the popup keeps its size and its words.
    assert_eq!((s.words().len(), s.size()), (words, size));
    // The half of it that's outside the popup counts as well, and doesn't close it.
    let corner = |s: &Screen| Rect::from_min_size(Pos2::ZERO, s.size()).shrink(ROOM).right_top() + vec2(2.0, -2.0);
    s.click(corner(&s));
    assert_eq!(s.words(), ["Kit 9.8.7", "Copies go twice as fast", "More places to pick from", "Later", "Update"]);
    // Escape goes back to the popup first.
    s.key(Key::Escape);
    assert!(s.app.page == Page::Main && s.app.open);
    s.click(corner(&s));
    s.press("Later");
    assert_eq!((s.app.updates.stage(), s.app.page, s.size()), (Stage::Quiet, Page::Main, size));
    assert!(!s.app.updates.dot());
    // It's still in the menu.
    s.open(true);
    assert_eq!(s.words()[0], "Update to 9.8.7");
    s.press("Update to 9.8.7");
    assert_eq!((s.app.updates.stage(), s.app.page), (Stage::Getting(0), Page::News));
    for stage in [Stage::Getting(62), Stage::Ready, Stage::Starting, Stage::Trouble("It didn’t start. The old one is back".into()), Stage::Done] {
        found(&s, stage.clone());
        s.wait(0.5);
        let sheet = Rect::from_min_size(Pos2::ZERO, s.size()).shrink(ROOM + 7.0);
        assert!(s.texts.iter().all(|(_, rect)| sheet.contains_rect(*rect)), "{stage:?} sticks out");
    }
    s.press("OK");
    assert_eq!((s.app.page, s.size()), (Page::Main, size));
}

/// Every time it opens until there's an answer, and never after.
#[test]
fn it_asks_once_how_someone_wants_new_versions() {
    const ASKS: &str = "Keep your apps up to date?";
    for (answer, on, auto) in [("Automatically", true, true), ("Just tell me", true, false), ("No", false, false)] {
        let mut s = kept(1.0, 3);
        s.open(false);
        let (small, page) = (s.size(), s.app.page);
        assert!(!s.words().contains(&ASKS));
        s.app.updates.pretend_new();
        for _ in 0..2 {
            s.app.close();
            s.open(false);
            assert_eq!(s.size() - small, vec2(0.0, 114.0));
            assert!(s.words().contains(&ASKS) && s.app.page == page);
            assert!(!s.app.updates.on() && !s.folder.join("updates.json").exists(), "nothing goes online before that");
        }
        // Beside its buttons nothing happens, and the popup stays.
        s.press(ASKS);
        assert!(s.app.updates.asks() && s.words().contains(&ASKS) && s.app.page == page);
        s.press(answer);
        s.wait(0.5);
        assert_eq!((s.app.updates.on(), s.app.updates.auto()), (on, false));
        assert!(!s.words().contains(&ASKS) && s.app.page == page);
        s.app.close();
        s.open(false);
        assert!(!s.words().contains(&ASKS) && s.app.extra() == 0.0);
        assert_eq!((s.app.prefs.looks(), s.app.prefs.renew), (on, auto));
    }
}

/// On Linux each app sees to itself, so what's said to Kit is only about Kit.
#[test]
fn where_kit_cant_get_the_others_it_only_keeps_itself_up_to_date() {
    for (answer, on, auto) in [("Automatically", true, true), ("Just tell me", true, false), ("No", false, false)] {
        let mut s = kept(1.0, 3);
        s.pc.gets_nothing.store(true, Relaxed);
        s.app.updates.pretend_new();
        s.open(false);
        assert!(s.words().contains(&"Keep Kit up to date?"), "{:?}", s.words());
        s.press(answer);
        s.wait(0.5);
        assert_eq!((s.app.updates.on(), s.app.updates.auto(), s.app.updates.asks()), (on, auto, false));
        assert!(!s.app.prefs.renew && !s.app.prefs.looks());
        let said = std::fs::read_to_string(s.folder.join("updates.json")).unwrap();
        assert!(said.contains("\"for_all\": null"), "the others still ask for themselves: {said}");
        // Both switches are on About then.
        s.window(Section::About, View::All);
        s.press("Update automatically");
        assert_eq!(s.app.updates.auto(), !auto);
    }
}

#[test]
fn looking_for_a_new_kit_is_off_until_its_switched_on() {
    let mut s = window(Section::About, View::All);
    let said = s.folder.join("updates.json");
    assert!(!s.app.updates.on() && !said.exists());
    s.press("Tell me about new versions");
    assert!(s.app.updates.on() && said.exists());
    found(&s, renew::Stage::Found);
    s.settle();
    assert!(s.has("Copies go twice as fast"), "{:?}", s.words());
    // Putting everything back switches it off too.
    s.app.open_window(Section::Settings, View::All);
    s.settle();
    s.app.panel.as_mut().unwrap().scroll = 9999.0;
    s.settle();
    s.press("Reset settings");
    s.press("Reset");
    assert!(!s.app.updates.on());
}

/// Not in the middle of getting, removing or copying.
#[test]
fn a_new_kit_waits_until_its_done() {
    let mut s = popup();
    assert!(s.app.is_free());
    s.app.getting.insert(Tool::Snap, Default::default());
    assert!(!s.app.is_free());
    s.app.getting.clear();
    s.app.removing.insert(Tool::Snap);
    assert!(!s.app.is_free());
    s.app.removing.clear();
    s.app.keeping.copying = Some(Tool::Clips);
    assert!(!s.app.is_free());
    s.app.keeping.copying = None;
    s.app.keeping.going_back = Some(Tool::Clips);
    assert!(!s.app.is_free());
    s.app.keeping.going_back = None;
    s.app.busy.fetch_add(1, Relaxed);
    assert!(!s.app.is_free());
}

fn smooth_there() -> Screen {
    let mut screen = kept(1.0, 1);
    screen.pc.get_smooth(&Progress::default()).unwrap();
    screen.window(Section::Apps, View::Smooth);
    screen
}

/// In the middle of the button in the row of Terrace.
fn smooths_button(screen: &Screen) -> Pos2 { pos2(WINDOW.x - 24.0 - 54.0, screen.place(smooth::NAME).y + 9.0) }

#[test]
fn terrace_is_got_opened_and_goes_when_it_says_so() {
    let mut screen = window(Section::Apps, View::All);
    assert!(screen.has(smooth::NAME) && screen.has("Get") && !screen.has(smooth::CREDIT), "{:?}", screen.words());
    screen.click(smooths_button(&screen));
    assert!(screen.has("Terrace is ready") && screen.has(&smooth::version()) && !screen.has("Get"), "{:?}", screen.words());
    assert_eq!(done(&screen), ["get Terrace"]);
    assert!(!screen.pc.smooth().unwrap().along, "only if it was asked");
    screen.press(smooth::NAME);
    assert_eq!(screen.app.panel.as_ref().unwrap().view, View::Smooth);
    assert!(screen.has(&format!("Version {}", smooth::version())) && screen.has(smooth::CREDIT));
    screen.press("Start with Windows");
    assert!(screen.pc.smooth().unwrap().along);
    // It asks by itself. After a no it's still there.
    screen.pc.goes.store(false, Relaxed);
    screen.press("Remove");
    assert!(screen.pc.smooth().is_some() && screen.has("Remove") && !screen.has("Terrace is gone"));
    screen.pc.goes.store(true, Relaxed);
    screen.press("Remove");
    assert!(screen.has("Terrace is gone") && screen.has("Get") && !screen.has("Remove"), "{:?}", screen.words());
    screen.press(smooth::CREDIT);
    assert_eq!(done(&screen).last().unwrap(), &format!("page {}", smooth::PAGE));
    screen.key(Key::Escape);
    assert_eq!(screen.app.panel.as_ref().unwrap().view, View::All);
}

#[test]
fn someones_own_taskbar_is_left_as_it_is() {
    for name in [smooth::NAME, smooth::THEIRS] {
        let mut screen = kept(1.0, 1);
        let file = format!("{}.exe", name.to_lowercase());
        let own = Found { exe: screen.pc.home.join("Documents").join(name).join(&file), version: "0.5.0".into(), along: true };
        *screen.pc.smooth.lock().unwrap() = Some(own.clone());
        screen.window(Section::Apps, View::All);
        // Nothing newer is ever offered, not even with everything else.
        screen.app.check(true);
        screen.settle();
        assert!(screen.has(name) && screen.has("0.5.0") && !screen.app.updates().is_empty());
        screen.app.fetch_all();
        screen.app.fetch_smooth(true);
        screen.settle();
        assert_eq!(screen.pc.smooth(), Some(own.clone()));
        screen.press(name);
        assert!(screen.has("Version 0.5.0") && screen.has(smooth::credit_of(Some(&own.exe))) && screen.has("Open") && !screen.has("Remove"), "{:?}", screen.words());
        screen.press("Open");
        assert!(done(&screen).contains(&format!("open {}", name.to_lowercase())) && screen.app.panel.is_none(), "{:?}", done(&screen));
    }
}

/// Kit got that one before there was Terrace, so Kit still takes it away.
#[test]
fn a_smooth_that_kit_got_can_go_and_then_theres_terrace() {
    let mut screen = kept(1.0, 1);
    *screen.pc.smooth.lock().unwrap() = Some(Found { exe: smooth::their_home(&screen.pc.usual()), version: "0.7.1".into(), along: false });
    screen.window(Section::Apps, View::Smooth);
    screen.settle();
    assert!(screen.has("Smooth") && !screen.has(smooth::NAME), "{:?}", screen.words());
    screen.press("Remove");
    assert!(screen.has("Smooth is gone") && screen.has(smooth::NAME) && screen.has("Get"), "{:?}", screen.words());
    assert_eq!(done(&screen), ["ask Smooth to go"]);
}

#[test]
fn terrace_only_comes_if_its_ticked() {
    for ticked in [false, true] {
        let mut screen = Screen::new(1.0);
        screen.app.prefs.started = false;
        screen.pc.apps.lock().unwrap().remove(&Tool::Scenes);
        screen.app.welcome = true;
        screen.open(false);
        screen.settle();
        assert!(screen.has("Get 1 app"), "{:?}", screen.words());
        screen.point(screen.place(smooth::NAME));
        assert!(film(&screen) == Pick::Smooth);
        if ticked { screen.press(smooth::NAME) }
        screen.press(if ticked { "Get 2 apps" } else { "Get 1 app" });
        assert_eq!(screen.pc.smooth().map(|found| found.along), ticked.then_some(true));
    }
}

#[test]
fn terrace_isnt_offered_where_it_cant_run() {
    let mut screen = kept(1.0, 1);
    (screen.app.smooth.takes, screen.app.smooth.here) = (false, None);
    screen.pc.old.store(true, Relaxed);
    for view in [View::All, View::Welcome] {
        screen.window(Section::Apps, view);
        assert!(screen.has("Snap") && !screen.has(smooth::NAME), "{:?}", screen.words());
    }
}

#[test]
fn it_says_why_terrace_didnt_come() {
    let mut screen = window(Section::Apps, View::Smooth);
    *screen.pc.unsigned.lock().unwrap() = Tool::ALL.into();
    screen.press("Get");
    assert!(screen.has("Terrace: No internet") && screen.has("Get"), "{:?}", screen.words());
    assert!(!screen.app.smooth.is_changing() && screen.app.is_free());
}

// ------------------------------------------------------------ moving to a new PC

pub const PASSWORD: &str = "tall green kettle, 41";

#[test]
fn a_password_can_be_pasted_but_never_copied() {
    let mut screen = kept(1.0, 2);
    screen.window(Section::Backup, View::Ready);
    let id = Id::unique(("password", "moving"));
    screen.ctx.memory_mut(|m| m.request_focus(id));
    screen.wait(0.1);
    screen.frame(vec![E::Paste(format!("{PASSWORD}\r\n"))]);
    assert_eq!(screen.app.moving.first.as_str(), PASSWORD);
    // Not even while it can be read.
    screen.app.moving.shown = true;
    screen.wait(0.1);
    let all = egui::Modifiers::COMMAND;
    screen.frame(vec![E::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: all }]);
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, WINDOW)), focused: true, events: vec![E::Copy], ..Default::default() };
    let mut out = screen.ctx.clone().run_ui(input, |ui| screen.app.draw(ui));
    let copies = |out: &egui::FullOutput| out.platform_output.commands.iter().any(|command| matches!(command, egui::OutputCommand::CopyText(_)));
    assert!(copies(&out), "or there's nothing to test");
    eframe::App::output_hook(&mut screen.app, &screen.ctx, &mut out);
    assert!(!copies(&out));
    screen.frame(vec![E::Cut]);
    assert_eq!(screen.app.moving.first.as_str(), PASSWORD, "cutting would lose it");
}

/// Types into one of the boxes.
pub fn typed(screen: &mut Screen, name: &str, words: &str) {
    let id = Id::unique(("password", name));
    screen.ctx.memory_mut(|m| m.request_focus(id));
    screen.wait(0.1);
    screen.frame(vec![E::Text(words.into())]);
    screen.wait(0.4);
}

pub fn set_password(screen: &mut Screen) {
    screen.window(Section::Backup, View::Ready);
    typed(screen, "moving", PASSWORD);
    typed(screen, "again", PASSWORD);
    screen.press("Turn on");
    assert!(screen.has("Ready to move"), "{:?}", screen.words());
}

/// A new PC with nothing on it, where the copies of an old one are found.
pub fn moved(scale: f32, with_password: bool) -> Screen {
    let mut old = kept(1.0, 2);
    if with_password { set_password(&mut old) }
    let mut screen = empty(scale);
    copy_folder(&old.pc.google().join(backup::PLACE), &screen.pc.google().join(backup::PLACE));
    fs::rename(screen.pc.google().join(backup::PLACE).join("DESKTOP"), screen.pc.google().join(backup::PLACE).join("STUDIO")).unwrap();
    screen.open(false);
    screen.settle();
    screen
}

/// Nothing's there, and nobody has been.
fn empty(scale: f32) -> Screen {
    let mut screen = Screen::new(scale);
    *screen.pc.who.lock().unwrap() = "sam on the new one".into();
    for tool in Tool::ALL { fs::remove_dir_all(screen.pc.keeps(tool)).unwrap(); }
    screen.pc.apps.lock().unwrap().clear();
    screen.pc.running.lock().unwrap().clear();
    (screen.app.prefs.started, screen.app.welcome, screen.app.along) = (false, true, false);
    screen
}

fn copy_folder(from: &std::path::Path, to: &std::path::Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let to = to.join(entry.file_name());
        if entry.path().is_dir() { copy_folder(&entry.path(), &to) } else { fs::copy(entry.path(), to).unwrap(); }
    }
}

fn history(screen: &Screen) -> Option<String> { kit::moving::read_made_up_clips(&fs::read(screen.pc.keeps(Tool::Clips).join("clips.dat")).ok()?, &*screen.pc) }

#[test]
fn everything_comes_back_on_a_new_pc() {
    let mut screen = moved(1.0, true);
    assert!(screen.has("Bring it all back?") && screen.has("STUDIO") && screen.has("Start without it"), "{:?}", screen.words());
    assert!(done(&screen).is_empty(), "nothing happens by itself");
    screen.press("Bring it all back");
    // The two that need it wait, and Stash is there already.
    assert!(screen.has("Your moving password") && screen.has("It opens Clips’ history and Snap’s keys") && screen.has("Open Stash"), "{:?}", screen.words());
    let here = |screen: &Screen| { let mut all: Vec<Tool> = screen.pc.apps.lock().unwrap().keys().copied().collect(); all.sort(); all };
    assert_eq!(here(&screen), [Tool::Stash, Tool::Swap, Tool::Charge, Tool::Mixer, Tool::Scenes, Tool::Tidy]);
    assert!(screen.pc.keeps(Tool::Stash).join("vault.dat").is_file() && history(&screen).is_none());
    assert!(screen.ctx.read_response(Id::unique(("password", "moving"))).unwrap().has_focus(), "it shows that it's ready for typing");
    screen.press("Open Stash");
    assert!(done(&screen).contains(&"open Stash".to_owned()) && screen.has("Your moving password"), "this window stays");
    typed(&mut screen, "moving", "tall green kettle");
    screen.key(Key::Enter);
    screen.settle();
    assert!(screen.has("That’s not it") && history(&screen).is_none());
    typed(&mut screen, "moving", ", 41");
    screen.press("Open");
    assert!(screen.has("Everything is back") && screen.has("Stash and Swap open with their own passwords"), "{:?}", screen.words());
    assert_eq!(here(&screen), Tool::ALL);
    assert!(history(&screen).unwrap().starts_with("locked 2"));
    assert!(screen.pc.apps.lock().unwrap().values().all(|found| found.along) && screen.app.along);
    assert!(screen.app.moving.first.is_empty() && screen.app.prefs.waits.is_none() && screen.app.prefs.started);
    screen.press("Done");
    assert!(screen.has("Apps"));
    // This PC has copies of its own now, and they can move on with the same password.
    let own = screen.pc.google().join(backup::PLACE).join("DESKTOP");
    assert!(own.join("moving.key").is_file() && own.join("Clips").is_dir());
    let door = fs::read(own.join("moving.key")).unwrap();
    assert!(kit::moving::open_door(&door, PASSWORD).is_ok());
    screen.press("Backup");
    assert!(screen.has("Your apps are safe") && screen.has("Ready"), "{:?}", screen.words());
}

#[test]
fn the_password_can_follow_later() {
    let mut screen = moved(1.0, true);
    screen.press("Bring it all back");
    screen.press("Do this later");
    assert!(screen.has("Almost everything is back") && screen.has("Clips’ history and Snap’s keys can still follow, under Backup"), "{:?}", screen.words());
    assert_eq!(screen.pc.apps.lock().unwrap().len(), 8);
    assert!(history(&screen).is_none() && screen.pc.keeps(Tool::Clips).join("settings.json").is_file());
    // Clips begins a new one meanwhile, and Snap is set another way.
    screen.pc.change(Tool::Clips, 7);
    screen.pc.change(Tool::Snap, 7);
    let set = fs::read(screen.pc.keeps(Tool::Snap).join("settings.json")).unwrap();
    screen.press("Done");
    screen.press("Backup");
    assert!(screen.has("Waits for a password"));
    screen.press("Moving to a new PC");
    typed(&mut screen, "moving", PASSWORD);
    screen.press("Open");
    assert!(screen.has("Everything is back"), "{:?}", screen.words());
    assert!(history(&screen).unwrap().starts_with("locked 2") && screen.app.prefs.waits.is_none());
    assert_eq!(fs::read(screen.pc.keeps(Tool::Snap).join("settings.json")).unwrap(), set, "what was set since stays");
    // What was here until then is a copy.
    let own = screen.pc.google().join(backup::PLACE).join("DESKTOP");
    let before = backup::copies(&home_of(&own, Tool::Clips), None).into_iter().find(|copy| copy.before).unwrap();
    assert!(kit::moving::read_made_up_clips(&fs::read(before.path.join("clips.dat")).unwrap(), &*screen.pc).unwrap().starts_with("locked 7"));
}

#[test]
fn the_apps_come_even_if_all_they_kept_is_locked() {
    for with_password in [true, false] {
        let mut old = kept(1.0, 2);
        for (tool, extra) in [(Tool::Clips, vec!["settings.json"]), (Tool::Snap, vec!["settings.json", "shots.json"])] {
            for name in extra { fs::remove_file(old.pc.keeps(tool).join(name)).unwrap(); }
            fs::remove_dir_all(old.pc.google().join(backup::PLACE).join("DESKTOP").join(tool.name())).unwrap();
        }
        old.window(Section::Backup, View::All);
        old.press("Copy now");
        if with_password { set_password(&mut old) }
        let mut screen = empty(1.0);
        copy_folder(&old.pc.google().join(backup::PLACE).join("DESKTOP"), &screen.pc.google().join(backup::PLACE).join("STUDIO"));
        screen.open(false);
        screen.press("Bring it all back");
        if with_password { screen.press("Do this later") }
        assert!(screen.has("Almost everything is back") && !screen.has("Try again"), "{:?}", screen.words());
        assert_eq!(screen.pc.apps.lock().unwrap().len(), 8);
        if !with_password { continue }
        assert!(screen.has("Clips’ history and Snap’s keys can still follow, under Backup"), "{:?}", screen.words());
        screen.press("Done");
        screen.press("Backup");
        screen.press("Moving to a new PC");
        typed(&mut screen, "moving", PASSWORD);
        screen.press("Open");
        assert!(screen.has("Everything is back") && history(&screen).is_some(), "{:?}", screen.words());
    }
}

#[test]
fn without_a_password_on_the_old_pc_the_rest_still_comes() {
    let mut screen = moved(1.0, false);
    assert!(screen.has("For Clips’ history and Snap’s keys, set a moving password on STUDIO first"), "{:?}", screen.words());
    screen.press("Bring it all back");
    assert!(screen.has("Clips’ history and Snap’s keys only open on STUDIO") && screen.has("Almost everything is back") && !screen.has("Your moving password"));
    assert_eq!(screen.pc.apps.lock().unwrap().len(), 8);
    assert!(screen.pc.keeps(Tool::Swap).join("accounts.dat").is_file() && history(&screen).is_none() && screen.app.prefs.waits.is_none());
}

#[test]
fn what_goes_wrong_is_said_and_tried_again() {
    let mut screen = moved(1.0, true);
    *screen.pc.unsigned.lock().unwrap() = vec![Tool::Tidy];
    screen.press("Bring it all back");
    typed(&mut screen, "moving", PASSWORD);
    screen.press("Open");
    assert!(screen.has("Almost everything is back") && screen.words().iter().any(|words| words.starts_with("Tidy: ")), "{:?}", screen.words());
    assert!(screen.pc.keeps(Tool::Tidy).join("settings.json").is_file(), "what it kept is there already");
    screen.pc.unsigned.lock().unwrap().clear();
    screen.press("Try again");
    assert!(screen.has("Everything is back"), "{:?}", screen.words());
}

#[test]
fn a_weak_password_or_two_different_ones_are_refused() {
    let mut screen = window(Section::Backup, View::Ready);
    typed(&mut screen, "moving", "password123");
    typed(&mut screen, "again", "password123");
    assert!(screen.has("Too easy"));
    screen.press("Turn on");
    assert!(!screen.app.moving.on && !screen.app.moving_file().exists());
    screen.app.forget_typed();
    typed(&mut screen, "moving", PASSWORD);
    typed(&mut screen, "again", "tall green kettle, 14");
    screen.press("Turn on");
    assert!(screen.has("They’re not the same") && !screen.app.moving.on);
    // What was typed doesn't wait for whoever opens it next.
    screen.app.close();
    assert!(screen.app.moving.first.is_empty() && screen.app.moving.again.is_empty());
}

#[test]
fn turning_it_off_takes_the_password_away_and_no_copy() {
    let mut screen = window(Section::Backup, View::Ready);
    set_password(&mut screen);
    let own = screen.pc.google().join(backup::PLACE).join("DESKTOP");
    assert!(own.join("moving.key").is_file());
    let many = backup::copies(&home_of(&own, Tool::Clips), None).len();
    for copy in backup::copies(&home_of(&own, Tool::Clips), None) { assert!(copy.path.join("moving.dat").is_file(), "older ones too") }
    screen.press("Turn off");
    assert!(own.join("moving.key").is_file(), "it's asked first");
    screen.press("Turn off");
    assert!(!own.join("moving.key").exists() && !screen.app.moving_file().exists() && !screen.app.moving.on);
    assert_eq!(backup::copies(&home_of(&own, Tool::Clips), None).len(), many);
}

#[test]
fn copies_somewhere_else_can_be_pointed_to() {
    let mut screen = empty(1.0);
    screen.open(false);
    screen.settle();
    assert!(screen.has("Pick your apps"));
    screen.press("Coming from another PC?");
    assert!(screen.has("Where are your copies?"));
    screen.press("Look there");
    assert!(screen.has("There are no copies in there"));
    let mut old = kept(1.0, 1);
    set_password(&mut old);
    let stick = screen.pc.home.join("Stick");
    copy_folder(&old.pc.google(), &stick);
    *screen.pc.picks.lock().unwrap() = Some(stick);
    screen.press("Another folder");
    screen.press("Look there");
    assert!(screen.has("Bring it all back?") && screen.has("DESKTOP"), "{:?}", screen.words());
    screen.press("Start without it");
    assert!(screen.has("Pick your apps"));
}

// ------------------------------------------------------------ whether the copies were sent

#[test]
fn its_only_safe_once_it_was_sent() {
    let mut screen = kept(1.0, 2);
    *screen.pc.sent.lock().unwrap() = Sent::No;
    screen.pc.change(Tool::Mixer, 7);
    screen.open(false);
    screen.app.copy_all(true);
    screen.settle();
    assert!(screen.has("On its way") && screen.has("Sending to Google Drive"), "{:?}", screen.words());
    assert_eq!(screen.app.next_look(), 3000, "it's asked again in a moment");
    *screen.pc.sent.lock().unwrap() = Sent::Yes;
    screen.tell(Event::Due);
    screen.settle();
    assert!(screen.has("Your apps are safe"), "{:?}", screen.words());
    assert_eq!(screen.app.next_look(), 50 * 60_000);
    // It's remembered, but not before the popup is closed.
    screen.app.close();
    assert_eq!(Prefs::load(&screen.folder.join("settings.json")).unwrap().states[&Tool::Mixer].sent, Sent::Yes);
}

#[test]
fn what_takes_too_long_is_said() {
    let mut screen = kept(1.0, 2);
    let due = |screen: &mut Screen, after: u64| {
        screen.app.frozen = Some(screen.pc.now + after);
        screen.tell(Event::Due);
        screen.settle();
    };
    *screen.pc.sent.lock().unwrap() = Sent::No;
    screen.open(false);
    assert!(screen.has("On its way"), "{:?}", screen.words());
    due(&mut screen, 2 * 3600);
    assert!(screen.has("Not in Google Drive yet") && screen.has("Waiting for 2 hours"), "{:?}", screen.words());
    screen.pc.asleep.store(true, Relaxed);
    due(&mut screen, 2 * 3600 + 60);
    assert!(screen.has("Google Drive isn’t running"), "{:?}", screen.words());
    // Copies are still made, so only this says it.
    due(&mut screen, 2 * DAY);
    assert!(!screen.app.prefs.told && card::THERE.with_borrow(Option::is_none));
    screen.pc.asleep.store(false, Relaxed);
    due(&mut screen, 4 * DAY);
    assert_eq!(card::THERE.with_borrow(|said| said.as_ref().map(card::Said::all)).as_deref(), Some("Copies aren’t being sent. Waiting for 4 days."));
    assert!(screen.app.prefs.told);
    *screen.pc.sent.lock().unwrap() = Sent::Yes;
    due(&mut screen, 4 * DAY + 60);
    assert!(screen.has("Your apps are safe") && !screen.app.prefs.told && card::THERE.with_borrow(Option::is_none), "{:?}", screen.words());
}

#[test]
fn what_nobody_knows_isnt_called_safe() {
    let mut screen = kept(1.0, 2);
    *screen.pc.sent.lock().unwrap() = Sent::Unsure;
    screen.open(false);
    assert!(screen.has("Your apps are copied") && screen.has("Can’t see if it was sent"), "{:?}", screen.words());
    assert!(screen.app.next_look() > 60_000, "asking again soon doesn't help");
    // Without Google's program it's sure that nothing is sent.
    screen.pc.asleep.store(true, Relaxed);
    screen.app.frozen = Some(screen.pc.now + 60);
    screen.open(false);
    assert!(screen.has("On its way"), "{:?}", screen.words());
    screen.app.frozen = Some(screen.pc.now + 2 * 3600);
    screen.open(false);
    assert!(screen.has("Google Drive isn’t running"), "{:?}", screen.words());
}

#[test]
fn nothing_has_to_be_sent_from_another_drive() {
    let mut screen = kept(1.0, 1);
    *screen.pc.sent.lock().unwrap() = Sent::No;
    let go = |screen: &mut Screen, kind: Spot, path: std::path::PathBuf| {
        fs::create_dir_all(&path).unwrap();
        screen.app.move_to(Place { kind, path });
        screen.open(false);
    };
    let d = screen.pc.home.join("D");
    screen.open(false);
    go(&mut screen, Spot::Drive('D'), d.clone());
    assert!(screen.has("Your apps are safe"), "{:?}", screen.words());
    go(&mut screen, Spot::Folder, d.join("Copies"));
    assert!(screen.has("Your apps are safe"), "{:?}", screen.words());
    // A folder that someone picked can be one of Google's too.
    let inside = screen.pc.google().join("Mine");
    go(&mut screen, Spot::Folder, inside);
    assert!(screen.has("On its way"), "{:?}", screen.words());
}

#[test]
fn an_answer_from_before_copying_doesnt_count() {
    let mut screen = kept(1.0, 2);
    screen.open(false);
    assert!(screen.has("Your apps are safe"));
    // It was asked, then something was copied, and only then the answer came.
    screen.app.keeping.asking = true;
    screen.pc.change(Tool::Mixer, 7);
    *screen.pc.sent.lock().unwrap() = Sent::No;
    screen.app.copy_all(false);
    screen.settle();
    screen.app.known(&screen.pc.google(), Some((Tool::ALL.into_iter().map(|tool| (tool, Sent::Yes)).collect(), true)));
    screen.wait(0.1);
    assert!(!screen.has("Your apps are safe"), "{:?}", screen.words());
    screen.settle();
    assert!(screen.has("On its way"), "{:?}", screen.words());
}

#[test]
fn about_leads_to_the_site_the_source_and_someone_to_write_to() {
    let mut s = window(Section::About, View::All);
    let new = &*format!("New in {VERSION}");
    for link in ["Website", "Source code", new, "Contact"] {
        s.press(link);
    }
    s.wait(0.5);
    // A PC without anything to write mail with still says where to.
    assert!(s.words().contains(&popup::links::CONTACT) && !s.words().contains(&"Contact"), "{:?}", s.words());
}

/// The log is written before a version goes out, and its first line has to fit into its row.
#[test]
fn the_log_starts_with_this_version() {
    let (version, line) = popup::links::newest(CHANGELOG).expect("CHANGELOG.md has no newest version");
    assert_eq!(version, VERSION, "CHANGELOG.md doesn't have this version yet");
    assert!(line.chars().count() <= 60 && !line.contains(['*', '`', '[', '#']), "{line}");
}

#[test]
fn the_wheel_opens_the_settings_wherever_it_was() {
    // While it's closed, over the popup, over its menu, and over the popup as it's going.
    for before in 0..4 {
        let mut s = popup();
        if before > 0 {
            s.open(before == 2);
        }
        if before == 3 {
            s.app.close();
        }
        s.tell.send(Event::Middle).unwrap();
        s.frame(Vec::new());
        assert!(s.app.panel.is_some(), "{before}");
        s.tell.send(Event::Shown).unwrap();
        s.settle();
        assert!(s.app.panel.is_some() && s.app.panel.as_ref().unwrap().section == Section::Settings, "{before}");
        // Once more, and they stay on the page they're on.
        s.app.panel.as_mut().unwrap().section = Section::About;
        s.tell.send(Event::Middle).unwrap();
        s.settle();
        assert!(s.app.panel.is_some() && !(s.app.panel.as_ref().unwrap().section == Section::Settings), "{before}");
    }
}
