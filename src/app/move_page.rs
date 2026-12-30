//! Moving to a new PC: the password that's set on the old one, and bringing everything back on the new one.

use super::*;
use super::{keeping::{copy, when}, window::{EDGE, Section, TOP, View}};
use kit::{backup::Moving as With, moving::{self, Closed, Here, Key as MovingKey, Old}, strength::{self, Strength}};
use zeroize::{Zeroize, Zeroizing};

/// The screens of the two PCs, and the logos on them.
const SCREEN: Vec2 = vec2(262.0, 164.0);
const SIDE: f32 = 74.0;
const HIGH: f32 = 132.0;
const LOGO: f32 = 44.0;
const SPACE: f32 = 12.0;
/// How long one is in the middle at least, or nobody would see what's happening.
const SEEN: Duration = Duration::from_millis(420);
/// Below that it could be guessed by someone who has the folder with the copies.
const ENOUGH: Strength = Strength::Good;

#[derive(Default)]
pub struct Moving {
    /// Whether a password was set on this PC.
    pub on: bool,
    /// Those whose newest copy couldn't be made ready.
    pub stuck: Vec<Tool>,
    /// Copies of other PCs. None until it's been looked.
    pub olds: Option<Vec<(Place, Old)>>,
    looking: bool,
    /// Which of them.
    pub at: usize,
    pub first: Zeroizing<String>,
    pub again: Zeroizing<String>,
    pub shown: bool,
    /// What's wrong with what was typed.
    wrong: Option<String>,
    /// Something's being worked out from the password.
    pub working: bool,
    /// The password is set, and there's to be another one.
    change: bool,
    fresh: bool,
    pub trip: Option<Trip>,
    /// Whether the page with the places is asked where copies are, and not where they should go.
    pub coming: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step { Going, Password, Done }

/// One that's under way.
pub struct Trip {
    place: Place,
    pub old: Old,
    pub step: Step,
    pub now: Option<(Tool, Arc<Progress>)>,
    pub done: Vec<Tool>,
    failed: Vec<(Tool, String)>,
    /// Those whose locked part stayed behind.
    left: Vec<Tool>,
    missed: usize,
    key: Option<MovingKey>,
}

impl Trip {
    fn new(place: Place, old: Old) -> Self { Self { place, old, step: Step::Going, now: None, done: vec![], failed: vec![], left: vec![], missed: 0, key: None } }

    pub fn is_going(&self) -> bool { self.step == Step::Going }
}

fn shaken() -> Id { Id::unique("moving refused") }
fn sent(tool: Tool) -> Id { Id::unique(("moving sent", tool)) }
fn landed(tool: Tool) -> Id { Id::unique(("moving landed", tool)) }

/// `Clips and Snap`.
fn named(tools: &[Tool]) -> String {
    match tools {
        [] => String::new(),
        [one] => one.name().into(),
        [first @ .., last] => format!("{} and {}", first.iter().map(|tool| tool.name()).collect::<Vec<_>>().join(", "), last.name()),
    }
}

/// What of these needs the password.
fn secrets(tools: &[Tool]) -> String {
    let all: Vec<&str> = tools.iter().map(|tool| if *tool == Tool::Clips { "Clips’ history" } else { "Snap’s keys" }).collect();
    all.join(" and ")
}

/// Puts one app and what it keeps on this PC.
fn bring(machine: &dyn Machine, old: &Old, tool: Tool, there: Option<PathBuf>, folder: &std::path::Path, place: &Place, now: u64, key: Option<&MovingKey>, progress: &Progress) -> Result<Back, String> {
    let to = machine.keeps(tool);
    let back = {
        let _under_way = ending::under_way().ok_or("Kit is closing")?;
        let was_running = machine.stop(tool, there.as_deref())?;
        let back = (|| {
            // Whatever is here already is copied first.
            if tool.keeps().files.iter().any(|name| to.join(name).exists()) {
                match backup::own(&place.path, &machine.pc(), machine, true).and_then(|own| copy(machine, tool, &own, now, None, true)) {
                    Ok(_) | Err(Trouble::Nothing) => {}
                    Err(Trouble::Full) => return Err(format!("{} is full", place.name())),
                    Err(_) => return Err("What’s here now couldn’t be copied".into()),
                }
            }
            let with = key.map(|key| With { key, guard: machine, only: there.is_some() && old.locked.contains(&tool) });
            // An older one is better than none.
            let mut why = Err("There’s no copy".to_owned());
            for copy in old.copies(tool) {
                why = backup::put_back(tool, &copy, &to, with.as_ref());
                if why.is_ok() { break }
            }
            // Someone who never set anything in Clips has only what's locked. The app comes all the same.
            if why.as_ref().is_err_and(|why| why == backup::ELSEWHERE) { return Ok(Back { left_out: true, ..Back::default() }) }
            why
        })();
        if let Some(exe) = was_running { let _ = machine.open(&exe, true); }
        back?
    };
    if there.is_none() {
        let exe = machine.get(tool, None, folder, progress)?;
        machine.set_along(tool, &exe, old.along(tool))?;
    }
    Ok(back)
}

impl App {
    pub(super) fn moving_file(&self) -> PathBuf { self.folder.join(moving::DOOR) }

    /// Nothing that was typed stays once it's been used or left.
    pub(super) fn forget_typed(&mut self) {
        self.moving.first.zeroize();
        self.moving.again.zeroize();
        (self.moving.shown, self.moving.wrong) = (false, None);
        self.ctx.data_mut(|data| data.remove_by_type::<egui::text_edit::TextEditState>());
    }

    /// Whether a password is set. Asked when it's shown, as Windows may not be ready to say so right after signing in.
    pub(super) fn see_moving(&mut self) { self.moving.on = Here::load(&self.moving_file(), &*self.machine).is_some() }

    // ------------------------------------------------------------ which PCs there are

    /// In every place where copies could be, or in one that was picked.
    pub(super) fn look_for_olds(&mut self, only: Option<Place>) {
        if std::mem::replace(&mut self.moving.looking, true) { return }
        let own = self.prefs.place.clone();
        self.aside(move |machine| {
            let sure = only.is_some();
            let mut places: Vec<Place> = only.map_or_else(|| own.into_iter().chain(machine.offers().into_iter().filter_map(|offer| Some(Place { kind: offer.kind, path: offer.path? }))).collect(), |place| vec![place]);
            let mut seen = HashSet::new();
            places.retain(|place| seen.insert(place.path.clone()));
            let mut all: Vec<(Place, Old)> = places.into_iter().flat_map(|place| {
                let own = backup::find_own(&place.path, &machine.pc(), machine).ok().flatten();
                moving::olds(&place.path, own.as_deref()).into_iter().map(|old| (place.clone(), old)).collect::<Vec<_>>()
            }).collect();
            all.sort_by_key(|(_, old)| std::cmp::Reverse(old.at));
            News::Olds(sure, all)
        });
    }

    pub(super) fn found_olds(&mut self, sure: bool, olds: Vec<(Place, Old)>) {
        (self.moving.looking, self.moving.at) = (false, 0);
        // One that waits for its password comes first.
        if let Some(name) = &self.prefs.waits { self.moving.at = olds.iter().position(|(_, old)| old.name == *name).unwrap_or(0) }
        let none = olds.is_empty();
        self.moving.olds = Some(olds);
        if !sure { return }
        if none { return self.say_bad("There are no copies in there") }
        self.moving.coming = false;
        self.turn_to(Section::Backup, View::Move);
    }

    /// Goes on where it was left, or asks where the copies are if none turned up.
    pub(super) fn come_from_another(&mut self) {
        if self.moving.trip.is_none() && self.moving.olds.as_ref().is_none_or(Vec::is_empty) {
            self.moving.coming = true;
            return self.turn_to(Section::Backup, View::Where);
        }
        self.turn_to(Section::Backup, View::Move);
    }

    // ------------------------------------------------------------ bringing it back

    fn set_off(&mut self, place: Place, old: Old) {
        let waiting = old.waiting().to_vec();
        let tools = old.apps.iter().copied().filter(|tool| !waiting.contains(tool)).collect();
        self.moving.trip = Some(Trip::new(place, old));
        self.sound(Sound::Page);
        self.bring_these(tools);
    }

    fn bring_these(&mut self, tools: Vec<Tool>) {
        let Some(trip) = &mut self.moving.trip else { return };
        trip.step = Step::Going;
        trip.failed.retain(|(tool, _)| !tools.contains(tool));
        trip.left.retain(|tool| !tools.contains(tool));
        let (old, place, key) = (trip.old.clone(), trip.place.clone(), trip.key.clone());
        let there: HashMap<Tool, PathBuf> = self.found.iter().flatten().map(|(tool, found)| (*tool, found.exe.clone())).collect();
        let (folder, now) = (self.prefs.install.clone().unwrap_or_else(|| self.machine.usual()), self.now());
        let (tell, ctx) = (self.tell.clone(), self.ctx.clone());
        self.aside(move |machine| {
            for tool in tools {
                let (progress, since) = (Arc::new(Progress::default()), Instant::now());
                let _ = tell.send(News::Bringing(tool, progress.clone()));
                ctx.request_repaint();
                let end = bring(machine, &old, tool, there.get(&tool).cloned(), &folder, &place, now, key.as_ref(), &progress);
                if !machine.pretends() { std::thread::sleep(SEEN.saturating_sub(since.elapsed())) }
                let _ = tell.send(News::Brought(tool, end));
                ctx.request_repaint();
            }
            News::BroughtAll(machine.look(&HashMap::new()))
        });
    }

    pub(super) fn bringing(&mut self, tool: Tool, progress: Arc<Progress>) {
        motion::begin(&self.ctx, sent(tool));
        if let Some(trip) = &mut self.moving.trip { trip.now = Some((tool, progress)) }
    }

    pub(super) fn brought(&mut self, tool: Tool, end: Result<Back, String>) {
        let Some(trip) = &mut self.moving.trip else { return };
        trip.now = None;
        match end {
            Ok(back) => {
                trip.done.retain(|other| *other != tool);
                trip.done.push(tool);
                trip.missed += back.missed;
                if back.left_out { trip.left.push(tool) }
                motion::begin(&self.ctx, landed(tool));
                self.sound(Sound::Tick);
            }
            Err(why) => trip.failed.push((tool, why)),
        }
    }

    pub(super) fn brought_all(&mut self, found: HashMap<Tool, Found>) {
        self.looked(found);
        let Some(trip) = &mut self.moving.trip else { return };
        let waits = trip.old.waiting().iter().any(|tool| !trip.done.contains(tool) && !trip.failed.iter().any(|(other, _)| other == tool));
        trip.step = if waits { Step::Password } else { Step::Done };
        self.moving.fresh = true;
        let (place, note, name) = (trip.place.clone(), trip.old.note.clone(), trip.old.name.clone());
        // Those with a password on them were skipped, or didn't open.
        let locked = trip.old.waiting().iter().any(|tool| !trip.done.contains(tool) || trip.left.contains(tool));
        self.prefs.waits = locked.then_some(name);
        let nothing = trip.done.is_empty();
        if !self.prefs.started && !nothing {
            if let Some(note) = &note { note.put_in(&mut self.prefs) }
            if self.prefs.renew { self.set_renew(true) }
            self.prefs.started = true;
            if !self.along && note.is_none_or(|note| note.starts()) { self.flip_along() }
        }
        self.keep_prefs();
        if !waits { self.sound(if nothing { Sound::No } else { Sound::Done }) }
        if nothing { return }
        // From now on this PC has copies of its own.
        if self.prefs.place.is_none() { self.move_to(place) } else { self.copy_all(true) }
    }

    /// Works out the key from what was typed. The same password is good for the next move, so this PC gets it too.
    fn unlock_moving(&mut self) {
        let Some(door) = self.moving.trip.as_ref().and_then(|trip| trip.old.door.clone()) else { return };
        if self.moving.working || self.moving.first.is_empty() { return }
        (self.moving.working, self.moving.wrong) = (true, None);
        let (typed, file) = (self.moving.first.clone(), self.moving_file());
        self.aside(move |machine| {
            News::Unlocked(moving::open_door(&door, &typed).inspect(|_| {
                if Here::load(&file, machine).is_some() { return }
                let _ = moving::new_key().and_then(|key| Here { door: moving::door(&key, &typed)?, key }.save(&file, machine));
            }))
        });
    }

    pub(super) fn unlocked_moving(&mut self, end: Result<MovingKey, Closed>) {
        self.moving.working = false;
        match end {
            Ok(key) => {
                self.forget_typed();
                if let Some(trip) = &mut self.moving.trip { trip.key = Some(key) }
                self.see_moving();
                self.go_on();
            }
            Err(why) => {
                self.moving.wrong = Some(match why { Closed::Wrong => "That’s not it", Closed::Damaged => "Its file is damaged", Closed::Newer => "It needs a newer Kit" }.into());
                self.moving.fresh = true;
                motion::begin(&self.ctx, shaken());
                self.sound(Sound::No);
            }
        }
    }

    /// Brings what waited for the password, once nothing's being copied.
    pub(super) fn go_on(&mut self) {
        if self.keeping.copying.is_some() { return }
        let Some(trip) = self.moving.trip.as_ref().filter(|trip| trip.step == Step::Password && trip.key.is_some()) else { return };
        let tools = trip.old.waiting().to_vec();
        self.bring_these(tools);
    }

    /// Those that wait come without what was locked, and that can still follow.
    fn put_off(&mut self) {
        self.forget_typed();
        let Some(trip) = &self.moving.trip else { return };
        let tools: Vec<Tool> = trip.old.waiting().iter().copied().filter(|tool| !self.is_here(*tool)).collect();
        if tools.is_empty() { return self.arrived() }
        self.bring_these(tools);
    }

    fn arrived(&mut self) {
        self.moving.trip = None;
        self.turn_to(Section::Apps, View::All);
    }

    // ------------------------------------------------------------ setting the password

    fn set_password(&mut self) {
        if self.moving.working { return }
        let (first, again) = (&self.moving.first, &self.moving.again);
        if strength::of(first, &[NAME, "moving", &self.machine.pc()]) < ENOUGH { return }
        if first != again {
            self.moving.wrong = Some("They’re not the same".into());
            motion::begin(&self.ctx, shaken());
            return self.sound(Sound::No);
        }
        (self.moving.working, self.moving.wrong) = (true, None);
        let (typed, file) = (first.clone(), self.moving_file());
        self.aside(move |machine| {
            News::PasswordSet((|| {
                let key = match Here::load(&file, machine) { Some(here) => here.key, None => moving::new_key()? };
                Here { door: moving::door(&key, &typed)?, key }.save(&file, machine)
            })())
        });
    }

    pub(super) fn password_set(&mut self, end: Result<(), String>) {
        self.moving.working = false;
        if let Err(why) = end { return self.say_bad(why) }
        self.forget_typed();
        self.moving.change = false;
        self.see_moving();
        self.say("Your copies can move now");
        // Each copy gets what it needs, and the place the password's file.
        if self.keeping.copying.is_some() { self.keeping.again = true } else { self.copy_all(true) }
    }

    /// Takes the password away. The copies stay, and open on this PC as before.
    fn close_moving(&mut self) {
        let Some(place) = self.prefs.place.clone() else { return };
        if self.moving.working || self.keeping.copying.is_some() { return }
        self.moving.working = true;
        let file = self.moving_file();
        self.aside(move |machine| {
            News::PasswordGone((|| {
                let own = backup::find_own(&place.path, &machine.pc(), machine).ok().flatten().ok_or_else(|| format!("{} isn’t there", place.name()))?;
                moving::close(&own)?;
                std::fs::remove_file(&file).map_err(|why| why.to_string())
            })())
        });
    }

    pub(super) fn password_gone(&mut self, end: Result<(), String>) {
        self.moving.working = false;
        self.see_moving();
        match end { Ok(()) => self.say("Copies stay on this PC"), Err(why) => self.say_bad(why) }
    }

    /// What's said on the button that leads here.
    pub(super) fn moving_words(&self) -> (String, bool) {
        match () {
            _ if self.moving.trip.as_ref().is_some_and(Trip::is_going) => ("Bringing it all back".into(), false),
            _ if self.prefs.waits.is_some() => ("Waits for a password".into(), true),
            _ if self.moving.on && !self.moving.stuck.is_empty() => (format!("{} can’t move yet", named(&self.moving.stuck)), true),
            _ if self.moving.on => ("Ready".into(), false),
            _ => ("Set a password".into(), false),
        }
    }

    // ------------------------------------------------------------ how it looks

    /// A box for a password. True if Enter was pressed in it.
    fn password_box(&mut self, ui: &egui::Ui, rect: Rect, name: &str, hint: &str, again: bool) -> bool {
        let id = Id::unique(("password", name));
        let shake = motion::run(ui.ctx(), shaken(), 0.36).map_or(0.0, |gone| (gone * 44.0).sin() * 5.0 * (1.0 - gone / 0.36));
        let rect = rect.translate(vec2(shake, 0.0));
        let mut inside = part(ui, rect.expand(2.0));
        let bad = motion::turn(ui.ctx(), id.with("bad"), self.moving.wrong.is_some(), motion::QUICK);
        inside.painter().rect_filled(rect, round(11.0), Color32::from_rgb(0x10, 0x12, 0x13));
        draw(inside.painter(), rect.left_center() + vec2(20.0, 0.0), Icon::Lock, 15.0, 1.6, QUIET);
        let eye = pos2(rect.right() - 21.0, rect.center().y);
        let room = Rect::from_min_max(rect.min + vec2(38.0, 0.0), rect.max - vec2(42.0, 0.0));
        let text = if again { &mut self.moving.again } else { &mut self.moving.first };
        let before = text.len();
        let edit = egui::TextEdit::singleline(&mut **text).id(id).password(!self.moving.shown).frame(egui::Frame::NONE).font(medium(14.5)).char_limit(200)
            .hint_text(egui::RichText::new(hint).font(medium(14.0)).color(QUIET)).align(egui::Align2::LEFT_CENTER);
        let answer = inside.put(room, edit);
        if text.len() != before { self.moving.wrong = None }
        if !again && std::mem::take(&mut self.moving.fresh) { answer.request_focus() }
        let on = motion::turn(ui.ctx(), id.with("on"), answer.has_focus(), motion::QUICK);
        let edge = white(28).lerp_to_gamma(BLUE, on).lerp_to_gamma(RED, bad);
        inside.painter().rect_stroke(rect, round(11.0), Stroke::new(1.0 + 0.8 * on.max(bad), edge), egui::StrokeKind::Inside);
        let says = if again { "Show the second one" } else { "Show it" };
        if icon_button(&inside, eye, 28.0, if self.moving.shown { Icon::EyeOff } else { Icon::Eye }, says).clicked() { self.moving.shown = !self.moving.shown }
        answer.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
    }

    pub(super) fn ready_page(&mut self, ui: &egui::Ui, room: Rect) {
        self.back_title(ui, room, "New PC");
        if self.panel.as_ref().is_none_or(|panel| panel.view != View::Ready) { return }
        let ctx = ui.ctx().clone();
        let top = Rect::from_min_size(pos2(room.left(), TOP + 4.0), vec2(room.width(), 160.0));
        blend(ui.painter(), top, 16.0, (Color32::from_rgb(0x27, 0x51, 0x99), Color32::from_rgb(0x4D, 0x41, 0x90)));
        let done = motion::turn(&ctx, Id::unique("moving set"), self.moving.on, motion::SMOOTH);
        for (way, tool) in [(-1.0, Tool::Clips), (1.0, Tool::Snap)] { logo(ui.painter(), top.center() + vec2(way * 86.0, 0.0), 72.0, tool) }
        ui.painter().circle_filled(top.center(), 26.0, white(40).lerp_to_gamma(GREEN, done));
        draw(ui.painter(), top.center(), if self.moving.on { Icon::Tick } else { Icon::Lock }, 26.0, 1.7, Color32::WHITE);
        let left = room.left();
        let foot = WINDOW.y - EDGE - 40.0;
        let line = |y: f32, words: &str, big: bool| { write(ui.painter(), pos2(left, y), words, if big { bold(17.0) } else { medium(13.5) }, room.width(), if big { TEXT } else { QUIET }); };
        if self.prefs.place.is_none() {
            line(top.bottom() + 36.0, "Pick where copies go first", true);
            line(top.bottom() + 61.0, "Then everything can move to a new PC with them.", false);
            if button(ui, Rect::from_min_size(pos2(room.right() - 130.0, foot), vec2(130.0, 40.0)), Id::unique("place first"), "Choose", None, Kind::Blue, true) { return self.turn_to(Section::Backup, View::Where) }
            return self.other_way(ui, pos2(left, foot + 20.0));
        }
        if self.moving.on && !self.moving.change {
            line(top.bottom() + 36.0, "Ready to move", true);
            line(top.bottom() + 61.0, if self.moving.stuck.is_empty() { "Get Kit on the new PC, and it brings everything back." } else { "Open Clips and Snap once, and copy again." }, false);
            let card_at = Rect::from_min_size(pos2(left, top.bottom() + 84.0), vec2(room.width(), 2.0 * 48.0 + 8.0));
            card(ui.painter(), card_at);
            let mut rows = settings::Rows::on(ui, card_at.left(), card_at.top(), card_at.width());
            if rows.button(Icon::Lock, BLUE, "Moving password", &["Change"]).is_some() { (self.moving.change, self.moving.fresh) = (true, true) }
            let sure = self.panel.as_ref().is_some_and(|panel| panel.sure);
            match rows.button(Icon::Screen, GREY, if sure { "Clips and Snap’s keys stay on this PC" } else { "Let copies move" }, if sure { &["Cancel", "Turn off"] } else { &["Turn off"] }) {
                Some(0) if !sure => if let Some(panel) = &mut self.panel { panel.sure = true },
                Some(at) => {
                    if let Some(panel) = &mut self.panel { panel.sure = false }
                    if at == 1 { self.close_moving() }
                }
                None => {}
            }
            return self.other_way(ui, pos2(left, foot + 20.0));
        }
        line(top.bottom() + 32.0, if self.moving.on { "Pick a new moving password" } else { "Pick a moving password" }, true);
        line(top.bottom() + 56.0, "Clips and Snap open on a new PC only with this. Nobody can get it back for you.", false);
        let field = |down: f32| Rect::from_min_size(pos2(left, top.bottom() + down), vec2(room.width(), 44.0));
        self.password_box(ui, field(78.0), "moving", "Moving password", false);
        let strong = (!self.moving.first.is_empty()).then(|| strength::of(&self.moving.first, &[NAME, "moving", &self.machine.pc()]));
        let bars = field(78.0).left_bottom() + vec2(0.0, 13.0);
        let wide = (room.width() - 86.0 - 3.0 * 6.0) / 4.0;
        for n in 0..4 {
            let lit = motion::turn(&ctx, Id::unique(("strong", n)), strong.is_some_and(|strong| strong as usize > n), motion::QUICK);
            let colour = match strong { Some(Strength::Weak) => RED, Some(Strength::Fair) => ORANGE, _ => GREEN };
            ui.painter().rect_filled(Rect::from_min_size(bars + vec2(n as f32 * (wide + 6.0), -2.5), vec2(wide, 5.0)), round(2.5), white(22).lerp_to_gamma(colour, lit));
        }
        if let Some(strong) = strong { write_to(ui.painter(), pos2(room.right(), bars.y), if strong < ENOUGH { "Too easy" } else { strong.word() }, medium(13.0), 84.0, QUIET); }
        let enter = self.password_box(ui, field(148.0), "again", "Once more", true);
        let can = strong.is_some_and(|strong| strong >= ENOUGH) && !self.moving.again.is_empty() && !self.moving.working;
        let yes = Rect::from_min_size(pos2(room.right() - 130.0, foot), vec2(130.0, 40.0));
        if self.moving.working {
            spinner(ui, yes.center(), 26.0, TEXT);
        } else if button(ui, yes, Id::unique("set password"), if self.moving.on { "Change" } else { "Turn on" }, None, Kind::Blue, can) || enter && can {
            self.set_password();
        }
        if let Some(wrong) = &self.moving.wrong { write_to(ui.painter(), pos2(yes.left() - 14.0, foot + 20.0), wrong, medium(13.0), 200.0, WARM); }
        if self.moving.change {
            if words_button(ui, pos2(left, foot + 20.0), "Keep the old one") { self.forget_typed(); self.moving.change = false }
        } else {
            self.other_way(ui, pos2(left, foot + 20.0));
        }
    }

    /// For whoever is on the new PC already.
    fn other_way(&mut self, ui: &egui::Ui, at: Pos2) {
        let words = match (&self.prefs.waits, self.moving.olds.as_deref()) {
            (Some(name), _) => format!("Go on with {name}"),
            (_, Some([(_, old), ..])) => format!("Bring back from {}", old.name),
            _ => "Coming from another PC?".into(),
        };
        if words_button(ui, at, &words) { self.come_from_another() }
    }

    /// Everything goes from the one PC to the other.
    pub(super) fn move_page(&mut self, ui: &egui::Ui, all: Rect) {
        let ctx = ui.ctx().clone();
        let middle = all.center().x;
        // One that was put off goes straight to its password.
        if self.moving.trip.is_none() && let Some(name) = self.prefs.waits.clone() && let Some((place, old)) = self.moving.olds.iter().flatten().find(|(_, old)| old.name == name).cloned() {
            let mut trip = Trip::new(place, old);
            trip.step = Step::Password;
            trip.done = trip.old.apps.iter().copied().filter(|tool| !trip.old.waiting().contains(tool)).collect();
            (self.moving.trip, self.moving.fresh) = (Some(trip), true);
        }
        let Some((place, old, step)) = self.moving.trip.as_ref().map(|trip| (trip.place.clone(), trip.old.clone(), Some(trip.step))).or_else(|| self.moving.olds.as_ref()?.get(self.moving.at).map(|(place, old)| (place.clone(), old.clone(), None))) else {
            spinner(ui, all.center(), 32.0, TEXT);
            return;
        };
        let (done, failed, left, missed) = self.moving.trip.as_ref().map(|trip| (trip.done.clone(), trip.failed.clone(), trip.left.clone(), trip.missed)).unwrap_or_default();
        let whole = failed.is_empty() && left.is_empty() && missed == 0;
        let title = match step {
            None => "Bring it all back?",
            Some(Step::Going) => "Bringing it all back",
            Some(Step::Password) => "Your moving password",
            Some(Step::Done) if done.is_empty() => "Nothing came back",
            Some(Step::Done) if whole => "Everything is back",
            Some(Step::Done) => "Almost everything is back",
        };
        write_mid(ui.painter(), pos2(middle, 66.0), title, bold(24.0), 560.0, TEXT);

        let from = Rect::from_min_size(pos2(all.left() + SIDE, HIGH), SCREEN);
        let to = Rect::from_min_size(pos2(all.right() - SIDE - SCREEN.x, HIGH), SCREEN);
        let state = if step == Some(Step::Done) && !done.is_empty() { "All set" } else { "New" };
        screen(ui.painter(), from, false, &old.name, "Your old PC");
        screen(ui.painter(), to, true, "This PC", if self.prefs.started && step.is_none() { "Now" } else { state });
        let centre = pos2(middle, from.center().y);
        let now = self.moving.trip.as_ref().and_then(|trip| trip.now.clone());
        for (n, tool) in Tool::ALL.into_iter().enumerate() {
            let (start, end) = (slot(from, n), slot(to, n));
            if !old.apps.contains(&tool) { continue }
            let there = enter(self.entering, n + 1);
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(there);
            let is_done = done.contains(&tool);
            let landing = motion::run(&ctx, landed(tool), motion::SMOOTH).map(|gone| motion::ease(gone / motion::SMOOTH));
            let going = now.as_ref().filter(|(other, _)| *other == tool);
            // Nothing's taken from the old one, so it stays there.
            let mut faint = painter.clone();
            faint.multiply_opacity(egui::lerp(1.0..=0.38, motion::turn(&ctx, Id::unique(("moving left", tool)), is_done || going.is_some(), motion::QUICK)));
            logo(&faint, start, LOGO, tool);
            if !is_done || landing.is_some() { ghost(&painter, end) }
            if let Some((_, progress)) = going {
                let gone = motion::run(&ctx, sent(tool), motion::SMOOTH).map_or(1.0, |gone| motion::ease(gone / motion::SMOOTH));
                logo(&painter, start.lerp(centre, gone), LOGO + 6.0 * gone, tool);
                let far = progress.part.load(Relaxed) as f32 / 1000.0;
                if far > 0.0 && gone >= 1.0 { gauge(&painter, centre, 40.0, 3.0, motion::follow(&ctx, Id::unique(("far", tool)), far, motion::QUICK), BLUE) }
                ctx.request_repaint_after(motion::BEAT);
            } else if is_done {
                let at = landing.unwrap_or(1.0);
                logo(&painter, centre.lerp(end, at), LOGO + 6.0 * (1.0 - at), tool);
                if at >= 1.0 {
                    let spot = end + Vec2::splat(LOGO / 2.0 - 2.0) * vec2(1.0, -1.0);
                    let good = !left.contains(&tool);
                    painter.circle_filled(spot, 8.0, if good { GREEN } else { ORANGE });
                    if good { draw(&painter, spot, Icon::Tick, 10.0, 2.6, Color32::WHITE) } else { draw(&painter, spot, Icon::Lock, 9.5, 2.2, Color32::WHITE) }
                }
            }
        }
        if now.is_none() && step != Some(Step::Password) {
            let colour = if step == Some(Step::Done) && !done.is_empty() { GREEN } else { BLUE };
            for (n, lit) in [0.3, 0.6, 1.0].into_iter().enumerate() { ui.painter().circle_filled(centre + vec2(n as f32 * 16.0 - 16.0, 0.0), 3.5, colour.gamma_multiply(lit)); }
        }
        if step == Some(Step::Password) {
            ui.painter().circle_filled(centre, 25.0, BLUE);
            draw(ui.painter(), centre, Icon::Lock, 25.0, 1.7, Color32::WHITE);
        }

        match step {
            None => self.move_asks(ui, all, place, old),
            Some(Step::Going) => {
                let track = Rect::from_center_size(pos2(middle, 444.0), vec2(400.0, 6.0));
                ui.painter().rect_filled(track, round(3.0), white(24));
                let held = if self.moving.trip.as_ref().is_some_and(|trip| trip.key.is_some()) { 0 } else { old.waiting().iter().filter(|tool| !done.contains(tool) && now.as_ref().is_none_or(|(now, _)| now != *tool)).count() };
                let far = motion::follow(&ctx, Id::unique("moving bar"), (done.len() + failed.len()) as f32 / (old.apps.len() - held).max(1) as f32, motion::SMOOTH).min(1.0);
                if far > 0.02 { ui.painter().rect_filled(track.with_max_x(track.left() + track.width() * far), round(3.0), BLUE); }
                if let Some((tool, progress)) = &now {
                    write_mid(ui.painter(), pos2(middle, 474.0), tool.name(), bold(14.5), 300.0, TEXT);
                    let words = if progress.part.load(Relaxed) > 0 { "Getting the app" } else { "Putting back what it kept" };
                    write_mid(ui.painter(), pos2(middle, 495.0), words, medium(13.0), 300.0, QUIET);
                }
            }
            Some(Step::Password) => {
                let field = Rect::from_min_size(pos2(middle - 220.0, 416.0), vec2(300.0, 44.0));
                let enter = self.password_box(ui, field, "moving", "Moving password", false);
                let yes = Rect::from_min_size(field.right_top() + vec2(12.0, 0.0), vec2(128.0, 44.0));
                let busy = self.moving.working || self.moving.trip.as_ref().is_some_and(|trip| trip.key.is_some());
                if busy {
                    spinner(ui, yes.center(), 26.0, TEXT);
                } else if button(ui, yes, Id::unique("unlock moving"), "Open", None, Kind::Blue, !self.moving.first.is_empty()) || enter {
                    self.unlock_moving();
                }
                let (words, ink) = match &self.moving.wrong { Some(wrong) => (wrong.clone(), WARM), None => (format!("It opens {}", secrets(old.waiting())), QUIET) };
                write_mid(ui.painter(), pos2(middle, 487.0), &words, medium(13.5), 500.0, ink);
                let stash = self.get(Tool::Stash).map(|found| found.exe.clone());
                let links: &[&str] = if stash.is_some() { &["Open Stash", "Do this later"] } else { &["Do this later"] };
                match words_row(ui, pos2(middle, 528.0), links) {
                    // This window stays, as what's copied there belongs in here.
                    Some("Open Stash") => if let Some(exe) = stash { self.aside(move |machine| News::Opened(machine.open(&exe, false))) },
                    Some(_) if !busy => self.put_off(),
                    _ => {}
                }
            }
            Some(Step::Done) => {
                let again: Vec<Tool> = failed.iter().map(|(tool, _)| *tool).collect();
                let wide = 150.0;
                let first = Rect::from_center_size(pos2(middle + if again.is_empty() { 0.0 } else { wide / 2.0 + 6.0 }, 438.0), vec2(wide, 42.0));
                if button(ui, first, Id::unique("moved"), "Done", None, if again.is_empty() { Kind::Blue } else { Kind::Quiet }, true) { return self.arrived() }
                if !again.is_empty() && button(ui, first.translate(vec2(-wide - 12.0, 0.0)), Id::unique("move again"), "Try again", None, Kind::Blue, self.keeping.copying.is_none()) { return self.bring_these(again) }
                let own: Vec<Tool> = done.iter().copied().filter(|tool| tool.lock() == Lock::Password).collect();
                let mut lines = vec![];
                match failed.as_slice() {
                    [] => {}
                    [(tool, why)] if why.contains(tool.name()) => lines.push(why.clone()),
                    [(tool, why)] => lines.push(format!("{}: {why}", tool.name())),
                    [(_, why), ..] => lines.push(format!("{}: {why}", named(&again))),
                }
                if !left.is_empty() {
                    lines.push(if old.door.is_none() { format!("{} only open{} on {}", secrets(&left), if left == [Tool::Clips] { "s" } else { "" }, old.name) }
                        else if self.prefs.waits.is_some() { format!("{} can still follow, under Backup", secrets(&left)) }
                        else { format!("{} couldn’t be opened", secrets(&left)) });
                }
                if missed > 0 { lines.push(format!("{missed} picture{} of Clips didn’t come along", if missed == 1 { "" } else { "s" })) }
                if !own.is_empty() { lines.push(format!("{} open{} with {} own password{}", named(&own), if own.len() == 1 { "s" } else { "" }, if own.len() == 1 { "its" } else { "their" }, if own.len() == 1 { "" } else { "s" })) }
                for (n, words) in lines.iter().take(3).enumerate() { write_mid(ui.painter(), pos2(middle, 490.0 + n as f32 * 22.0), words, medium(13.5), 640.0, QUIET); }
            }
        }
    }

    fn move_asks(&mut self, ui: &egui::Ui, all: Rect, place: Place, old: Old) {
        let middle = all.center().x;
        let free = self.keeping.copying.is_none() && self.keeping.going_back.is_none() && self.getting.is_empty() && self.removing.is_empty();
        let yes = Rect::from_center_size(pos2(middle, 438.0), vec2(190.0, 44.0));
        let here = old.apps.iter().any(|tool| tool.keeps().files.iter().any(|name| self.machine.keeps(*tool).join(name).exists()));
        write_mid(ui.painter(), pos2(middle, 487.0), &format!("{}, last copy {}", place.name(), when(old.at, wall(&*self.machine, self.now())).replacen("Today", "today", 1).replacen("Yesterday", "yesterday", 1)), medium(13.5), 560.0, QUIET);
        let more = match () {
            _ if old.door.is_none() && !old.locked.is_empty() => format!("For {}, set a moving password on {} first", secrets(&old.locked), old.name),
            _ if here => "What’s here now is kept as a copy".into(),
            _ => String::new(),
        };
        write_mid(ui.painter(), pos2(middle, 508.0), &more, medium(13.0), 560.0, QUIET);
        let several = self.moving.olds.as_ref().is_some_and(|all| all.len() > 1);
        let first = !self.prefs.started;
        let links: Vec<&str> = [(first, "Start fresh"), (several, "Another PC"), (!first, "Not now")].into_iter().filter_map(|(on, words)| on.then_some(words)).collect();
        match words_row(ui, pos2(middle, 541.0), &links) {
            Some("Start fresh") => return self.turn_to(Section::Apps, View::Welcome),
            Some("Not now") => { self.leave_view(); return }
            Some(_) => {
                self.moving.at = (self.moving.at + 1) % self.moving.olds.as_ref().map_or(1, Vec::len);
                self.sound(Sound::Page);
            }
            None => {}
        }
        if button(ui, yes, Id::unique("bring it back"), "Bring it all back", None, Kind::Blue, free && self.found.is_some()) { self.set_off(place, old) }
    }
}

#[cfg(test)]
impl App {
    /// As if it had come this far, for a picture.
    pub(super) fn moving_by_hand(&mut self, done: usize, now: Option<(Tool, u32)>) {
        let (place, old) = self.moving.olds.as_ref().expect("it's been looked")[0].clone();
        let mut trip = Trip::new(place, old);
        trip.done = Tool::ALL[..done].to_vec();
        trip.now = now.map(|(tool, far)| (tool, Arc::new(Progress { part: far.into(), ..Default::default() })));
        self.moving.trip = Some(trip);
    }
}

fn slot(screen: Rect, n: usize) -> Pos2 {
    let step = LOGO + SPACE;
    screen.center() + vec2(((n % 4) as f32 - 1.5) * step, ((n / 4) as f32 - 0.5) * step)
}

/// Where an app will be.
fn ghost(painter: &Painter, middle: Pos2) {
    const EACH: usize = 12;
    let (half, radius) = (LOGO / 2.0 - 1.0, 10.0);
    // Little pieces around the edge of a rounded box.
    let mut edge: Vec<Pos2> = vec![];
    for (corner, turn) in [(vec2(1.0, -1.0), 0.0), (vec2(1.0, 1.0), 0.25), (vec2(-1.0, 1.0), 0.5), (vec2(-1.0, -1.0), 0.75)] {
        edge.extend(paint::arc(middle + corner * (half - radius), radius, turn, turn + 0.25));
    }
    edge.push(edge[0]);
    let dash = egui::Shape::dashed_line(&edge, Stroke::new(1.3, white(80)), EACH as f32 / 3.0, EACH as f32 / 3.4);
    painter.extend(dash);
}

/// A PC, with its name below.
fn screen(painter: &Painter, rect: Rect, new: bool, name: &str, below: &str) {
    let foot = pos2(rect.center().x, rect.bottom());
    painter.rect_filled(Rect::from_center_size(foot + vec2(0.0, 14.0), vec2(46.0, 18.0)), 0.0, Color32::from_rgb(0x2B, 0x2F, 0x32));
    painter.rect_filled(Rect::from_center_size(foot + vec2(0.0, 25.0), vec2(104.0, 6.0)), round(3.0), Color32::from_rgb(0x3A, 0x3F, 0x43));
    painter.rect_filled(rect.expand(6.0), round(20.0), Color32::from_rgb(0x3A, 0x3F, 0x43));
    painter.rect_filled(rect.expand(5.0), round(19.0), Color32::from_rgb(0x0D, 0x0E, 0x0F));
    let colours = if new { (Color32::from_rgb(0x2F, 0x7D, 0x74), Color32::from_rgb(0x43, 0x43, 0x8C)) } else { (Color32::from_rgb(0x33, 0x38, 0x3C), Color32::from_rgb(0x24, 0x28, 0x2B)) };
    blend(painter, rect, 14.0, colours);
    write_mid(painter, foot + vec2(0.0, 48.0), name, bold(15.0), rect.width(), TEXT);
    write_mid(painter, foot + vec2(0.0, 68.0), below, medium(13.0), rect.width(), QUIET);
}

/// Words that can be pressed, starting there.
pub(super) fn words_button(ui: &egui::Ui, left: Pos2, words: &str) -> bool {
    let wide = layout(ui.painter(), words, medium(13.5), 400.0, TEXT).size().x;
    let rect = Rect::from_min_size(left - vec2(0.0, 14.0), vec2(wide, 28.0));
    let answer = press(ui, rect.expand2(vec2(8.0, 0.0)), Id::unique(("words", words)), words);
    glow(ui.painter(), answer.rect, 8.0, 14, near(ui.ctx(), &answer));
    focused(ui.painter(), answer.rect, 8.0, &answer);
    write(ui.painter(), rect.left_center(), words, medium(13.5), wide + 2.0, Color32::from_rgb(0x6E, 0xA3, 0xF7));
    answer.clicked()
}

/// A few of them beside each other, around there.
fn words_row<'a>(ui: &egui::Ui, middle: Pos2, all: &[&'a str]) -> Option<&'a str> {
    const APART: f32 = 30.0;
    let wide: Vec<f32> = all.iter().map(|words| layout(ui.painter(), words, medium(13.5), 400.0, TEXT).size().x).collect();
    let mut left = middle.x - (wide.iter().sum::<f32>() + APART * all.len().saturating_sub(1) as f32) / 2.0;
    let mut pressed = None;
    for (words, wide) in all.iter().zip(wide) {
        if words_button(ui, pos2(left, middle.y), words) { pressed = Some(*words) }
        left += wide + APART;
    }
    pressed
}
