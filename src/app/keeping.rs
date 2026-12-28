//! When copies are made and how that went, and putting one back.

use super::*;
use kit::stamp;

/// Without a copy for this long, something's wrong.
const LONG: u64 = 3 * DAY;

#[derive(Default)]
pub struct Keeping {
    /// What's being copied right now.
    pub copying: Option<Tool>,
    /// Whether it's to be done again once it has ended, as the place has changed meanwhile.
    pub again: bool,
    /// The copies of one app.
    pub copies: Option<(Tool, Vec<Copy>)>,
    pub chosen: usize,
    pub going_back: bool,
}

/// What's said on top of the page and in the popup.
pub struct Summary {
    pub kind: Option<Spot>,
    pub colour: Color32,
    pub words: String,
    pub below: String,
    /// When everything was last sure to be copied, if all is well.
    pub since: Option<u64>,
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
fn copy(machine: &dyn Machine, tool: Tool, own: &std::path::Path, now: u64, days: Option<u32>, before: bool) -> Result<Done, Trouble> {
    backup::copy(tool, &machine.keeps(tool), &home_of(own, tool), wall(machine, now), days, machine.free(own), before)
}

impl App {
    /// The apps that copies are made of.
    pub(super) fn kept(&self) -> Vec<Tool> { Tool::ALL.into_iter().filter(|tool| self.prefs.copies(*tool) && self.is_here(*tool)).collect() }

    fn sure(&self, tool: Tool) -> u64 { self.prefs.states.get(&tool).map_or(0, |state| state.sure) }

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
            Trouble::Failed(why) => why.clone(),
        }
    }

    fn is_late(&self) -> bool { self.prefs.often != Often::ByHand && self.expected().into_iter().any(|tool| self.now().saturating_sub(self.sure(tool)) > LONG) }

    pub(super) fn summary(&self) -> Summary {
        let Some(place) = &self.prefs.place else {
            return Summary { kind: None, colour: TEAL, words: "Keep them safe".into(), below: "Pick where copies go".into(), since: None };
        };
        let (kept, name) = (self.expected(), place.name());
        let bad: Vec<Tool> = kept.iter().copied().filter(|tool| self.trouble(*tool).is_some()).collect();
        let oldest = kept.iter().map(|tool| self.sure(*tool)).min();
        let old = || format!("Last copied {}", ago(oldest.unwrap_or(0), self.now()));
        let (colour, words, below, since) = match self.keeping.copying {
            _ if self.found.is_none() => (TEAL, "Looking".into(), name, None),
            Some(tool) => (TEAL, format!("Copying {}", tool.name()), name, None),
            None if kept.is_empty() => (TEAL, "Nothing to copy".into(), name, None),
            None if !bad.is_empty() && kept.iter().all(|tool| self.trouble(*tool) == Some(&Trouble::Away)) => (ORANGE, self.why(&Trouble::Away), if oldest == Some(0) { "Nothing’s copied yet".into() } else { old() }, None),
            None if !bad.is_empty() => {
                let why = self.trouble(bad[0]).map(|why| self.why(why)).unwrap_or_default();
                (ORANGE, if bad.len() == 1 { format!("{} needs a look", bad[0].name()) } else { format!("{} apps need a look", bad.len()) }, why, None)
            }
            None if oldest == Some(0) => (TEAL, "Not everything’s copied yet".into(), name, None),
            None if self.is_late() => (ORANGE, "The copies are old".into(), old(), None),
            None => (TEAL, "Everything is safe".into(), format!("{name}, {}", ago(oldest.unwrap_or(0), self.now())), oldest),
        };
        Summary { kind: Some(place.kind), colour, words, below, since }
    }

    // ------------------------------------------------------------ copying

    pub(super) fn copies_by_itself(&self) -> bool { self.prefs.place.is_some() && self.prefs.often != Often::ByHand }

    /// If it's been long enough.
    pub(super) fn copy_if_due(&mut self) {
        if !self.copies_by_itself() { return }
        let hourly = self.prefs.often == Often::Hourly;
        let (long, now) = (if hourly { 50 * 60 } else { 23 * 3600 }, self.now());
        if self.found.is_none() {
            // Nobody has opened it since it started. It's quick, and this is on its way anyway once an hour.
            self.found = Some(self.machine.look(&self.prefs.seen));
        }
        let due: Vec<Tool> = self.kept().into_iter().filter(|tool| hourly || now.saturating_sub(self.sure(*tool)) >= long).collect();
        if due.iter().any(|tool| now.saturating_sub(self.sure(*tool)) >= long) { self.copy_these(due, false) }
    }

    pub(super) fn copy_all(&mut self, sure: bool) { self.copy_these(self.kept(), sure) }

    /// `sure` if someone asked for it.
    pub(super) fn copy_these(&mut self, tools: Vec<Tool>, sure: bool) {
        let Some(place) = self.prefs.place.clone() else { return };
        if self.keeping.copying.is_some() || self.keeping.going_back || tools.is_empty() { return }
        self.keeping.copying = Some(tools[0]);
        let (days, now) = (self.prefs.days, self.now());
        let (tell, ctx) = (self.tell.clone(), self.ctx.clone());
        self.aside(move |machine| {
            let own = backup::own(&place.path, &machine.pc(), machine);
            for tool in tools {
                let _ = tell.send(News::Copying(tool));
                let end = own.clone().and_then(|own| copy(machine, tool, &own, now, Some(days), false));
                let _ = tell.send(News::Copied(tool, place.path.clone(), end));
                ctx.request_repaint();
            }
            News::CopiedAll(sure)
        });
    }

    pub(super) fn copied(&mut self, tool: Tool, end: Result<Done, Trouble>) {
        let now = self.now();
        let state = self.prefs.states.entry(tool).or_default();
        match end {
            Ok(done) => (state.sure, state.copies, state.trouble) = (now, done.copies, None),
            Err(trouble) => state.trouble = Some(trouble),
        }
    }

    pub(super) fn copied_all(&mut self, sure: bool) {
        self.keeping.copying = None;
        self.keep_prefs();
        if std::mem::take(&mut self.keeping.again) {
            self.copy_all(true);
            return;
        }
        if let Some((tool, _)) = &self.keeping.copies { self.see_copies(*tool) }
        let bad = self.kept().into_iter().any(|tool| self.trouble(tool).is_some());
        if sure && self.open {
            self.sound(if bad { Sound::No } else { Sound::Done });
            if !bad { motion::begin(&self.ctx, cheered()) }
        }
        if !self.is_late() {
            if std::mem::take(&mut self.prefs.told) { self.keep_prefs() }
        } else if self.prefs.tell && !self.prefs.told && !sure {
            self.prefs.told = true;
            self.keep_prefs();
            let said = self.summary();
            platform::notify(tray_picture(), "Your apps aren’t being copied".into(), said.words);
        }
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
        let Some(place) = self.prefs.place.clone() else { return self.seen_copies(tool, vec![]) };
        self.aside(move |machine| {
            let own = backup::find_own(&place.path, &machine.pc(), machine).ok().flatten();
            let mut all = own.as_ref().map(|own| backup::copies(&home_of(own, tool), None)).unwrap_or_default();
            for (name, folder) in backup::others(&place.path, own.as_deref()) { all.extend(backup::copies(&home_of(&folder, tool), Some(&name))) }
            all.sort_by_key(|copy| std::cmp::Reverse(copy.at));
            News::Copies(tool, all)
        });
    }

    /// Only for the one that's open: someone may have gone on to another.
    pub(super) fn seen_copies(&mut self, tool: Tool, copies: Vec<Copy>) {
        let Some(panel) = self.panel.as_mut().filter(|panel| panel.view == window::View::Copies(tool)) else { return };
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
        if self.keeping.going_back || self.keeping.copying.is_some() { return }
        self.keeping.going_back = true;
        let (exe, now) = (self.get(tool).map(|found| found.exe.clone()), self.now());
        self.aside(move |machine| {
            let end = (|| {
                // First of all, as it may still have something to write down.
                let was_running = exe.as_ref().map(|exe| machine.stop(tool, exe)).transpose()?.unwrap_or(false);
                let back = (|| {
                    let safe = backup::own(&place.path, &machine.pc(), machine).and_then(|own| copy(machine, tool, &own, now, None, true));
                    match safe {
                        // There's nothing that could be lost.
                        Ok(_) | Err(Trouble::Nothing) => backup::put_back(tool, &copy_then, &machine.keeps(tool)),
                        Err(Trouble::Full) => Err(format!("{} is full", place.name())),
                        Err(Trouble::Away) => Err(format!("{} isn’t there", place.name())),
                        Err(_) => Err("How it is now couldn’t be copied, so nothing changed".into()),
                    }
                })();
                if let Some(exe) = exe.filter(|_| was_running) { machine.open(&exe, true)? }
                back
            })();
            News::WentBack(tool, end)
        });
    }

    pub(super) fn went_back(&mut self, tool: Tool, end: Result<Back, String>) {
        self.keeping.going_back = false;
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
