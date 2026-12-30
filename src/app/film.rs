//! A short film of an app at work. It comes with the program, so nothing's fetched for it.

use super::*;
use eframe::egui::epaint::RectShape;
use image_webp::WebPDecoder;
use std::io::Cursor;

/// As wide as a film is for its height.
pub const SHAPE: f32 = 760.0 / 432.0;
/// How big its pictures are.
const SIZE: [usize; 2] = [760, 432];
/// What's shown where nothing should move: by then the app's popup is open.
const STILL: f64 = 1.0;

/// What's on the first page: the apps, and Smooth after them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pick { App(Tool), Smooth }

impl Pick {
    pub fn name(self) -> &'static str { match self { Self::App(tool) => tool.name(), Self::Smooth => smooth::NAME } }
    pub fn does(self) -> &'static str { match self { Self::App(tool) => tool.does(), Self::Smooth => smooth::DOES } }
    pub fn picture(self) -> &'static [u8] { match self { Self::App(tool) => tool.picture(), Self::Smooth => smooth::picture() } }
    fn film(self) -> &'static [u8] { match self { Self::App(tool) => tool.film(), Self::Smooth => smooth::film() } }
}

pub struct Film {
    pub of: Pick,
    frames: mpsc::Receiver<Next>,
    /// What's shown now, and when the one after it is due. None until it's first drawn.
    due: Option<f64>,
    shown: TextureHandle,
    /// The film before, while this one takes its place.
    before: Option<TextureHandle>,
}

/// A picture and for how many seconds it's shown, or that the film starts over.
enum Next { Frame(egui::ColorImage, f64), Over }

/// Its pictures one after another, over and over. Unpacking one can take longer than the screen shows a picture, so that's done on the
/// side, always one ahead. It ends when nobody wants any more of them, and waits without doing anything while nobody asks.
fn open(of: Pick) -> mpsc::Receiver<Next> {
    let (give, frames) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let Ok(mut film) = WebPDecoder::new(Cursor::new(of.film())) else { return };
        // Room for exactly this is what it unpacks into. A test sees to it that every film is like that.
        if !film.is_animated() || film.num_frames() == 0 || film.output_buffer_size() != Some(SIZE[0] * SIZE[1] * 4) { return }
        loop {
            for _ in 0..film.num_frames() {
                // Nothing in a film is see-through.
                let mut picture = egui::ColorImage::filled(SIZE, Color32::BLACK);
                // One that can't be read stays as it is.
                let Ok(long) = film.read_frame(picture.as_raw_mut()) else { return };
                if give.send(Next::Frame(picture, f64::from(long) / 1000.0)).is_err() { return }
            }
            if give.send(Next::Over).is_err() { return }
            film.reset_animation();
        }
    });
    frames
}

fn taking_over() -> Id { Id::unique("film taking over") }

impl Film {
    pub fn new(ctx: &egui::Context, of: Pick, before: Option<Film>) -> Self {
        let shown = ctx.load_texture("film", egui::ColorImage::filled([1, 1], look::PANEL), egui::TextureOptions::LINEAR);
        let before = before.map(|film| film.shown);
        if before.is_some() { motion::begin(ctx, taking_over()) }
        Self { of, frames: open(of), due: None, shown, before }
    }

    /// Draws it, and says whether it has just come to its end. It then starts over.
    pub fn show(&mut self, painter: &Painter, rect: Rect, radius: f32) -> bool {
        let ctx = painter.ctx();
        let ended = self.go_on(ctx);
        let there = motion::run(ctx, taking_over(), motion::SMOOTH).map_or(1.0, |gone| motion::ease(gone / motion::SMOOTH));
        if there >= 1.0 { self.before = None }
        let draw = |film: &TextureHandle, ink: Color32| { painter.add(RectShape::filled(rect, round(radius), ink).with_texture(film.id(), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)))); };
        if let Some(before) = &self.before { draw(before, Color32::WHITE) }
        draw(&self.shown, Color32::WHITE.gamma_multiply(if self.before.is_some() { there } else { 1.0 }));
        ended
    }

    fn go_on(&mut self, ctx: &egui::Context) -> bool {
        let now = ctx.input(|i| i.time);
        if motion::calm() {
            if self.due.is_none() {
                let mut gone = 0.0;
                let still = self.frames.iter().find_map(|next| match next {
                    Next::Frame(picture, long) => { gone += long; (gone >= STILL).then_some(picture) }
                    Next::Over => None,
                });
                if let Some(picture) = still { self.shown.set(picture, egui::TextureOptions::LINEAR) }
                self.due = Some(f64::INFINITY);
            }
            return false;
        }
        // After a pause, such as another window in front, it goes on from where it was.
        let mut due = self.due.filter(|due| now - due < 0.5).unwrap_or(now);
        let (mut new, mut ended) = (None, false);
        while due <= now {
            match self.frames.recv() {
                Ok(Next::Frame(picture, long)) => {
                    due += long.max(0.01);
                    new = Some(picture);
                }
                Ok(Next::Over) => ended = true,
                // There are no more of them.
                Err(_) => due = f64::INFINITY,
            }
        }
        if let Some(picture) = new { self.shown.set(picture, egui::TextureOptions::LINEAR) }
        self.due = Some(due);
        if due.is_finite() { ctx.request_repaint_after(Duration::from_secs_f64(due - now)) }
        ended
    }
}
