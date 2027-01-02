//! The popup and the window: what they know, and what happens when something is pressed. How it looks is in the files below.

use eframe::egui::{self, Color32, Id, Key, Painter, PointerButton, Pos2, Rect, Sense, Stroke, TextureHandle, Vec2, pos2, vec2};
use kit::{
    NAME, CHANGELOG, VERSION,
    apps::{App as Tool, Lock},
    backup::{self, Back, Copy, Done, Trouble},
    icons::Icon,
    machine::{self, ELSEWHERE, Found, Machine, Newer, Offer, Progress, USED, home_of, is_newer, wall},
    moving::{self, Old},
    prefs::{Kind as Spot, Often, Place, Prefs},
    smooth,
};
use popup::{
    ending,
    look::{self, BLUE, QUIET, ROOM, TEXT, WIDTH, bold, medium, white},
    menu::{self, Choice},
    motion, notice, paint,
    platform::{self, Event, Window},
    pull,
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
mod card;
mod film;
mod first_page;
mod keeping;
mod move_page;
mod panes;
mod parts;
#[cfg(test)]
mod monkey_tests;
#[cfg(test)]
mod pictures;
mod popup_page;
mod settings;
mod smooth_page;
#[cfg(test)]
mod tests;
mod window;

use parts::*;

const MARGIN: f32 = 8.0;
pub const WINDOW: Vec2 = vec2(860.0, 580.0);
/// After signing in, when everything has had time to finish starting. In milliseconds.
const STARTED: u32 = 90_000;
/// How often it sees at least whether something is due. In milliseconds.
const HOUR: u32 = 3_600_000;
const DAY: u64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page { Main, Menu, News }

/// What other threads found out.
enum News {
    Looked(HashMap<Tool, Found>, Option<Games>, Option<Found>),
    GotSmooth(Result<(), String>),
    /// Whether it went. If not, someone said no.
    SmoothGone(Result<bool, String>),
    /// What's here, just before new versions come by themselves.
    Renew(HashMap<Tool, Found>),
    Offers(Vec<Offer>),
    /// Whether someone asked for it, and what's newest.
    /// The last is what came of asking about Kit itself, if someone wanted to know.
    Newest(bool, Result<(HashMap<Tool, Newer>, Vec<Tool>), String>, Option<Result<(), String>>),
    Got(Tool, Result<PathBuf, String>),
    Along(Result<(), String>),
    Removed(Tool, Result<(), String>),
    Opened(Result<(), String>),
    /// A folder that someone picked.
    Picked(Option<PathBuf>),
    /// The same, for where new apps go.
    Installs(Option<PathBuf>),
    /// The place for the copies is somewhere else now: from where, and to where.
    Moved(PathBuf, PathBuf),
    Copying(Tool),
    /// Also to where.
    Copied(Tool, PathBuf, Result<Done, Trouble>),
    CopiedAll(bool),
    /// From which place, and what's known about what's there. None if nothing is.
    Sent(PathBuf, Option<keeping::Known>),
    /// Someone saw the card that says that copying has stopped.
    Told,
    /// None if the place isn't there.
    Copies(Tool, Option<Vec<Copy>>),
    WentBack(Tool, Result<Back, String>),
    /// The apps whose newest copy couldn't be made ready for another PC.
    Stuck(Vec<Tool>),
    /// Whether someone picked where to look, and the other PCs whose copies are there.
    Olds(bool, Vec<(Place, Old)>),
    Bringing(Tool, Arc<Progress>),
    Brought(Tool, Result<Back, String>),
    /// And what's on this PC now.
    BroughtAll(HashMap<Tool, Found>),
    Unlocked(Result<moving::Key, moving::Closed>),
    PasswordSet(Result<(), String>),
    PasswordGone(Result<(), String>),
}

/// What Tidy keeps safe by itself.
#[derive(Clone, Debug, PartialEq)]
struct Games { many: usize, to: Option<String> }

struct Toast {
    words: String,
    bad: bool,
    /// None until it's first seen.
    since: Option<Instant>,
}

impl Toast {
    fn long(&self) -> f32 { if self.bad { 5.0 } else { 2.2 } }
    fn is_over(&self) -> bool { self.since.is_some_and(|since| since.elapsed().as_secs_f32() > self.long()) }
}

pub struct App {
    ctx: egui::Context,
    window: Window,
    folder: PathBuf,
    machine: Arc<dyn Machine>,
    events: mpsc::Receiver<Event>,
    tell: mpsc::Sender<News>,
    news: mpsc::Receiver<News>,
    prefs: Prefs,
    /// They're there, but something else had them open. Until they've been read nothing's saved, or that would take their place.
    unread: bool,
    /// Whether something has to be written down once it closes, such as that the icon was pressed somewhere else.
    elsewhere: bool,

    /// The apps that are on this PC. None until it's been looked.
    found: Option<HashMap<Tool, Found>>,
    games: Option<Games>,
    checking: bool,
    /// What's being got right now, and how far that is.
    getting: HashMap<Tool, Arc<Progress>>,
    removing: HashSet<Tool>,
    /// What's being got without anyone asking for it, and which versions were tried like that. Each is only tried once.
    unasked: HashSet<Tool>,
    tried: HashMap<Tool, String>,
    smooth: smooth_page::Smooth,
    keeping: keeping::Keeping,
    first: first_page::Picking,
    moving: move_page::Moving,
    /// How many things are being done on the side.
    busy: Arc<AtomicUsize>,

    /// New versions of Kit itself.
    updates: renew::Updates,
    page: Page,
    /// The page that was drawn last, to see it turn.
    drawn: Page,
    /// How long ago the window turned to its page, in seconds. None once everything on it is in place.
    entering: Option<f32>,
    panel: Option<window::Panel>,
    toast: Option<Toast>,
    /// What the button at the top of the list said before, and what it says now.
    faces: [apps_page::Face; 2],
    along: bool,
    /// Whether the first pages open as soon as the popup has been drawn once.
    welcome: bool,

    unseen: bool,
    hushed: bool,
    open: bool,
    opened: Instant,
    had_focus: bool,
    size: Vec2,
    /// How much smaller the window is drawn to fit its screen, and at which scale that was. None until it's needed.
    fit: Option<(f32, f32)>,
    /// For tests and pictures: the time it is, and the room there is.
    frozen: Option<u64>,
    room: Option<(i32, i32)>,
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
        // One that's made up replaces nothing.
        if !app.machine.pretends() { app.updates = notice::begin(&cc.egui_ctx, NAME, VERSION, &["settings.json"]) }
        app.speak();
        pull::remember(&platform::data_folder());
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
            // Otherwise the first page asks for it.
            if app.prefs.damaged { platform::notify(tray_picture(), "Kit’s settings were damaged".into(), "Pick again where copies go".into()) }
            app.watch();
        } else {
            app.watch();
            motion::settle(app.prefs.still);
            (app.unseen, app.open, app.welcome) = (false, true, !app.prefs.started && !app.unread);
            app.refresh();
            app.asks_again();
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
        let prefs = Prefs::load(&folder.join("settings.json"));
        let takes = machine.takes_smooth();
        Self {
            ctx,
            window,
            unread: prefs.is_err(),
            elsewhere: false,
            prefs: prefs.unwrap_or_default(),
            updates: notice::asleep(NAME, VERSION, &folder),
            folder,
            machine,
            events,
            tell,
            news,
            found: None,
            games: None,
            checking: false,
            getting: HashMap::new(),
            removing: HashSet::new(),
            unasked: HashSet::new(),
            tried: HashMap::new(),
            smooth: smooth_page::Smooth { takes, ..Default::default() },
            keeping: Default::default(),
            first: Default::default(),
            moving: Default::default(),
            busy: Default::default(),
            page: Page::Main,
            drawn: Page::Main,
            entering: None,
            panel: None,
            toast: None,
            faces: Default::default(),
            along: false,
            welcome: false,
            unseen: true,
            hushed: false,
            open: false,
            opened: Instant::now(),
            had_focus: false,
            size: Vec2::ZERO,
            fit: None,
            frozen: None,
            room: None,
            #[cfg(test)]
            heard: Default::default(),
        }
    }

    fn now(&self) -> u64 {
        self.frozen.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs())
    }

    /// A time that was written down. One that's still to come is from when the clock was wrong, and then nobody knows: 0.
    fn past(&self, at: u64) -> u64 { if at > self.now() + 60 { 0 } else { at } }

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
        self.aside(move |machine| News::Looked(machine.look(&seen), games(machine), machine.smooth()));
    }

    fn looked(&mut self, found: HashMap<Tool, Found>) {
        let seen: HashMap<Tool, PathBuf> = found.iter().map(|(tool, found)| (*tool, found.exe.clone())).collect();
        self.found = Some(found);
        // One on a drive that's away is remembered.
        if seen.iter().any(|(tool, exe)| self.prefs.seen.get(tool) != Some(exe)) {
            self.prefs.seen.extend(seen);
            self.keep_prefs();
        }
    }

    fn get(&self, tool: Tool) -> Option<&Found> { self.found.as_ref()?.get(&tool) }

    fn is_here(&self, tool: Tool) -> bool { self.get(tool).is_some() }

    /// The newer version of an app that's on this PC. One that's to stay as it is, such as someone's own build, never has one.
    fn newer(&self, tool: Tool) -> Option<&Newer> {
        let found = self.get(tool).filter(|_| !self.prefs.stays.contains(&tool))?;
        self.prefs.newest.get(&tool).filter(|newer| is_newer(&newer.version, &found.version))
    }

    fn updates(&self) -> Vec<Tool> { Tool::ALL.into_iter().filter(|tool| self.newer(*tool).is_some()).collect() }

    /// Whether an app is being updated, removed or put back to how it was. Until that's done nothing else happens to it.
    fn is_changing(&self, tool: Tool) -> bool { self.getting.contains_key(&tool) || self.removing.contains(&tool) || self.keeping.going_back == Some(tool) || self.moving.trip.as_ref().is_some_and(|trip| trip.is_going() && trip.old.apps.contains(&tool)) }

    // ------------------------------------------------------------ getting, opening, removing

    /// Gets the newest version of an app, or its first one. `along` says whether a new one starts with Windows.
    fn fetch(&mut self, tool: Tool, along: Option<bool>) {
        if !self.machine.can_get() {
            // Nothing can be checked without a key, so it's up to whoever's there.
            self.machine.page(&tool.page());
            return;
        }
        if self.is_changing(tool) { return }
        self.toast = None;
        let progress = Arc::new(Progress { unasked: self.unasked.contains(&tool), ..Default::default() });
        self.getting.insert(tool, progress.clone());
        let (there, folder) = (self.get(tool).map(|found| found.exe.clone()), self.prefs.install.clone().unwrap_or_else(|| self.machine.usual()));
        self.aside(move |machine| {
            let end = machine.get(tool, there.as_deref(), &folder, &progress).and_then(|exe| {
                if let Some(along) = along { machine.set_along(tool, &exe, along)? }
                Ok(exe)
            });
            News::Got(tool, end)
        });
    }

    /// Kit itself is put in place once the others are.
    fn fetch_all(&mut self) {
        self.updates().into_iter().for_each(|tool| self.fetch(tool, None));
        if self.own_waits() { self.updates.get() }
    }

    /// Whether there's a newer Kit, also one that was put off or is on its way.
    fn own_newer(&self) -> bool { self.updates.release().is_some() }

    /// Whether there's a newer Kit that only has to be pressed.
    fn own_waits(&self) -> bool {
        use renew::Stage;
        self.own_newer() && !self.updates.is_put_off() && matches!(self.updates.stage(), Stage::Found | Stage::Quiet | Stage::Trouble(_) | Stage::Done)
    }

    /// Whether new versions may be put in place by themselves just now. Not while Kit is open: then it's up to whoever is looking at it.
    fn may_renew(&self) -> bool {
        self.prefs.renew && self.machine.can_get() && !self.machine.is_busy() && !self.open && self.panel.is_none()
            && self.keeping.copying.is_none() && self.keeping.going_back.is_none() && self.moving.trip.is_none()
    }

    /// Looks at what's here first, since apps also get newer without Kit. What can't be done now is looked at again within the hour.
    fn renew(&mut self) {
        if !self.may_renew() { return }
        let seen = self.prefs.seen.clone();
        self.aside(move |machine| News::Renew(machine.look(&seen)));
    }

    /// Whether new versions come by themselves. Kit asks about itself for as long then, if it doesn't already.
    fn set_renew(&mut self, on: bool) {
        self.prefs.renew = on;
        self.speak();
        if on && !self.updates.on() {
            self.prefs.own = true;
            self.updates.turn(true);
        } else if !on && std::mem::take(&mut self.prefs.own) {
            self.updates.turn(false);
        }
        if on { self.check(false) }
    }

    /// Only those that nobody's using.
    fn renew_these(&mut self, found: HashMap<Tool, Found>) {
        self.looked(found);
        if !self.may_renew() { return }
        for tool in self.updates() {
            let Some(version) = self.newer(tool).map(|newer| newer.version.clone()) else { continue };
            if self.is_changing(tool) || self.tried.get(&tool) == Some(&version) || self.machine.in_use(tool) { continue }
            self.tried.insert(tool, version);
            self.unasked.insert(tool);
            self.fetch(tool, None);
        }
        // Kit itself comes last, as it starts anew.
        if self.getting.is_empty() && self.updates.stage() == renew::Stage::Found { self.updates.get() }
    }

    /// `sure` is whether someone pressed for it. Then Kit asks about itself as well, which it does by itself otherwise.
    fn check(&mut self, sure: bool) {
        if self.checking || !self.machine.can_get() { return }
        self.checking = true;
        if sure { self.toast = None }
        let own = sure.then(|| self.updates.asker());
        self.aside(move |machine| std::thread::scope(|both| {
            let own = own.map(|own| both.spawn(own));
            News::Newest(sure, machine.newest(), own.map(|own| own.join().unwrap_or_else(|_| Err("That didn’t work".into()))))
        }));
    }

    fn start(&mut self, tool: Tool) {
        if self.is_changing(tool) { return }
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
        if self.is_changing(tool) { return }
        let Some(exe) = self.get(tool).map(|found| found.exe.clone()) else { return };
        self.removing.insert(tool);
        self.aside(move |machine| {
            let end = (|| {
                let _under_way = ending::under_way().ok_or("Kit is closing")?;
                let was_running = machine.stop(tool, Some(&exe))?;
                if let Err(why) = machine.recycle(&exe) {
                    if let Some(exe) = was_running { let _ = machine.open(&exe, true); }
                    return Err(why);
                }
                machine.set_along(tool, &exe, false)
            })();
            News::Removed(tool, end)
        });
    }

    fn take_news(&mut self) {
        while let Ok(news) = self.news.try_recv() {
            match news {
                News::GotSmooth(end) => self.got_smooth(end),
                News::SmoothGone(end) => self.smooth_gone(end),
                News::Looked(found, games, smooth) => {
                    self.looked(found);
                    self.smooth.here = smooth;
                    self.games = games;
                    self.ask_if_sent();
                }
                News::Renew(found) => self.renew_these(found),
                News::Offers(offers) => self.offered(offers),
                News::Newest(sure, end, own) => {
                    self.checking = false;
                    match end {
                        Ok((mut newest, silent)) => {
                            // What was known about those that couldn't be asked about still counts, and it's tried again soon.
                            for tool in &silent { if let Some(before) = self.prefs.newest.remove(tool) { newest.insert(*tool, before); } }
                            self.prefs.newest = newest;
                            if silent.is_empty() { self.prefs.checked = self.now() }
                            self.keep_prefs();
                            let silent: Vec<_> = silent.iter().map(|tool| tool.name()).chain(own.is_some_and(|own| own.is_err()).then_some(NAME)).collect();
                            if sure && !silent.is_empty() {
                                self.say_bad(if let [one] = silent[..] { format!("{one} couldn’t be checked") } else { format!("{} apps couldn’t be checked", silent.len()) });
                                continue;
                            }
                            // Without a single signed version nobody can say that it's the newest that's here.
                            if sure && self.updates().is_empty() && !self.own_newer() { self.say(if self.prefs.newest.is_empty() { "No updates yet" } else { "Everything is up to date" }) }
                        }
                        Err(why) if sure => self.say_bad(why),
                        Err(_) => {}
                    }
                    if !sure { self.renew() }
                }
                News::Got(tool, end) => {
                    self.getting.remove(&tool);
                    let unasked = self.unasked.remove(&tool);
                    let used = unasked && end.as_ref().is_err_and(|why| why == USED);
                    if used { self.tried.remove(&tool); }
                    if unasked && !used { self.renew() }
                    // What's there now is the newest, also if an even newer one was taken back.
                    if end.is_ok() && self.prefs.newest.remove(&tool).is_some() { self.keep_prefs() }
                    match end {
                        // The list shows which ones are new. If it didn't work it's still there to be pressed, and then it says why.
                        Ok(_) if unasked => {
                            self.prefs.fresh.retain(|other| *other != tool);
                            self.prefs.fresh.push(tool);
                            self.keep_prefs();
                        }
                        Err(_) if unasked => {}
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
                    self.removing.remove(&tool);
                    match end {
                        Ok(()) => {
                            if let Some(found) = &mut self.found { found.remove(&tool); }
                            self.prefs.seen.remove(&tool);
                            self.keep_prefs();
                            self.leave_view();
                            self.say(format!("{} is in the {}", tool.name(), popup::here("Recycle Bin", "trash")));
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
                News::Moved(from, to) => if let Some(place) = self.prefs.place.as_mut().filter(|place| place.path == from) {
                    place.path = to;
                    self.keep_prefs();
                },
                News::Copying(tool) => (self.keeping.copying, self.keeping.looks) = (Some(tool), 0),
                News::Copied(tool, to, end) => {
                    // What went to a place that isn't the one any more says nothing about this one.
                    if self.prefs.place.as_ref().is_some_and(|place| place.path == to) { self.copied(tool, end) }
                }
                News::CopiedAll(sure) => self.copied_all(sure),
                News::Sent(path, known) => self.known(&path, known),
                News::Told => self.told(),
                News::Copies(tool, copies) => self.seen_copies(tool, copies),
                News::WentBack(tool, end) => self.went_back(tool, end),
                News::Stuck(tools) => self.moving.stuck = tools,
                News::Olds(sure, olds) => self.found_olds(sure, olds),
                News::Bringing(tool, progress) => self.bringing(tool, progress),
                News::Brought(tool, end) => self.brought(tool, end),
                News::BroughtAll(found) => self.brought_all(found),
                News::Unlocked(end) => self.unlocked_moving(end),
                News::PasswordSet(end) => self.password_set(end),
                News::PasswordGone(end) => self.password_gone(end),
            }
        }
    }

    // ------------------------------------------------------------ what comes in from outside

    /// Whether the card that asks about new versions is there this time. What's said here goes for all of the apps, so it isn't asked again
    /// where that's settled already, nor before the first pages.
    fn asks_again(&self) {
        if self.prefs.started {
            notice::opened(&self.ctx, &self.updates, (!cfg!(test)).then(platform::room));
        }
    }

    /// Nor do the others ask then. Not where Kit can't get them, such as on Linux: there each of them sees to itself, and so does Kit.
    fn speak(&self) {
        if self.prefs.looks() && self.machine.can_get() { self.updates.speaks_for_all() }
    }

    fn answer(&mut self, answer: renew::Answer) {
        if !self.machine.can_get() { return self.updates.answer(answer) }
        self.updates.answer(renew::Answer::No);
        match answer {
            renew::Answer::Itself => self.set_renew(true),
            renew::Answer::Tell => {
                self.prefs.check = true;
                self.updates.turn(true);
                self.check(false);
            }
            renew::Answer::No => {}
        }
        self.updates.speaks_for_all();
        self.keep_prefs();
        self.watch();
    }

    /// How much higher the window is for it.
    fn extra(&self) -> f32 {
        if self.page == Page::Main { notice::extra(&self.ctx, self.whole().y - 2.0 * ROOM) } else { 0.0 }
    }

    fn take_events(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            // The wheel leads to the settings as the menu does, without showing that.
            let wheel = event == Event::Middle;
            if wheel && self.panel.is_some() {
                continue;
            }
            let event = if wheel { Event::Opened { menu: true } } else { event };
            if matches!(event, Event::Opened { .. } | Event::Keys | Event::Due) { self.read_again() }
            match event {
                Event::Opened { .. } | Event::Keys => {
                    // The menu was asked for while the window was open.
                    if self.panel.is_some() {
                        self.put_away();
                        self.panel = None;
                    }
                    // What it says is in here too.
                    card::take_back();
                    motion::settle(self.prefs.still);
                    self.page = if event == (Event::Opened { menu: true }) { Page::Menu } else { Page::Main };
                    // If it closed with a button held down, nobody heard it being let go.
                    self.ctx.input_mut(|i| i.pointer = Default::default());
                    (self.hushed, self.unseen, self.open) = (false, true, true);
                    self.clear_toast();
                    (self.opened, self.had_focus) = (Instant::now(), false);
                    if !self.machine.pretends() { self.along = platform::starts_with_windows() }
                    self.refresh();
                    self.keeping.asks = 0;
                    self.asks_again();
                    // Written down once it closes: saving takes a moment, and the popup would come that much later.
                    let here = platform::anchor();
                    self.elsewhere |= self.prefs.anchor != here;
                    self.prefs.anchor = here;
                }
                Event::Shown => {
                    self.unseen = false;
                    self.drawn = self.page;
                    motion::begin(&self.ctx, opening());
                    self.sound(Sound::Open);
                }
                Event::Beside if self.panel.is_some() => {}
                Event::Beside => self.close(),
                Event::Closed => {
                    self.put_away();
                    self.keep_place();
                }
                Event::Due => {
                    // It's awake now anyway, so a lost icon never stays away for long.
                    platform::check_icon();
                    self.looked_after();
                    self.copy_if_due();
                    self.ask_if_wanted();
                    if self.prefs.looks() && self.now().saturating_sub(self.past(self.prefs.checked)) >= DAY { self.check(false) } else { self.renew() }
                    self.watch();
                }
                Event::Middle | Event::Locked => {}
            }
            if wheel {
                self.open_window(window::Section::Settings, window::View::All);
            }
        }
        self.take_news();
    }

    fn is_watching(&self) -> bool { self.unread || self.copies_by_itself() || self.next_ask().is_some() || self.prefs.looks() && self.machine.can_get() }

    /// Wakes up when something's due, and once an hour at least, but only if there's something to do then.
    fn watch(&self) { if self.is_watching() { platform::wake_in(self.next_look()) } }

    /// In how many milliseconds to look again whether something's due. Asking twice puts nothing off.
    fn next_look(&self) -> u32 {
        if self.unread || self.found.is_none() { return STARTED }
        let check = (self.prefs.looks() && !self.checking && self.machine.can_get()).then(|| (self.past(self.prefs.checked) + DAY).saturating_sub(self.now()));
        let next = check.into_iter().chain(self.next_copy()).min();
        let next = next.map_or(HOUR, |next| next.saturating_mul(1000).clamp(STARTED.into(), HOUR.into()) as u32);
        self.next_ask().map_or(next, |ask| next.min(ask as u32 * 1000))
    }

    fn read_again(&mut self) {
        if !self.unread { return }
        let Ok(prefs) = Prefs::load(&self.folder.join("settings.json")) else { return };
        (self.prefs, self.unread) = (prefs, false);
        self.watch();
    }

    fn keep_prefs(&mut self) {
        // A new version that's starting has the files to itself.
        if platform::is_aside() { return }
        if self.unread {
            // What was just changed is lost, and not everything else.
            self.read_again();
            if self.unread { self.say_bad("Kit’s settings can’t be read just now") }
            return;
        }
        self.elsewhere = false;
        if let Err(why) = self.prefs.save(&self.folder.join("settings.json")) { self.say_bad(format!("Not saved. {why}")) }
    }

    /// What went wrong isn't covered by something else that worked.
    fn say(&mut self, words: impl Into<String>) {
        if self.toast.as_ref().is_some_and(|toast| toast.bad && !toast.is_over()) { return }
        self.toast = Some(Toast { words: words.into(), bad: false, since: None });
    }

    fn say_bad(&mut self, words: impl Into<String>) {
        self.sound(Sound::No);
        self.toast = Some(Toast { words: words.into(), bad: true, since: None });
    }

    /// What went wrong while nothing was open still has to be seen.
    fn clear_toast(&mut self) { self.toast = self.toast.take().filter(|toast| toast.bad && toast.since.is_none()) }

    fn sound(&self, sound: Sound) {
        if self.prefs.sounds > 0 {
            sound.play(self.prefs.sounds.min(100));
            #[cfg(test)]
            self.heard.borrow_mut().push(sound);
        }
    }

    // ------------------------------------------------------------ a frame

    /// Whether a new version of Kit can take over: not while it's getting, removing or copying anything, or looking at what's there.
    fn is_free(&self) -> bool {
        self.getting.is_empty() && self.removing.is_empty() && !self.smooth.is_changing() && self.keeping.copying.is_none() && self.keeping.going_back.is_none() && self.busy.load(Relaxed) == 0
    }

    /// Windows, or someone with Alt and F4, wants the window gone. The program stays.
    fn answer_close(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close();
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        notice::drawn(&ctx);
        pull::begin(&ctx, popup_page::WIDEST);
        if !self.is_pulled() {
            pull::plain();
        }
        self.answer_close(&ctx);
        let zoom = self.zoom(&ctx);
        ctx.set_zoom_factor(zoom);
        if self.panel.is_some() {
            self.draw_window(ui);
            if self.panel.is_some() {
                let size = (WINDOW * ctx.native_pixels_per_point().unwrap_or(1.0) * zoom).round();
                self.window.centre((size.x as i32, size.y as i32));
            }
            return;
        }
        let whole = self.whole();
        let extra = self.extra();
        let window = whole + vec2(0.0, extra);
        let all = Rect::from_min_size(pull::corner(&ctx, window).unwrap_or(pos2(menu::across(&ctx, whole.x), 0.0)), window).shrink(ROOM);
        let sheet = notice::beside(&ctx, all, extra);
        let asks = notice::card_at(&ctx, all);
        // Before the input is looked at, as this may ask the context something too.
        let pulls = self.limits().is_some();
        let (focused, escape, beside) = ctx.input(|i| {
            let beside = i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|at| !sheet.contains(at) && !(self.page == Page::Main && (notice::on_badge(&self.updates, sheet, at) || pulls && pull::holds(i, sheet, at))) && !asks.is_some_and(|card| card.contains(at)));
            (i.viewport().focused == Some(true), i.key_pressed(Key::Escape), beside)
        });
        let left = !focused && self.had_focus && self.opened.elapsed() > Duration::from_millis(250);
        if focused && !self.had_focus {
            self.had_focus = true;
            platform::has_focus();
        }
        // From the new version it's back to the popup first.
        let back = escape && self.page == Page::News;
        if back { self.page = Page::Main }
        let gone = escape && !back || beside || left;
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
            let up = vec2(0.0, motion::near(ui.ctx(), 8.0 * (1.0 - open)));
            let (sheet, all) = (sheet.translate(up), all.translate(up));
            ui.multiply_opacity(open);
            look::sheet(ui.painter(), sheet);
            // Another page of the popup comes in while its box is already there.
            let mut page = part(ui, ui.max_rect());
            page.multiply_opacity(flip);
            let whole = std::mem::replace(ui, page);
            let page = self.page;
            match page {
                Page::Menu => self.menu(ui, sheet),
                Page::Main => {
                    self.main(ui, sheet);
                    if notice::badge(ui, sheet, &self.updates) { self.page = Page::News }
                }
                Page::News => if !notice::page(ui, sheet, &self.updates, NAME, mark) { self.page = Page::Main },
            }
            *ui = whole;
            self.draw_toast(ui, sheet, false);
            if page == Page::Main && self.page == Page::Main && self.panel.is_none()
                && let Some(limits) = self.limits()
            {
                pull::edges(ui, sheet, limits, |at| notice::on_badge(&self.updates, sheet, at));
            }
            if page == Page::Main && self.page == Page::Main && self.panel.is_none()
                && let Some(answer) = notice::ask(ui, all, if self.machine.can_get() { "your apps" } else { NAME }, mark)
            {
                self.answer(answer);
            }
        });
        if self.welcome && !gone {
            // What's in the places says which page comes first. One that doesn't answer isn't waited for.
            if self.moving.olds.is_none() && self.opened.elapsed() < Duration::from_secs(3) {
                self.look_for_olds(None);
                ctx.request_repaint_after(Duration::from_millis(100));
            } else {
                self.welcome = false;
                self.open_first();
            }
        } else if gone { self.welcome = false }
        if self.panel.is_some() {
            // It becomes another window from the next frame on.
            return;
        }
        let size = (if gone { whole } else { self.whole() }) + vec2(0.0, self.extra());
        let size = (size * ctx.pixels_per_point()).round();
        if size != self.size {
            self.size = size;
            ctx.request_repaint();
        }
        if !self.hushed { pull::place(self.window, (size.x as i32, size.y as i32)) }
    }

    /// 1, or less if the window would be bigger than what's free of its screen. The popup always fits.
    fn zoom(&mut self, ctx: &egui::Context) -> f32 {
        if self.panel.is_none() { self.fit = None; return 1.0 }
        let scale = ctx.native_pixels_per_point().unwrap_or(1.0);
        if let Some((zoom, _)) = self.fit.filter(|(_, at)| *at == scale) { return zoom }
        let (wide, high) = self.room.or_else(|| self.window.room()).unwrap_or((i32::MAX, i32::MAX));
        let zoom = (wide as f32 / (WINDOW.x * scale)).min(high as f32 / (WINDOW.y * scale)).clamp(0.3, 1.0);
        self.fit = Some((zoom, scale));
        zoom
    }

    /// At the bottom of the popup, and beside the title of the big window.
    /// What there is to say, and for how many seconds it's been there. It counts from when it's first seen.
    fn toast_now(&mut self, ctx: &egui::Context) -> Option<(&Toast, f32)> {
        if !self.open || self.unseen { return None }
        self.toast = self.toast.take().filter(|toast| !toast.is_over());
        let toast = self.toast.as_mut()?;
        let (long, gone) = (toast.long(), toast.since.get_or_insert_with(Instant::now).elapsed().as_secs_f32());
        ctx.request_repaint_after(Duration::from_secs_f32((long - 0.2 - gone).max(0.016)));
        Some((toast, gone))
    }

    fn draw_toast(&mut self, ui: &egui::Ui, area: Rect, up: bool) {
        let Some((toast, gone)) = self.toast_now(ui.ctx()) else { return };
        let long = toast.long();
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
        pull::let_go();
        self.put_away();
        if self.panel.take().is_some() {
            self.window.gather();
            self.page = Page::Main;
        } else {
            self.window.hide();
        }
        self.keep_place();
    }

    /// Once nothing is seen any more, as a checked save takes its time.
    fn keep_place(&mut self) {
        if self.elsewhere { self.keep_prefs() }
    }

    fn put_away(&mut self) {
        // They were on the list just now.
        if self.panel.as_ref().is_some_and(|panel| panel.section == window::Section::Apps) && !std::mem::take(&mut self.prefs.fresh).is_empty() { self.keep_prefs() }
        (self.had_focus, self.open) = (false, false);
        (self.first.film, self.smooth.film) = (None, None);
        self.forget_typed();
        self.updates.seen();
        self.machine.rest();
    }

    fn open_window(&mut self, section: window::Section, view: window::View) {
        self.panel = Some(window::Panel::at(section, view));
        (self.page, self.open) = (Page::Main, true);
        self.clear_toast();
        self.arrive();
        self.window.spread();
        self.size = Vec2::ZERO;
        self.ctx.request_repaint();
    }

    fn flip_along(&mut self) {
        if self.machine.pretends() {
            self.along = !self.along;
            return;
        }
        if self.machine.may_start_along() && platform::set_starts_with_windows(!self.along).is_err() { self.say_bad(popup::here("Windows refused that", "That couldn’t be changed")) }
        self.along = platform::starts_with_windows();
    }

    /// What mustn't be left halfway comes to its end first.
    fn quit(&mut self) {
        self.close();
        #[cfg(test)]
        if monkey_tests::STAYS.load(Relaxed) { return }
        ending::leave();
    }
}

impl eframe::App for App {
    /// Also runs while the popup is hidden, and then nothing is drawn that could say no to being closed.
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.answer_close(ctx);
        // A new version is taking over, and whatever comes in is for that one.
        if platform::is_aside() { return }
        self.take_events();
        // Where Kit gets the others it comes last, and that's seen to in `renew_these`.
        notice::tend(&self.updates, NAME, self.is_free(), !self.machine.can_get());
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) { self.draw(ui) }

    /// A window doesn't always say that it got the keyboard, such as when it had it before anyone listened. Then a box takes what's
    /// typed, but nothing shows that it does. So Windows is asked.
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        input.focused |= input.viewport().focused == Some(true);
        // Cutting would lose the password, as nothing of it is copied. Windows' own boxes don't cut either.
        input.events.retain(|event| !matches!(event, egui::Event::Cut));
        for event in &mut input.events {
            // The end of a line that came along would count as a space.
            if let egui::Event::Paste(words) = event { words.truncate(words.trim_end_matches(['\r', '\n']).len()) }
        }
        #[cfg(windows)]
        if !cfg!(test) && input.viewport().visible() != Some(false) { input.focused |= kit::win::has_keyboard() }
    }

    /// Whatever is copied would go to Windows' clipboard, where every program can read it. The only boxes are those for the moving password.
    fn output_hook(&mut self, _: &egui::Context, output: &mut egui::FullOutput) {
        output.platform_output.commands.retain(|command| !matches!(command, egui::OutputCommand::CopyText(_)));
    }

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

/// A list that may be longer than its room. The wheel moves it over `area`, and so does the keyboard, to what it's on. Gives back how
/// far down it is.
fn roll(ui: &egui::Ui, id: Id, scroll: &mut f32, area: Rect, all: f32, step: f32) -> f32 {
    let more = (all - area.height()).max(0.0);
    let (seen, on) = (id.with("on"), ui.memory(|m| m.focused()));
    let (was_on, was_at) = ui.data(|d| d.get_temp::<(Option<Id>, f32)>(seen)).unwrap_or_default();
    // What's cut off at an edge is in the list, and all else isn't.
    if on != was_on && let Some(rect) = on.and_then(|on| ui.ctx().read_response(on)).filter(|answer| answer.interact_rect != answer.rect).map(|answer| answer.rect) {
        let (top, bottom) = (rect.top() - area.top() + was_at, rect.bottom() - area.top() + was_at);
        // A little of the next one shows too.
        *scroll = scroll.min(top - step / 4.0).max(bottom + step / 4.0 - area.height());
    }
    if more > 0.0 && ui.rect_contains_pointer(area) { *scroll -= notches(ui.ctx()) * step }
    *scroll = scroll.clamp(0.0, more);
    let at = motion::follow(ui.ctx(), id, *scroll, motion::QUICK).min(more);
    ui.data_mut(|d| d.insert_temp(seen, (on, at)));
    at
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
        Some(Spot::Drive(_)) => sign(painter, middle, Icon::Drive, size * 0.62, ICON),
        Some(Spot::Folder) => sign(painter, middle, Icon::Folder, size * 0.62, ICON),
        None => sign(painter, middle, Icon::Shield, size * 0.62, ICON),
    }
}

/// Where the copies go, with how far they are on the corner of it, as on the card by the clock.
fn sender(painter: &Painter, middle: Pos2, size: f32, said: &keeping::Summary) {
    spot(painter, middle, size, said.kind);
    let Some(way) = said.way else { return };
    let (middle, radius) = (middle + Vec2::splat(size * 0.42), size * 0.21);
    painter.circle_filled(middle, radius + 2.4, look::PANEL);
    way.mark(painter, middle, radius);
}
