//! Terrace, our taskbar, or the Smooth that someone has: its button, its page, and what comes of them.

use super::*;
use super::{apps_page::far, film::{Film, Pick, SHAPE}, panes::Panes, settings::buttons, window::{EDGE, TOP, banner}};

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
    fn exe(&self) -> Option<&std::path::Path> { self.here.as_ref().map(|found| found.exe.as_path()) }
    pub fn name(&self) -> &'static str { smooth::name_of(self.exe()) }
    pub fn picture(&self) -> &'static [u8] { smooth::picture_of(self.exe()) }
    pub fn is_changing(&self) -> bool { self.getting.is_some() || self.going }
}

impl App {
    pub(super) fn offers_smooth(&self) -> bool { self.smooth.takes || self.smooth.here.is_some() }

    /// Kit only ever gets it where there's none. A newer one it finds by itself.
    pub(super) fn smooth_deed(&mut self, ui: &egui::Ui, rect: Rect) {
        if let Some(progress) = &self.smooth.getting { return far(ui, rect, self.smooth.name(), progress) }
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
                self.say("Terrace is ready");
                self.sound(Sound::Done);
            }
            Err(why) => self.say_bad(format!("{}: {why}", smooth::NAME)),
        }
        self.refresh();
    }

    pub(super) fn smooth_gone(&mut self, end: Result<bool, String>) {
        self.smooth.going = false;
        let name = self.smooth.name();
        match end {
            Ok(true) => {
                self.smooth.here = None;
                self.say(format!("{name} is gone"));
            }
            Ok(false) => {}
            Err(why) => self.say_bad(format!("{name}: {why}")),
        }
        self.refresh();
    }

    pub(super) fn smooth_page(&mut self, ui: &egui::Ui, room: Rect) {
        self.back_title(ui, room, self.smooth.name());
        let here = self.smooth.here.clone();
        let below = here.as_ref().map_or(String::new(), |found| if found.version.is_empty() { String::new() } else { format!("Version {}", found.version) });
        let below = if here.is_some() { below } else { "Windows’ own is back once it closes".into() };
        let colours = (Color32::from_rgb(0x4A, 0x55, 0x66), Color32::from_rgb(0x22, 0x26, 0x2C));
        let top = banner(ui, room, colours, self.smooth.picture(), smooth::DOES, &below);
        self.smooth_deed(ui, Rect::from_min_size(top.right_center() - vec2(102.0, 17.0), vec2(84.0, 34.0)));
        let credit = smooth::credit_of(self.smooth.exe());
        let answer = press(ui, Rect::from_center_size(pos2(room.center().x, WINDOW.y - EDGE - 8.0), vec2(230.0, 24.0)), Id::unique("credit"), credit);
        let lit = near(ui.ctx(), &answer);
        focused(ui.painter(), answer.rect, 8.0, &answer);
        write_mid(ui.painter(), answer.rect.center(), credit, medium(12.0), 230.0, QUIET.lerp_to_gamma(TEXT, 0.6 * lit));
        if answer.clicked() { self.machine.page(smooth::page_of(self.smooth.exe())) }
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
        let ours = smooth::can_go(&found.exe, &self.machine.usual());
        let mut panes = Panes::new(ui, room, top.bottom() + 12.0);
        panes.whole("", |rows| {
            if rows.switch(Icon::Windows, "Start with Windows", &mut { found.along }) && !self.smooth.is_changing() {
                let on = !found.along;
                if let Some(found) = &mut self.smooth.here { found.along = on }
                let exe = found.exe.clone();
                self.sound(Sound::Tick);
                self.aside(move |machine| News::Along(machine.set_smooth_along(&exe, on)));
            }
            let does: &[&str] = if self.smooth.is_changing() { &[] } else { &["Remove"] };
            if ours && buttons(rows, Icon::Trash, "Remove from this PC", does).is_some() {
                self.smooth.going = true;
                let exe = found.exe.clone();
                self.aside(move |machine| News::SmoothGone(machine.remove_smooth(&exe)));
            }
        });
        debug_assert!(top.top() == TOP && panes.bottom() < answer.rect.top());
    }
}
