//! Smooth, which others make: its button, its page, and what comes of them.

use super::*;
use super::{apps_page::far, film::{Film, Pick, SHAPE}, settings::Rows, window::{EDGE, TOP, banner}};

#[derive(Default)]
pub struct Smooth {
    /// Whether it runs on this Windows.
    pub takes: bool,
    pub here: Option<Found>,
    pub getting: Option<Arc<Progress>>,
    /// It has been asked to go, and asks by itself whether that's right.
    pub going: bool,
    /// How it looks, for whoever hasn't got it.
    pub film: Option<Film>,
}

impl Smooth {
    pub fn is_changing(&self) -> bool { self.getting.is_some() || self.going }
}

impl App {
    pub(super) fn offers_smooth(&self) -> bool { self.smooth.takes || self.smooth.here.is_some() }

    /// Kit only ever gets it where there's none. A newer one it finds by itself.
    pub(super) fn smooth_deed(&mut self, ui: &egui::Ui, rect: Rect) {
        if let Some(progress) = &self.smooth.getting { return far(ui, rect, smooth::NAME, progress) }
        let here = self.smooth.here.is_some();
        let (words, kind) = if here { ("Open", Kind::Quiet) } else { ("Get", Kind::Main) };
        if !button(ui, rect, Id::unique(("deed", smooth::NAME)), words, None, kind, self.found.is_some() && !self.smooth.going) { return }
        if let Some(found) = &self.smooth.here {
            let exe = found.exe.clone();
            self.close();
            self.aside(move |machine| News::Opened(machine.open(&exe, false)));
        } else {
            self.fetch_smooth(false);
        }
    }

    pub(super) fn fetch_smooth(&mut self, along: bool) {
        if self.smooth.is_changing() { return }
        self.toast = None;
        let progress = Arc::new(Progress::default());
        self.smooth.getting = Some(progress.clone());
        self.aside(move |machine| News::GotSmooth(machine.get_smooth(&progress).and_then(|exe| if along { machine.set_smooth_along(&exe, true) } else { Ok(()) })));
    }

    pub(super) fn got_smooth(&mut self, end: Result<(), String>) {
        self.smooth.getting = None;
        match end {
            Ok(()) => {
                self.say("Smooth is ready");
                self.sound(Sound::Done);
            }
            Err(why) => self.say_bad(format!("Smooth: {why}")),
        }
        self.refresh();
    }

    pub(super) fn smooth_gone(&mut self, end: Result<bool, String>) {
        self.smooth.going = false;
        match end {
            Ok(true) => {
                self.smooth.here = None;
                self.say("Smooth is gone");
            }
            Ok(false) => {}
            Err(why) => self.say_bad(format!("Smooth: {why}")),
        }
        self.refresh();
    }

    pub(super) fn smooth_page(&mut self, ui: &egui::Ui, room: Rect) {
        self.back_title(ui, room, smooth::NAME);
        let here = self.smooth.here.clone();
        let below = here.as_ref().map_or(String::new(), |found| if found.version.is_empty() { String::new() } else { format!("Version {}", found.version) });
        let below = if here.is_some() { below } else { "Windows’ own is back once it closes".into() };
        let colours = (Color32::from_rgb(0x4A, 0x55, 0x66), Color32::from_rgb(0x22, 0x26, 0x2C));
        let top = banner(ui, room, colours, smooth::picture(), smooth::DOES, &below);
        self.smooth_deed(ui, Rect::from_min_size(top.right_center() - vec2(102.0, 17.0), vec2(84.0, 34.0)));
        let answer = press(ui, Rect::from_center_size(pos2(room.center().x, WINDOW.y - EDGE - 8.0), vec2(230.0, 24.0)), Id::unique("credit"), smooth::CREDIT);
        let lit = near(ui.ctx(), &answer);
        focused(ui.painter(), answer.rect, 8.0, &answer);
        write_mid(ui.painter(), answer.rect.center(), smooth::CREDIT, medium(12.0), 230.0, QUIET.lerp_to_gamma(TEXT, 0.6 * lit));
        if answer.clicked() { self.machine.page(smooth::PAGE) }
        if self.panel.is_none() { return }
        let Some(found) = here else {
            let top = top.bottom() + 12.0;
            let stage = Rect::from_min_size(pos2(room.left(), top), vec2(room.width(), room.width() / SHAPE));
            debug_assert!(stage.bottom() < answer.rect.top());
            self.smooth.film.get_or_insert_with(|| Film::new(ui.ctx(), Pick::Smooth, None)).show(ui.painter(), stage, 14.0);
            return;
        };
        self.smooth.film = None;
        // One that someone put somewhere themselves isn't Kit's to take away.
        let ours = found.exe == smooth::home(&self.machine.usual());
        let list = Rect::from_min_size(pos2(room.left(), top.bottom() + 12.0), vec2(room.width(), if ours { 2.0 } else { 1.0 } * 48.0 + 8.0));
        debug_assert!(top.top() == TOP && list.bottom() < answer.rect.top());
        card(ui.painter(), list);
        let mut rows = Rows::on(ui, list.left(), list.top(), list.width());
        if rows.switch(Icon::Windows, BLUE, "Start with Windows", found.along) && !self.smooth.is_changing() {
            let on = !found.along;
            if let Some(found) = &mut self.smooth.here { found.along = on }
            let exe = found.exe.clone();
            self.sound(Sound::Tick);
            self.aside(move |machine| News::Along(machine.set_smooth_along(&exe, on)));
        }
        let does: &[&str] = if self.smooth.is_changing() { &[] } else { &["Remove"] };
        if ours && rows.button(Icon::Trash, GREY, "Remove from this PC", does).is_some() {
            self.smooth.going = true;
            self.aside(move |machine| News::SmoothGone(machine.remove_smooth(&found.exe)));
        }
    }
}
