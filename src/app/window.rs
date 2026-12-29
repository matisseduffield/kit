//! The window: its sidebar, and which page is in it.

use super::*;

const SIDE: f32 = 184.0;
pub(super) const EDGE: f32 = 24.0;
pub(super) const TOP: f32 = 66.0;
const BAR: Color32 = Color32::from_rgb(0x1B, 0x1D, 0x1F);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section { Apps, Backup, Settings, About }

/// Which part of a page is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    #[default]
    All,
    One(Tool),
    Copies(Tool),
    Smooth,
    /// The first time: which apps, and then where copies go. These have the whole window.
    Welcome,
    Where,
    /// Everything comes back from another PC.
    Move,
    /// The password that lets it.
    Ready,
}

pub struct Panel {
    pub section: Section,
    pub view: View,
    /// Whether what was pressed has been asked about.
    pub sure: bool,
    /// A row that was there when the page opened stays until it's left. Otherwise the next one moves up under the pointer.
    pub updating: bool,
    pub scroll: f32,
}

/// How long the last thing on a page takes to be in its place.
const ENTER: f32 = 12.0 * 0.022 + motion::SMOOTH;

fn turned() -> Id { Id::unique("page turned") }

pub(super) fn rolled() -> Id { Id::unique("page scroll") }

impl Panel {
    pub fn at(section: Section, view: View) -> Self { Self { section, view, sure: false, updating: false, scroll: 0.0 } }
}

pub(super) fn title(ui: &egui::Ui, room: Rect, words: &str) { write(ui.painter(), pos2(room.left(), 33.0), words, bold(20.0), 330.0, TEXT); }

/// Two buttons in a row that end at the right. Whether the first and the second were pressed.
pub(super) fn two(ui: &egui::Ui, end: Pos2, no: &str, yes: &str, kind: Kind) -> (bool, bool) {
    let wide = button_width(ui, yes, false).max(66.0);
    let done = Rect::from_min_size(end - vec2(wide, 17.0), vec2(wide, 34.0));
    let wide = button_width(ui, no, false);
    let cancel = Rect::from_min_size(done.min - vec2(wide + 8.0, 0.0), vec2(wide, 34.0));
    (button(ui, cancel, Id::unique("no"), no, None, Kind::Quiet, true), button(ui, done, Id::unique("yes"), yes, None, kind, true))
}

/// The card on top of an app's own page, in its colours, with two lines, and room for buttons at its right.
pub(super) fn banner(ui: &egui::Ui, room: Rect, colours: (Color32, Color32), logo: &'static [u8], words: &str, below: &str) -> Rect {
    let rect = Rect::from_min_size(pos2(room.left(), TOP), vec2(room.width(), 92.0));
    blend(ui.painter(), rect, 14.0, colours);
    picture(ui.painter(), rect.left_center() + vec2(46.0, 0.0), 56.0, logo);
    let left = pos2(rect.left() + 90.0, rect.center().y);
    write(ui.painter(), left - vec2(0.0, 10.5), words, bold(17.0), 320.0, TEXT);
    write(ui.painter(), left + vec2(0.0, 11.5), below, medium(13.0), 320.0, white(184));
    rect
}

impl App {
    pub(super) fn turn_to(&mut self, section: Section, view: View) {
        let Some(panel) = &mut self.panel else { return };
        *panel = Panel::at(section, view);
        self.sound(Sound::Page);
        self.arrive();
    }

    /// What a page needs to know when it's gone to.
    pub(super) fn arrive(&mut self) {
        self.smooth.film = None;
        self.forget_typed();
        motion::jump(&self.ctx, rolled(), 0.0);
        motion::begin(&self.ctx, turned());
        let view = self.panel.as_ref().map(|panel| panel.view);
        match view {
            Some(View::Copies(tool)) => {
                (self.keeping.copies, self.keeping.chosen) = (None, 0);
                self.see_copies(tool);
            }
            Some(View::Where) => self.look_for_places(),
            Some(View::Ready) => {
                self.see_moving();
                self.look_for_olds(None);
            }
            Some(View::Move) if self.moving.olds.is_none() => self.look_for_olds(None),
            Some(View::All) => self.see_moving(),
            _ => {}
        }
    }

    /// Back to where this part was opened from. False if it wasn't.
    pub(super) fn leave_view(&mut self) -> bool {
        let Some(panel) = &self.panel else { return false };
        match panel.view {
            View::One(_) | View::Copies(_) | View::Smooth | View::Ready => self.turn_to(panel.section, View::All),
            View::Where if self.moving.coming => self.back_from_coming(),
            // Only if it was opened to change it.
            View::Where if self.prefs.started => self.turn_to(panel.section, View::All),
            View::Move if self.prefs.started && self.moving.trip.is_none() => self.turn_to(Section::Backup, View::All),
            _ => return false,
        }
        true
    }

    pub(super) fn back_title(&mut self, ui: &egui::Ui, room: Rect, words: &str) {
        let back = icon_button(ui, pos2(room.left() + 10.0, 33.0), 30.0, Icon::Left, "Back").clicked();
        write(ui.painter(), pos2(room.left() + 34.0, 33.0), words, bold(20.0), 400.0, TEXT);
        if back { self.leave_view(); }
    }

    pub(super) fn draw_window(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| self.window_inside(ui));
    }

    fn window_inside(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let all = Rect::from_min_size(Pos2::ZERO, WINDOW);
        ui.painter().rect_filled(all, 0.0, look::PANEL);
        if ui.interact(all, Id::unique("window"), Sense::drag()).drag_started_by(PointerButton::Primary) { ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag) }
        let is_bare = |view| matches!(view, View::Welcome | View::Where | View::Move);
        if self.panel.as_ref().is_some_and(|panel| !is_bare(panel.view)) { self.sidebar(ui, all.with_max_x(SIDE)) }
        let Some((section, view)) = self.panel.as_ref().map(|panel| (panel.section, panel.view)) else { return };
        self.entering = motion::run(&ctx, turned(), ENTER);
        let room = if is_bare(view) { all } else { Rect::from_min_max(pos2(SIDE, 0.0), all.max) };
        let mut page = part(ui, room);
        page.multiply_opacity(enter(self.entering, 0));
        let inner = room.shrink2(vec2(EDGE, 0.0));
        match (view, section) {
            (View::Welcome, _) => self.welcome_page(&page, all),
            (View::Where, _) => self.where_page(&page, all),
            (View::Move, _) => self.move_page(&page, all),
            (View::Ready, _) => self.ready_page(&page, inner),
            (View::One(tool), _) => self.one_page(&page, inner, tool),
            (View::Smooth, _) => self.smooth_page(&page, inner),
            (View::Copies(tool), _) => self.copies_page(&page, inner, tool),
            (_, Section::Apps) => self.apps_page(&page, inner),
            (_, Section::Backup) => self.backup_page(&page, inner),
            (_, Section::Settings) => self.settings_page(&page, inner),
            (_, Section::About) => self.about_page(&page, inner),
        }
        let close = pos2(all.right() - 28.0, 33.0);
        if icon_button(ui, close, 30.0, Icon::Cross, "Close").clicked() || ctx.input(|i| i.key_pressed(Key::Escape)) && !self.step_back() { self.close() }
        // The list of the apps has a place of its own for it.
        if (section, view) != (Section::Apps, View::All) { self.draw_toast(ui, room, true) }
    }

    /// Escape takes back what was asked or gone into first. False if there was nothing.
    fn step_back(&mut self) -> bool { self.panel.as_mut().is_some_and(|panel| std::mem::take(&mut panel.sure)) || self.leave_view() }

    fn sidebar(&mut self, ui: &egui::Ui, side: Rect) {
        let ctx = ui.ctx().clone();
        let painter = ui.painter();
        painter.rect_filled(side, 0.0, BAR);
        painter.vline(side.right() - 0.5, side.y_range(), Stroke::new(1.0, white(14)));
        mark(painter, pos2(30.0, 33.0), 24.0);
        write(painter, pos2(51.0, 33.0), NAME, bold(16.0), 100.0, TEXT);
        let now = self.panel.as_ref().map(|panel| panel.section);
        let new = self.updates().len();
        let rows = [
            (Section::Apps, 61.0, Icon::Apps, BLUE, "Apps", if new > 0 { new.to_string() } else { String::new() }),
            (Section::Backup, 99.0, Icon::Shield, TEAL, "Backup", String::new()),
            (Section::Settings, 494.0, Icon::Sliders, BLUE, "Settings", String::new()),
            (Section::About, 532.0, Icon::Info, GREY, "About", String::new()),
        ];
        for (section, top, icon, colour, words, end) in rows {
            let rect = Rect::from_min_size(pos2(10.0, top), vec2(SIDE - 21.0, 36.0));
            let answer = press(ui, rect, Id::unique(("section", section)), words);
            let on = motion::turn(&ctx, answer.id.with("on"), now == Some(section), motion::QUICK);
            glow(painter, rect, 9.0, 26, on.max(0.45 * near(&ctx, &answer)));
            focused(painter, rect, 9.0, &answer);
            badge(painter, rect.left_center() + vec2(20.0, 0.0), icon, colour, 24.0);
            write(painter, rect.left_center() + vec2(42.0, 0.0), words, bold(14.0), 90.0, TEXT);
            write_to(painter, rect.right_center() - vec2(11.0, 0.0), &end, medium(13.0), 40.0, QUIET);
            if section == Section::About {
                notice::spot(painter, rect.right_center() - vec2(17.0, 0.0), motion::turn(&ctx, answer.id.with("spot"), self.updates.dot(), motion::QUICK));
            }
            if answer.clicked() { self.turn_to(section, View::All) }
        }
    }

    // ------------------------------------------------------------ about

    fn about_page(&mut self, ui: &egui::Ui, room: Rect) {
        let painter = ui.painter();
        let middle = pos2(room.center().x, 142.0);
        mark(painter, middle, 88.0);
        write_mid(painter, middle + vec2(0.0, 72.0), NAME, bold(22.0), 200.0, TEXT);
        write_mid(painter, middle + vec2(0.0, 96.0), &format!("Version {VERSION}"), medium(13.0), 200.0, QUIET);
        let here = Tool::ALL.into_iter().filter(|tool| self.is_here(*tool)).count();
        let copies: usize = self.prefs.states.values().map(|state| state.copies).sum();
        let place = self.prefs.place.as_ref();
        let top = middle.y + 130.0;
        const WIDE: f32 = 150.0;
        let left = room.center().x - (3.0 * WIDE + 20.0) / 2.0;
        let place_of = |down: f32, high: f32| Rect::from_min_size(pos2(left, top + down), vec2(3.0 * WIDE + 20.0, high));
        // The card for a new version takes the place of the tiles.
        if notice::has_card(&self.updates) {
            notice::card(ui, place_of(0.0, 104.0), &self.updates, NAME);
        } else {
            for (at, (number, words)) in [(here.to_string(), "Apps"), (copies.to_string(), "Copies"), (place.map_or("Nowhere yet".into(), Place::name), "Kept in")].into_iter().enumerate() {
                let rect = Rect::from_min_size(pos2(left + at as f32 * (WIDE + 10.0), top), vec2(WIDE, 104.0));
                card(painter, rect);
                match at {
                    0 => badge(painter, rect.min + vec2(27.0, 27.0), Icon::Apps, BLUE, 26.0),
                    1 => badge(painter, rect.min + vec2(27.0, 27.0), Icon::Shield, TEAL, 26.0),
                    _ => spot(painter, rect.min + vec2(27.0, 27.0), 26.0, place.map(|place| place.kind)),
                }
                write(painter, rect.min + vec2(14.0, 62.0), &number, bold(17.0), WIDE - 28.0, TEXT);
                write(painter, rect.min + vec2(14.0, 83.0), words, medium(12.5), WIDE - 28.0, QUIET);
            }
        }
        if notice::switch(ui, place_of(116.0, notice::SWITCH), &self.updates) { self.sound(Sound::Tick) }
    }
}
