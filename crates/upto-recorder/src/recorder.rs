//! Turns a snapshot every second or so into events with a start and an end.

use std::collections::HashMap;

use anyhow::Result;
use upto_core::control::Status;
use upto_core::filter::{self, DESKTOP, Label};
use upto_core::settings::Settings;
use upto_core::store::{Event, Kind, Store};

use crate::platform::Snapshot;

/// Idle time is saved from here up. The limit for "away" is applied later.
const IDLE_AFTER: i64 = 30_000;
/// How much a crash or power cut can lose.
const SAVE_EVERY: i64 = 30_000;
/// No snapshot for this long means the computer was asleep.
const ASLEEP_AFTER: i64 = 90_000;
/// A window has to stay this long, so switching past others isn't recorded.
const SETTLE: i64 = 900;

/// An event that is still going on.
struct Open<T> {
    id: String,
    what: T,
}

pub struct Recorder {
    store: Store,
    settings: Settings,
    started: i64,
    last: i64,
    saved: i64,
    focus: Option<Open<Label>>,
    /// A different window, and when it was first seen.
    next_focus: Option<(Label, i64)>,
    idle: Option<Open<()>>,
    lock: Option<Open<()>>,
    video: Option<Open<Label>>,
    pause: Option<Open<()>>,
    media: HashMap<Label, String>,
}

impl Recorder {
    pub fn new(store: Store, now: i64) -> Result<Self> {
        Ok(Self {
            settings: store.settings()?,
            store,
            started: now,
            last: now,
            saved: now,
            focus: None,
            next_focus: None,
            idle: None,
            lock: None,
            video: None,
            pause: None,
            media: HashMap::new(),
        })
    }

    pub fn status(&self) -> Status {
        let mut playing: Vec<_> = self.media.keys().cloned().collect();
        playing.sort_by(|a, b| (&a.app, &a.title).cmp(&(&b.app, &b.title)));
        Status { paused: self.pause.is_some(), playing }
    }

    pub fn reload_settings(&mut self) -> Result<()> {
        self.settings = self.store.settings()?;
        Ok(())
    }

    pub fn set_paused(&mut self, paused: bool, now: i64) -> Result<()> {
        if paused == self.pause.is_some() {
            return Ok(());
        }
        self.close_all(now)?;
        // Idle time from before the pause must not reach back into it.
        self.started = now;
        if paused {
            self.pause = Some(self.open(Kind::Pause, now, ())?);
        }
        Ok(())
    }

    /// Ends everything that is still going on.
    pub fn close_all(&mut self, at: i64) -> Result<()> {
        self.store.extend(&self.open_ids(), at)?;
        (self.focus, self.next_focus) = (None, None);
        (self.idle, self.lock, self.video, self.pause) = (None, None, None, None);
        self.media.clear();
        Ok(())
    }

    pub fn step(&mut self, snap: &Snapshot, now: i64) -> Result<()> {
        self.check_clock(now)?;
        if self.pause.is_none() {
            self.track_lock(snap, now)?;
            self.track_idle(snap, now)?;
            self.track_focus(snap, now)?;
            self.track_video(snap, now)?;
            self.track_media(snap, now)?;
        }
        self.last = now;
        if now - self.saved >= SAVE_EVERY {
            self.save(now)?;
        }
        Ok(())
    }

    /// Handles sleep, and a clock that was set back.
    fn check_clock(&mut self, now: i64) -> Result<()> {
        let gap = now - self.last;
        if (0..ASLEEP_AFTER).contains(&gap) {
            return Ok(());
        }
        let was_paused = self.pause.is_some();
        self.close_all(self.last)?;
        if gap > 0 {
            self.store.insert(&Event::new(Kind::Sleep, self.last, now))?;
        }
        (self.started, self.saved) = (now, now);
        if was_paused {
            self.pause = Some(self.open(Kind::Pause, now, ())?);
        }
        Ok(())
    }

    fn track_lock(&mut self, snap: &Snapshot, now: i64) -> Result<()> {
        match (snap.locked, self.lock.take()) {
            (true, None) => self.lock = Some(self.open(Kind::Lock, now, ())?),
            (false, Some(open)) => self.close(open.id, now)?,
            (_, same) => self.lock = same,
        }
        Ok(())
    }

    fn track_idle(&mut self, snap: &Snapshot, now: i64) -> Result<()> {
        let last_input = (now - snap.idle_ms).max(self.started);
        match (now - last_input >= IDLE_AFTER, self.idle.take()) {
            (true, None) => {
                let open = self.open(Kind::Idle, last_input, ())?;
                self.store.extend(std::slice::from_ref(&open.id), now)?;
                self.idle = Some(open);
            }
            (false, Some(open)) => self.close(open.id, last_input)?,
            (_, same) => self.idle = same,
        }
        Ok(())
    }

    fn track_focus(&mut self, snap: &Snapshot, now: i64) -> Result<()> {
        if snap.locked {
            self.next_focus = None;
            return match self.focus.take() {
                Some(open) => self.close(open.id, now),
                None => Ok(()),
            };
        }
        let label = match &snap.window {
            Some(w) => filter::window(w, &self.settings),
            None => Label { app: DESKTOP.into(), ..Label::default() },
        };
        let Some(current) = &self.focus else {
            self.next_focus = None;
            self.focus = Some(self.open_label(Kind::Focus, now, label)?);
            return Ok(());
        };
        if current.what == label {
            self.next_focus = None;
            return Ok(());
        }
        match &self.next_focus {
            Some((next, since)) if *next == label => {
                let since = *since;
                if now - since >= SETTLE {
                    let id = current.id.clone();
                    self.close(id, since)?;
                    self.next_focus = None;
                    self.focus = Some(self.open_label(Kind::Focus, since, label)?);
                }
            }
            _ => self.next_focus = Some((label, now)),
        }
        Ok(())
    }

    fn track_video(&mut self, snap: &Snapshot, now: i64) -> Result<()> {
        // The window in use comes first, then the ones on other screens.
        let mut windows = snap.window.iter().chain(&snap.others).filter(|_| !snap.locked);
        let video = windows
            .find(|w| snap.playing.iter().any(|p| filter::is_watching(w, p)))
            .map(|w| filter::window(w, &self.settings));
        if self.video.as_ref().map(|open| &open.what) == video.as_ref() {
            return Ok(());
        }
        if let Some(open) = self.video.take() {
            self.close(open.id, now)?;
        }
        if let Some(label) = video {
            self.video = Some(self.open_label(Kind::Video, now, label)?);
        }
        Ok(())
    }

    fn track_media(&mut self, snap: &Snapshot, now: i64) -> Result<()> {
        let playing: Vec<Label> = snap.playing.iter().map(|p| filter::media(p, &self.settings)).collect();
        let ended: Vec<Label> = self.media.keys().filter(|l| !playing.contains(l)).cloned().collect();
        for label in ended {
            if let Some(id) = self.media.remove(&label) {
                self.close(id, now)?;
            }
        }
        for label in playing {
            if !self.media.contains_key(&label) {
                let open = self.open_label(Kind::Media, now, label)?;
                self.media.insert(open.what, open.id);
            }
        }
        Ok(())
    }

    /// Writes how far open events have come. Any that the user deleted are
    /// dropped, and the next snapshot starts them again from then on.
    fn save(&mut self, now: i64) -> Result<()> {
        self.saved = now;
        let gone = self.store.extend(&self.open_ids(), now)?;
        if gone.is_empty() {
            return Ok(());
        }
        let keep = |id: &String| !gone.contains(id);
        for open in [&mut self.focus, &mut self.video] {
            *open = open.take().filter(|o| keep(&o.id));
        }
        for open in [&mut self.idle, &mut self.lock, &mut self.pause] {
            *open = open.take().filter(|o| keep(&o.id));
        }
        self.media.retain(|_, id| keep(id));
        Ok(())
    }

    fn open_ids(&self) -> Vec<String> {
        let plain = [&self.idle, &self.lock, &self.pause].into_iter().flatten().map(|o| &o.id);
        let windows = [&self.focus, &self.video].into_iter().flatten().map(|o| &o.id);
        plain.chain(windows).chain(self.media.values()).cloned().collect()
    }

    fn open<T>(&self, kind: Kind, at: i64, what: T) -> Result<Open<T>> {
        let event = Event::new(kind, at, at);
        self.store.insert(&event)?;
        Ok(Open { id: event.id, what })
    }

    fn open_label(&self, kind: Kind, at: i64, label: Label) -> Result<Open<Label>> {
        let mut event = Event::new(kind, at, at);
        event.app = Some(label.app.clone());
        event.title = label.title.clone();
        event.extra.artist = label.artist.clone();
        event.extra.category = label.category.clone();
        self.store.insert(&event)?;
        Ok(Open { id: event.id, what: label })
    }

    fn close(&mut self, id: String, at: i64) -> Result<()> {
        self.store.extend(&[id], at)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use upto_core::filter::{Playing, Privacy, Window};

    const S: i64 = 1000;

    struct Test {
        _dir: tempfile::TempDir,
        r: Recorder,
        now: i64,
    }

    impl Test {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let r = Recorder::new(Store::open(dir.path()).unwrap(), 0).unwrap();
            Self { _dir: dir, r, now: 0 }
        }

        /// Repeats a snapshot every second, up to but not including `until`.
        fn run(&mut self, until: i64, snap: impl Fn(i64) -> Snapshot) {
            while self.now < until * S {
                self.r.step(&snap(self.now), self.now).unwrap();
                self.now += S;
            }
        }

        fn events(&self, kind: Kind) -> Vec<(i64, i64, String)> {
            let all = self.r.store.events(i64::MIN, i64::MAX).unwrap();
            all.into_iter()
                .filter(|e| e.kind == kind)
                .map(|e| (e.start / S, e.end / S, e.title.or(e.app).unwrap_or_default()))
                .collect()
        }
    }

    fn at(app: &str, title: &str) -> Snapshot {
        let window = Window { app: app.into(), title: title.into(), privacy: Privacy::Normal };
        Snapshot { window: Some(window), ..Snapshot::default() }
    }

    fn own(v: &[(i64, i64, &str)]) -> Vec<(i64, i64, String)> {
        v.iter().map(|(a, b, t)| (*a, *b, t.to_string())).collect()
    }

    #[test]
    fn records_windows_and_ignores_passing_ones() {
        let mut t = Test::new();
        t.run(10, |_| at("VS Code", "a"));
        t.run(11, |_| at("Files", "passing"));
        t.run(20, |_| at("VS Code", "b"));
        t.r.close_all(20 * S).unwrap();
        assert_eq!(t.events(Kind::Focus), own(&[(0, 11, "a"), (11, 20, "b")]));
    }

    #[test]
    fn idle_starts_at_the_last_input() {
        let mut t = Test::new();
        t.run(100, |_| at("A", "a"));
        t.run(300, |now| Snapshot { idle_ms: now - 100 * S, ..at("A", "a") });
        t.run(310, |_| at("A", "a"));
        assert_eq!(t.events(Kind::Idle), own(&[(100, 300, "")]));
    }

    #[test]
    fn idle_never_starts_before_recording_did() {
        let mut t = Test::new();
        t.run(60, |_| Snapshot { idle_ms: 3_600 * S, ..at("A", "a") });
        assert_eq!(t.events(Kind::Idle)[0].0, 0);
    }

    #[test]
    fn a_crash_loses_at_most_the_last_save() {
        let mut t = Test::new();
        t.run(100, |_| at("A", "a"));
        assert_eq!(t.events(Kind::Focus), own(&[(0, 90, "a")]));
    }

    #[test]
    fn sleep_is_not_screen_time() {
        let mut t = Test::new();
        t.run(50, |_| at("A", "a"));
        t.now = 5_000 * S;
        t.run(5_010, |_| at("A", "a"));
        t.r.close_all(5_010 * S).unwrap();
        assert_eq!(t.events(Kind::Focus), own(&[(0, 49, "a"), (5_000, 5_010, "a")]));
        assert_eq!(t.events(Kind::Sleep), own(&[(49, 5_000, "")]));
    }

    #[test]
    fn survives_the_clock_being_set_back() {
        let mut t = Test::new();
        t.run(100, |_| at("A", "a"));
        t.now = 20 * S;
        t.run(40, |_| at("A", "a"));
        t.r.close_all(40 * S).unwrap();
        assert_eq!(t.events(Kind::Focus), own(&[(0, 99, "a"), (20, 40, "a")]));
        assert!(t.events(Kind::Sleep).is_empty());
    }

    #[test]
    fn nothing_is_recorded_while_paused() {
        let mut t = Test::new();
        t.run(10, |_| at("A", "before"));
        t.r.set_paused(true, 10 * S).unwrap();
        t.run(200, |_| Snapshot {
            playing: vec![Playing { app: "Spotify".into(), title: "secret".into(), artist: String::new() }],
            ..at("A", "secret")
        });
        assert!(t.r.status().paused && t.r.status().playing.is_empty());
        t.r.set_paused(false, 200 * S).unwrap();
        // Idle since long before the pause ended.
        t.run(260, |_| Snapshot { idle_ms: 900 * S, ..at("A", "after") });
        t.r.close_all(260 * S).unwrap();
        assert_eq!(t.events(Kind::Focus), own(&[(0, 10, "before"), (200, 260, "after")]));
        assert_eq!(t.events(Kind::Pause), own(&[(10, 200, "")]));
        assert_eq!(t.events(Kind::Idle), own(&[(200, 260, "")]));
        assert!(t.events(Kind::Media).is_empty());
    }

    #[test]
    fn a_pause_survives_sleep() {
        let mut t = Test::new();
        t.r.set_paused(true, 0).unwrap();
        t.run(10, |_| at("A", "secret"));
        t.now = 5_000 * S;
        t.run(5_010, |_| at("A", "secret"));
        assert!(t.r.status().paused);
        assert!(t.events(Kind::Focus).is_empty());
    }

    #[test]
    fn locking_ends_the_window_but_not_the_music() {
        let song = || vec![Playing { app: "Spotify".into(), title: "Song".into(), artist: "X".into() }];
        let mut t = Test::new();
        t.run(10, |_| Snapshot { playing: song(), ..at("A", "a") });
        t.run(20, |_| Snapshot { playing: song(), locked: true, ..at("A", "a") });
        t.run(30, |_| Snapshot { playing: song(), ..at("A", "a") });
        t.r.close_all(30 * S).unwrap();
        assert_eq!(t.events(Kind::Focus), own(&[(0, 10, "a"), (20, 30, "a")]));
        assert_eq!(t.events(Kind::Lock), own(&[(10, 20, "")]));
        assert_eq!(t.events(Kind::Media), own(&[(0, 30, "Song")]));
    }

    #[test]
    fn video_is_noticed_even_when_its_title_is_hidden() {
        let mut t = Test::new();
        t.r.settings.browser_titles = false;
        t.run(10, |_| Snapshot {
            playing: vec![Playing { app: "Google Chrome".into(), title: "Film".into(), artist: String::new() }],
            ..at("Google Chrome", "Film - YouTube - Google Chrome")
        });
        t.r.close_all(10 * S).unwrap();
        assert_eq!(t.events(Kind::Video), own(&[(0, 10, "Google Chrome")]));
        assert_eq!(t.events(Kind::Focus), own(&[(0, 10, "Google Chrome")]));
    }

    #[test]
    fn video_on_another_screen_is_noticed() {
        let chrome = |title: &str, privacy| Window { app: "Google Chrome".into(), title: title.into(), privacy };
        let film = || vec![Playing { app: "Google Chrome".into(), title: "Film".into(), artist: String::new() }];
        let mut t = Test::new();
        let others = [chrome("Docs - Google Chrome", Privacy::Normal), chrome("Film - YouTube - Google Chrome", Privacy::Normal)];
        t.run(10, |_| Snapshot { playing: film(), others: others.to_vec(), ..at("VS Code", "a") });
        // Hidden behind another window: still playing, no longer watched.
        t.run(20, |_| Snapshot { playing: film(), ..at("VS Code", "a") });
        // A window that can't be confirmed as normal keeps its title private.
        let unknown = [chrome("Film - YouTube - Google Chrome", Privacy::Unknown)];
        t.run(30, |_| Snapshot { playing: film(), others: unknown.to_vec(), ..at("VS Code", "a") });
        t.run(40, |_| Snapshot { playing: film(), others: unknown.to_vec(), locked: true, ..at("VS Code", "a") });
        assert_eq!(t.events(Kind::Video), own(&[(0, 10, "Film - YouTube"), (20, 30, "Google Chrome")]));
        t.r.close_all(40 * S).unwrap();
        assert_eq!(t.events(Kind::Focus), own(&[(0, 30, "a")]));
        assert_eq!(t.events(Kind::Media), own(&[(0, 40, "Film")]));
    }

    #[test]
    fn a_deleted_entry_stays_deleted() {
        let mut t = Test::new();
        t.run(40, |_| at("A", "secret"));
        t.r.store.delete_app("A", 0, 40 * S).unwrap();
        t.run(100, |_| at("A", "secret"));
        t.r.close_all(100 * S).unwrap();
        // Noticed at the next save, then recorded again from there.
        assert_eq!(t.events(Kind::Focus), own(&[(61, 100, "secret")]));
    }
}
