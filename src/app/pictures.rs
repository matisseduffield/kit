//! Pictures of the popup without a window: the triangles a frame is made of, filled in by hand the way the graphics card does it.
//!
//! `KIT_PICTURES=<folder> cargo test pictures -- --ignored` puts one of each scene in that folder. Everything in them is made up.

use super::tests::Screen;
use super::*;
use eframe::{
    egui::{ClippedPrimitive, ImageData, Mesh, TextureId, epaint::Primitive, epaint::textures::TexturesDelta},
    epaint::ClippedShape,
};

/// What the last frame drew, and the pictures and letters it was drawn with.
#[derive(Default)]
pub struct Paper {
    textures: HashMap<TextureId, ([usize; 2], Vec<Color32>)>,
    pub shapes: Vec<ClippedShape>,
}

impl Paper {
    pub fn take(&mut self, mut delta: TexturesDelta, shapes: Vec<ClippedShape>) {
        for (id, changes) in delta.set.drain() {
            for change in changes {
                let ImageData::Color(image) = change.image;
                let Some([left, top]) = change.pos else {
                    self.textures.insert(id, (image.resolution(), image.pixels().to_vec()));
                    continue;
                };
                let (size, dots) = self.textures.get_mut(&id).expect("a part of a texture that isn't there");
                for (y, line) in image.pixels().chunks_exact(image.resolution()[0]).enumerate() {
                    let start = (top + y) * size[0] + left;
                    dots[start..start + line.len()].copy_from_slice(line);
                }
            }
        }
        for id in delta.free.drain() {
            self.textures.remove(&id);
        }
        self.shapes = shapes;
    }

    /// This many points of the frame from the top left, `scale` dots to a point, on a plain colour.
    pub fn draw(&self, ctx: &egui::Context, size: Vec2, scale: f32, back: Color32) -> image::RgbaImage {
        let wide = (size * scale).round();
        let mut out = Sheet { wide: wide.x as usize, high: wide.y as usize, dots: vec![floats(back); wide.x as usize * wide.y as usize] };
        for ClippedPrimitive { clip_rect, primitive } in ctx.tessellate(self.shapes.clone(), scale) {
            let Primitive::Mesh(mesh) = primitive else { continue };
            let clip = Rect::from_min_max((clip_rect.min.to_vec2() * scale).round().to_pos2(), (clip_rect.max.to_vec2() * scale).round().to_pos2());
            out.fill(&mesh, clip, scale, &self.textures[&mesh.texture_id]);
        }
        image::RgbaImage::from_fn(out.wide as u32, out.high as u32, |x, y| image::Rgba(out.dots[y as usize * out.wide + x as usize].map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8)))
    }
}

fn floats(colour: Color32) -> [f32; 4] {
    colour.to_array().map(|c| f32::from(c) / 255.0)
}

struct Sheet {
    wide: usize,
    high: usize,
    dots: Vec<[f32; 4]>,
}

impl Sheet {
    fn fill(&mut self, mesh: &Mesh, clip: Rect, scale: f32, texture: &([usize; 2], Vec<Color32>)) {
        let clip = clip.intersect(Rect::from_min_size(Pos2::ZERO, vec2(self.wide as f32, self.high as f32)));
        for three in mesh.indices.chunks_exact(3) {
            let mut corners = [0, 1, 2].map(|i| &mesh.vertices[three[i] as usize]);
            let mut at = corners.map(|corner| corner.pos * scale);
            let cross = |a: Pos2, b: Pos2, p: Pos2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
            let mut area = cross(at[0], at[1], at[2]);
            if area == 0.0 {
                continue;
            }
            if area < 0.0 {
                corners.swap(1, 2);
                at.swap(1, 2);
                area = -area;
            }
            let colours = corners.map(|corner| floats(corner.color));
            let around = Rect::from_points(&at).intersect(clip);
            if !around.is_positive() {
                continue;
            }
            for y in around.top().floor() as usize..(around.bottom().ceil() as usize).min(self.high) {
                for x in around.left().floor() as usize..(around.right().ceil() as usize).min(self.wide) {
                    let middle = pos2(x as f32 + 0.5, y as f32 + 0.5);
                    if !clip.contains(middle) {
                        continue;
                    }
                    // How much each corner counts. A dot right on the edge of two triangles belongs to only one of them.
                    let part = [(1, 2), (2, 0), (0, 1)].map(|(a, b)| {
                        let (way, much) = (at[b] - at[a], cross(at[a], at[b], middle));
                        let mine = way.y < 0.0 || (way.y == 0.0 && way.x > 0.0);
                        if much > 0.0 || (much == 0.0 && mine) { much / area } else { -1.0 }
                    });
                    if part.iter().any(|part| *part < 0.0) {
                        continue;
                    }
                    let mix = |of: [f32; 3]| of[0] * part[0] + of[1] * part[1] + of[2] * part[2];
                    let dot = looked_up(texture, mix(corners.map(|c| c.uv.x)), mix(corners.map(|c| c.uv.y)));
                    let ink: [f32; 4] = std::array::from_fn(|i| dot[i] * mix([colours[0][i], colours[1][i], colours[2][i]]));
                    let under = &mut self.dots[y * self.wide + x];
                    *under = std::array::from_fn(|i| ink[i] + under[i] * (1.0 - ink[3]));
                }
            }
        }
    }
}

/// Between the four nearest dots of a texture.
fn looked_up((size, dots): &([usize; 2], Vec<Color32>), u: f32, v: f32) -> [f32; 4] {
    let (x, y) = (u * size[0] as f32 - 0.5, v * size[1] as f32 - 0.5);
    let dot = |x: f32, y: f32| floats(dots[(y.max(0.0) as usize).min(size[1] - 1) * size[0] + (x.max(0.0) as usize).min(size[0] - 1)]);
    let (left, top) = (x.floor(), y.floor());
    let (right, down) = (x - left, y - top);
    let four = [(dot(left, top), (1.0 - right) * (1.0 - down)), (dot(left + 1.0, top), right * (1.0 - down)), (dot(left, top + 1.0), (1.0 - right) * down), (dot(left + 1.0, top + 1.0), right * down)];
    std::array::from_fn(|i| four.iter().map(|(dot, part)| dot[i] * part).sum())
}

const WALL: Color32 = Color32::from_rgb(0x3A, 0x55, 0x5E);

/// `KIT_PICTURES=<folder> cargo test the_card -- --ignored`
#[test]
#[ignore = "only when pictures are wanted"]
fn the_card_by_the_clock() {
    let folder = PathBuf::from(std::env::var_os("KIT_PICTURES").expect("KIT_PICTURES says where they go"));
    for (name, kind, why, over) in [("google", Spot::Google, "Google Drive isn’t there", false), ("pointed at", Spot::Google, "Google Drive isn’t there", true), ("folder", Spot::Folder, "Last copied 5 days ago", false), ("drive", Spot::Drive('D'), "3 apps need a look", false)] {
        let mut card = card::tests::Alone::new(kind, why);
        if over { card.point(pos2(ROOM + card::SIZE.x - 24.0, ROOM + card::SIZE.y / 2.0)) }
        let (wide, high, dots) = card.paper.draw(&card.ctx, card::tests::Alone::whole(), 2.0, WALL);
        image::RgbaImage::from_raw(wide as u32, high as u32, dots.concat()).unwrap().save(folder.join(format!("g card {name}.png"))).unwrap();
    }
}

/// `KIT_PICTURES=<folder> cargo test the_way -- --ignored`
#[test]
#[ignore = "only when pictures are wanted"]
fn the_way_of_the_copies() {
    use super::tests::kept;
    use kit::sent::Sent;
    use window::{Section, View};
    let folder = PathBuf::from(std::env::var_os("KIT_PICTURES").expect("KIT_PICTURES says where they go"));
    std::thread::scope(|s| for big in [false, true] { let folder = &folder; s.spawn(move || {
        for (name, sent, after) in [("safe", 8, 0), ("going", 5, 0), ("stuck", 5, 7200), ("unsure", 0, 0)] {
            let mut screen = kept(2.0, 9);
            if big { screen.window(Section::Backup, View::All) } else { screen.open(false) }
            for (n, tool) in Tool::ALL.into_iter().enumerate() {
                let state = screen.app.prefs.states.get_mut(&tool).unwrap();
                (state.sent, state.waits) = match () { _ if name == "unsure" => (Sent::Unsure, 0), _ if n >= sent => (Sent::No, screen.pc.now), _ => (Sent::Yes, 0) };
            }
            screen.app.frozen = Some(screen.pc.now + after);
            screen.wait(1.0);
            screen.paper.draw(&screen.ctx, screen.size(), 2.0, WALL).save(folder.join(format!("j {} {name}.png", if big { "window" } else { "popup" }))).unwrap();
        }
    }); });
}

/// `KIT_PICTURES=<folder> cargo test pictures -- --ignored`
#[test]
#[ignore = "only when pictures are wanted"]
fn pictures() {
    use super::tests::kept;
    use window::{Section, View};
    let folder = PathBuf::from(std::env::var_os("KIT_PICTURES").expect("KIT_PICTURES says where they go"));
    let save = |name: &str, screen: &Screen| screen.paper.draw(&screen.ctx, screen.size(), 2.0, WALL).save(folder.join(format!("{name}.png"))).unwrap();
    let new = |screen: &mut Screen| {
        screen.app.check(false);
        std::fs::write(screen.pc.keeps(Tool::Tidy).join("backup.json"), r#"{"items":[{},{},{},{},{}]}"#).unwrap();
        std::fs::write(screen.pc.keeps(Tool::Tidy).join("settings.json"), r#"{"copy_to":"D"}"#).unwrap();
    };
    std::thread::scope(|s| {
        s.spawn(|| {
            let mut screen = kept(2.0, 9);
            screen.open(false);
            save("a1 popup calm", &screen);
            new(&mut screen);
            screen.settle();
            screen.point(screen.place("All apps"));
            save("a2 popup", &screen);
            screen.open(true);
            screen.point(screen.place("Settings"));
            save("a3 menu", &screen);
            let mut screen = Screen::new(2.0);
            screen.open(false);
            save("a4 popup first", &screen);
            let mut screen = kept(2.0, 1);
            screen.app.prefs.states.get_mut(&Tool::Snap).unwrap().trouble = Some(Trouble::Busy);
            screen.open(false);
            save("a5 popup trouble", &screen);
        });
        s.spawn(|| {
            let mut screen = kept(2.0, 9);
            screen.pc.apps.lock().unwrap().remove(&Tool::Scenes);
            new(&mut screen);
            screen.window(Section::Apps, View::All);
            save("b1 apps", &screen);
            screen.press(kit::smooth::NAME);
            save("b6 terrace none", &screen);
            screen.press("Get");
            screen.wait(3.0);
            save("b7 terrace", &screen);
            screen.key(Key::Escape);
            save("b8 apps terrace", &screen);
            screen.app.getting.insert(Tool::Snap, Arc::new(Progress { part: 620.into(), ..Default::default() }));
            screen.wait(0.5);
            save("b2 getting", &screen);
            screen.app.getting.clear();
            screen.press("Charge");
            save("b3 one", &screen);
            screen.press("Remove");
            save("b4 remove", &screen);
            screen.press("Cancel");
            screen.app.prefs.stays.push(Tool::Charge);
            screen.wait(0.6);
            save("b5 stays", &screen);
            // The button at the top of the list, from being pressed to being one again.
            let mut screen = kept(2.0, 9);
            for newer in screen.pc.newest.lock().unwrap().values_mut() { newer.version = "0.0.1".into() }
            screen.window(Section::Apps, View::All);
            screen.point(screen.place("Check for updates"));
            save("b9 corner 0", &screen);
            screen.app.checking = true;
            screen.wait(0.5);
            save("b9 corner 1", &screen);
            screen.app.checking = false;
            screen.app.say("Everything is up to date");
            for at in 2..6 {
                screen.wait(0.08);
                save(&format!("b9 corner {at}"), &screen);
            }
            screen.wait(0.5);
            save("b9 corner 6", &screen);
            screen.app.toast = None;
            for at in 7..11 {
                screen.wait(0.08);
                save(&format!("b9 corner {at}"), &screen);
            }
            screen.app.say_bad("Charge: It’s only on its web page for now, and this goes on for longer than fits in one line");
            screen.wait(0.6);
            save("b9 corner trouble", &screen);
        });
        s.spawn(|| {
            let mut screen = kept(2.0, 9);
            new(&mut screen);
            screen.window(Section::Backup, View::All);
            save("c1 backup", &screen);
            screen.press("Scenes");
            save("c2 copies", &screen);
            screen.press("Go back");
            save("c3 sure", &screen);
            screen.press("Backup");
            screen.app.prefs.states.get_mut(&Tool::Mixer).unwrap().trouble = Some(Trouble::Damaged);
            screen.app.prefs.left_out.push(Tool::Swap);
            screen.pc.apps.lock().unwrap().remove(&Tool::Scenes);
            screen.app.refresh();
            screen.settle();
            save("c4 trouble", &screen);
            let mut screen = Screen::new(2.0);
            screen.window(Section::Backup, View::All);
            save("c5 empty", &screen);
            screen.press("Snap");
            save("c6 no copies", &screen);
        });
        s.spawn(|| {
            let mut screen = Screen::new(2.0);
            for tool in Tool::ALL { screen.pc.apps.lock().unwrap().remove(&tool); }
            (screen.app.prefs.started, screen.app.welcome) = (false, true);
            screen.open(false);
            screen.settle();
            screen.point(screen.place("Swap"));
            screen.wait(0.5);
            save("d1 swap", &screen);
            screen.press("Swap");
            save("d1 welcome", &screen);
            screen.point(screen.place("Tidy"));
            screen.wait(4.7);
            save("d1 tidy", &screen);
            screen.point(screen.place("Scenes"));
            screen.wait(0.7);
            save("d1 pointed", &screen);
            screen.wait(8.6);
            save("d1 scenes", &screen);
            screen.wait(0.6);
            screen.point(screen.place("Snap"));
            screen.wait(1.0);
            save("d1 snap", &screen);
            screen.point(screen.place(kit::smooth::NAME));
            screen.wait(4.6);
            save("d1 terrace", &screen);
            screen.pc.google.store(false, Relaxed);
            screen.app.turn_to(Section::Apps, View::Where);
            screen.settle();
            save("d2 where", &screen);
            let mut screen = kept(2.0, 1);
            screen.window(Section::Backup, View::Where);
            screen.press("OneDrive");
            save("d3 change", &screen);
        });
        s.spawn(|| {
            use super::tests::{moved, set_password, typed};
            let mut screen = kept(2.0, 9);
            new(&mut screen);
            screen.window(Section::Backup, View::All);
            screen.press("Moving to a new PC");
            save("h1 set", &screen);
            typed(&mut screen, "moving", "tall green kettle, 41");
            typed(&mut screen, "again", "tall green kettle, 41");
            save("h2 typed", &screen);
            screen.press("Turn on");
            screen.wait(3.0);
            save("h3 ready", &screen);
            screen.press("Change");
            save("h4 change", &screen);
            screen.key(Key::Escape);
            save("h5 backup", &screen);
            let mut screen = moved(2.0, true);
            save("i1 asks", &screen);
            screen.app.moving_by_hand(3, Some((Tool::Mixer, 640)));
            screen.wait(1.0);
            save("i2 going", &screen);
            screen.app.moving.trip = None;
            screen.wait(0.5);
            screen.press("Bring it all back");
            save("i3 password", &screen);
            typed(&mut screen, "moving", "tall green kettle");
            screen.key(Key::Enter);
            screen.settle();
            save("i4 wrong", &screen);
            typed(&mut screen, "moving", ", 41");
            screen.press("Open");
            save("i5 back", &screen);
            let mut screen = moved(2.0, false);
            save("i6 no password", &screen);
            screen.press("Bring it all back");
            save("i7 almost", &screen);
            let mut screen = moved(2.0, true);
            screen.press("Bring it all back");
            screen.press("Do this later");
            save("i8 later", &screen);
            screen.press("Done");
            screen.press("Backup");
            save("i9 waits", &screen);
            let _ = set_password;
        });
        s.spawn(|| {
            let mut screen = kept(2.0, 9);
            screen.window(Section::Settings, View::All);
            save("e1 settings", &screen);
            screen.press("Reset settings");
            screen.wait(0.6);
            save("e2 sure", &screen);
            screen.key(Key::Escape);
            screen.press("About");
            save("e3 about", &screen);
            super::tests::found(&screen, renew::Stage::Found);
            screen.wait(0.5);
            save("e4 about new", &screen);
        });
        s.spawn(|| {
            use renew::Stage;
            let mut screen = kept(2.0, 9);
            screen.open(false);
            for (name, stage) in [("found", Stage::Found), ("getting", Stage::Getting(62)), ("done", Stage::Done)] {
                super::tests::found(&screen, stage);
                for page in [Page::Main, Page::News] {
                    screen.app.page = page;
                    screen.wait(0.5);
                    save(&format!("g update {name} {page:?}"), &screen);
                }
            }
            super::tests::found(&screen, Stage::Quiet);
            screen.open(true);
            save("g update menu", &screen);
        });
    });
    let tray = tray_picture();
    image::RgbaImage::from_raw(tray.size as u32, tray.size as u32, tray.dots).unwrap().save(folder.join("f1 tray.png")).unwrap();
}

/// Someone's own copy of a taskbar: `KIT_PICTURES=<folder> cargo test someones_taskbar -- --ignored`
#[test]
#[ignore = "only when pictures are wanted"]
fn someones_taskbar() {
    use super::tests::kept;
    use window::{Section, View};
    let folder = PathBuf::from(std::env::var_os("KIT_PICTURES").expect("KIT_PICTURES says where they go"));
    let mut screen = kept(2.0, 9);
    for name in [kit::smooth::NAME, kit::smooth::THEIRS] {
        let exe = screen.pc.home.join("Documents").join(name).join(format!("{}.exe", name.to_lowercase()));
        *screen.pc.smooth.lock().unwrap() = Some(kit::machine::Found { exe, version: kit::smooth::version(), along: true });
        for (what, view) in [("apps", View::All), ("page", View::Smooth)] {
            screen.window(Section::Apps, view);
            screen.settle();
            screen.wait(1.0);
            screen.paper.draw(&screen.ctx, screen.size(), 2.0, WALL).save(folder.join(format!("h {name} {what}.png"))).unwrap();
        }
    }
}

/// A new Kit in the list of the apps: `KIT_PICTURES=<folder> cargo test kit_in_the_list -- --ignored`
#[test]
#[ignore = "only when pictures are wanted"]
fn kit_in_the_list() {
    use super::tests::kept;
    use renew::Stage;
    use window::{Section, View};
    let folder = PathBuf::from(std::env::var_os("KIT_PICTURES").expect("KIT_PICTURES says where they go"));
    let mut screen = kept(2.0, 9);
    screen.window(Section::Apps, View::All);
    for (name, stage) in [("found", Stage::Found), ("getting", Stage::Getting(62)), ("trouble", Stage::Trouble("No internet".into()))] {
        super::tests::found(&screen, stage);
        screen.settle();
        screen.wait(1.0);
        screen.paper.draw(&screen.ctx, screen.size(), 2.0, WALL).save(folder.join(format!("i kit {name}.png"))).unwrap();
    }
}

/// The card that asks about new versions: `KIT_PICTURES=<folder> cargo test only_the_question -- --ignored`
#[test]
#[ignore = "only when pictures are wanted"]
fn only_the_question() {
    use super::tests::kept;
    use window::{Section, View};
    let folder = std::path::PathBuf::from(std::env::var_os("KIT_PICTURES").expect("KIT_PICTURES says where they go"));
    std::fs::create_dir_all(&folder).unwrap();
    let save = |name: &str, screen: &Screen| screen.paper.draw(&screen.ctx, screen.size(), 2.0, WALL).save(folder.join(format!("{name}.png"))).unwrap();
    let mut s = kept(2.0, 9);
    s.app.updates.pretend_new();
    s.open(false);
    save("asks", &s);
    s.app.updates.answer(renew::Answer::Itself);
    s.window(Section::About, View::All);
    save("asks about", &s);
}

/// The popup pulled to each of the sizes in KIT_PULLED, as "304x0 480x500": 0 is as it comes.
#[test]
#[ignore = "only when pictures are wanted"]
fn pulled_pictures() {
    let folder = std::path::PathBuf::from(std::env::var_os("KIT_PICTURES").expect("KIT_PICTURES says where they go"));
    let scale = std::env::var("KIT_SCALE").ok().and_then(|scale| scale.parse().ok()).unwrap_or(2.0);
    let mut s = super::tests::kept(scale, 9);
    s.open(false);
    s.wait(1.0);
    for (at, size) in std::env::var("KIT_PULLED").unwrap().split_whitespace().enumerate() {
        let some = |text: &str| text.parse::<f32>().ok().filter(|size| *size > 0.0);
        let (wide, high) = size.split_once('x').unwrap();
        pull::pull_to(some(wide), some(high));
        for _ in 0..if at == 0 { 1 } else { 3 } {
            s.wait(if at == 0 { 1.0 } else { 0.0 });
            s.frame(vec![]);
        }
        clear(&s.paper, &s.ctx, s.size(), scale).save(folder.join(format!("p{at:03}.png"))).unwrap();
    }
}

/// On black and on white, and what's between them is how solid it is.
fn clear(paper: &Paper, ctx: &egui::Context, size: Vec2, scale: f32) -> image::RgbaImage {
    let (dark, light) = (paper.draw(ctx, size, scale, Color32::BLACK), paper.draw(ctx, size, scale, Color32::WHITE));
    image::RgbaImage::from_fn(dark.width(), dark.height(), |x, y| {
        let (on, off) = (dark.get_pixel(x, y).0, light.get_pixel(x, y).0);
        let solid = 255 - (off[1] - on[1].min(off[1]));
        let part = |at: usize| if solid == 0 { 0 } else { (u32::from(on[at]) * 255 / u32::from(solid)).min(255) as u8 };
        image::Rgba([part(0), part(1), part(2), solid])
    })
}
