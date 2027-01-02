//! When copies are made and how that went, and putting one back.

use super::*;
use kit::{disk, moving::{self, Here, Note}, sent::Sent, stamp};

/// Without a copy for this long, something's wrong.
const LONG: u64 = 3 * DAY;

/// How soon it's tried again if the place wasn't there or a file was in use, in seconds: that may be over in a moment, such as when
/// Google's program is still starting along with Windows. The wait doubles, and after this many times it's once an hour.
const AGAIN: u64 = 120;
const TIMES: u32 = 5;

/// What wasn't sent after this long isn't just on its way.
const SLOW: u64 = 3600;

/// In how many seconds it's asked again whether everything was sent, after asking this many times. Mostly that takes ten to twenty.
fn ask_in(asks: u32) -> u64 { if asks <= 8 { 3 } else { (3 << (asks - 8).min(11)).min(HOUR as u64 / 1000) } }

/// After how many seconds a copy is due. A little less than what's said, as it's only looked at now and then.
fn due(often: Often) -> u64 { if often == Often::Hourly { 50 * 60 } else { 23 * 3600 } }

#[derive(Default)]
pub struct Keeping {
    /// What's being copied right now.
    pub copying: Option<Tool>,
    /// Whether it's to be done again once it has ended, as the place has changed meanwhile.
    pub again: bool,
    /// How many times it was looked at, about once an hour, while one app was being copied. Google's own drive can hold on to whoever
    /// writes there for ever.
    pub looks: u32,
    /// How many times in a row something was only in the way.
    pub tries: u32,
    /// The copies of one app.
    pub copies: Option<(Tool, Vec<Copy>)>,
    /// Whether they couldn't be looked at, as the place isn't there.
    pub away: bool,
    pub chosen: usize,
    pub going_back: Option<Tool>,
    /// A card about it is there, or waits until someone can see it.
    pub said: bool,
    /// Whether it's just being asked if everything was sent.
    pub asking: bool,
    /// Whether that answer doesn't count, as something was copied meanwhile.
    pub stale: bool,
    /// Whether that was found out since Kit started. What's written down may be old.
    pub asked: bool,
    /// How many times in a row something wasn't.
    pub asks: u32,
    /// Whether the program that sends it runs.
    pub sends: bool,
    /// Whether the last copying was asked for by someone, until everything's known about it.
    pub sure: bool,
}

/// What was found out about each app, and whether the program that sends the copies runs.
pub type Known = (Vec<(Tool, Sent)>, bool);

/// What's said on top of the page and in the popup.
pub struct Summary {
    pub kind: Option<Spot>,
    pub colour: Color32,
    pub words: String,
    pub below: String,
    /// When everything was last sure to be copied, if all is well.
    pub since: Option<u64>,
    /// How far sending is, if the copies go on from here.
    pub way: Option<Way>,
}

/// How the copies are doing on their way to Google Drive or OneDrive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    There,
    Going,
    Stuck,
    /// Nobody can see it.
    Unknown,
}

impl Way {
    pub fn mark(self, painter: &Painter, middle: Pos2, radius: f32) {
        let (ink, icon) = match self { Self::There => (GREEN, Icon::Tick), Self::Going => (BLUE, Icon::Up), Self::Stuck => (ORANGE, Icon::Clock), Self::Unknown => (GREY, Icon::Tick) };
        painter.circle_filled(middle, radius, ink);
        draw(painter, middle, icon, radius * 1.28, 2.4, Color32::WHITE);
    }
}

pub fn ago(at: u64, now: u64) -> String {
    let some = |many: u64, what: &str| format!("{many} {what}{} ago", if many == 1 { "" } else { "s" });
    match now.saturating_sub(at) {
        0..=119 => "just now".into(),
        gone @ 120..=3_599 => some(gone / 60, "minute"),
        gone @ 3_600..=86_399 => some(gone / 3_600, "hour"),
        gone => some(gone / DAY, "day"),
    }
}

/// How long something waits by now.
fn long(since: u64, now: u64) -> String { format!("Waiting for {}", ago(since, now).trim_end_matches(" ago")) }

/// What can be over by itself in a moment.
fn passes(trouble: &Trouble) -> bool { matches!(trouble, Trouble::Away | Trouble::Busy) }

/// `Yesterday, 11:02 pm`. Both are by the clock on the wall.
pub fn when(at: i64, now: i64) -> String {
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let (day, today) = (at.div_euclid(86_400), now.div_euclid(86_400));
    let (hour, minute) = (at.rem_euclid(86_400) / 3600, at.rem_euclid(3600) / 60);
    let time = format!("{}:{minute:02} {}", (hour + 11) % 12 + 1, if hour < 12 { "am" } else { "pm" });
    let (year, month, date) = stamp::date(day);
    let name = match today - day {
        0 => "Today".to_owned(),
        1 => "Yesterday".into(),
        2..=6 => DAYS[(day + 4).rem_euclid(7) as usize].into(),
        _ if year == stamp::date(today).0 => format!("{date} {}", MONTHS[month as usize - 1]),
        _ => format!("{date} {} {year}", MONTHS[month as usize - 1]),
    };
    format!("{name}, {time}")
}

/// The same, with the seconds if it says no more than that of the one next to it.
pub fn when_among(all: &[Copy], n: usize, now: i64) -> String {
    let words = when(all[n].at, now);
    let same = |other: Option<&Copy>| other.is_some_and(|other| when(other.at, now) == words);
    if !same(n.checked_sub(1).and_then(|n| all.get(n))) && !same(all.get(n + 1)) { return words }
    let (front, end) = words.split_at(words.len() - 3);
    format!("{front}:{:02}{end}", all[n].at.rem_euclid(60))
}

pub fn copies(many: usize) -> String { format!("{many} cop{}", if many == 1 { "y" } else { "ies" }) }

pub fn sized(bytes: u64) -> String {
    match bytes as f64 {
        size if size >= 1_047_527_424.0 => format!("{:.1} GB", size / 1_073_741_824.0).replace(".0 ", " "),
        size if size >= 1_022_976.0 => format!("{:.0} MB", (size / 1_048_576.0).max(1.0)),
        size => format!("{:.0} KB", (size / 1024.0).max(1.0)),
    }
}

/// One after the other, on the side.
pub(super) fn copy(machine: &dyn Machine, tool: Tool, own: &std::path::Path, now: u64, days: Option<u32>, before: bool) -> Result<Done, Trouble> {
    backup::copy(tool, &machine.keeps(tool), &home_of(own, tool), wall(machine, now), days, machine.free(own), before)
}

/// Google's and Microsoft's own folder can turn up somewhere else, such as under another letter. If this PC's copies are in it, that's
/// the place now.
fn follow(machine: &dyn Machine, place: &Place, tell: &mpsc::Sender<News>) -> PathBuf {
    let has = |path: &std::path::Path| backup::find_own(path, &machine.pc(), machine).is_ok_and(|own| own.is_some());
    if matches!(place.kind, Spot::Google | Spot::OneDrive) && !has(&place.path) {
        let other = machine.offers().into_iter().filter(|offer| offer.kind == place.kind).find_map(|offer| offer.path.filter(|path| has(path)));
        if let Some(path) = other {
            let _ = tell.send(News::Moved(place.path.clone(), path.clone()));
            return path;
        }
    }
    place.path.clone()
}

/// How each app's newest copy is doing. None if there's no telling.
fn ask(machine: &dyn Machine, place: &Place, tools: Vec<Tool>, now: i64) -> Option<Known> {
    let own = backup::find_own(&place.path, &machine.pc(), machine).ok()??;
    let Some(by) = machine.sender(place) else { return Some((tools.into_iter().map(|tool| (tool, Sent::Here)).collect(), true)) };
    let all: Vec<_> = tools.into_iter().map(|tool| (tool, backup::is_sent(tool, &own, &home_of(&own, tool), now, &|file| machine.sent(by, file)))).collect();
    let fine = all.iter().all(|(_, sent)| matches!(sent, Sent::Yes | Sent::Unasked));
    let sends = fine || machine.sends(by);
    // Whatever it's that nobody knows, without that program it isn't sent.
    Some((all.into_iter().map(|(tool, sent)| (tool, if sent == Sent::Unsure && !sends { Sent::No } else { sent })).collect(), sends))
}

const OLD: &str = "The copies are old";

impl App {
    /// The apps that copies are made of.
    pub(super) fn kept(&self) -> Vec<Tool> { Tool::ALL.into_iter().filter(|tool| self.prefs.copies(*tool) && self.is_here(*tool)).collect() }

    pub(super) fn sure(&self, tool: Tool) -> u64 { self.prefs.states.get(&tool).map_or(0, |state| self.past(state.sure)) }

    /// What's wrong with the copies of an app. One that has nothing to copy yet is fine.
    pub(super) fn trouble(&self, tool: Tool) -> Option<&Trouble> { self.prefs.states.get(&tool)?.trouble.as_ref().filter(|trouble| **trouble != Trouble::Nothing) }

    /// Those that should have copies by now.
    fn expected(&self) -> Vec<Tool> { self.kept().into_iter().filter(|tool| self.prefs.states.get(tool).is_none_or(|state| state.trouble != Some(Trouble::Nothing))).collect() }

    pub(super) fn why(&self, trouble: &Trouble) -> String {
        let place = self.prefs.place.as_ref().map(Place::name).unwrap_or_default();
        match trouble {
            Trouble::Away => format!("{place} isn’t there"),
            Trouble::Nothing => "Nothing to copy yet".into(),
            Trouble::Gone => "Its file is gone, the copies aren’t".into(),
            Trouble::Damaged => "Its file is damaged, the copies aren’t".into(),
            Trouble::Busy => "Its file was in use".into(),
            Trouble::Full => format!("{place} is full"),
            Trouble::Failed(why) => {
                // What Windows calls it, and what Linux does.
                let is = |windows: &[u32], linux: &[u32]| (if cfg!(windows) { windows } else { linux }).iter().any(|n| why.contains(&format!("(os error {n})")));
                match () {
                    _ if is(&[5, 19], &[1, 13, 30]) => popup::here("Windows doesn’t let Kit write there", "Kit may not write there").into(),
                    _ if is(&[2, 3], &[2]) => "That folder is gone".into(),
                    _ if is(&[32, 33], &[11, 16, 26]) => "Something else has the copies open".into(),
                    _ if is(&[21, 23, 1117, 1392], &[5, 6, 19, 117]) => "That drive doesn’t work right".into(),
                    _ if is(&[80, 183, 267], &[17, 20, 21, 39]) => "A file is in the way there".into(),
                    _ if is(&[51, 53, 55, 59, 64, 67, 121, 1167, 1231], &[101, 104, 107, 110, 112, 113, 116]) => format!("{place} stopped answering"),
                    _ => match why.split_once("(os error ").and_then(|(_, rest)| rest.split_once(')')) {
                        // Windows' own sentence is long, and in its own language.
                        Some((number, _)) => format!("{} ({number})", popup::here("Windows couldn’t write it", "It couldn’t be written")),
                        None => why.trim_start_matches("Couldn’t save: ").into(),
                    },
                }
            }
        }
    }

    fn sent(&self, tool: Tool) -> Sent { self.prefs.states.get(&tool).map(|state| state.sent).unwrap_or_default() }

    /// Since when an app's copy is only on this PC.
    fn waits(&self, tool: Tool) -> Option<u64> { self.prefs.states.get(&tool).filter(|state| state.sent == Sent::No).map(|state| self.past(state.waits)) }

    /// The same for the one that waits longest.
    fn waiting(&self) -> Option<u64> { self.expected().into_iter().filter_map(|tool| self.waits(tool)).min() }

    /// How an app's newest copy is doing.
    pub(super) fn way(&self, tool: Tool) -> Way {
        match self.waits(tool) {
            Some(since) if self.now().saturating_sub(since) >= SLOW => Way::Stuck,
            Some(_) => Way::Going,
            None if self.is_there(tool) => Way::There,
            None => Way::Unknown,
        }
    }

    /// Whether it's where it should be, as far as anyone can tell.
    fn is_there(&self, tool: Tool) -> bool { matches!(self.sent(tool), Sent::Yes | Sent::Here) }

    fn is_late(&self) -> bool { self.is_old() || self.waiting().is_some_and(|since| self.now().saturating_sub(since) > LONG) }

    /// Without a first copy yet, it counts from when that should have been made.
    fn is_old(&self) -> bool {
        let since = |tool: &Tool| self.prefs.states.get(tool).and_then(|state| if state.sure > 0 { Some(self.sure(*tool)) } else { Some(state.since).filter(|at| *at > 0) });
        self.prefs.often != Often::ByHand && self.expected().iter().filter_map(since).any(|at| self.now().saturating_sub(at) > LONG)
    }

    pub(super) fn summary(&self) -> Summary {
        let Some(place) = &self.prefs.place else {
            return Summary { kind: None, colour: TEAL, words: "Keep your apps safe".into(), below: "Pick where copies go".into(), since: None, way: None };
        };
        let (kept, name) = (self.expected(), place.name());
        let bad: Vec<Tool> = kept.iter().copied().filter(|tool| self.trouble(*tool).is_some()).collect();
        let oldest = kept.iter().map(|tool| self.sure(*tool)).min();
        let old = || format!("Last copied {}", ago(oldest.unwrap_or(0), self.now()));
        let mut way = None;
        let (colour, words, below, since) = match self.keeping.copying {
            _ if self.found.is_none() => (TEAL, "Looking".into(), name, None),
            Some(_) if self.hangs() => (ORANGE, format!("{name} doesn’t answer"), if oldest == Some(0) { "Nothing’s copied yet".into() } else { old() }, None),
            Some(tool) => (TEAL, format!("Copying {}", tool.name()), name, None),
            None if kept.is_empty() => (TEAL, "Nothing to copy".into(), name, None),
            None if !bad.is_empty() && kept.iter().all(|tool| self.trouble(*tool) == Some(&Trouble::Away)) => (ORANGE, self.why(&Trouble::Away), if oldest == Some(0) { "Nothing’s copied yet".into() } else { old() }, None),
            None if !bad.is_empty() => {
                let why = self.trouble(bad[0]).map(|why| self.why(why)).unwrap_or_default();
                (ORANGE, if bad.len() == 1 { format!("{} needs a look", bad[0].name()) } else { format!("{} apps need a look", bad.len()) }, why, None)
            }
            None if oldest == Some(0) => (TEAL, "Not everything’s copied yet".into(), name, None),
            None if self.is_old() => (ORANGE, OLD.into(), old(), None),
            None if self.waiting().is_some_and(|since| self.now().saturating_sub(since) >= SLOW) => {
                let why = if self.keeping.sends || !self.keeping.asked { long(self.waiting().unwrap_or(0), self.now()) } else { format!("{name} isn’t running") };
                way = Some(Way::Stuck);
                (ORANGE, format!("Not in {name} yet"), why, None)
            }
            None if self.waiting().is_some() => {
                way = Some(Way::Going);
                (TEAL, "On its way".into(), format!("Sending to {name}"), None)
            }
            // Just now, for as long as it takes to look.
            None if (!self.keeping.asked || self.keeping.asking) && kept.iter().any(|tool| self.sent(*tool) == Sent::Unasked) => (TEAL, "Looking".into(), name, None),
            None if !kept.iter().all(|tool| self.is_there(*tool)) => {
                way = Some(Way::Unknown);
                (TEAL, "Your apps are copied".into(), "Can’t see if it was sent".into(), None)
            }
            None => {
                way = kept.iter().any(|tool| self.sent(*tool) == Sent::Yes).then_some(Way::There);
                (TEAL, "Your apps are safe".into(), format!("{name}, {}", ago(oldest.unwrap_or(0), self.now())), oldest)
            }
        };
        Summary { kind: Some(place.kind), colour, words, below, since, way }
    }

    // ------------------------------------------------------------ copying

    pub(super) fn copies_by_itself(&self) -> bool { self.prefs.place.is_some() && self.prefs.often != Often::ByHand }

    /// If it's been long enough.
    pub(super) fn copy_if_due(&mut self) {
        if !self.copies_by_itself() { return }
        let hourly = self.prefs.often == Often::Hourly;
        let (long, now) = (due(self.prefs.often), self.now());
        // One may have come since. It's quick, and this is on its way anyway once an hour.
        let found = self.machine.look(&self.prefs.seen);
        self.looked(found);
        let due: Vec<Tool> = self.kept().into_iter().filter(|tool| hourly || now.saturating_sub(self.sure(*tool)) >= long).collect();
        if due.iter().any(|tool| now.saturating_sub(self.sure(*tool)) >= long) { self.copy_these(due, false) }
    }

    /// Whether an app is being copied for more than an hour. One look alone can also come right after the PC was asleep.
    fn hangs(&self) -> bool { self.keeping.copying.is_some() && self.keeping.looks > 1 }

    /// Something's due. If it's still being copied since the last time, that has to be said by now, as nothing else will.
    pub(super) fn looked_after(&mut self) {
        self.keeping.looks = if self.keeping.copying.is_some() { self.keeping.looks.saturating_add(1) } else { 0 };
        if self.hangs() { self.tell_if_late() }
    }

    /// Once, until there are new copies again.
    fn tell_if_late(&mut self) {
        if !self.is_late() || !self.prefs.tell || self.prefs.told || self.keeping.said { return }
        let (said, Some(kind)) = (self.summary(), self.prefs.place.as_ref().map(|place| place.kind)) else { return };
        let copied = self.is_old() || self.keeping.copying.is_some();
        // Not only that they're old, if that's all there is to say.
        let why = if said.words == OLD || !copied { said.below } else { said.words };
        self.keeping.said = true;
        let (tell, ctx) = (self.tell.clone(), self.ctx.clone());
        card::show(card::Said { title: if copied { card::STOPPED } else { card::UNSENT }, kind, why }, move || {
            let _ = tell.send(News::Told);
            ctx.request_repaint();
        });
    }

    /// Only from here on it's not said again. If the PC was switched off before anyone saw it, the next start says it anew.
    pub(super) fn told(&mut self) {
        if !std::mem::take(&mut self.keeping.said) || !self.is_late() { return }
        self.prefs.told = true;
        self.keep_prefs();
    }

    /// In how many seconds the next copy is due. None if that's not known, or if it's just being tried.
    pub(super) fn next_copy(&self) -> Option<u64> {
        if !self.copies_by_itself() || self.keeping.copying.is_some() { return None }
        self.kept().into_iter().filter_map(|tool| {
            let next = (self.sure(tool) + due(self.prefs.often)).saturating_sub(self.now());
            match self.prefs.states.get(&tool).and_then(|state| state.trouble.as_ref()) {
                None => Some(next),
                Some(trouble) if passes(trouble) && (1..=TIMES).contains(&self.keeping.tries) => Some(next.max(AGAIN << (self.keeping.tries - 1))),
                // Any other that didn't work waits for the next hour.
                Some(_) => None,
            }
        }).min()
    }

    // ------------------------------------------------------------ whether it was sent

    /// Whether something hasn't been, so that it's worth asking again soon.
    fn is_sending(&self) -> bool { self.prefs.place.is_some() && self.waiting().is_some() }

    /// In how many seconds to ask again. None if there's no need.
    pub(super) fn next_ask(&self) -> Option<u64> { (self.is_sending() && self.keeping.copying.is_none()).then(|| ask_in(self.keeping.asks)) }

    pub(super) fn ask_if_wanted(&mut self) { if !self.keeping.asked || self.is_sending() { self.ask_if_sent() } }

    /// On the side, as with everything that has to do with that folder.
    pub(super) fn ask_if_sent(&mut self) {
        let Some(place) = self.prefs.place.clone() else { return };
        if self.keeping.copying.is_some() || self.found.is_none() { return }
        if self.keeping.asking {
            self.keeping.stale = true;
            return;
        }
        self.keeping.asking = true;
        let (tools, now) = (self.kept(), self.now());
        self.aside(move |machine| { let known = ask(machine, &place, tools, wall(machine, now)); News::Sent(place.path, known) });
    }

    pub(super) fn known(&mut self, path: &std::path::Path, known: Option<Known>) {
        self.keeping.asking = false;
        if std::mem::take(&mut self.keeping.stale) { return self.ask_if_sent() }
        // After copying it's asked anyway, and the same goes for another place.
        if self.keeping.copying.is_some() || self.prefs.place.as_ref().is_none_or(|place| place.path != path) { return }
        self.keeping.asked = true;
        let now = self.now();
        let mut new = false;
        if let Some((all, sends)) = known {
            self.keeping.sends = sends;
            for (tool, sent) in all {
                let Some(state) = self.prefs.states.get_mut(&tool) else { continue };
                let before = (state.sent, state.waits);
                state.waits = match sent { Sent::No if (1..=now).contains(&state.waits) => state.waits, Sent::No => now, _ => 0 };
                state.sent = sent;
                new |= before != (state.sent, state.waits);
            }
        }
        // The popup may just be opening, and saving takes a moment.
        if new { if self.open { self.elsewhere = true } else { self.keep_prefs() } }
        self.keeping.asks = if self.is_sending() { self.keeping.asks.saturating_add(1) } else { 0 };
        if self.is_sending() { self.watch() }
        self.see_if_late();
    }

    /// Says it if it's been too long, and takes that back if it hasn't.
    fn see_if_late(&mut self) {
        let sure = std::mem::take(&mut self.keeping.sure);
        if !self.is_late() {
            if std::mem::take(&mut self.keeping.said) | std::mem::take(&mut self.prefs.told) {
                card::take_back();
                self.keep_prefs();
            }
        } else if !sure && !self.may_pass() {
            self.tell_if_late();
        }
    }

    /// Whether it may still be in the way for just a moment, so that there's nothing to say about it yet.
    fn may_pass(&self) -> bool { (1..TIMES).contains(&self.keeping.tries) && self.expected().iter().filter_map(|tool| self.trouble(*tool)).all(passes) }

    pub(super) fn copy_all(&mut self, sure: bool) { self.copy_these(self.kept(), sure) }

    /// `sure` if someone asked for it.
    pub(super) fn copy_these(&mut self, tools: Vec<Tool>, sure: bool) {
        let Some(place) = self.prefs.place.clone() else { return };
        if self.keeping.copying.is_some() || self.keeping.going_back.is_some() || tools.is_empty() || self.moving.trip.as_ref().is_some_and(|trip| trip.is_going()) { return }
        (self.keeping.copying, self.keeping.looks) = (Some(tools[0]), 0);
        let (days, now) = (self.prefs.days, self.now());
        let (tell, ctx) = (self.tell.clone(), self.ctx.clone());
        // By itself it only goes on where it began.
        let make = sure || self.prefs.states.values().all(|state| state.copies == 0);
        let (mine, note) = (self.moving_file(), Note::of(&self.prefs, Tool::ALL.into_iter().filter(|tool| self.get(*tool).is_some_and(|found| found.along)).collect(), self.along));
        self.aside(move |machine| {
            let path = follow(machine, &place, &tell);
            let own = backup::own(&path, &machine.pc(), machine, make);
            let here = Here::load(&mine, machine);
            // With a new password, or in a new place, older copies need it as well.
            let anew = own.as_ref().is_ok_and(|own| here.as_ref().is_some_and(|here| moving::door_in(own).as_ref() != Some(&here.door)));
            let mut stuck = vec![];
            for tool in tools {
                let _ = tell.send(News::Copying(tool));
                let end = own.clone().and_then(|own| copy(machine, tool, &own, now, Some(days), false));
                if let (Ok(own), Some(here)) = (&own, &here) && end.is_ok() && !moving::make_ready(tool, &home_of(own, tool), here, machine, anew) { stuck.push(tool) }
                let _ = tell.send(News::Copied(tool, path.clone(), end));
                ctx.request_repaint();
            }
            if let Ok(own) = &own {
                // Without these a move is less complete, but the copies themselves are fine.
                let _ = note.save(own);
                if let Some(here) = here.filter(|_| anew) { let _ = disk::write(&own.join(moving::DOOR), &here.door); }
            }
            let _ = tell.send(News::Stuck(stuck));
            News::CopiedAll(sure)
        });
    }

    pub(super) fn copied(&mut self, tool: Tool, end: Result<Done, Trouble>) {
        let now = self.now();
        let state = self.prefs.states.entry(tool).or_default();
        match end {
            Ok(done) => {
                (state.sure, state.copies, state.trouble) = (now, done.copies, None);
                // What was just written can't be anywhere else yet.
                if done.new && self.prefs.place.as_ref().is_some_and(|place| matches!(place.kind, Spot::Google | Spot::OneDrive)) {
                    if state.sent != Sent::No || !(1..=now).contains(&state.waits) { state.waits = now }
                    state.sent = Sent::No;
                }
            }
            Err(trouble) => {
                if state.sure == 0 && (state.since == 0 || state.since > now) { state.since = now }
                state.trouble = Some(trouble);
            }
        }
    }

    pub(super) fn copied_all(&mut self, sure: bool) {
        (self.keeping.copying, self.keeping.looks) = (None, 0);
        self.keeping.tries = if self.kept().into_iter().any(|tool| self.trouble(tool).is_some_and(passes)) { self.keeping.tries.saturating_add(1) } else { 0 };
        self.keep_prefs();
        if std::mem::take(&mut self.keeping.again) {
            self.copy_all(true);
            return;
        }
        if self.keeping.tries > 0 { self.watch() }
        if let Some((tool, _)) = &self.keeping.copies { self.see_copies(*tool) }
        self.go_on();
        let bad = self.kept().into_iter().any(|tool| self.trouble(tool).is_some());
        if sure && self.open {
            self.sound(if bad { Sound::No } else { Sound::Done });
            if !bad { motion::begin(&self.ctx, cheered()) }
        }
        self.renew();
        // Only then it's known how things are.
        (self.keeping.sure, self.keeping.asks) = (sure, 0);
        self.ask_if_sent();
    }

    /// Copies go to another place from now on. Those that were made stay where they are.
    pub(super) fn move_to(&mut self, place: Place) {
        if self.prefs.place.as_ref() == Some(&place) { return }
        self.prefs.place = Some(place);
        self.prefs.states.clear();
        self.keeping.copies = None;
        self.keep_prefs();
        if self.keeping.copying.is_some() { self.keeping.again = true } else { self.copy_all(true) }
        self.watch();
    }

    // ------------------------------------------------------------ the copies of one app

    pub(super) fn see_copies(&mut self, tool: Tool) {
        let Some(place) = self.prefs.place.clone() else { return self.seen_copies(tool, Some(vec![])) };
        let copied = self.prefs.states.get(&tool).is_some_and(|state| state.copies > 0);
        let tell = self.tell.clone();
        self.aside(move |machine| {
            let path = follow(machine, &place, &tell);
            let Ok(own) = backup::find_own(&path, &machine.pc(), machine) else { return News::Copies(tool, None) };
            let mut all = own.as_ref().map(|own| backup::copies(&home_of(own, tool), None)).unwrap_or_default();
            for (name, folder) in backup::others(&path, own.as_deref()) { all.extend(backup::copies(&home_of(&folder, tool), Some(&name))) }
            all.sort_by_key(|copy| std::cmp::Reverse(copy.at));
            // Without this PC's folder it's not the place that it was.
            News::Copies(tool, Some(all).filter(|all| path.is_dir() && (own.is_some() || !all.is_empty() || !copied)))
        });
    }

    /// Only for the one that's open: someone may have gone on to another.
    pub(super) fn seen_copies(&mut self, tool: Tool, copies: Option<Vec<Copy>>) {
        let Some(panel) = self.panel.as_mut().filter(|panel| panel.view == window::View::Copies(tool)) else { return };
        self.keeping.away = copies.is_none();
        let copies = copies.unwrap_or_default();
        // A new one comes on top, and the one that was chosen stays that.
        if let Some(path) = self.keeping.copies.as_ref().and_then(|(_, before)| before.get(self.keeping.chosen)).map(|copy| copy.path.clone()) {
            let place = copies.iter().position(|copy| copy.path == path);
            panel.sure &= place.is_some();
            self.keeping.chosen = place.unwrap_or(0);
        }
        self.keeping.copies = Some((tool, copies));
    }

    /// Only after a yes. How it is now is copied first, and if that can't be done nothing changes.
    pub(super) fn go_back(&mut self, tool: Tool, copy_then: Copy) {
        let Some(place) = self.prefs.place.clone() else { return };
        if self.keeping.going_back.is_some() || self.keeping.copying.is_some() || self.is_changing(tool) || self.moving.trip.as_ref().is_some_and(|trip| trip.is_going()) { return }
        self.keeping.going_back = Some(tool);
        self.toast = None;
        let (exe, now) = (self.get(tool).map(|found| found.exe.clone()), self.now());
        self.aside(move |machine| {
            let end = (|| {
                let _under_way = ending::under_way().ok_or("Kit is closing")?;
                // First of all, as it may still have something to write down.
                let was_running = machine.stop(tool, exe.as_deref())?;
                let back = (|| {
                    let safe = backup::own(&place.path, &machine.pc(), machine, true).and_then(|own| copy(machine, tool, &own, now, None, true));
                    match safe {
                        // There's nothing that could be lost.
                        Ok(_) | Err(Trouble::Nothing) => backup::put_back(tool, &copy_then, &machine.keeps(tool), None),
                        Err(Trouble::Full) => Err(format!("{} is full", place.name())),
                        Err(Trouble::Away) => Err(format!("{} isn’t there", place.name())),
                        Err(_) => Err("How it is now couldn’t be copied, so nothing changed".into()),
                    }
                })();
                if let Some(exe) = was_running { machine.open(&exe, true)? }
                back
            })();
            News::WentBack(tool, end)
        });
    }

    pub(super) fn went_back(&mut self, tool: Tool, end: Result<Back, String>) {
        self.keeping.going_back = None;
        match end {
            Ok(back) => {
                match back {
                    Back { left_out: true, .. } => self.say("Its settings are back"),
                    Back { missed: 0, .. } => self.say("It’s back"),
                    Back { missed, .. } => self.say(format!("It’s back, without {missed} picture{}", if missed == 1 { "" } else { "s" })),
                }
                self.sound(Sound::Done);
            }
            Err(why) => self.say_bad(why),
        }
        self.see_copies(tool);
    }
}
