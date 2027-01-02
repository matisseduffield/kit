//! The popup: whether everything is safe, and what's new. And its menu.

use super::*;
use popup::pull::Limits;
use super::{keeping::ago, window::{Section, View}};

const HERO: f32 = 70.0;
const ROW: f32 = 48.0;
const GAP: f32 = 6.0;
const ALL: f32 = 38.0;
/// More new versions than this are only in the window.
const MOST: usize = 4;
/// A cell for each app, in a popup that's pulled higher: how high they get, and from when there's room for the name.
const CELL: f32 = 84.0;
const NAMED: f32 = 62.0;
/// How wide a row is at least, by which there are two beside each other.
const WIDE: f32 = 240.0;
pub(super) const WIDEST: f32 = 600.0;

const MENU: [Choice; 2] = [Choice::Settings, Choice::Quit];

/// How many of these rows are beside each other.
fn beside(many: usize) -> usize { ((pull::wide() - 2.0 * MARGIN) / WIDE).max(1.0).min(many.max(1) as f32) as usize }

impl App {
    /// Whether what's there now goes by the size someone pulled the popup to.
    pub(super) fn is_pulled(&self) -> bool { self.page == Page::Main && self.panel.is_none() }

    pub(super) fn limits(&self) -> Option<Limits> {
        let (itself, most) = self.heights();
        self.is_pulled().then(|| Limits { least: vec2(WIDTH, itself), most: vec2(WIDEST, most) })
    }

    /// How high the first page is by itself, and the most that there's something to see in.
    fn heights(&self) -> (f32, f32) {
        let around = HERO + GAP + GAP + ALL + 2.0 * MARGIN;
        let lines = |many: usize| many.div_ceil(beside(many)) as f32 * ROW;
        match self.all_new().len() {
            0 => (around + ROW, around + if pull::wide() - 2.0 * MARGIN >= 8.0 * NAMED + 8.0 { CELL } else { 2.0 * CELL }),
            many => (around + lines(many.min(MOST)), around + lines(many)),
        }
    }

    pub(super) fn whole(&self) -> Vec2 {
        let inside = match self.page {
            Page::Menu => return menu::size(&MENU, &self.updates) + Vec2::splat(2.0 * ROOM),
            Page::News => notice::PAGE - 2.0 * MARGIN,
            Page::Main => { let (itself, most) = self.heights(); pull::high(itself, most) - 2.0 * MARGIN }
        };
        vec2(pull::wide(), inside + 2.0 * MARGIN) + Vec2::splat(2.0 * ROOM)
    }

    /// The apps with something new, or with that on its way.
    fn all_new(&self) -> Vec<Tool> { Tool::ALL.into_iter().filter(|tool| self.newer(*tool).is_some() || self.getting.contains_key(tool)).collect() }

    pub(super) fn main(&mut self, ui: &mut egui::Ui, sheet: Rect) {
        let area = sheet.shrink(MARGIN);
        let ctx = ui.ctx().clone();
        let said = self.summary();
        let top = area.with_max_y(area.top() + HERO);
        let answer = press(ui, top, Id::unique("hero"), &said.words);
        let painter = ui.painter();
        coloured(painter, top, 12.0, said.colour);
        glow(painter, top, 12.0, 14, near(&ctx, &answer));
        focused(painter, top, 12.0, &answer);
        sender(painter, top.left_center() + vec2(35.0, 0.0), 42.0, &said);
        let left = top.left_center() + vec2(68.0, 0.0);
        let room = top.width() - 80.0 - if self.keeping.copying.is_some() { 26.0 } else { 0.0 };
        write(painter, left - vec2(0.0, 9.5), &said.words, bold(14.5), room, TEXT);
        // The picture says where already.
        let below = said.since.map_or(said.below, |since| { let mut words = ago(since, self.now()); words[..1].make_ascii_uppercase(); words });
        write(painter, left + vec2(0.0, 10.0), &below, medium(12.5), room, white(184));
        if self.keeping.copying.is_some() { spinner(ui, top.right_center() - vec2(24.0, 0.0), 20.0, TEXT) }
        if let Some(gone) = motion::run(&ctx, cheered(), 0.75) { sparks(ui.painter(), top.left_center() + vec2(35.0, 0.0), gone / 0.75) }
        if answer.clicked() {
            let view = if self.prefs.place.is_none() { View::Where } else { View::All };
            return self.open_window(Section::Backup, view);
        }

        let mut rows = self.all_new();
        let list = Rect::from_min_max(pos2(area.left(), top.bottom() + GAP), area.max - vec2(0.0, ALL + GAP));
        let beside = beside(rows.len().min(MOST));
        rows.truncate(((list.height() + 0.5) / ROW) as usize * beside);
        if rows.is_empty() {
            // Nothing's new, so they're all here to be opened.
            card(ui.painter(), list);
            // With more room there are two lines of them, and their names.
            let across = if (list.width() - 8.0) / 8.0 < NAMED && list.height() >= 2.0 * ROW { 4 } else { 8 };
            let cell = vec2((list.width() - 8.0) / across as f32, list.height() / (8 / across) as f32);
            let named = if cell.x < NAMED { 0.0 } else { ((cell.y - 54.0) / 12.0).clamp(0.0, 1.0) };
            for (n, tool) in Tool::ALL.into_iter().enumerate() {
                let rect = Rect::from_min_size(list.min + vec2(4.0 + (n % across) as f32 * cell.x, (n / across) as f32 * cell.y), cell);
                let answer = press(ui, rect, Id::unique(("small", tool)), tool.name());
                let mut painter = ui.painter().clone();
                let around = rect.shrink2(vec2(0.0, 6.0 - 2.0 * named));
                glow(&painter, around, 10.0, 26, near(&ctx, &answer));
                focused(&painter, around, 10.0, &answer);
                if !self.is_here(tool) { painter.multiply_opacity(0.35) }
                logo(&painter, rect.center() - vec2(0.0, 9.0 * named), 26.0 + 4.0 * named, tool);
                if named > 0.0 {
                    write_mid(&painter, rect.center() + vec2(0.0, 19.0), tool.name(), medium(11.5), cell.x - 4.0, QUIET.gamma_multiply(named));
                }
                if answer.clicked() {
                    if self.is_here(tool) { self.start(tool) } else { self.open_window(Section::Apps, View::All) }
                    return;
                }
            }
        }
        for (n, tool) in rows.into_iter().enumerate() {
            let wide = (list.width() - (beside - 1) as f32 * GAP) / beside as f32;
            let rect = Rect::from_min_size(list.min + vec2((n % beside) as f32 * (wide + GAP), (n / beside) as f32 * ROW), vec2(wide, ROW));
            logo(ui.painter(), rect.left_center() + vec2(27.0, 0.0), 30.0, tool);
            write(ui.painter(), rect.left_center() + vec2(54.0, 0.0), tool.name(), bold(14.0), (wide - 54.0 - 90.0).max(120.0), TEXT);
            self.deed(ui, Rect::from_min_size(rect.right_center() - vec2(84.0, 15.0), vec2(74.0, 30.0)), tool);
        }

        let foot = Rect::from_min_size(pos2(area.left(), list.bottom() + GAP), vec2(area.width(), ALL));
        let answer = press(ui, foot, Id::unique("all apps"), "All apps");
        ui.painter().rect_filled(foot, round(10.0), CARD);
        glow(ui.painter(), foot, 10.0, 16, near(&ctx, &answer));
        focused(ui.painter(), foot, 10.0, &answer);
        write_mid(ui.painter(), foot.center(), "All apps", bold(13.5), 200.0, TEXT);
        if answer.clicked() { self.open_window(Section::Apps, View::All) }
    }

    pub(super) fn menu(&mut self, ui: &mut egui::Ui, sheet: Rect) {
        match menu::draw(ui, sheet, &MENU, &self.updates) {
            None => {}
            Some(menu::Pressed::Update) => {
                self.page = Page::News;
                platform::left_menu();
            }
            Some(menu::Pressed::Of(Choice::Quit)) => self.quit(),
            Some(menu::Pressed::Of(_)) => self.open_window(Section::Settings, View::All),
        }
    }
}
