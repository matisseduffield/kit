//! The popup and the window: what they know, and what happens when something is pressed. How it looks is in the files below.

use eframe::egui::{self, Color32, Id, Key, Painter, PointerButton, Pos2, Rect, Sense, Stroke, TextureHandle, Vec2, pos2, vec2};
use kit::{
    NAME,
    apps::{App as Tool, Lock},
    backup::{self, Back, Copy, Done, Trouble},
    icons::Icon,
    machine::{self, ELSEWHERE, Found, Machine, Newer, Offer, Progress, home_of, is_newer, wall},
    prefs::{First, Kind as Spot, Often, Place, Prefs},
};
use popup::{
    look::{self, BLUE, QUIET, ROOM, TEXT, WIDTH, bold, medium, white},
    motion, paint,
    platform::{self, Event, Window},
    sound::Sound,
};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, atomic::{AtomicUsize, Ordering::Relaxed}, mpsc},
    time::{Duration, Instant},
};

mod apps_page;
mod backup_page;
mod first_page;
mod keeping;
mod parts;
#[cfg(test)]
mod pictures;
mod popup_page;
mod settings;
#[cfg(test)]
mod tests;
mod window;

use parts::*;

const MARGIN: f32 = 8.0;
pub const WINDOW: Vec2 = vec2(860.0, 580.0);
/// After signing in, when everything has had time to finish starting. In milliseconds.
const STARTED: u32 = 90_000;
/// How often it sees whether something is due. In milliseconds.
const HOUR: u32 = 3_600_000;
const DAY: u64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page { Main, Menu }

/// What other threads found out.
enum News {
    Looked(HashMap<Tool, Found>, Option<Games>),
    Offers(Vec<Offer>),
    /// Whether someone asked for it, and what's newest.
    Newest(bool, Result<HashMap<Tool, Newer>, String>),
    Got(Tool, Result<PathBuf, String>),
    Along(Result<(), String>),
    Removed(Tool, Result<(), String>),
    Opened(Result<(), String>),
    /// A folder that someone picked.
    Picked(Option<PathBuf>),
    /// The same, for where new apps go.
    Installs(Option<PathBuf>),
    Copying(Tool),
    /// Also to where.
    Copied(Tool, PathBuf, Result<Done, Trouble>),
    CopiedAll(bool),
    Copies(Tool, Vec<Copy>),
    WentBack(Tool, Result<Back, String>),
}

/// What Tidy keeps safe by itself.
#[derive(Clone, Debug, PartialEq)]
struct Games { many: usize, to: Option<String> }

struct Toast { words: String, bad: bool, since: Instant }

pub struct App {
    ctx: egui::Context,
    window: Window,
    folder: PathBuf,
    machine: Arc<dyn Machine>,
    events: mpsc::Receiver<Event>,
    tell: mpsc::Sender<News>,
    news: mpsc::Receiver<News>,
    prefs: Prefs,

    /// The apps that are on this PC. None until it's been looked.
    found: Option<HashMap<Tool, Found>>,
    games: Option<Games>,
    newest: HashMap<Tool, Newer>,
    checking: bool,
    /// What's being got right now, and how far that is.
    getting: HashMap<Tool, Arc<Progress>>,
    keeping: keeping::Keeping,
    first: first_page::Picking,
    /// How many things are being done on the side.
    busy: Arc<AtomicUsize>,

    page: Page,
    /// The page that was drawn last, to see it turn.
    drawn: Page,
    /// How long ago the window turned to its page, in seconds. None once everything on it is in place.
    entering: Option<f32>,
    panel: Option<window::Panel>,
    toast: Option<Toast>,
    along: bool,
    /// Whether the first pages open as soon as the popup has been drawn once.
    welcome: bool,

    unseen: bool,
    hushed: bool,
    open: bool,
    opened: Instant,
    had_focus: bool,
    size: Vec2,
    /// For tests and pictures: the time it is.
    frozen: Option<u64>,
    #[cfg(test)]
    heard: std::cell::RefCell<Vec<Sound>>,
}

/// The dots on their own, for the bar.
fn tray_picture() -> platform::Picture {
    let size = platform::icon_size();
    // As much as fits: the ring with its dots goes from one edge to the other.
    let whole = 2.0 * (RING + DOT * 1.16) + 2.0;
    let dots = (0..size * size).flat_map(|i| {
        let mut sum = [0u32; 4];
        for part in 0..64 {
            let at = |dot: usize, part: usize| ((dot as f32 + (part as f32 + 0.5) / 8.0) / size as f32 - 0.5) * whole;
            let here = vec2(at(i % size, part % 8), at(i / size, part / 8));
            // A little bigger than on the picture, as it's drawn so small.
            if let Some(hit) = (0..8).find(|which| (here - dot(*which)).length() <= DOT * 1.16) {
                (0..3).for_each(|c| sum[c] += u32::from(DOTS[hit][c]));
                sum[3] += 1;
            }
        }
        let mean = |c: usize| (sum[c] / sum[3].max(1)) as u8;
        [mean(0), mean(1), mean(2), (sum[3] * 255 / 64) as u8]
    });
    platform::Picture { size, dots: dots.collect() }
}

/// What Tidy has written down about what it keeps safe. Only read, never changed.
fn games(machine: &dyn Machine) -> Option<Games> {
    let folder = machine.keeps(Tool::Tidy);
    let read = |name: &str| serde_json::from_slice::<serde_json::Value>(&std::fs::read(folder.join(name)).ok()?).ok();
    let many = read("backup.json")?.get("items")?.as_array()?.len();
    let to = read("settings.json").and_then(|all| {
        // From 0.6.0 on it can follow the place that's chosen here.
        let follows = all.get("copy_kit").filter(|to| !to.is_null());
        let drive = follows.map_or(all.get("copy_to"), |to| to.get("Drive"));
        drive.and_then(|letter| Some(format!("{}:", letter.as_str()?))).or_else(|| Some(follows?.get("Folder")?.get("name")?.as_str()?.to_owned()))
    });
    Some(Games { many, to })
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, quietly: bool) -> Self {
        look::style(&cc.egui_ctx);
        let window = Window::of(cc);
        let (tell, events) = mpsc::channel();
        let mut app = Self::with(cc.egui_ctx.clone(), window, std::env::var_os("KIT_DIR").map_or_else(platform::data_folder, PathBuf::from), machine::find(), events);
        platform::set_anchor(app.prefs.anchor);
        platform::set_icon(tray_picture(), NAME.into());
        let waker = cc.egui_ctx.clone();
        platform::start_shell(window, move |event| {
            let _ = tell.send(event);
            waker.request_repaint();
        });
        if quietly {
            app.hushed = true;
            window.hide_once_drawn();
            if app.is_watching() { platform::wake_in(STARTED) }
        } else {
            app.watch();
            motion::settle(app.prefs.still);
            (app.unseen, app.open, app.welcome) = (false, true, !app.prefs.started);
            app.refresh();
            motion::begin(&cc.egui_ctx, opening());
            // It isn't opened from the icon this time, which is when that's read otherwise.
            if !app.machine.pretends() { app.along = platform::starts_with_windows() }
            // Windows may have given the focus to nobody.
            platform::watch();
        }
        app
    }

    fn with(ctx: egui::Context, window: Window, folder: PathBuf, machine: Arc<dyn Machine>, events: mpsc::Receiver<Event>) -> Self {
        let (tell, news) = mpsc::channel();
        Self {
            ctx,
            window,
            prefs: Prefs::load(&folder.join("settings.json")),
            folder,
            machine,
            events,
            tell,
            news,
            found: None,
            games: None,
            newest: HashMap::new(),
            checking: false,
            getting: HashMap::new(),
            keeping: Default::default(),
            first: Default::default(),
            busy: Default::default(),
            page: Page::Main,
            drawn: Page::Main,
            entering: None,
            panel: None,
            toast: None,
            along: false,
            welcome: false,
            unseen: true,
            hushed: false,
            open: false,
            opened: Instant::now(),
            had_focus: false,
            size: Vec2::ZERO,
            frozen: None,
            #[cfg(test)]
            heard: Default::default(),
        }
    }

    fn now(&self) -> u64 {
        self.frozen.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs())
    }

    /// Does something on the side and sends back what came of it.
    fn aside(&self, work: impl FnOnce(&dyn Machine) -> News + Send + 'static) {
        let (machine, tell, ctx, busy) = (self.machine.clone(), self.tell.clone(), self.ctx.clone(), self.busy.clone());
        busy.fetch_add(1, Relaxed);
        std::thread::spawn(move || {
            let _ = tell.send(work(&*machine));
            busy.fetch_sub(1, Relaxed);
            ctx.request_repaint();
        });
    }

    /// Looks again which apps are there.
    fn refresh(&mut self) {
        let seen = self.prefs.seen.clone();
        self.aside(move |machine| News::Looked(machine.look(&seen), games(machine)));
    }

    fn get(&self, tool: Tool) -> Option<&Found> { self.found.as_ref()?.get(&tool) }

    fn is_here(&self, tool: Tool) -> bool { self.get(tool).is_some() }

    /// The newer version of an app that's on this PC. One that's to stay as it is, such as someone's own build, never has one.
    fn newer(&self, tool: Tool) -> Option<&Newer> {
        let found = self.get(tool).filter(|_| !self.prefs.stays.contains(&tool))?;
        self.newest.get(&tool).filter(|newer| is_newer(&newer.version, &found.version))
    }

    fn updates(&self) -> Vec<Tool> { Tool::ALL.into_iter().filter(|tool| self.newer(*tool).is_some()).collect() }

    // ------------------------------------------------------------ getting, opening, removing

    /// Gets the newest version of an app, or its first one. `along` says whether a new one starts with Windows.
    fn fetch(&mut self, tool: Tool, along: Option<bool>) {
        if !self.machine.can_get() {
            // Nothing can be checked without a key, so it's up to whoever's there.
            self.machine.page(&tool.page());
            return;
        }
        if self.getting.contains_key(&tool) { return }
        let progress = Arc::new(Progress::default());
        self.getting.insert(tool, progress.clone());
        let folder = self.prefs.install.clone().unwrap_or_else(|| self.machine.usual());
        self.aside(move |machine| {
            let end = machine.get(tool, &folder, &progress).and_then(|exe| {
                if let Some(along) = along { machine.set_along(tool, &exe, along)? }
                Ok(exe)
            });
            News::Got(tool, end)
        });
    }

    fn fetch_all(&mut self) { self.updates().into_iter().for_each(|tool| self.fetch(tool, None)) }

    fn check(&mut self, sure: bool) {
        if self.checking || !self.machine.can_get() { return }
        self.checking = true;
        self.aside(move |machine| News::Newest(sure, machine.newest()));
    }

    fn start(&mut self, tool: Tool) {
        let Some(exe) = self.get(tool).map(|found| found.exe.clone()) else { return };
        // Its popup comes where this one is.
        self.close();
        self.aside(move |machine| News::Opened(machine.open(&exe, false)));
    }

    fn flip(&mut self, tool: Tool) {
        let Some(found) = self.found.as_mut().and_then(|all| all.get_mut(&tool)) else { return };
        found.along = !found.along;
        let (exe, on) = (found.exe.clone(), found.along);
        self.sound(Sound::Tick);
        self.aside(move |machine| News::Along(machine.set_along(tool, &exe, on)));
    }

    /// Only the program goes, and only to the Recycle Bin. What it keeps stays.
    fn remove(&mut self, tool: Tool) {
        let Some(exe) = self.get(tool).map(|found| found.exe.clone()) else { return };
        self.aside(move |machine| {
            let end = machine.stop(tool, &exe).and_then(|_| machine.set_along(tool, &exe, false)).and_then(|()| machine.recycle(&exe));
            News::Removed(tool, end)
        });
    }

    fn take_news(&mut self) {
        while let Ok(news) = self.news.try_recv() {
            match news {
                News::Looked(found, games) => {
                    let seen: HashMap<Tool, PathBuf> = found.iter().map(|(tool, found)| (*tool, found.exe.clone())).collect();
                    // One on a drive that's away is remembered.
                    if seen.iter().any(|(tool, exe)| self.prefs.seen.get(tool) != Some(exe)) {
                        self.prefs.seen.extend(seen);
                        self.keep_prefs();
                    }
                    (self.found, self.games) = (Some(found), games);
                }
                News::Offers(offers) => self.offered(offers),
                News::Newest(sure, end) => {
                    self.checking = false;
                    match end {
                        Ok(newest) => {
                            self.newest = newest;
                            self.prefs.checked = self.now();
                            self.keep_prefs();
                            // Without a single signed version nobody can say that it's the newest that's here.
                            if sure && self.newest.is_empty() { self.say("No updates yet") } else if sure && self.updates().is_empty() { self.say("Everything is up to date") }
                        }
                        Err(why) if sure => self.say_bad(why),
                        Err(_) => {}
                    }
                }
                News::Got(tool, end) => {
                    self.getting.remove(&tool);
                    match end {
                        Ok(_) if self.getting.is_empty() => {
                            self.say(format!("{} is ready", tool.name()));
                            self.sound(Sound::Done);
                        }
                        Ok(_) => {}
                        Err(why) if why.contains(tool.name()) => self.say_bad(why),
                        // Of several only the last one's page opens, not a heap of them.
                        Err(why) if why == ELSEWHERE && self.getting.is_empty() => {
                            self.machine.page(&tool.page());
                            self.say_bad(format!("{}: {why}", tool.name()));
                        }
                        Err(why) => self.say_bad(format!("{}: {why}", tool.name())),
                    }
                    self.refresh();
                }
                News::Along(end) => {
                    if let Err(why) = end { self.say_bad(why) }
                    self.refresh();
                }
                News::Removed(tool, end) => {
                    match end {
                        Ok(()) => {
                            if let Some(found) = &mut self.found { found.remove(&tool); }
                            self.prefs.seen.remove(&tool);
                            self.keep_prefs();
                            self.leave_view();
                            self.say(format!("{} is in the Recycle Bin", tool.name()));
                            self.sound(Sound::Done);
                        }
                        Err(why) => self.say_bad(why),
                    }
                    self.refresh();
                }
                News::Opened(end) => if let Err(why) = end { self.say_bad(why) },
                News::Picked(path) => if let Some(path) = path { self.picked(path) },
                News::Installs(path) => if path.is_some() {
                    self.prefs.install = path;
                    self.keep_prefs();
                },
                News::Copying(tool) => self.keeping.copying = Some(tool),
                News::Copied(tool, to, end) => {
                    // What went to a place that isn't the one any more says nothing about this one.
                    if self.prefs.place.as_ref().is_some_and(|place| place.path == to) { self.copied(tool, end) }
                }
                News::CopiedAll(sure) => self.copied_all(sure),
                News::Copies(tool, copies) => self.seen_copies(tool, copies),
                News::WentBack(tool, end) => self.went_back(tool, end),
            }
        }
    }

    // ------------------------------------------------------------ what comes in from outside

    fn take_events(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Opened { .. } | Event::Keys => {
                    motion::settle(self.prefs.still);
                    self.page = if event == (Event::Opened { menu: true }) { Page::Menu } else { Page::Main };
                    // If it closed with a button held down, nobody heard it being let go.
                    self.ctx.input_mut(|i| i.pointer = Default::default());
                    (self.hushed, self.unseen, self.open, self.toast) = (false, true, true, None);
                    (self.opened, self.had_focus) = (Instant::now(), false);
                    if !self.machine.pretends() { self.along = platform::starts_with_windows() }
                    self.refresh();
                    let here = platform::anchor();
                    if self.prefs.anchor != here {
                        self.prefs.anchor = here;
                        self.keep_prefs();
                    }
                }
                Event::Shown => {
                    self.unseen = false;
                    self.drawn = self.page;
                    motion::begin(&self.ctx, opening());
                    self.sound(Sound::Open);
                }
                Event::Beside if self.panel.is_some() => {}
                Event::Beside => self.close(),
                Event::Closed => self.put_away(),
                Event::Due => {
                    // It's awake now anyway, so a lost icon never stays away for long.
                    platform::check_icon();
                    self.copy_if_due();
                    if self.prefs.check && self.now().saturating_sub(self.prefs.checked) >= DAY { self.check(false) }
                    self.watch();
                }
                Event::Middle | Event::Locked => {}
            }
        }
        self.take_news();
    }

    fn is_watching(&self) -> bool { self.copies_by_itself() || self.prefs.check && self.machine.can_get() }

    /// Wakes up once an hour, but only if there's something to do then.
    fn watch(&self) { if self.is_watching() { platform::wake_in(HOUR) } }

    fn keep_prefs(&mut self) {
        if let Err(why) = self.prefs.save(&self.folder.join("settings.json")) { self.say_bad(format!("Not saved. {why}")) }
    }

    fn say(&mut self, words: impl Into<String>) { self.toast = Some(Toast { words: words.into(), bad: false, since: Instant::now() }) }

    fn say_bad(&mut self, words: impl Into<String>) {
        self.sound(Sound::No);
        self.toast = Some(Toast { words: words.into(), bad: true, since: Instant::now() });
    }

    fn sound(&self, sound: Sound) {
        if self.prefs.sounds > 0 {
            sound.play(self.prefs.sounds.min(100));
            #[cfg(test)]
            self.heard.borrow_mut().push(sound);
        }
    }

    // ------------------------------------------------------------ a frame

    /// Windows, or someone with Alt and F4, wants the window gone. The program stays.
    fn answer_close(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close();
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.answer_close(&ctx);
        if self.panel.is_some() {
            self.draw_window(ui);
            if self.panel.is_some() {
                let size = (WINDOW * ctx.pixels_per_point()).round();
                self.window.centre((size.x as i32, size.y as i32));
            }
            return;
        }
        let whole = self.whole();
        let sheet = Rect::from_min_size(Pos2::ZERO, whole).shrink(ROOM);
        let (focused, escape, beside) = ctx.input(|i| {
            let beside = i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|at| !sheet.contains(at));
            (i.viewport().focused == Some(true), i.key_pressed(Key::Escape), beside)
        });
        let left = !focused && self.had_focus && self.opened.elapsed() > Duration::from_millis(250);
        if focused && !self.had_focus {
            self.had_focus = true;
            platform::has_focus();
        }
        let gone = escape || beside || left;
        if gone {
            self.close();
        } else if !focused && self.had_focus {
            ctx.request_repaint_after(Duration::from_millis(260).saturating_sub(self.opened.elapsed()));
        }
        let open = if self.unseen { 0.0 } else { motion::run(&ctx, opening(), motion::SMOOTH).map_or(1.0, |gone| motion::ease(gone / motion::SMOOTH)) };
        if std::mem::replace(&mut self.drawn, self.page) != self.page {
            motion::begin(&ctx, flipped());
            self.sound(Sound::Page);
        }
        let flip = motion::run(&ctx, flipped(), motion::SMOOTH).map_or(1.0, |gone| motion::ease(gone / motion::SMOOTH));
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            let sheet = sheet.translate(vec2(0.0, motion::near(ui.ctx(), 8.0 * (1.0 - open))));
            ui.multiply_opacity(open);
            look::sheet(ui.painter(), sheet);
            // Another page of the popup comes in while its box is already there.
            let mut page = part(ui, ui.max_rect());
            page.multiply_opacity(flip);
            let whole = std::mem::replace(ui, page);
            match self.page {
                Page::Menu => self.menu(ui, sheet),
                Page::Main => self.main(ui, sheet),
            }
            *ui = whole;
            self.draw_toast(ui, sheet, false);
        });
        if std::mem::take(&mut self.welcome) && !gone { self.open_first() }
        if self.panel.is_some() {
            // It becomes another window from the next frame on.
            return;
        }
        let size = if gone { whole } else { self.whole() };
        let size = (size * ctx.pixels_per_point()).round();
        if size != self.size {
            self.size = size;
            ctx.request_repaint();
        }
        if !self.hushed { self.window.place(Some((size.x as i32, size.y as i32))) }
    }

    /// At the bottom of the popup, and beside the title of the big window.
    fn draw_toast(&mut self, ui: &egui::Ui, area: Rect, up: bool) {
        let Some(toast) = &self.toast else { return };
        let long = if toast.bad { 5.0 } else { 2.2 };
        let gone = toast.since.elapsed().as_secs_f32();
        if gone > long {
            self.toast = None;
            return;
        }
        ui.ctx().request_repaint_after(Duration::from_secs_f32((long - 0.2 - gone).max(0.016)));
        let there = if motion::calm() { 1.0 } else { motion::ease(gone / 0.14).min((long - gone) / 0.2).clamp(0.0, 1.0) };
        let mut painter = ui.painter().clone();
        painter.multiply_opacity(there);
        let ink = if toast.bad { WARM } else { TEXT };
        let mut job = egui::text::LayoutJob::simple(toast.words.clone(), bold(13.0), ink, if up { 340.0 } else { area.width() - 56.0 });
        job.halign = egui::Align::Center;
        let galley = painter.layout_job(job);
        let size = galley.size() + vec2(30.0, 17.0);
        let away = 4.0 * (1.0 - there);
        let y = if up { area.top() + 33.0 - away } else { area.bottom() - 14.0 - size.y / 2.0 + away };
        let rect = Rect::from_center_size(pos2(area.center().x, y), size);
        painter.add(look::SHADOW.as_shape(rect, round(12.0)));
        painter.rect(rect, round(12.0), RAISED, Stroke::new(1.0, white(26)), egui::StrokeKind::Inside);
        painter.galley(pos2(rect.center().x, rect.center().y - galley.size().y / 2.0), galley, ink);
    }

    fn close(&mut self) {
        self.put_away();
        if self.panel.take().is_some() {
            self.window.gather();
            self.page = Page::Main;
        } else {
            self.window.hide();
        }
    }

    fn put_away(&mut self) {
        (self.had_focus, self.open) = (false, false);
        self.machine.rest();
    }

    fn open_window(&mut self, section: window::Section, view: window::View) {
        self.panel = Some(window::Panel::at(section, view));
        (self.page, self.open, self.toast) = (Page::Main, true, None);
        self.arrive();
        self.window.spread();
        self.size = Vec2::ZERO;
        self.ctx.request_repaint();
    }

    /// The page that the window opens on by itself.
    fn open_usual(&mut self) {
        let section = match self.prefs.first { First::Apps => window::Section::Apps, First::Backup => window::Section::Backup };
        self.open_window(section, window::View::All);
    }

    fn flip_along(&mut self) {
        if self.machine.pretends() {
            self.along = !self.along;
            return;
        }
        if self.machine.may_start_along() && platform::set_starts_with_windows(!self.along).is_err() { self.say_bad("Windows refused that") }
        self.along = platform::starts_with_windows();
    }

    fn quit(&mut self) {
        self.window.hide();
        platform::leave()
    }
}

impl eframe::App for App {
    /// Also runs while the popup is hidden, and then nothing is drawn that could say no to being closed.
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.answer_close(ctx);
        self.take_events();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) { self.draw(ui) }

    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] { [0.0; 4] }
}

/// How far something on a page is in its place, from 0 to 1. The first is there before the next.
fn enter(entering: Option<f32>, at: usize) -> f32 {
    entering.map_or(1.0, |gone| motion::ease((gone - at.min(12) as f32 * 0.022) / motion::SMOOTH))
}

/// The popup's other page.
fn flipped() -> Id { Id::unique("flipped") }

/// Everything was just copied.
fn cheered() -> Id { Id::unique("cheered") }

fn opening() -> Id { Id::unique("opening") }

/// How far the wheel turned in this frame, up being more.
fn notches(ctx: &egui::Context) -> f32 {
    ctx.input(|i| {
        let turned = i.events.iter().filter_map(|event| match event {
            egui::Event::MouseWheel { unit, delta, .. } => Some(match unit {
                egui::MouseWheelUnit::Point => delta.y / 50.0,
                egui::MouseWheelUnit::Line => delta.y,
                egui::MouseWheelUnit::Page => delta.y * 5.0,
            }),
            _ => None,
        });
        turned.sum()
    })
}

/// A list that may be longer than its room. The wheel moves it over `area`. Gives back how far down it is.
fn roll(ui: &egui::Ui, id: Id, scroll: &mut f32, area: Rect, all: f32, step: f32) -> f32 {
    let more = (all - area.height()).max(0.0);
    if more > 0.0 && ui.rect_contains_pointer(area) { *scroll -= notches(ui.ctx()) * step }
    *scroll = scroll.clamp(0.0, more);
    motion::follow(ui.ctx(), id, *scroll, motion::QUICK).min(more)
}

fn scroll_bar(painter: &Painter, area: Rect, all: f32, at: f32) {
    let more = all - area.height();
    if more > 0.5 {
        let track = Rect::from_min_max(pos2(area.right() - 6.0, area.top() + 6.0), pos2(area.right() - 3.0, area.bottom() - 6.0));
        let long = track.height() * area.height() / all;
        painter.rect_filled(Rect::from_min_size(track.min + vec2(0.0, (track.height() - long) * at / more), vec2(3.0, long)), round(2.0), white(46));
    }
}

fn colours(tool: Tool) -> (Color32, Color32) {
    let (from, to) = tool.colours();
    (Color32::from_rgb(from[0], from[1], from[2]), Color32::from_rgb(to[0], to[1], to[2]))
}

fn logo(painter: &Painter, middle: Pos2, size: f32, tool: Tool) { picture(painter, middle, size, tool.picture()) }

/// What stands for a place, on a tile of its own.
fn spot(painter: &Painter, middle: Pos2, size: f32, kind: Option<Spot>) {
    let tile = Rect::from_center_size(middle, Vec2::splat(size));
    match kind {
        Some(Spot::Google | Spot::OneDrive) => {
            painter.rect_filled(tile, round(size * 0.28), Color32::WHITE);
            if kind == Some(Spot::Google) { picture(painter, middle, size * 0.6, include_bytes!("../assets/places/google.png")) } else { picture(painter, middle, size * 0.7, include_bytes!("../assets/places/onedrive.png")) }
        }
        Some(Spot::Drive(_)) => badge(painter, middle, Icon::Drive, VIOLET, size),
        Some(Spot::Folder) => badge(painter, middle, Icon::Folder, ORANGE, size),
        None => badge(painter, middle, Icon::Shield, TEAL, size),
    }
}
