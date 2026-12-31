//! Backup: how each app is doing, and the older copies of one.

use super::*;
use super::{keeping::{Way, ago, copies, sized, when_among}, window::{EDGE, Section, TOP, View, banner, rolled, title, two}};

const GAP: f32 = 12.0;
const TILE: f32 = 151.0;
const WIDE: f32 = 60.0;
const ROW: f32 = 50.0;

impl App {
    pub(super) fn backup_page(&mut self, ui: &egui::Ui, room: Rect) {
        let ctx = ui.ctx().clone();
        title(ui, room, "Backup");
        let said = self.summary();
        let painter = ui.painter();
        let top = Rect::from_min_size(pos2(room.left(), TOP), vec2(room.width(), 84.0));
        coloured(painter, top, 14.0, said.colour);
        sender(painter, top.left_center() + vec2(42.0, 0.0), 50.0, &said);
        let left = pos2(top.left() + 82.0, top.center().y);
        write(painter, left - vec2(0.0, 10.5), &said.words, bold(17.0), 290.0, TEXT);
        // It's safe now, but not for long.
        let below = if said.since.is_some() && self.copies_by_itself() && !self.along { "Kit doesn’t start with Windows yet" } else { &said.below };
        write(painter, left + vec2(0.0, 11.5), below, medium(13.0), 290.0, white(184));
        if let Some(gone) = motion::run(&ctx, cheered(), 0.75) { sparks(painter, top.left_center() + vec2(42.0, 0.0), gone / 0.75) }
        let mut end = top.right_center() - vec2(18.0, 0.0);
        let mut deed = |words: &str, kind: Kind, can: bool| {
            let wide = button_width(ui, words, false);
            let rect = Rect::from_min_size(end - vec2(wide, 17.0), vec2(wide, 34.0));
            end.x -= wide + 8.0;
            button(ui, rect, Id::unique(("backup", words)), words, None, kind, can)
        };
        if self.prefs.place.is_none() {
            if deed("Choose", Kind::Main, true) { return self.turn_to(Section::Backup, View::Where) }
        } else if self.keeping.copying.is_some() {
            spinner(ui, end - vec2(12.0, 0.0), 24.0, TEXT);
        } else {
            if deed("Copy now", Kind::Main, !self.kept().is_empty() && self.keeping.going_back.is_none()) { self.copy_all(true) }
            if deed("Change", Kind::Quiet, true) { return self.turn_to(Section::Backup, View::Where) }
        }

        let wide = (room.width() - 3.0 * GAP) / 4.0;
        for (n, tool) in Tool::ALL.into_iter().enumerate() {
            let corner = pos2(room.left() + (n % 4) as f32 * (wide + GAP), top.bottom() + GAP + (n / 4) as f32 * (TILE + GAP));
            let whole = Rect::from_min_size(corner, vec2(wide, TILE));
            let answer = press(ui, whole, Id::unique(("kept", tool)), tool.name());
            let there = enter(self.entering, n + 1);
            let rect = Rect::from_center_size(whole.center(), whole.size() * (0.94 + 0.06 * there));
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(there);
            let kept = self.is_here(tool) && self.prefs.copies(tool);
            let mut inside = painter.clone();
            inside.multiply_opacity(if kept { 1.0 } else { 0.5 });
            blend(&inside, rect, 14.0, colours(tool));
            glow(&painter, rect, 14.0, 14, near(&ctx, &answer));
            focused(&painter, rect, 14.0, &answer);
            logo(&inside, rect.min + vec2(35.0, 35.0), 44.0, tool);
            let foot = rect.left_bottom() + vec2(13.0, 0.0);
            write(&inside, foot - vec2(0.0, 37.0), tool.name(), bold(14.5), wide - 26.0, TEXT);
            let state = self.prefs.states.get(&tool).cloned().unwrap_or_default();
            let trouble = self.trouble(tool).cloned();
            let (icon, words) = match (tool.lock(), &trouble) {
                _ if !self.is_here(tool) => (None, if self.found.is_some() { "Not on this PC".to_owned() } else { String::new() }),
                _ if !self.prefs.copies(tool) => (None, "Left out".into()),
                (_, Some(_)) => (None, "Needs a look".into()),
                _ if self.prefs.place.is_none() || state.copies == 0 => (None, "No copies yet".into()),
                _ if self.way(tool) == Way::Going => (None, "On its way".into()),
                _ if self.way(tool) == Way::Stuck => (None, "Not sent yet".into()),
                (Lock::Password, _) => (Some(Icon::Lock), "Locked".into()),
                (Lock::Here, _) if self.moving.on => (Some(Icon::Lock), "Locked".into()),
                (Lock::Here, _) => (Some(Icon::Screen), "Opens on this PC".into()),
                (Lock::None, _) => (None, copies(state.copies)),
            };
            let line = foot - vec2(0.0, 18.0);
            if let Some(icon) = icon { draw(&inside, line + vec2(6.0, 0.0), icon, 13.0, 1.7, white(190)) }
            write(&inside, line + vec2(if icon.is_some() { 17.0 } else { 0.0 }, 0.0), &words, medium(12.5), wide - 26.0 - if icon.is_some() { 17.0 } else { 0.0 }, white(190));
            let middle = pos2(rect.right() - 21.0, rect.top() + 21.0);
            if kept && self.keeping.copying == Some(tool) {
                let mut turning = part(ui, whole);
                turning.multiply_opacity(there);
                spinner(&turning, middle, 18.0, TEXT);
            } else if kept && trouble.is_some() {
                painter.circle_filled(middle, 9.0, ORANGE);
                painter.text(middle, egui::Align2::CENTER_CENTER, "!", bold(13.0), look::PANEL);
            } else if kept && self.sure(tool) > 0 && self.prefs.place.is_some() {
                self.way(tool).mark(&painter, middle, 9.0);
            }
            if answer.clicked() { return self.turn_to(Section::Backup, View::Copies(tool)) }
        }

        // What Tidy does by itself, and is only shown here. Beside it, the way to another PC.
        let half = (room.width() - GAP) / 2.0;
        let place = |n: f32| Rect::from_min_size(pos2(room.left() + n * (half + GAP), top.bottom() + 3.0 * GAP + 2.0 * TILE), vec2(half, WIDE));
        let mut last = part(ui, place(0.0).union(place(1.0)));
        last.multiply_opacity(enter(self.entering, 9));
        let row = |rect: Rect, name: &str, words: &str, ink: Color32, icons: &[(Icon, Color32)]| {
            let answer = press(&last, rect, Id::unique(("last", name)), name);
            let painter = last.painter();
            card(painter, rect);
            glow(painter, rect, 13.0, 12, near(&ctx, &answer));
            focused(painter, rect, 13.0, &answer);
            for (at, (icon, colour)) in icons.iter().enumerate() {
                let middle = rect.left_center() + vec2(32.0 + (icons.len() - 1 - at) as f32 * 15.0, 0.0);
                painter.rect_filled(Rect::from_center_size(middle, Vec2::splat(37.0)), round(12.0), CARD);
                badge(painter, middle, *icon, *colour, 32.0);
            }
            let left = 62.0 + (icons.len() - 1) as f32 * 15.0;
            write(painter, rect.left_center() + vec2(left, -9.0), name, bold(14.5), half - left - 40.0, TEXT);
            write(painter, rect.left_center() + vec2(left, 9.5), words, medium(12.5), half - left - 40.0, ink);
            draw(painter, rect.right_center() - vec2(24.0, 0.0), Icon::Right, 15.0, 1.6, QUIET);
            answer.clicked()
        };
        let games = self.games.clone().filter(|games| games.many > 0);
        let words = match &games {
            Some(Games { many, to }) => {
                let many = if *many == 1 { "1 thing".to_owned() } else { format!("{many} things") };
                match to { Some(to) => format!("{many} from Tidy, on {to}"), None => format!("{many} from Tidy") }
            }
            None if self.is_here(Tool::Tidy) => "Set up in Tidy".into(),
            None => "Tidy keeps those safe".into(),
        };
        if row(place(0.0), "Games and folders", &words, QUIET, &[(Icon::Photo, LEAF), (Icon::Text, BLUE), (Icon::Game, VIOLET)]) {
            if self.is_here(Tool::Tidy) { self.start(Tool::Tidy) } else { self.turn_to(Section::Apps, View::All) }
            return;
        }
        let (words, bad) = self.moving_words();
        if row(place(1.0), "Moving to a new PC", &words, if bad { ORANGE } else { QUIET }, &[(Icon::Screen, BLUE)]) {
            if self.moving.trip.is_some() || self.prefs.waits.is_some() { self.come_from_another() } else { self.turn_to(Section::Backup, View::Ready) }
        }
    }

    // ------------------------------------------------------------ the copies of one

    pub(super) fn copies_page(&mut self, ui: &egui::Ui, room: Rect, tool: Tool) {
        let ctx = ui.ctx().clone();
        self.back_title(ui, room, tool.name());
        // It may have gone somewhere else just now.
        let Some(panel) = self.panel.as_ref().filter(|panel| panel.view == View::Copies(tool)) else { return };
        // While something's copied, or the app is updated, nothing can go back, also if it was asked about already.
        let free = self.keeping.copying.is_none() && self.keeping.going_back.is_none() && !self.is_changing(tool);
        let sure = panel.sure && free;
        let seen = self.keeping.copies.as_ref().filter(|(which, _)| *which == tool).map(|(_, all)| all.clone());
        let all = seen.clone().unwrap_or_default();
        let chosen = self.keeping.chosen.min(all.len().saturating_sub(1));
        let sure_at = self.sure(tool);
        let checked = match () {
            _ if sure_at == 0 => "Not copied yet".into(),
            _ if self.way(tool) == Way::Going => "The newest is on its way".into(),
            _ if self.way(tool) == Way::Stuck => format!("The newest isn’t in {} yet", self.prefs.place.as_ref().map(Place::name).unwrap_or_default()),
            _ => format!("Checked {}", ago(sure_at, self.now())),
        };
        let (words, below) = match (all.get(chosen), self.trouble(tool)) {
            (Some(copy), _) if sure => {
                let more = match tool.lock() {
                    Lock::Here if copy.from.is_some() => "Only its settings. The rest opens on its own PC",
                    Lock::Password => "It opens with the password it had then",
                    _ => "So you can always undo this",
                };
                ("How it is now is copied first".to_owned(), more.to_owned())
            }
            (_, Some(why)) => (self.why(why), checked),
            _ if self.prefs.place.is_none() => (tool.does().into(), "Pick where copies go first".into()),
            _ if self.keeping.away => (tool.does().into(), checked),
            _ if all.is_empty() => (tool.does().into(), if seen.is_some() { "Not copied yet".into() } else { String::new() }),
            _ => (copies(all.len()), checked),
        };
        let top = banner(ui, room, colours(tool), tool.picture(), &words, &below);
        let end = top.right_center() - vec2(18.0, 0.0);
        if !sure && let Some(copy) = all.get(chosen) {
            let wide = button_width(ui, "Show", false);
            if button(ui, Rect::from_min_size(end - vec2(wide, 17.0), vec2(wide, 34.0)), Id::unique("show"), "Show", None, Kind::Quiet, true) { self.machine.show(&copy.path) }
        }

        let place = Rect::from_min_max(pos2(room.left(), top.bottom() + GAP), pos2(room.right(), WINDOW.y - EDGE));
        if seen.is_none() || self.keeping.going_back.is_some() {
            card(ui.painter(), place);
            spinner(ui, place.center() - vec2(0.0, 12.0), 32.0, TEXT);
            write_mid(ui.painter(), place.center() + vec2(0.0, 24.0), if self.keeping.going_back.is_some() { "Putting it back" } else { "Looking" }, medium(13.0), 200.0, QUIET);
            return;
        }
        if all.is_empty() {
            card(ui.painter(), place);
            badge(ui.painter(), place.center() - vec2(0.0, 40.0), Icon::Clock, GREY, 48.0);
            let away = self.keeping.away;
            let title = if away { self.why(&Trouble::Away) } else if self.is_here(tool) { "No copies yet".into() } else { "Not on this PC".into() };
            write_mid(ui.painter(), place.center() + vec2(0.0, 6.0), &title, bold(15.0), 300.0, TEXT);
            let words = if away { "Look again" } else if !self.is_here(tool) { "Get it" } else if self.prefs.place.is_none() { "Choose a place" } else if self.prefs.copies(tool) { "Copy now" } else { "Back it up" };
            let wide = button_width(ui, words, false);
            if button(ui, Rect::from_center_size(place.center() + vec2(0.0, 42.0), vec2(wide, 34.0)), Id::unique("begin"), words, None, Kind::Main, free) {
                if away {
                    self.see_copies(tool);
                } else if !self.is_here(tool) {
                    self.turn_to(Section::Apps, View::All);
                    self.fetch(tool, Some(false));
                } else if self.prefs.place.is_none() {
                    self.turn_to(Section::Backup, View::Where);
                } else {
                    self.prefs.left_out.retain(|other| *other != tool);
                    self.copy_these(vec![tool], true);
                }
            }
            return;
        }
        let long = all.len() as f32 * ROW + 12.0;
        let list = Rect::from_min_size(place.min, vec2(place.width(), long.min(place.height())));
        card(ui.painter(), list);
        let Some(panel) = &mut self.panel else { return };
        let at = roll(ui, rolled(), &mut panel.scroll, list, long, ROW);
        let inside = part(ui, list.shrink2(vec2(0.0, 1.0)));
        let now = wall(&*self.machine, self.now());
        let mut wanted = None;
        for (n, copy) in all.iter().enumerate() {
            let rect = Rect::from_min_size(pos2(list.left() + 6.0, list.top() + 6.0 + n as f32 * ROW - at), vec2(list.width() - if long > list.height() { 20.0 } else { 12.0 }, ROW));
            // One more at each end, for the keyboard to go on to.
            if !rect.expand2(vec2(0.0, ROW)).intersects(list) { continue }
            let name = when_among(&all, n, now);
            let answer = press(&inside, rect, Id::unique(("copy", &copy.path)), &name);
            let there = enter(self.entering, n.saturating_sub((at / ROW) as usize) + 1);
            let mut row = part(&inside, rect);
            row.multiply_opacity(there);
            let painter = row.painter();
            let on = motion::turn(&ctx, answer.id.with("on"), n == chosen, motion::QUICK);
            glow(painter, rect.shrink2(vec2(0.0, 1.0)), 9.0, 26, on.max(0.45 * near(&ctx, &answer)));
            focused(painter, rect.shrink2(vec2(0.0, 1.0)), 9.0, &answer);
            // One line through all the dots.
            let line = rect.left() + 21.0;
            let (up, down) = (if n == 0 { rect.center().y } else { rect.top() }, if n + 1 == all.len() { rect.center().y } else { rect.bottom() });
            painter.vline(line, up..=down, Stroke::new(2.0, Color32::from_rgb(0x3B, 0x40, 0x43)));
            painter.circle_filled(pos2(line, rect.center().y), 5.0, Color32::from_rgb(0x5B, 0x61, 0x65).lerp_to_gamma(TEAL, on));
            let end = rect.right_center() - vec2(12.0, 0.0);
            let asked = n == chosen && sure;
            let words = if asked { format!("Go back to {}?", name.replace("Today", "today").replace("Yesterday", "yesterday")) } else { name };
            write(painter, rect.left_center() + vec2(44.0, 0.0), &words, bold(14.0), 330.0, TEXT);
            let mut x = end.x;
            if asked {
                let (no, yes) = two(&row, end, "Cancel", "Go back", Kind::Main);
                if no || yes { wanted = Some(yes) }
            } else {
                if n == chosen {
                    let wide = button_width(ui, "Go back", false);
                    if button(&row, Rect::from_min_size(end - vec2(wide, 16.0), vec2(wide, 32.0)), Id::unique("go back"), "Go back", None, Kind::Main, free) && let Some(panel) = &mut self.panel { panel.sure = true }
                    x -= wide + 14.0;
                }
                let words = match &copy.from {
                    Some(pc) => format!("{pc}, {}", sized(copy.size)),
                    None if copy.before => format!("Before going back, {}", sized(copy.size)),
                    None => sized(copy.size),
                };
                write_to(painter, pos2(x, end.y), &words, medium(13.0), 220.0, QUIET);
            }
            if answer.clicked() && n != chosen {
                self.keeping.chosen = n;
                self.sound(Sound::Tick);
                if let Some(panel) = &mut self.panel { panel.sure = false }
            }
        }
        scroll_bar(ui.painter(), list, long, at);
        if let Some(yes) = wanted {
            if let Some(panel) = &mut self.panel { panel.sure = false }
            if yes { self.go_back(tool, all[chosen].clone()) }
        }
    }
}
