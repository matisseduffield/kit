//! The first time it's opened: which apps, and where copies go. The second is also for changing that later on.

use super::*;
use super::window::{Section, View};
use kit::backup::PLACE;

const GAP: f32 = 12.0;

#[derive(Default)]
pub struct Picking {
    /// The apps that aren't wanted.
    pub unwanted: HashSet<Tool>,
    /// Whether what's got starts with Windows.
    pub along: bool,
    pub offers: Option<Vec<Offer>>,
    pub place: Option<Place>,
}

impl App {
    /// Nothing's asked if there's nothing to choose.
    pub(super) fn open_first(&mut self) {
        // Known in a moment, but this is about which page comes first.
        let found = self.machine.look(&self.prefs.seen);
        let missing = self.machine.can_get() && found.len() < Tool::ALL.len();
        self.found = Some(found);
        self.first.along = true;
        self.open_window(Section::Apps, if missing { View::Welcome } else { View::Where });
    }

    pub(super) fn welcome_page(&mut self, ui: &egui::Ui, all: Rect) {
        let ctx = ui.ctx().clone();
        mark(ui.painter(), pos2(all.center().x, 62.0), 52.0);
        write_mid(ui.painter(), pos2(all.center().x, 113.0), "Pick your apps", bold(24.0), 400.0, TEXT);
        let area = Rect::from_min_max(pos2(all.left() + 56.0, 152.0), pos2(all.right() - 56.0, all.bottom()));
        let (wide, high) = ((area.width() - 3.0 * GAP) / 4.0, 158.0);
        for (n, tool) in Tool::ALL.into_iter().enumerate() {
            let whole = Rect::from_min_size(area.min + vec2((n % 4) as f32 * (wide + GAP), (n / 4) as f32 * (high + GAP)), vec2(wide, high));
            let here = self.is_here(tool);
            let on = here || !self.first.unwanted.contains(&tool);
            let answer = press(ui, whole, Id::unique(("pick", tool)), tool.name());
            let (there, lit) = (enter(self.entering, n + 1), motion::turn(&ctx, answer.id.with("lit"), on, motion::QUICK));
            let rect = Rect::from_center_size(whole.center(), whole.size() * (0.94 + 0.06 * there));
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(there);
            let mut inside = painter.clone();
            inside.multiply_opacity(0.45 + 0.55 * lit);
            blend(&inside, rect, 14.0, colours(tool));
            if !here { glow(&painter, rect, 14.0, 14, near(&ctx, &answer)) }
            focused(&painter, rect, 14.0, &answer);
            logo(&inside, pos2(rect.center().x, rect.top() + 52.0), 50.0, tool);
            write_mid(&inside, pos2(rect.center().x, rect.top() + 95.0), tool.name(), bold(14.5), wide - 20.0, TEXT);
            write_mid(&inside, pos2(rect.center().x, rect.top() + 114.0), if here { "Already here" } else { tool.does() }, medium(12.5), wide - 20.0, white(184));
            let corner = pos2(rect.right() - 20.0, rect.top() + 20.0);
            if here {
                painter.circle_filled(corner, 9.0, GREEN);
                draw(&painter, corner, Icon::Tick, 11.5, 2.5, Color32::WHITE);
            } else {
                tick(&ctx, &painter, corner, 19.0, answer.id, on);
            }
            if answer.clicked() && !here {
                if !self.first.unwanted.remove(&tool) { self.first.unwanted.insert(tool); }
                self.sound(Sound::Tick);
            }
        }
        let y = area.top() + 2.0 * high + GAP + 44.0;
        let rect = Rect::from_min_size(pos2(area.left(), y - 17.0), vec2(190.0, 34.0));
        let answer = press(ui, rect, Id::unique("with windows"), "Start with Windows");
        focused(ui.painter(), rect.expand2(vec2(5.0, 0.0)), 9.0, &answer);
        toggle(ui, pos2(rect.left() + 17.0, y), answer.id, self.first.along);
        write(ui.painter(), pos2(rect.left() + 45.0, y), "Start with Windows", bold(14.0), 160.0, TEXT);
        if answer.clicked() { self.first.along = !self.first.along; }
        let wanted: Vec<Tool> = Tool::ALL.into_iter().filter(|tool| !self.is_here(*tool) && !self.first.unwanted.contains(tool)).collect();
        let words = match wanted.len() { 0 => "Next".to_owned(), 1 => "Get 1 app".into(), many => format!("Get {many} apps") };
        if button(ui, Rect::from_min_size(pos2(area.right() - 150.0, y - 20.0), vec2(150.0, 40.0)), Id::unique("get them"), &words, None, Kind::Blue, true) {
            // They come while the next page is being looked at.
            wanted.into_iter().for_each(|tool| self.fetch(tool, Some(self.first.along)));
            self.turn_to(Section::Apps, View::Where);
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
        write_mid(ui.painter(), pos2(all.center().x, 73.0), "Where should copies go?", bold(24.0), 500.0, TEXT);
        if self.first.offers.is_none() {
            spinner(ui, area.center(), 32.0, TEXT);
            return;
        }
        let chosen = self.first.place.clone();
        let tiles: Vec<Option<&Offer>> = offers.iter().take(many - 1).map(Some).chain([None]).collect();
        for (n, offer) in tiles.into_iter().enumerate() {
            let whole = Rect::from_min_size(area.min + vec2((n % across) as f32 * (wide + SPACE), (n / across) as f32 * (high + SPACE)), vec2(wide, high));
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
        let words = chosen.as_ref().map_or("Use this".to_owned(), |place| format!("Use {}", place.name()));
        let wide = button_width(ui, &words, false).clamp(130.0, 240.0);
        let yes = Rect::from_min_size(pos2(area.right() - wide, foot), vec2(wide, 40.0));
        let first = !self.prefs.started;
        let no = Rect::from_min_size(pos2(yes.left() - 120.0, foot), vec2(110.0, 40.0));
        if self.prefs.place.is_some() && self.prefs.place != chosen { write(ui.painter(), pos2(area.left(), foot + 20.0), "The old copies stay where they are", medium(13.0), 260.0, QUIET); }
        if button(ui, no, Id::unique("not now"), if first { "Not now" } else { "Cancel" }, None, Kind::Quiet, true) { return self.after_first(None) }
        if button(ui, yes, Id::unique("use it"), &words, None, Kind::Blue, chosen.is_some()) { self.after_first(chosen) }
    }

    fn after_first(&mut self, place: Option<Place>) {
        self.prefs.started = true;
        self.keep_prefs();
        let section = if place.is_some() || self.panel.as_ref().is_some_and(|panel| panel.section == Section::Backup) { Section::Backup } else { Section::Apps };
        self.turn_to(section, View::All);
        if let Some(place) = place { self.move_to(place) }
    }
}
