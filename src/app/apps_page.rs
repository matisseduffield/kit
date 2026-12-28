//! The list of the eight apps, and the page of one.

use super::*;
use super::{keeping::{ago, copies}, settings::Rows, window::{EDGE, Section, TOP, View, banner, title, two}};

const ROW: f32 = 59.0;

impl App {
    /// What an app needs most, on a button that fills `rect`: getting it, a new version, or opening it.
    pub(super) fn deed(&mut self, ui: &egui::Ui, rect: Rect, tool: Tool) {
        if let Some(progress) = self.getting.get(&tool) {
            let part = progress.part.load(Relaxed) as f32 / 1000.0;
            let middle = pos2(rect.right() - 17.0, rect.center().y);
            if part > 0.0 {
                let there = motion::follow(ui.ctx(), Id::unique(("getting", tool)), part, motion::SMOOTH);
                gauge(ui.painter(), middle, 9.0, 3.0, there, BLUE);
                // Nothing says when it's further.
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            } else {
                spinner(ui, middle, 24.0, BLUE);
            }
            return;
        }
        let (words, kind) = if self.newer(tool).is_some() { ("Update", Kind::Blue) } else if self.is_here(tool) { ("Open", Kind::Quiet) } else { ("Get", Kind::Main) };
        if button(ui, rect, Id::unique(("deed", tool)), words, None, kind, self.found.is_some() && !self.is_changing(tool)) {
            match words {
                "Open" => self.start(tool),
                "Get" => self.fetch(tool, Some(false)),
                _ => self.fetch(tool, None),
            }
        }
    }

    pub(super) fn apps_page(&mut self, ui: &egui::Ui, room: Rect) {
        let ctx = ui.ctx().clone();
        title(ui, room, "Apps");
        // Beside the button that closes the window.
        let end = pos2(room.right() - 34.0, 33.0);
        if self.updates().iter().any(|tool| !self.getting.contains_key(tool)) {
            let wide = button_width(ui, "Update all", false);
            if button(ui, Rect::from_min_size(end - vec2(wide, 15.0), vec2(wide, 30.0)), Id::unique("update all"), "Update all", None, Kind::Blue, true) { self.fetch_all() }
        } else if self.checking {
            spinner(ui, end - vec2(15.0, 0.0), 22.0, TEXT);
        } else if self.machine.can_get() && self.getting.is_empty() {
            let wide = button_width(ui, "Check for updates", false);
            if button(ui, Rect::from_min_size(end - vec2(wide, 15.0), vec2(wide, 30.0)), Id::unique("check"), "Check for updates", None, Kind::Quiet, true) { self.check(true) }
        }
        let list = Rect::from_min_size(pos2(room.left(), TOP), vec2(room.width(), 8.0 * ROW + 8.0));
        card(ui.painter(), list);
        for (n, tool) in Tool::ALL.into_iter().enumerate() {
            let there = enter(self.entering, n + 1);
            let rect = Rect::from_min_size(pos2(list.left(), list.top() + 4.0 + n as f32 * ROW + motion::near(&ctx, 10.0 * (1.0 - there))), vec2(list.width(), ROW));
            let mut row = part(ui, rect);
            row.multiply_opacity(there);
            let here = self.is_here(tool);
            let answer = press(&row, rect, Id::unique(("app", tool)), tool.name());
            let painter = row.painter();
            if n > 0 { painter.hline(rect.left() + 65.0..=rect.right() - 14.0, rect.top(), Stroke::new(1.0, white(14))); }
            if here {
                glow(painter, rect.shrink2(vec2(4.0, 2.0)), 10.0, 12, near(&ctx, &answer));
                focused(painter, rect.shrink2(vec2(4.0, 2.0)), 10.0, &answer);
            }
            logo(painter, rect.left_center() + vec2(33.0, 0.0), 38.0, tool);
            let left = rect.left_center() + vec2(65.0, 0.0);
            write(painter, left - vec2(0.0, 9.0), tool.name(), bold(14.5), 240.0, TEXT);
            write(painter, left + vec2(0.0, 9.5), tool.does(), medium(12.5), 240.0, QUIET);
            let button = Rect::from_min_size(rect.right_center() - vec2(94.0, 15.0), vec2(80.0, 30.0));
            if let Some(found) = self.get(tool) { write_to(painter, button.left_center() - vec2(17.0, 0.0), &found.version, medium(13.0), 80.0, QUIET); }
            self.deed(&row, button, tool);
            if answer.clicked() && here && self.panel.is_some() { self.turn_to(Section::Apps, View::One(tool)) }
        }
    }

    pub(super) fn one_page(&mut self, ui: &egui::Ui, room: Rect, tool: Tool) {
        self.back_title(ui, room, tool.name());
        let Some(found) = self.get(tool).cloned() else { return };
        let changing = self.is_changing(tool);
        let sure = self.panel.as_ref().is_some_and(|panel| panel.sure) && !changing;
        let newer = self.newer(tool).cloned();
        let (words, below) = match &newer {
            _ if sure => (format!("Remove {}?", tool.name()), "What it keeps stays on this PC".to_owned()),
            Some(newer) => (format!("{} is here", newer.version), if newer.says.is_empty() { format!("You have {}", found.version) } else { newer.says.clone() }),
            None => (tool.does().to_owned(), if found.version.is_empty() { String::new() } else { format!("Version {}", found.version) }),
        };
        let top = banner(ui, room, tool, &words, &below);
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
        // Rarely wanted, but never hidden once it's off.
        let stays = self.prefs.stays.contains(&tool);
        let updating = self.prefs.advanced || stays;
        let list = Rect::from_min_size(pos2(room.left(), top.bottom() + 12.0), vec2(room.width(), if updating { 5.0 } else { 4.0 } * 48.0 + 8.0));
        card(ui.painter(), list);
        debug_assert!(list.bottom() < WINDOW.y - EDGE);
        let mut rows = Rows::on(ui, list.left(), list.top(), list.width());
        if rows.switch(Icon::Windows, BLUE, "Start with Windows", found.along) { self.flip(tool) }
        let on = self.prefs.copies(tool);
        if rows.switch(Icon::Shield, TEAL, "Back up", on) {
            if on { self.prefs.left_out.push(tool) } else { self.prefs.left_out.retain(|other| *other != tool) }
            self.keep_prefs();
            self.sound(Sound::Tick);
            if !on { self.copy_these(vec![tool], false) }
        }
        let state = self.prefs.states.get(&tool).cloned().unwrap_or_default();
        let words = if state.copies == 0 { String::new() } else { format!("{}, {}", copies(state.copies), ago(self.sure(tool), self.now())) };
        if rows.link(Icon::Clock, VIOLET, "Copies", &words) { self.turn_to(Section::Backup, View::Copies(tool)) }
        if updating && rows.switch(Icon::Again, LEAF, "Offer new versions", !stays) {
            if stays { self.prefs.stays.retain(|other| *other != tool) } else { self.prefs.stays.push(tool) }
            self.keep_prefs();
            self.sound(Sound::Tick);
        }
        // It's asked about above by then.
        let does: &[&str] = if sure || changing { &[] } else { &["Remove"] };
        if rows.button(Icon::Trash, GREY, "Remove from this PC", does).is_some() && let Some(panel) = &mut self.panel { panel.sure = true }
    }
}
