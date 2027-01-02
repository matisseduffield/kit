//! The first time it's opened: which apps, and where copies go. The second is also for changing that later on.

use super::*;
use super::film::{self, Film, Pick};
use super::window::{Section, View};
use kit::backup::PLACE;

const EDGE: f32 = 40.0;
/// How wide the list of the apps is, beside the film of one of them.
const LIST: f32 = 192.0;

#[derive(Default)]
pub struct Picking {
    /// The apps that aren't wanted.
    pub unwanted: HashSet<Tool>,
    /// Whether Terrace is. It takes the place of the taskbar, so nobody gets it without asking for it.
    pub smooth: bool,
    /// Whether what's got starts with Windows, and Kit along with it. Only on if it was asked.
    pub along: bool,
    pub offers: Option<Vec<Offer>>,
    pub place: Option<Place>,
    /// Of the app that's looked at on the first page.
    pub film: Option<Film>,
}

impl App {
    /// Nothing's asked if there's nothing to choose.
    pub(super) fn open_first(&mut self) {
        // Known in a moment, but this is about which page comes first.
        let found = self.machine.look(&self.prefs.seen);
        let missing = self.machine.can_get() && found.len() < Tool::ALL.len();
        self.found = Some(found);
        self.smooth.here = self.machine.smooth();
        self.first.along = missing;
        self.open_window(Section::Apps, match missing { true if self.moving.olds.as_ref().is_some_and(|olds| !olds.is_empty()) => View::Move, true => View::Welcome, false => View::Where });
    }

    pub(super) fn welcome_page(&mut self, ui: &egui::Ui, all: Rect) {
        let ctx = ui.ctx().clone();
        mark(ui.painter(), pos2(all.left() + EDGE + 20.0, 72.0), 40.0);
        write(ui.painter(), pos2(all.left() + EDGE + 54.0, 72.0), "Pick your apps", bold(24.0), 400.0, TEXT);
        let area = Rect::from_min_max(pos2(all.left() + EDGE, 134.0), pos2(all.right() - EDGE, 458.0));
        let (list, stage) = (area.with_max_x(area.left() + LIST), area.with_min_x(area.right() - area.height() * film::SHAPE));
        let all: Vec<Pick> = Tool::ALL.into_iter().map(Pick::App).chain(self.offers_smooth().then_some(Pick::Smooth)).collect();
        let high = area.height() / all.len() as f32;
        let now = self.first.film.as_ref().map_or(all[0], |film| film.of);
        let (mut pointed, mut on_it) = (None, None);
        for (n, pick) in all.iter().copied().enumerate() {
            let whole = Rect::from_min_size(list.min + vec2(0.0, n as f32 * high), vec2(list.width(), high));
            let (here, wanted) = match pick { Pick::App(tool) => (self.is_here(tool), !self.first.unwanted.contains(&tool)), Pick::Smooth => (self.smooth.here.is_some(), self.first.smooth) };
            let (name, logo) = match pick { Pick::App(tool) => (tool.name(), tool.picture()), Pick::Smooth => (self.smooth.name(), self.smooth.picture()) };
            let on = here || wanted;
            let answer = press(ui, whole, Id::unique(("pick", pick)), &format!("{name}: {}", pick.does()));
            if answer.hovered() { pointed = Some(pick) }
            if answer.has_focus() { on_it = Some(pick) }
            let (there, lit) = (enter(self.entering, n + 1), motion::turn(&ctx, answer.id.with("lit"), on, motion::QUICK));
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(there);
            let mut inside = painter.clone();
            inside.multiply_opacity(0.5 + 0.5 * lit);
            let rect = whole.shrink2(vec2(0.0, 1.0));
            glow(&painter, rect, 10.0, 22, motion::turn(&ctx, answer.id.with("shown"), pick == now, motion::QUICK));
            focused(&painter, rect, 10.0, &answer);
            picture(&inside, pos2(rect.left() + 21.0, rect.center().y), 28.0, logo);
            write(&inside, pos2(rect.left() + 46.0, rect.center().y), name, bold(14.0), 100.0, TEXT);
            let end = pos2(rect.right() - 20.0, rect.center().y);
            if here {
                painter.circle_filled(end, 9.0, GREEN);
                draw(&painter, end, Icon::Tick, 11.5, 2.5, Color32::WHITE);
            } else {
                tick(&ctx, &painter, end, 18.0, answer.id, on);
            }
            if answer.clicked() && !here {
                match pick {
                    Pick::App(tool) => if !self.first.unwanted.remove(&tool) { self.first.unwanted.insert(tool); },
                    Pick::Smooth => self.first.smooth = !self.first.smooth,
                }
                self.sound(Sound::Tick);
            }
        }
        // The one that's pointed at, or all of them one after the other.
        let ended = self.first.film.get_or_insert_with(|| Film::new(&ctx, now, None)).show(ui.painter(), stage, 14.0);
        let next = pointed.or(on_it).unwrap_or(if ended { all[(all.iter().position(|pick| *pick == now).unwrap_or(0) + 1) % all.len()] } else { now });
        if next != now {
            let before = self.first.film.take();
            self.first.film = Some(Film::new(&ctx, next, before));
            ctx.request_repaint();
        }
        let y = 523.0;
        let rect = Rect::from_min_size(pos2(area.left(), y - 17.0), vec2(190.0, 34.0));
        let answer = press(ui, rect, Id::unique("with windows"), popup::here("Start with Windows", "Start when I sign in"));
        focused(ui.painter(), rect.expand2(vec2(5.0, 0.0)), 9.0, &answer);
        toggle(ui, pos2(rect.left() + 17.0, y), answer.id, self.first.along);
        write(ui.painter(), pos2(rect.left() + 45.0, y), popup::here("Start with Windows", "Start when I sign in"), bold(14.0), 160.0, TEXT);
        if answer.clicked() { self.first.along = !self.first.along; }
        if super::move_page::words_button(ui, pos2(rect.right() + 26.0, y), "Coming from another PC?") { return self.come_from_another() }
        let wanted: Vec<Tool> = Tool::ALL.into_iter().filter(|tool| !self.is_here(*tool) && !self.first.unwanted.contains(tool)).collect();
        let smooth = self.first.smooth && self.offers_smooth() && self.smooth.here.is_none();
        let words = match wanted.len() + usize::from(smooth) { 0 => "Next".to_owned(), 1 => "Get 1 app".into(), many => format!("Get {many} apps") };
        if button(ui, Rect::from_min_size(pos2(area.right() - 150.0, y - 20.0), vec2(150.0, 40.0)), Id::unique("get them"), &words, None, Kind::Blue, true) {
            // They come while the next page is being looked at.
            wanted.into_iter().for_each(|tool| self.fetch(tool, Some(self.first.along)));
            if smooth { self.fetch_smooth(self.first.along) }
            self.turn_to(Section::Apps, View::Where);
            self.first.film = None;
        }
    }

    // ------------------------------------------------------------ where copies go

    pub(super) fn look_for_places(&mut self) {
        (self.first.offers, self.first.place) = (None, self.prefs.place.clone());
        self.aside(|machine| News::Offers(machine.offers()));
    }

    pub(super) fn offered(&mut self, offers: Vec<Offer>) {
        // Their own Google Drive is what copies were first meant for. After that comes another drive. Neither is used without a yes.
        if self.first.place.is_none() {
            let there = |wanted: fn(&Spot) -> bool| offers.iter().find(|offer| wanted(&offer.kind) && offer.path.is_some());
            self.first.place = there(|kind| *kind == Spot::Google).or_else(|| there(|kind| matches!(kind, Spot::Drive(_)))).and_then(|offer| Some(Place { kind: offer.kind, path: offer.path.clone()? }));
        }
        self.first.offers = Some(offers);
    }

    pub(super) fn picked(&mut self, path: PathBuf) {
        let same = |a: &std::path::Path, b: &std::path::Path| { let plain = |path: &std::path::Path| path.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase() + "/"; plain(a).starts_with(&plain(b)) };
        if Tool::ALL.into_iter().any(|tool| same(&path, &self.machine.keeps(tool))) { return self.say_bad("That’s where the app itself keeps it") }
        // One of the copies' own folders: the one above it was meant.
        let path = path.ancestors().find(|up| up.file_name().is_some_and(|name| name == PLACE)).and_then(|own| own.parent()).map_or(path.clone(), PathBuf::from);
        // It may be one of the others, picked the long way round.
        let known = self.first.offers.iter().flatten().find(|offer| offer.path.as_deref() == Some(&path)).map(|offer| offer.kind);
        self.first.place = Some(Place { kind: known.unwrap_or(Spot::Folder), path });
        self.sound(Sound::Tick);
    }

    pub(super) fn where_page(&mut self, ui: &egui::Ui, all: Rect) {
        let ctx = ui.ctx().clone();
        let offers = self.first.offers.clone().unwrap_or_default();
        // Two beside each other, or three if there are more drives.
        let many = (offers.len() + 1).min(6);
        let across = if many > 4 { 3 } else { 2 };
        let (wide, high) = (if across == 3 { 212.0 } else { 293.0 }, 166.0);
        const SPACE: f32 = 14.0;
        let row = across as f32 * (wide + SPACE) - SPACE;
        let area = Rect::from_min_size(pos2(all.center().x - row / 2.0, 118.0), vec2(row, 2.0 * high + SPACE));
        write_mid(ui.painter(), pos2(all.center().x, 73.0), if self.moving.coming { "Where are your copies?" } else { "Where should copies go?" }, bold(24.0), 500.0, TEXT);
        if self.first.offers.is_none() {
            spinner(ui, area.center(), 32.0, TEXT);
            return;
        }
        let chosen = self.first.place.clone();
        let tiles: Vec<Option<&Offer>> = offers.iter().take(many - 1).map(Some).chain([None]).collect();
        for (n, offer) in tiles.into_iter().enumerate() {
            // One by itself is in the middle.
            let aside = if many < across { (wide + SPACE) / 2.0 } else { 0.0 };
            let whole = Rect::from_min_size(area.min + vec2((n % across) as f32 * (wide + SPACE) + aside, (n / across) as f32 * (high + SPACE)), vec2(wide, high));
            let own = chosen.as_ref().filter(|place| place.kind == Spot::Folder);
            let kind = offer.map_or(Spot::Folder, |offer| offer.kind);
            let on = match offer { Some(offer) => chosen.as_ref().is_some_and(|place| Some(&place.path) == offer.path.as_ref()), None => own.is_some() };
            let (name, below) = match offer {
                Some(offer) => {
                    let place = Place { kind, path: offer.path.clone().unwrap_or_default() };
                    let below = match (kind, offer.free) {
                        _ if offer.path.is_none() => if kind == Spot::Google { "Needs Google’s own app".to_owned() } else { "Not set up on this PC".into() },
                        (Spot::Drive(_), Some(free)) => format!("{} free", keeping::sized(free)),
                        _ => "Already on this PC".into(),
                    };
                    (place.name(), below)
                }
                None => match own { Some(place) => (place.name(), "Press to pick another".into()), None => ("Another folder".into(), "A USB stick, or anywhere".into()) },
            };
            let answer = press(ui, whole, Id::unique(("place", n)), &name);
            let there = enter(self.entering, n * 2 + 1);
            let rect = Rect::from_center_size(whole.center(), whole.size() * (0.95 + 0.05 * there));
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(there);
            painter.rect_filled(rect, round(16.0), CARD);
            glow(&painter, rect, 16.0, 12, near(&ctx, &answer));
            let lit = motion::turn(&ctx, answer.id.with("lit"), on, motion::QUICK);
            painter.rect_stroke(rect, round(16.0), Stroke::new(2.0, BLUE.gamma_multiply(lit)), egui::StrokeKind::Inside);
            focused(&painter, rect, 16.0, &answer);
            spot(&painter, pos2(rect.center().x, rect.top() + 59.0), 60.0, Some(kind));
            write_mid(&painter, pos2(rect.center().x, rect.top() + 112.0), &name, bold(15.0), wide - 30.0, TEXT);
            write_mid(&painter, pos2(rect.center().x, rect.top() + 131.0), &below, medium(12.5), wide - 30.0, QUIET);
            if on { tick(&ctx, &painter, pos2(rect.right() - 22.0, rect.top() + 22.0), 20.0, answer.id, true) }
            if answer.clicked() {
                match offer {
                    None => self.aside(|machine| News::Picked(machine.pick_folder())),
                    Some(Offer { path: Some(path), .. }) => {
                        self.first.place = Some(Place { kind, path: path.clone() });
                        self.sound(Sound::Tick);
                    }
                    Some(_) if kind == Spot::Google => {
                        // It has to be signed in to, which nobody but themselves does.
                        self.machine.page("https://www.google.com/drive/download/");
                        self.say("Open this page again once it’s set up");
                    }
                    Some(_) => self.machine.page("ms-settings:sync"),
                }
            }
        }
        let foot = area.bottom() + 24.0;
        let words = if self.moving.coming { Some("Look there".to_owned()) } else { None }.unwrap_or_else(|| chosen.as_ref().map_or("Use this".to_owned(), |place| format!("Use {}", place.name())));
        let wide = button_width(ui, &words, false).clamp(130.0, 240.0);
        let yes = Rect::from_min_size(pos2(area.right() - wide, foot), vec2(wide, 40.0));
        let first = !self.prefs.started;
        let no = Rect::from_min_size(pos2(yes.left() - 120.0, foot), vec2(110.0, 40.0));
        if self.prefs.place.is_some() && self.prefs.place != chosen && !self.moving.coming { write(ui.painter(), pos2(area.left(), foot + 20.0), "The old copies stay where they are", medium(13.0), 260.0, QUIET); }
        if self.moving.coming {
            if button(ui, no, Id::unique("not now"), "Back", None, Kind::Quiet, true) { return self.back_from_coming() }
            if button(ui, yes, Id::unique("use it"), &words, None, Kind::Blue, chosen.is_some()) { self.look_for_olds(chosen) }
            return;
        }
        if button(ui, no, Id::unique("not now"), if first { "Not now" } else { "Cancel" }, None, Kind::Quiet, true) { return self.after_first(None) }
        if button(ui, yes, Id::unique("use it"), &words, None, Kind::Blue, chosen.is_some()) { self.after_first(chosen) }
    }

    /// Where the copies are doesn't matter any more.
    pub(super) fn back_from_coming(&mut self) {
        self.moving.coming = false;
        if self.prefs.started { self.turn_to(Section::Backup, View::Ready) } else { self.turn_to(Section::Apps, View::Welcome) }
    }

    fn after_first(&mut self, place: Option<Place>) {
        // Whoever left that switch on wants copies after the next start too.
        if !self.prefs.started && place.is_some() && self.first.along && !self.along { self.flip_along() }
        self.prefs.started = true;
        self.keep_prefs();
        let section = if place.is_some() || self.panel.as_ref().is_some_and(|panel| panel.section == Section::Backup) { Section::Backup } else { Section::Apps };
        self.turn_to(section, View::All);
        if let Some(place) = place { self.move_to(place) }
    }
}
