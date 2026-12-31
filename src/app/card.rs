//! The small card by the clock that says that the apps aren't being copied any more.

#![cfg_attr(not(any(windows, test)), allow(dead_code))]

use super::*;

/// Without the room for its shadow.
pub const SIZE: Vec2 = vec2(288.0, 72.0);
pub const STOPPED: &str = "Copying has stopped";
pub const UNSENT: &str = "Copies aren’t being sent";

/// What it's about, for `popup::card`.
#[cfg(all(windows, not(test)))]
const ABOUT: &str = "copies";

#[derive(Clone, Debug, PartialEq)]
pub struct Said { pub title: &'static str, pub kind: Spot, pub why: String }

impl Said {
    pub fn all(&self) -> String { format!("{}. {}.", self.title, self.why) }
}

/// True if it was pressed, and what for: to see more, or to put it away.
pub fn draw(ui: &mut egui::Ui, sheet: Rect, said: &Said) -> Option<bool> {
    let (ctx, painter) = (&ui.ctx().clone(), &ui.painter().clone());
    look::sheet(painter, sheet);
    let answer = press(ui, sheet, Id::unique("card"), &said.all());
    // Its cross lies on top of it, and is part of it.
    let over = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|at| sheet.contains(at));
    let lit = motion::turn(ctx, Id::unique("card pointed at"), over, motion::QUICK);
    glow(painter, sheet.shrink(5.0), 10.0, 13, lit);
    let at = sheet.left_center() + vec2(38.0, 0.0);
    spot(painter, at, 42.0, Some(said.kind));
    // What's wrong with it, on its corner.
    let corner = at + vec2(18.0, 17.0);
    painter.circle_filled(corner, 11.5, look::PANEL);
    painter.circle_filled(corner, 9.0, ORANGE);
    draw_mark(painter, corner);
    let left = at.x + 36.0;
    let room = sheet.right() - 14.0 - left - 24.0 * lit;
    write(painter, pos2(left, sheet.center().y - 10.0), said.title, bold(14.5), room, TEXT);
    write(painter, pos2(left, sheet.center().y + 10.5), &said.why, medium(13.0), room, QUIET);
    // Its cross comes when it's pointed at.
    let mut part = ui.new_child(egui::UiBuilder::new().max_rect(sheet));
    part.multiply_opacity(lit);
    let away = icon_button(&part, sheet.right_center() - vec2(24.0, 0.0), 26.0, Icon::Cross, "Close").clicked() || answer.secondary_clicked();
    if away { Some(false) } else { answer.clicked().then_some(true) }
}

fn draw_mark(painter: &Painter, middle: Pos2) {
    let bar = Rect::from_center_size(middle - vec2(0.0, 1.8), vec2(2.4, 6.4));
    painter.rect_filled(bar, round(1.2), Color32::WHITE);
    painter.circle_filled(middle + vec2(0.0, 4.2), 1.4, Color32::WHITE);
}

/// Goes along with what makes the card, which is let go of once it was seen, and says so then. If the program ends first, it never does.
#[cfg(all(windows, not(test)))]
struct Seen<F: Fn()>(F);
#[cfg(all(windows, not(test)))]
impl<F: Fn()> Drop for Seen<F> {
    fn drop(&mut self) { if !platform::is_aside() { (self.0)() } }
}

#[cfg(all(windows, not(test)))]
pub fn show(said: Said, seen: impl Fn() + Send + 'static) {
    let seen = Seen(seen);
    popup::card::show(ABOUT, move || {
        let _seen = &seen;
        // A new version takes over just now, and says it itself.
        if platform::is_aside() { return None }
        let said = said.clone();
        let says = said.all();
        let draw = move |ui: &mut egui::Ui, sheet: Rect| {
            let pressed = draw(ui, sheet, &said);
            if pressed == Some(true) { platform::open_popup() }
            pressed.is_some()
        };
        Some(popup::card::Card { says, size: SIZE, stays: Duration::from_secs(8), draw: Box::new(draw) })
    });
}

#[cfg(all(windows, not(test)))]
pub fn take_back() { popup::card::take_back(ABOUT) }

#[cfg(test)]
thread_local! {
    pub static THERE: std::cell::RefCell<Option<Said>> = const { std::cell::RefCell::new(None) };
    /// Whether something fills the screen, so that nobody sees it.
    pub static HIDDEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// The tests look at what it would say.
#[cfg(any(test, not(windows)))]
pub fn show(_said: Said, _seen: impl Fn() + Send + 'static) {
    #[cfg(test)]
    {
        THERE.set(Some(_said));
        if !HIDDEN.get() { _seen() }
    }
}
#[cfg(any(test, not(windows)))]
pub fn take_back() {
    #[cfg(test)]
    THERE.set(None);
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use eframe::egui::{Event as E, Modifiers};

    /// A card without a window, and how it was pressed.
    pub struct Alone { pub ctx: egui::Context, pub paper: popup::paper::Paper, pub time: f64, said: Said }

    impl Alone {
        pub fn new(kind: Spot, why: &str) -> Self {
            let ctx = egui::Context::default();
            look::style(&ctx);
            let mut it = Self { ctx, paper: Default::default(), time: 0.0, said: Said { title: STOPPED, kind, why: why.into() } };
            it.frame(vec![]);
            it
        }

        pub fn whole() -> Vec2 { SIZE + Vec2::splat(2.0 * ROOM) }

        pub fn frame(&mut self, events: Vec<E>) -> Option<bool> {
            self.time += 0.05;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Self::whole())), time: Some(self.time), focused: true, events, ..Default::default() };
            let mut pressed = None;
            let out = self.ctx.run_ui(input, |ui| pressed = pressed.or(draw(ui, Rect::from_min_size(Pos2::ZERO, Self::whole()).shrink(ROOM), &self.said)));
            self.paper.take(out.textures_delta, out.shapes);
            pressed
        }

        pub fn point(&mut self, at: Pos2) { for _ in 0..8 { self.frame(vec![E::PointerMoved(at)]); } }

        fn press(&mut self, at: Pos2, button: PointerButton) -> Option<bool> {
            self.point(at);
            let mut all = [true, false].map(|pressed| self.frame(vec![E::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE }]));
            all[0].take().or(all[1])
        }
    }

    #[test]
    fn a_press_shows_more_and_its_cross_puts_it_away() {
        let mut card = Alone::new(Spot::Google, "Google Drive isn’t there");
        let (middle, cross) = (Pos2::ZERO + Alone::whole() / 2.0, pos2(ROOM + SIZE.x - 24.0, ROOM + SIZE.y / 2.0));
        assert_eq!(card.press(middle, PointerButton::Primary), Some(true));
        assert_eq!(card.press(cross, PointerButton::Primary), Some(false));
        assert_eq!(card.press(middle, PointerButton::Secondary), Some(false));
        assert_eq!(card.frame(vec![E::PointerGone]), None);
        assert_eq!(card.said.all(), "Copying has stopped. Google Drive isn’t there.");
    }
}
