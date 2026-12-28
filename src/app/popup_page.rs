//! The popup: whether everything is safe, and what's new. And its menu.

use super::*;
use super::{keeping::ago, window::{Section, View}};

const HERO: f32 = 70.0;
const ROW: f32 = 48.0;
const GAP: f32 = 6.0;
const ALL: f32 = 38.0;
const OPTION: f32 = 42.0;
const BREAK: f32 = 13.0;
/// More new versions than this are only in the window.
const MOST: usize = 4;

#[derive(Clone, Copy)]
enum Choice { Update, Copy, Window, Settings, Along, Quit }

const CHOICES: [Option<Choice>; 6] = [Some(Choice::Copy), Some(Choice::Window), Some(Choice::Settings), None, Some(Choice::Along), Some(Choice::Quit)];

impl App {
    pub(super) fn whole(&self) -> Vec2 {
        let inside = match self.page {
            Page::Menu => CHOICES.iter().map(|choice| if choice.is_some() { OPTION } else { BREAK }).sum::<f32>() + if notice::offer(&self.updates).is_some() { OPTION } else { 0.0 },
            Page::News => notice::PAGE - 2.0 * MARGIN,
            Page::Main => HERO + GAP + self.new_rows().len().max(1) as f32 * ROW + GAP + ALL,
        };
        vec2(WIDTH, inside + 2.0 * MARGIN) + Vec2::splat(2.0 * ROOM)
    }

    /// The apps with something new, or with that on its way.
    fn new_rows(&self) -> Vec<Tool> { Tool::ALL.into_iter().filter(|tool| self.newer(*tool).is_some() || self.getting.contains_key(tool)).take(MOST).collect() }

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
        spot(painter, top.left_center() + vec2(35.0, 0.0), 42.0, said.kind);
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

        let rows = self.new_rows();
        let list = Rect::from_min_size(pos2(area.left(), top.bottom() + GAP), vec2(area.width(), rows.len().max(1) as f32 * ROW));
        if rows.is_empty() {
            // Nothing's new, so they're all here to be opened.
            card(ui.painter(), list);
            let wide = (list.width() - 8.0) / 8.0;
            for (n, tool) in Tool::ALL.into_iter().enumerate() {
                let rect = Rect::from_min_size(list.min + vec2(4.0 + n as f32 * wide, 0.0), vec2(wide, ROW));
                let answer = press(ui, rect, Id::unique(("small", tool)), tool.name());
                let mut painter = ui.painter().clone();
                glow(&painter, rect.shrink2(vec2(0.0, 6.0)), 10.0, 26, near(&ctx, &answer));
                focused(&painter, rect.shrink2(vec2(0.0, 6.0)), 10.0, &answer);
                if !self.is_here(tool) { painter.multiply_opacity(0.35) }
                logo(&painter, rect.center(), 26.0, tool);
                if answer.clicked() {
                    if self.is_here(tool) { self.start(tool) } else { self.open_window(Section::Apps, View::All) }
                    return;
                }
            }
        }
        for (n, tool) in rows.into_iter().enumerate() {
            let rect = Rect::from_min_size(list.min + vec2(0.0, n as f32 * ROW), vec2(list.width(), ROW));
            logo(ui.painter(), rect.left_center() + vec2(27.0, 0.0), 30.0, tool);
            write(ui.painter(), rect.left_center() + vec2(54.0, 0.0), tool.name(), bold(14.0), 120.0, TEXT);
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
        let mut top = sheet.top() + MARGIN;
        let offer = notice::offer(&self.updates);
        for choice in offer.is_some().then_some(Some(Choice::Update)).into_iter().chain(CHOICES) {
            let Some(choice) = choice else {
                let y = motion::near(ui.ctx(), top + BREAK / 2.0) + 0.5 / ui.ctx().pixels_per_point();
                ui.painter().hline(sheet.left() + 18.0..=sheet.right() - 18.0, y, Stroke::new(1.0, white(20)));
                top += BREAK;
                continue;
            };
            let rect = Rect::from_min_size(pos2(sheet.left() + MARGIN, top), vec2(WIDTH - 2.0 * MARGIN, OPTION));
            top += OPTION;
            let (icon, colour, words, on) = match choice {
                Choice::Update => (Icon::Down, BLUE, offer.as_deref().unwrap_or_default(), None),
                Choice::Copy => (Icon::Shield, TEAL, "Copy now", None),
                Choice::Window => (Icon::Apps, BLUE, "Open Kit", None),
                Choice::Settings => (Icon::Sliders, GREY, "Settings", None),
                Choice::Along => (Icon::Windows, BLUE, "Start with Windows", Some(self.along)),
                Choice::Quit => (Icon::Power, RED, "Quit Kit", None),
            };
            let answer = press(ui, rect, Id::unique(("choice", words)), words);
            glow(ui.painter(), rect, 10.0, 18, near(ui.ctx(), &answer));
            focused(ui.painter(), rect, 10.0, &answer);
            badge(ui.painter(), rect.left_center() + vec2(23.0, 0.0), icon, colour, 26.0);
            write(ui.painter(), rect.left_center() + vec2(48.0, 0.0), words, bold(14.5), 180.0, TEXT);
            if let Some(on) = on { toggle(ui, rect.right_center() - vec2(27.0, 0.0), answer.id, on) }
            if !answer.clicked() { continue }
            match choice {
                Choice::Update => {
                    self.updates.get();
                    self.page = Page::News;
                    platform::left_menu();
                }
                Choice::Copy if self.prefs.place.is_none() => self.open_window(Section::Backup, View::Where),
                Choice::Copy => {
                    self.copy_all(true);
                    self.page = Page::Main;
                    platform::left_menu();
                }
                Choice::Window => self.open_usual(),
                Choice::Settings => self.open_window(Section::Settings, View::All),
                Choice::Along => self.flip_along(),
                Choice::Quit => self.quit(),
            }
        }
    }
}
