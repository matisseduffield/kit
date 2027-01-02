//! The list of the apps, and the page of one.

use super::*;
use super::{keeping::{ago, copies}, panes::{End, Panes}, settings::buttons, window::{EDGE, Section, TOP, View, banner, title, two}};

/// How high an app is in the list, by how many have a card below: Terrace, and Kit itself while there's a new one.
const ROWS: [f32; 3] = [59.0, 52.0, 47.0];
/// What Kit does, in its own row.
pub(super) const OWN: &str = "Updates, backups";

/// How far getting something is, where its button was.
pub(super) fn far(ui: &egui::Ui, rect: Rect, name: &str, progress: &Progress) {
    let part = progress.part.load(Relaxed) as f32 / 1000.0;
    let middle = pos2(rect.right() - 17.0, rect.center().y);
    if part > 0.0 {
        let there = motion::follow(ui.ctx(), Id::unique(("getting", name)), part, motion::SMOOTH);
        gauge(ui.painter(), middle, 9.0, 3.0, there, BLUE);
        // Nothing says when it's further.
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    } else {
        spinner(ui, middle, 24.0, BLUE);
    }
}

/// What the button at the top of the list says. What came of pressing it is said there too, and not beside it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum Face {
    #[default]
    Nothing,
    Check,
    Checking,
    All,
    Says(String, bool),
}

impl Face {
    fn words(&self) -> &str {
        match self {
            Self::Nothing | Self::Checking => "",
            Self::Check => "Check for updates",
            Self::All => "Update all",
            Self::Says(words, _) => words,
        }
    }

    fn layout(&self, painter: &Painter) -> std::sync::Arc<egui::Galley> {
        let ink = match self { Self::All => Color32::WHITE, Self::Says(_, true) => WARM, _ => TEXT };
        // Some of what can go wrong takes two lines.
        let mut job = egui::text::LayoutJob::simple(self.words().to_owned(), bold(13.5), ink, 440.0);
        job.halign = egui::Align::Center;
        painter.layout_job(job)
    }

    fn draw(&self, ui: &egui::Ui, middle: Pos2, there: f32) {
        if there <= 0.0 { return }
        let mut ui = part(ui, ui.clip_rect());
        ui.multiply_opacity(there);
        if *self == Self::Checking { return spinner(&ui, middle, 20.0, TEXT) }
        let (ctx, words) = (ui.ctx(), self.layout(ui.painter()));
        // Its left edge is on a whole dot, not its middle.
        let half = words.size().x / 2.0;
        ui.painter().galley(pos2(motion::near(ctx, middle.x - half) + half, motion::near(ctx, middle.y - words.size().y / 2.0)), words, TEXT);
    }
}

impl App {
    /// The button at the top of the list, which ends at `end`. It says for a moment what came of it, and is a button again.
    fn corner(&mut self, ui: &egui::Ui, end: Pos2) {
        let ctx = ui.ctx();
        let face = if let Some((toast, _)) = self.toast_now(ctx) {
            Face::Says(toast.words.clone(), toast.bad)
        } else if self.own_waits() || self.updates().iter().any(|tool| !self.getting.contains_key(tool)) {
            Face::All
        } else if self.checking {
            Face::Checking
        } else if self.machine.can_get() && self.getting.is_empty() {
            Face::Check
        } else {
            Face::Nothing
        };
        let id = Id::unique("corner");
        if face != self.faces[1] {
            self.faces.swap(0, 1);
            self.faces[1] = face;
            motion::begin(ctx, id);
        }
        let [before, face] = &self.faces;
        // First the old words go, then the new ones come.
        let gone = motion::run(ctx, id, 0.08 + motion::SMOOTH);
        let (old, new) = gone.map_or((0.0, 1.0), |gone| ((1.0 - gone / 0.1).max(0.0), motion::ease((gone - 0.08) / motion::SMOOTH)));
        // It keeps its size while it's checking, or while it goes.
        let sized = match face { Face::Checking => &Face::Check, Face::Nothing => before, _ => face };
        let size = sized.layout(ui.painter()).size();
        if *before == Face::Nothing {
            motion::jump(ctx, id.with("wide"), size.x);
            motion::jump(ctx, id.with("high"), size.y);
        }
        let (wide, high) = (motion::follow(ctx, id.with("wide"), size.x, motion::SMOOTH), motion::follow(ctx, id.with("high"), size.y, motion::SMOOTH));
        let rect = Rect::from_center_size(end - vec2(wide / 2.0 + 17.0, 0.0), vec2(wide + 34.0, (high + 13.0).max(30.0)));

        // The same one the whole time, so that the keyboard stays on it. What it turns into can't be pressed before it can be read.
        let can = matches!(face, Face::Check | Face::All) && gone.is_none();
        let answer = ui.interact(rect, id, if *face == Face::Nothing { Sense::hover() } else { Sense::click() });
        answer.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, can, if *face == Face::Checking { "Checking" } else { face.words() }));
        let lit = motion::turn(ctx, id.with("near"), can && (answer.hovered() || answer.has_focus()), motion::QUICK);
        let down = motion::turn(ctx, id.with("down"), can && answer.is_pointer_button_down_on(), 0.08);
        let blue = motion::turn(ctx, id.with("blue"), *face == Face::All, motion::SMOOTH);
        let there = motion::turn(ctx, id.with("there"), *face != Face::Nothing, motion::QUICK);
        if there > 0.0 {
            let mut pill = part(ui, rect.expand(3.0));
            pill.multiply_opacity(there);
            let fill = white((26.0 + 14.0 * lit) as u8).lerp_to_gamma(BLUE.lerp_to_gamma(Color32::WHITE, 0.14 * lit), blue);
            pill.painter().rect_filled(rect.shrink(down), round(15.0), fill);
            if can { focused(pill.painter(), rect.shrink(down).expand(2.0), 17.0, &answer) }
            before.draw(&pill, rect.center(), old);
            face.draw(&pill, rect.center(), new);
        }
        if can && answer.clicked() { if *face == Face::All { self.fetch_all() } else { self.check(true) } }
    }

    /// What an app needs most, on a button that fills `rect`: getting it, a new version, or opening it.
    pub(super) fn deed(&mut self, ui: &egui::Ui, rect: Rect, tool: Tool) {
        if let Some(progress) = self.getting.get(&tool) { return far(ui, rect, tool.name(), progress) }
        let (words, kind) = if self.newer(tool).is_some() { ("Update", Kind::Blue) } else if self.is_here(tool) { ("Open", Kind::Quiet) } else { ("Get", Kind::Main) };
        if button(ui, rect, Id::unique(("deed", tool)), words, None, kind, self.found.is_some() && !self.is_changing(tool)) {
            match words {
                "Open" => self.start(tool),
                "Get" => self.fetch(tool, Some(false)),
                _ => self.fetch(tool, None),
            }
        }
    }

    /// The same for Kit itself. What it's doing is on About too.
    fn own_deed(&self, ui: &egui::Ui, rect: Rect) {
        use renew::Stage;
        let part = match self.updates.stage() {
            Stage::Getting(percent) => u32::from(percent) * 10,
            Stage::Ready | Stage::Starting => 1000,
            stage => {
                let words = if matches!(stage, Stage::Trouble(_)) { "Again" } else { "Update" };
                if button(ui, rect, Id::unique(("deed", NAME)), words, None, Kind::Blue, true) { self.updates.get() }
                return;
            }
        };
        far(ui, rect, NAME, &Progress { part: part.into(), ..Default::default() });
    }

    pub(super) fn apps_page(&mut self, ui: &egui::Ui, room: Rect) {
        let ctx = ui.ctx().clone();
        title(ui, room, "Apps");
        // Beside the button that closes the window.
        let end = pos2(room.right() - 34.0, 33.0);
        self.corner(ui, end);
        let (more, own) = (self.offers_smooth(), self.own_newer());
        let extra = usize::from(more) + usize::from(own);
        let high = ROWS[extra];
        let list = Rect::from_min_size(pos2(room.left(), TOP), vec2(room.width(), 8.0 * high + 8.0));
        card(ui.painter(), list);
        // What isn't one of the small ones has a card of its own.
        let below = Rect::from_min_size(list.left_bottom() + vec2(0.0, 10.0), vec2(list.width(), extra as f32 * high + 4.0));
        if extra > 0 { card(ui.painter(), below) }
        // What every row has: where it is, how far it has come in, and whether it's been pressed.
        let row = |n: usize, name: &str, does: &str, logo: Option<&'static [u8]>, opens: bool| {
            let there = enter(self.entering, n + 1);
            let top = if n < Tool::ALL.len() { list.top() + 4.0 + n as f32 * high } else { below.top() + 2.0 + (n - Tool::ALL.len()) as f32 * high };
            let rect = Rect::from_min_size(pos2(list.left(), top + motion::near(&ctx, 10.0 * (1.0 - there))), vec2(list.width(), high));
            let mut row = part(ui, rect);
            row.multiply_opacity(there);
            let answer = press(&row, rect, Id::unique(("app", name)), name);
            let painter = row.painter();
            if n > 0 && n != Tool::ALL.len() { painter.hline(rect.left() + 65.0..=rect.right() - 14.0, rect.top(), Stroke::new(1.0, white(14))); }
            if opens {
                glow(painter, rect.shrink2(vec2(4.0, 2.0)), 10.0, 12, near(&ctx, &answer));
                focused(painter, rect.shrink2(vec2(4.0, 2.0)), 10.0, &answer);
            }
            let middle = rect.left_center() + vec2(33.0, 0.0);
            if let Some(logo) = logo { picture(painter, middle, 38.0, logo) } else { mark(painter, middle, 38.0) }
            let left = rect.left_center() + vec2(65.0, 0.0);
            write(painter, left - vec2(0.0, 9.0), name, bold(14.5), 240.0, TEXT);
            write(painter, left + vec2(0.0, 9.5), does, medium(12.5), 240.0, QUIET);
            (row, Rect::from_min_size(rect.right_center() - vec2(94.0, 15.0), vec2(80.0, 30.0)), answer.clicked() && opens)
        };
        let version = |row: &egui::Ui, button: Rect, version: &str, fresh: bool| {
            let words = write_to(row.painter(), button.left_center() - vec2(17.0, 0.0), version, medium(13.0), 80.0, if fresh { TEXT } else { QUIET });
            if fresh { row.painter().circle_filled(words.left_center() - vec2(10.0, 0.0), 3.5, BLUE); }
        };
        let rows: Vec<_> = Tool::ALL.into_iter().enumerate().map(|(n, tool)| (tool, row(n, tool.name(), tool.does(), Some(tool.picture()), self.is_here(tool)))).collect();
        let last = more.then(|| row(Tool::ALL.len(), self.smooth.name(), smooth::DOES, Some(self.smooth.picture()), true));
        let own = own.then(|| row(Tool::ALL.len() + usize::from(more), NAME, OWN, None, true));
        for (tool, (row, button, pressed)) in rows {
            if let Some(found) = self.get(tool) { version(&row, button, &found.version, self.prefs.fresh.contains(&tool)) }
            self.deed(&row, button, tool);
            if pressed && self.panel.is_some() { self.turn_to(Section::Apps, View::One(tool)) }
        }
        if let Some((row, button, pressed)) = last {
            if let Some(found) = &self.smooth.here { version(&row, button, &found.version, false) }
            self.smooth_deed(&row, button);
            if pressed && self.panel.is_some() { self.turn_to(Section::Apps, View::Smooth) }
        }
        if let Some((row, button, pressed)) = own {
            version(&row, button, VERSION, false);
            self.own_deed(&row, button);
            // What's new in it is there.
            if pressed && self.panel.is_some() { self.turn_to(Section::About, View::All) }
        }
    }

    pub(super) fn one_page(&mut self, ui: &egui::Ui, room: Rect, tool: Tool) {
        self.back_title(ui, room, tool.name());
        let Some(found) = self.get(tool).cloned() else { return };
        let changing = self.is_changing(tool);
        let sure = self.panel.as_ref().is_some_and(|panel| panel.sure) && !changing;
        let newer = self.newer(tool).cloned();
        let (words, below) = match &newer {
            _ if sure => (format!("Remove {}?", tool.name()), "What you saved in it stays".to_owned()),
            Some(newer) => (format!("{} is here", newer.version), if newer.says.is_empty() { format!("You have {}", found.version) } else { newer.says.clone() }),
            None => (tool.does().to_owned(), if found.version.is_empty() { String::new() } else { format!("Version {}", found.version) }),
        };
        let top = banner(ui, room, colours(tool), tool.picture(), &words, &below);
        let end = top.right_center() - vec2(18.0, 0.0);
        if sure {
            let (no, yes) = two(ui, end, "Cancel", "Remove", Kind::Danger);
            if (no || yes) && let Some(panel) = &mut self.panel { panel.sure = false }
            if yes { self.remove(tool) }
        } else {
            self.deed(ui, Rect::from_min_size(end - vec2(84.0, 17.0), vec2(84.0, 34.0)), tool);
            if newer.is_some() && !changing && button(ui, Rect::from_min_size(end - vec2(176.0, 17.0), vec2(84.0, 34.0)), Id::unique("open too"), "Open", None, Kind::Quiet, true) { self.start(tool) }
        }
        if self.panel.is_none() { return }
        let state = self.prefs.states.get(&tool).cloned().unwrap_or_default();
        let many = if state.copies == 0 { String::new() } else { copies(state.copies) };
        let last = (state.copies > 0).then(|| ago(self.sure(tool), self.now()));
        let mut panes = Panes::new(ui, room, top.bottom() + 12.0);
        panes.left("On this PC", |rows| {
            if rows.switch(if cfg!(windows) { Icon::Windows } else { Icon::Power }, popup::here("Start with Windows", "Start when I sign in"), &mut { found.along }) { self.flip(tool) }
            let stays = self.prefs.stays.contains(&tool);
            if rows.switch(Icon::Again, "Offer new versions", &mut { !stays }) {
                if stays { self.prefs.stays.retain(|other| *other != tool) } else { self.prefs.stays.push(tool) }
                self.keep_prefs();
                self.sound(Sound::Tick);
            }
            // It's asked about above by then.
            let does: &[&str] = if sure || changing { &[] } else { &["Remove"] };
            if buttons(rows, Icon::Trash, "Remove from this PC", does).is_some() && let Some(panel) = &mut self.panel { panel.sure = true }
        });
        panes.right("Backup", |rows| {
            let on = self.prefs.copies(tool);
            if rows.switch(Icon::Shield, "Back up", &mut { on }) {
                if on { self.prefs.left_out.push(tool) } else { self.prefs.left_out.retain(|other| *other != tool) }
                self.keep_prefs();
                self.sound(Sound::Tick);
                if !on { self.copy_these(vec![tool], false) }
            }
            if rows.line(Icon::Clock, "Copies", last.as_deref().map(|last| (last, QUIET)), End::More(&many)).0.clicked() { self.turn_to(Section::Backup, View::Copies(tool)) }
        });
        panes.level();
        debug_assert!(panes.bottom() < WINDOW.y - EDGE);
    }
}
