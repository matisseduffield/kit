//! The page with the settings.

use super::*;
use super::{panes::{Panes, Rows, across}, window::{EDGE, Section, TOP, View, rolled, title}};

/// How far the wheel goes.
const STEP: f32 = 48.0;

/// Which button of a row was pressed. They're next to each other, beside its words or below them.
pub(super) fn buttons(rows: &mut Rows, icon: Icon, words: &str, does: &[&str]) -> Option<usize> {
    if does.is_empty() {
        rows.bare(icon, words);
        return None;
    }
    let wides: Vec<f32> = does.iter().map(|name| button_width(rows.ui(), name, false)).collect();
    let all = wides.iter().sum::<f32>() + 8.0 * (does.len() - 1) as f32;
    let (place, ui) = (rows.action(icon, words, all), rows.ui());
    // Below the words they're all as wide.
    let below = across(place, does.len());
    let is_below = place.width() > all + 1.0;
    let (mut left, mut pressed) = (place.left(), None);
    for (at, (name, wide)) in does.iter().zip(wides).enumerate() {
        let rect = if is_below { below(at) } else { Rect::from_min_size(pos2(left, place.top()), vec2(wide, place.height())) };
        left += wide + 8.0;
        if button(ui, rect, Id::unique(("setting", words, at)), name, None, Kind::Quiet, true) { pressed = Some(at) }
    }
    pressed
}

/// Which of these was pressed, unless it already was the one.
fn choose<T: std::marker::Copy + PartialEq>(rows: &mut Rows, icon: Icon, words: &str, all: &[(T, &str)], now: &mut T) {
    let names: Vec<&str> = all.iter().map(|(_, name)| *name).collect();
    // Something else can only come from a file that was changed by hand. Then none is lit.
    let on = all.iter().position(|(value, _)| value == now);
    if let Some(at) = rows.choose(icon, words, &names, on) { *now = all[at].0 }
}

impl App {
    pub(super) fn settings_page(&mut self, ui: &egui::Ui, room: Rect) {
        title(ui, room, "Settings");
        let before = self.prefs.clone();
        let sure = self.panel.as_ref().is_some_and(|panel| panel.sure);
        let gets = self.machine.can_get();
        let list = Rect::from_min_max(pos2(room.left(), TOP), pos2(room.right(), WINDOW.y - EDGE));
        let high = ui.data(|data| data.get_temp::<f32>(tall())).unwrap_or(0.0);
        let Some(panel) = &mut self.panel else { return };
        let at = roll(ui, rolled(), &mut panel.scroll, list, high, STEP);
        let inside = part(ui, list);
        // It comes up to its place.
        let late = motion::near(ui.ctx(), 16.0 * (1.0 - enter(self.entering, 1)));
        let mut panes = Panes::new(&inside, room, TOP - at + late);
        let mut elsewhere = false;

        panes.left("Kit", |rows| {
            if rows.switch(Icon::Windows, "Start with Windows", &mut { self.along }) { self.flip_along() }
            choose(rows, Icon::Screen, "Open on", &[(First::Apps, "Apps"), (First::Backup, "Backup")], &mut self.prefs.first);
            choose(rows, Icon::Speaker, "Sounds", &[(0, "Off"), (35, "Soft"), (80, "Normal")], &mut self.prefs.sounds);
            if rows.switch(Icon::Video, "Animations", &mut { !self.prefs.still }) {
                self.prefs.still = !self.prefs.still;
                motion::settle(self.prefs.still);
            }
        });
        panes.right("Copies", |rows| {
            let name = self.prefs.place.as_ref().map_or("Choose".into(), Place::name);
            elsewhere = rows.more(Icon::Folder, "Copies go to", &name);
            choose(rows, Icon::Shield, "Copy the apps", &[(Often::ByHand, "By hand"), (Often::Hourly, "Every hour"), (Often::Daily, "Every day")], &mut self.prefs.often);
            choose(rows, Icon::Clock, "Keep older copies for", &[(30, "1 month"), (90, "3 months"), (365, "1 year"), (0, "Always")], &mut self.prefs.days);
            rows.switch(Icon::Bell, "Tell me when copying stops", &mut self.prefs.tell);
            if buttons(rows, Icon::Folder, "The copies themselves", &["Show"]).is_some() {
                match self.prefs.place.as_ref().map(|place| place.path.join(backup::PLACE)) {
                    Some(path) if path.is_dir() => self.machine.show(&path),
                    _ => self.say("There are none yet"),
                }
            }
        });
        panes.left("New apps", |rows| {
            let (own, usual) = (self.prefs.install.clone(), self.machine.usual());
            let words = if own.is_some() { ["Show", "Usual place"] } else { ["Show", "Change"] };
            match buttons(rows, Icon::Apps, "New apps go to", &words) {
                Some(0) => self.machine.show(own.as_ref().unwrap_or(&usual)),
                Some(_) if own.is_some() => self.prefs.install = None,
                Some(_) => self.aside(|machine| News::Installs(machine.pick_folder())),
                None => {}
            }
        });
        panes.right("New versions", |rows| {
            if !gets { return }
            if rows.switch(Icon::Down, "Automatic updates", &mut { self.prefs.renew }) { self.set_renew(!self.prefs.renew) }
            // Without the other it only says what's new. There's no putting it in place without looking.
            if rows.switch(Icon::Again, "Look for new ones every day", &mut { self.prefs.looks() }) {
                self.prefs.check = !self.prefs.looks();
                self.speak();
                if self.prefs.check { self.check(false) } else { self.set_renew(false) }
            }
        });
        panes.left("", |rows| {
            if !sure {
                if rows.more(Icon::Again, "Reset settings", "") && let Some(panel) = &mut self.panel { panel.sure = true }
                return;
            }
            rows.bare(Icon::Again, "Reset all settings?");
            let (room, ui) = (rows.room(38.0), rows.ui());
            let place = across(room.with_max_y(room.top() + 32.0), 2);
            let no = button(ui, place(0), Id::unique("no"), "Cancel", None, Kind::Quiet, true);
            let yes = button(ui, place(1), Id::unique("yes"), "Reset", None, Kind::Danger, true);
            if (no || yes) && let Some(panel) = &mut self.panel { panel.sure = false }
            if yes {
                self.prefs.reset();
                self.updates.reset();
                motion::settle(self.prefs.still);
                self.say("Reset. The copies stay");
            }
        });
        let now = panes.bottom() - (TOP - at + late);
        ui.data_mut(|data| data.insert_temp(tall(), now));
        if now != high { ui.ctx().request_repaint() }
        scroll_bar(ui.painter(), list.translate(vec2(12.0, 0.0)), now, at);
        if self.prefs != before {
            self.keep_prefs();
            self.sound(Sound::Tick);
            self.watch();
        }
        if elsewhere { self.turn_to(Section::Settings, View::Where) }
    }
}

/// How high the page was the last time.
fn tall() -> Id { Id::unique("settings tall") }
