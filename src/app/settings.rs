//! The page with the settings.

use super::*;
use super::window::{EDGE, Section, TOP, View, rolled, title, two};

const ROW: f32 = 48.0;
const GAP: f32 = 12.0;

/// One of the rows of a card, from its top.
pub(super) struct Rows<'a> {
    ui: &'a egui::Ui,
    rect: Rect,
    first: bool,
}

impl<'a> Rows<'a> {
    pub(super) fn on(ui: &'a egui::Ui, left: f32, top: f32, wide: f32) -> Self {
        Self { ui, rect: Rect::from_min_size(pos2(left, top + 4.0), vec2(wide, ROW)), first: true }
    }

    /// The drawing and the words of the next row. Gives back the middle of its right end.
    pub(super) fn next(&mut self, icon: Icon, colour: Color32, words: &str) -> (Rect, Pos2) {
        let rect = self.rect;
        let painter = self.ui.painter();
        if !std::mem::take(&mut self.first) {
            painter.hline(rect.left() + 52.0..=rect.right(), rect.top(), Stroke::new(1.0, white(14)));
        }
        badge(painter, rect.left_center() + vec2(27.0, 0.0), icon, colour, 26.0);
        write(painter, rect.left_center() + vec2(52.0, 0.0), words, medium(14.0), 290.0, TEXT);
        self.rect = rect.translate(vec2(0.0, ROW));
        (rect, rect.right_center() - vec2(13.0, 0.0))
    }

    /// True if it was pressed.
    pub(super) fn switch(&mut self, icon: Icon, colour: Color32, words: &str, on: bool) -> bool {
        let answer = press(self.ui, self.rect, Id::unique(("setting", words)), words);
        glow(self.ui.painter(), self.rect.shrink2(vec2(4.0, 2.0)), 9.0, 12, near(self.ui.ctx(), &answer));
        focused(self.ui.painter(), self.rect.shrink2(vec2(4.0, 2.0)), 9.0, &answer);
        let (_, end) = self.next(icon, colour, words);
        toggle(self.ui, end - vec2(17.0, 0.0), answer.id, on);
        answer.clicked()
    }

    /// Which of these was pressed, unless it already was the one.
    pub(super) fn choose<T: std::marker::Copy + PartialEq>(&mut self, icon: Icon, colour: Color32, words: &str, all: &[(T, &str)], now: T) -> Option<T> {
        let (_, end) = self.next(icon, colour, words);
        let names: Vec<&str> = all.iter().map(|(_, name)| *name).collect();
        // Something else can only come from a file that was changed by hand. Then none is lit.
        let on = all.iter().position(|(value, _)| *value == now).unwrap_or(usize::MAX);
        segments(self.ui, end, words, &names, on).filter(|at| *at != on).map(|at| all[at].0)
    }

    /// Whether a button at the end was pressed.
    pub(super) fn button(&mut self, icon: Icon, colour: Color32, words: &str, does: &[&str]) -> Option<usize> {
        let (_, mut end) = self.next(icon, colour, words);
        let mut pressed = None;
        for (at, name) in does.iter().enumerate().rev() {
            let wide = button_width(self.ui, name, false);
            let rect = Rect::from_min_size(end - vec2(wide, 15.0), vec2(wide, 30.0));
            end.x -= wide + 8.0;
            if button(self.ui, rect, Id::unique(("setting", words, at)), name, None, Kind::Quiet, true) {
                pressed = Some(at);
            }
        }
        pressed
    }

    /// Leads to another page. True if it was pressed.
    pub(super) fn link(&mut self, icon: Icon, colour: Color32, words: &str, more: &str) -> bool {
        let answer = press(self.ui, self.rect, Id::unique(("setting", words)), words);
        glow(self.ui.painter(), self.rect.shrink2(vec2(4.0, 2.0)), 9.0, 12, near(self.ui.ctx(), &answer));
        focused(self.ui.painter(), self.rect.shrink2(vec2(4.0, 2.0)), 9.0, &answer);
        let (_, end) = self.next(icon, colour, words);
        draw(self.ui.painter(), end - vec2(8.0, 0.0), Icon::Right, 15.0, 1.6, QUIET);
        write_to(self.ui.painter(), end - vec2(23.0, 0.0), more, medium(13.0), 260.0, QUIET);
        answer.clicked()
    }
}

impl App {
    pub(super) fn settings_page(&mut self, ui: &egui::Ui, room: Rect) {
        let ctx = ui.ctx().clone();
        title(ui, room, "Settings");
        let before = self.prefs.clone();
        let sure = self.panel.as_ref().is_some_and(|panel| panel.sure);
        let shown = motion::turn(&ctx, Id::unique("advanced shown"), self.prefs.advanced, motion::SMOOTH);
        let gets = self.machine.can_get();
        let extra = if gets { 5.0 } else { 4.0 };
        let highs = [if gets { 4.0 } else { 3.0 }, 4.0].map(|rows| rows * ROW + 8.0);
        let last = ROW + 8.0 + extra * ROW * shown;
        let all = highs[0] + highs[1] + 2.0 * GAP + last;
        let list = Rect::from_min_max(pos2(room.left(), TOP), pos2(room.right(), WINDOW.y - EDGE));
        let Some(panel) = &mut self.panel else { return };
        // Goes along with the advanced options while they open below, or nobody would see them.
        if self.prefs.advanced && shown < 1.0 { panel.scroll = f32::MAX }
        let at = roll(ui, rolled(), &mut panel.scroll, list, all, ROW);
        let inside = part(ui, list);
        let page = ui;
        let ui = &inside;
        let mut top = list.top() - at;
        let (entering, mut many) = (self.entering, 0);
        let mut next = |high: f32| {
            // One after the other they come up to their places.
            let late = motion::near(&ctx, 16.0 * (1.0 - enter(entering, many * 2)));
            many += 1;
            let rect = Rect::from_min_size(pos2(list.left(), top + late), vec2(list.width(), high));
            card(ui.painter(), rect);
            top += high + GAP;
            Rows::on(ui, rect.left(), rect.top(), rect.width())
        };

        let mut rows = next(highs[0]);
        if rows.switch(Icon::Windows, BLUE, "Start with Windows", self.along) { self.flip_along() }
        if let Some(first) = rows.choose(Icon::Screen, VIOLET, "Open on", &[(First::Apps, "Apps"), (First::Backup, "Backup")], self.prefs.first) { self.prefs.first = first }
        if let Some(loud) = rows.choose(Icon::Speaker, PINK, "Sounds", &[(0, "Off"), (35, "Soft"), (80, "Normal")], self.prefs.sounds) { self.prefs.sounds = loud }
        if gets && rows.switch(Icon::Down, BLUE, "Automatic updates", self.prefs.renew) { self.set_renew(!self.prefs.renew) }

        let mut rows = next(highs[1]);
        let name = self.prefs.place.as_ref().map_or("Choose".into(), Place::name);
        let elsewhere = rows.link(Icon::Folder, ORANGE, "Copies go to", &name);
        if let Some(often) = rows.choose(Icon::Shield, TEAL, "Copy the apps", &[(Often::ByHand, "By hand"), (Often::Hourly, "Every hour"), (Often::Daily, "Every day")], self.prefs.often) { self.prefs.often = often }
        if let Some(days) = rows.choose(Icon::Clock, VIOLET, "Keep older copies for", &[(30, "1 month"), (90, "3 months"), (365, "1 year"), (0, "Always")], self.prefs.days) { self.prefs.days = days }
        if rows.switch(Icon::Bell, RED, "Tell me when copying stops", self.prefs.tell) { self.prefs.tell = !self.prefs.tell }

        let mut rows = next(last);
        if rows.switch(Icon::Sliders, GREY, "Advanced options", self.prefs.advanced) {
            self.prefs.advanced = !self.prefs.advanced;
            if self.prefs.advanced && let Some(panel) = &mut self.panel { panel.scroll = f32::MAX }
        }
        if shown > 0.0 {
            // Only as much of them as the card has room for by now.
            let card = Rect::from_min_size(rows.rect.min, vec2(list.width(), extra * ROW * shown));
            let more = part(ui, card.intersect(list));
            let mut rows = Rows { ui: &more, rect: rows.rect, first: false };
            if rows.switch(Icon::Video, PINK, "Animations", !self.prefs.still) {
                self.prefs.still = !self.prefs.still;
                motion::settle(self.prefs.still);
            }
            // Without the other it only says what's new. There's no putting it in place without looking.
            if gets && rows.switch(Icon::Down, LEAF, "Look for new versions every day", self.prefs.looks()) {
                self.prefs.check = !self.prefs.looks();
                if self.prefs.check { self.check(false) } else { self.set_renew(false) }
            }
            let (own, usual) = (self.prefs.install.clone(), self.machine.usual());
            let words = if own.is_some() { ["Show", "Usual place"] } else { ["Show", "Change"] };
            match rows.button(Icon::Apps, BLUE, "New apps go to", &words) {
                Some(0) => self.machine.show(own.as_ref().unwrap_or(&usual)),
                Some(_) if own.is_some() => self.prefs.install = None,
                Some(_) => self.aside(|machine| News::Installs(machine.pick_folder())),
                None => {}
            }
            if rows.button(Icon::Folder, ORANGE, "The copies themselves", &["Show"]).is_some() {
                match self.prefs.place.as_ref().map(|place| place.path.join(backup::PLACE)) {
                    Some(path) if path.is_dir() => self.machine.show(&path),
                    _ => self.say("There are none yet"),
                }
            }
            if sure {
                let (_, end) = rows.next(Icon::Again, RED, "Reset all settings?");
                let (no, yes) = two(&more, end, "Cancel", "Reset", Kind::Danger);
                if (no || yes) && let Some(panel) = &mut self.panel { panel.sure = false }
                if yes {
                    self.prefs.reset();
                    self.updates.turn(false);
                    motion::settle(self.prefs.still);
                    self.say("Reset. The copies stay");
                }
            } else if rows.button(Icon::Again, RED, "Reset all settings", &["Reset"]).is_some() && let Some(panel) = &mut self.panel {
                panel.sure = true;
            }
        }
        scroll_bar(page.painter(), list.translate(vec2(12.0, 0.0)), all, at);
        if self.prefs != before {
            self.keep_prefs();
            self.sound(Sound::Tick);
            self.watch();
        }
        if elsewhere { self.turn_to(Section::Settings, View::Where) }
    }
}
