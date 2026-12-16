//! Turns raw events into a day: what was used, and whether someone was there.
//!
//! Nothing here is stored, so a changed limit also applies to past days.

use std::collections::HashMap;

use anyhow::{Context, Result};
use chrono::{Days, Local, NaiveDate, TimeZone};
use serde::Serialize;

use crate::settings::Settings;
use crate::store::{Event, Kind, MOOD_CORRECTION, Store};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Active,
    /// No input, but a video is playing in a window that can be seen.
    Watching,
    /// Watching for so long without input that they may have left.
    MaybeAway,
    Away,
    Locked,
    Asleep,
    Paused,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Segment {
    pub start: i64,
    pub end: i64,
    pub state: State,
    pub app: Option<String>,
    #[serde(skip)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Amount {
    pub name: String,
    pub ms: i64,
}

/// One app used without switching to another.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub start: i64,
    pub end: i64,
    pub app: String,
    /// Active and watching time, so it can be shorter than end minus start.
    pub ms: i64,
    pub titles: Vec<Amount>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MediaItem {
    pub app: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub category: Option<String>,
    pub first: i64,
    pub ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mood {
    pub id: String,
    pub at: i64,
    pub score: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Totals {
    pub active_ms: i64,
    pub watching_ms: i64,
    pub maybe_away_ms: i64,
    pub away_ms: i64,
    pub media_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Day {
    pub date: String,
    pub from: i64,
    pub to: i64,
    /// Every computer start that day.
    pub boots: Vec<i64>,
    pub first_app: Option<Entry>,
    pub totals: Totals,
    /// Longest first.
    pub apps: Vec<Amount>,
    pub segments: Vec<Segment>,
    pub entries: Vec<Entry>,
    pub media: Vec<MediaItem>,
    pub moods: Vec<Mood>,
}

const MINUTE: i64 = 60_000;
/// Anything played for less was skipped, not listened to.
const MIN_MEDIA: i64 = 10_000;
/// The pause between two videos isn't a trip away from the computer.
const VIDEO_GAP: i64 = 30_000;

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// The local day's start and end. Not always 24 hours apart, because of
/// daylight saving time.
pub fn bounds(date: NaiveDate) -> Result<(i64, i64)> {
    let start = |d: NaiveDate| {
        // Some places skip midnight when the clocks change.
        (0..24)
            .find_map(|h| Local.from_local_datetime(&d.and_hms_opt(h, 0, 0)?).earliest())
            .map(|t| t.timestamp_millis())
            .context("invalid date")
    };
    Ok((start(date)?, start(date.checked_add_days(Days::new(1)).context("invalid date")?)?))
}

pub fn load(store: &Store, date: NaiveDate) -> Result<Day> {
    let (from, to) = bounds(date)?;
    // An idle stretch that began yesterday keeps its real start, so the limits
    // count from the last input and not from midnight.
    Ok(build(date, &store.events(from, to)?, from, to, &store.settings()?))
}

pub fn build(date: NaiveDate, events: &[Event], from: i64, to: i64, settings: &Settings) -> Day {
    let segments = segments(events, from, to, settings);
    let entries = entries(&segments);

    let mut totals = Totals::default();
    for s in &segments {
        let ms = s.end - s.start;
        match s.state {
            State::Active => totals.active_ms += ms,
            State::Watching => totals.watching_ms += ms,
            State::MaybeAway => totals.maybe_away_ms += ms,
            State::Away => totals.away_ms += ms,
            State::Locked | State::Asleep | State::Paused => {}
        }
    }
    totals.media_ms = union_ms(events.iter().filter(|e| e.kind == Kind::Media), from, to);

    let in_day = |kind| events.iter().filter(move |e| e.kind == kind && e.start >= from && e.start < to);
    Day {
        date: date.to_string(),
        from,
        to,
        boots: in_day(Kind::Boot).map(|e| e.start).collect(),
        first_app: entries.first().cloned(),
        totals,
        apps: ranked(entries.iter().map(|e| (e.app.clone(), e.ms))),
        media: media(events, from, to),
        moods: moods(in_day(Kind::Mood)),
        segments,
        entries,
    }
}

/// Non-overlapping stretches of one kind, for looking up what covers a moment.
struct Spans<'a>(Vec<&'a Event>);

impl<'a> Spans<'a> {
    fn new(events: &'a [Event], kind: Kind) -> Self {
        let mut spans: Vec<_> = events.iter().filter(|e| e.kind == kind && e.end > e.start).collect();
        spans.sort_by_key(|e| e.start);
        Self(spans)
    }

    fn at(&self, t: i64) -> Option<&'a Event> {
        let i = self.0.partition_point(|e| e.start <= t);
        self.0[..i].last().copied().filter(|e| e.end > t)
    }
}

/// Splits the day wherever anything changes, then decides what each piece was.
fn segments(events: &[Event], from: i64, to: i64, settings: &Settings) -> Vec<Segment> {
    let away_after = i64::from(settings.away_after_min) * MINUTE;
    let video_limit = i64::from(settings.video_limit_min) * MINUTE;
    let spans = |kind| Spans::new(events, kind);
    let (sleep, lock, pause) = (spans(Kind::Sleep), spans(Kind::Lock), spans(Kind::Pause));
    let (focus, idle, video) = (spans(Kind::Focus), spans(Kind::Idle), spans(Kind::Video));

    let mut cuts: Vec<i64> = [&sleep, &lock, &pause, &focus, &idle, &video]
        .iter()
        .flat_map(|s| s.0.iter().flat_map(|e| [e.start, e.end]))
        .chain(idle.0.iter().map(|e| e.start + video_limit))
        .map(|t| t.clamp(from, to))
        .collect();
    cuts.sort_unstable();
    cuts.dedup();

    let mut out: Vec<Segment> = Vec::new();
    for pair in cuts.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        let state = if sleep.at(start).is_some() {
            State::Asleep
        } else if lock.at(start).is_some() {
            State::Locked
        } else if pause.at(start).is_some() {
            State::Paused
        } else {
            match idle.at(start).filter(|i| i.end - i.start >= away_after) {
                Some(_) if video.at(start).is_none() => State::Away,
                Some(i) if start - i.start >= video_limit => State::MaybeAway,
                Some(_) => State::Watching,
                None => State::Active,
            }
        };
        let used = matches!(state, State::Active | State::Watching | State::MaybeAway);
        let mut window = focus.at(start).filter(|_| used || state == State::Away);
        if matches!(state, State::Watching | State::MaybeAway) {
            // The video can be on another screen than the window in use.
            window = video.at(start).filter(|v| v.app.is_some()).or(window);
        }
        // Nothing was recorded here at all.
        if window.is_none() && !matches!(state, State::Asleep | State::Locked | State::Paused | State::Away) {
            continue;
        }
        out.push(Segment {
            start,
            end,
            state,
            app: window.and_then(|w| w.app.clone()),
            title: window.and_then(|w| w.title.clone()),
        });
    }
    merge(bridge_videos(out))
}

/// A short "away" between two stretches of video becomes part of the video.
fn bridge_videos(mut s: Vec<Segment>) -> Vec<Segment> {
    let video = |x: &Segment| matches!(x.state, State::Watching | State::MaybeAway);
    let mut i = 1;
    while i < s.len() {
        if s[i].state == State::Away && video(&s[i - 1]) {
            let gap_end = s[i..].iter().position(|x| x.state != State::Away).map(|n| i + n);
            if let Some(next) = gap_end.filter(|&n| video(&s[n]) && s[n].start - s[i].start <= VIDEO_GAP) {
                let state = s[i - 1].state;
                s[i..next].iter_mut().for_each(|x| x.state = state);
            }
        }
        i += 1;
    }
    s
}

fn merge(segments: Vec<Segment>) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    for s in segments {
        match out.last_mut() {
            Some(p) if p.end == s.start && (p.state, &p.app, &p.title) == (s.state, &s.app, &s.title) => p.end = s.end,
            _ => out.push(s),
        }
    }
    out
}

fn entries(segments: &[Segment]) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let mut titles: Vec<HashMap<String, i64>> = Vec::new();
    // Being away for a while ends an entry, even if the same app follows.
    let mut broken = true;
    for s in segments {
        let Some(app) = s.app.as_ref().filter(|_| matches!(s.state, State::Active | State::Watching)) else {
            broken = true;
            continue;
        };
        let ms = s.end - s.start;
        match out.last_mut() {
            Some(e) if !broken && e.app == *app && e.end == s.start => {
                e.end = s.end;
                e.ms += ms;
            }
            _ => {
                out.push(Entry { start: s.start, end: s.end, app: app.clone(), ms, titles: vec![] });
                titles.push(HashMap::new());
            }
        }
        broken = false;
        if let (Some(t), Some(map)) = (&s.title, titles.last_mut()) {
            *map.entry(t.clone()).or_default() += ms;
        }
    }
    for (e, t) in out.iter_mut().zip(titles) {
        e.titles = ranked(t);
    }
    out
}

fn ranked(items: impl IntoIterator<Item = (String, i64)>) -> Vec<Amount> {
    let mut sums: HashMap<String, i64> = HashMap::new();
    for (name, ms) in items {
        *sums.entry(name).or_default() += ms;
    }
    let mut out: Vec<_> = sums.into_iter().map(|(name, ms)| Amount { name, ms }).collect();
    out.sort_by(|a, b| b.ms.cmp(&a.ms).then_with(|| a.name.cmp(&b.name)));
    out
}

fn media(events: &[Event], from: i64, to: i64) -> Vec<MediaItem> {
    let mut items: Vec<MediaItem> = Vec::new();
    for e in events.iter().filter(|e| e.kind == Kind::Media) {
        let (start, end) = (e.start.max(from), e.end.min(to));
        let app = e.app.clone().unwrap_or_default();
        let same = |m: &&mut MediaItem| {
            m.app == app && m.title == e.title && m.artist == e.extra.artist && m.category == e.extra.category
        };
        match items.iter_mut().find(same) {
            Some(m) => m.ms += end - start,
            None => items.push(MediaItem {
                app,
                title: e.title.clone(),
                artist: e.extra.artist.clone(),
                category: e.extra.category.clone(),
                first: start,
                ms: end - start,
            }),
        }
    }
    items.retain(|m| m.ms >= MIN_MEDIA);
    items
}

/// Older versions saved every click, so only the last of a quick series counts.
fn moods<'a>(events: impl Iterator<Item = &'a Event>) -> Vec<Mood> {
    let mut out: Vec<Mood> = Vec::new();
    for e in events {
        let Some(score) = e.extra.score else { continue };
        out.pop_if(|last| e.start - last.at < MOOD_CORRECTION);
        out.push(Mood { id: e.id.clone(), at: e.start, score });
    }
    out
}

/// Total time covered, counting overlapping events once.
fn union_ms<'a>(events: impl Iterator<Item = &'a Event>, from: i64, to: i64) -> i64 {
    let mut spans: Vec<_> = events.map(|e| (e.start.max(from), e.end.min(to))).collect();
    spans.sort_unstable();
    let (mut total, mut covered) = (0, from);
    for (start, end) in spans {
        total += (end - start.max(covered)).max(0);
        covered = covered.max(end);
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: i64 = MINUTE;

    fn ev(kind: Kind, start: i64, end: i64, app: &str, title: &str) -> Event {
        let mut e = Event::new(kind, start * M, end * M);
        e.app = Some(app.to_string()).filter(|a| !a.is_empty());
        e.title = Some(title.to_string()).filter(|a| !a.is_empty());
        e
    }

    fn day(events: &[Event]) -> Day {
        build(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(), events, 0, 1440 * M, &Settings::default())
    }

    fn states(d: &Day) -> Vec<(i64, i64, State)> {
        d.segments.iter().map(|s| (s.start / M, s.end / M, s.state)).collect()
    }

    #[test]
    fn away_starts_at_the_last_input() {
        use State::*;
        let d = day(&[ev(Kind::Focus, 0, 60, "VS Code", ""), ev(Kind::Idle, 20, 50, "", "")]);
        assert_eq!(states(&d), [(0, 20, Active), (20, 50, Away), (50, 60, Active)]);
        assert_eq!((d.totals.active_ms, d.totals.away_ms), (30 * M, 30 * M));
        assert_eq!(d.entries.len(), 2);
        assert_eq!(d.apps, [Amount { name: "VS Code".into(), ms: 30 * M }]);
    }

    #[test]
    fn a_short_break_still_counts() {
        let d = day(&[ev(Kind::Focus, 0, 60, "VS Code", ""), ev(Kind::Idle, 20, 22, "", "")]);
        assert_eq!(states(&d), [(0, 60, State::Active)]);
    }

    #[test]
    fn video_counts_until_the_limit() {
        use State::*;
        let d = day(&[
            ev(Kind::Focus, 0, 120, "Google Chrome", "Film"),
            ev(Kind::Idle, 10, 120, "", ""),
            ev(Kind::Video, 0, 110, "", ""),
        ]);
        assert_eq!(states(&d), [(0, 10, Active), (10, 70, Watching), (70, 110, MaybeAway), (110, 120, Away)]);
        assert_eq!(d.entries[0].ms, 70 * M);
    }

    #[test]
    fn a_video_on_another_screen_counts_for_its_own_app() {
        use State::*;
        let d = day(&[
            ev(Kind::Focus, 0, 60, "VS Code", "main.rs"),
            ev(Kind::Idle, 20, 50, "", ""),
            ev(Kind::Video, 5, 45, "Google Chrome", "Film"),
        ]);
        // While typing, the time belongs to the work.
        assert_eq!(states(&d), [(0, 20, Active), (20, 45, Watching), (45, 50, Away), (50, 60, Active)]);
        let apps: Vec<_> = d.entries.iter().map(|e| (e.app.as_str(), e.ms / M)).collect();
        assert_eq!(apps, [("VS Code", 20), ("Google Chrome", 25), ("VS Code", 10)]);
        assert_eq!(d.entries[1].titles[0].name, "Film");
    }

    #[test]
    fn the_gap_between_videos_is_not_away() {
        let mut a = ev(Kind::Video, 0, 20, "", "");
        a.end -= 10_000;
        let d = day(&[ev(Kind::Focus, 0, 40, "VLC", ""), ev(Kind::Idle, 0, 40, "", ""), a, ev(Kind::Video, 20, 40, "", "")]);
        assert_eq!(states(&d), [(0, 40, State::Watching)]);
    }

    #[test]
    fn locked_asleep_and_paused_time_never_counts() {
        use State::*;
        let d = day(&[
            ev(Kind::Focus, 0, 10, "A", ""),
            ev(Kind::Lock, 10, 20, "", ""),
            ev(Kind::Sleep, 15, 18, "", ""),
            ev(Kind::Pause, 20, 25, "", ""),
            ev(Kind::Idle, 5, 30, "", ""),
            ev(Kind::Focus, 30, 40, "A", ""),
        ]);
        assert_eq!(
            states(&d),
            [(0, 5, Active), (5, 10, Away), (10, 15, Locked), (15, 18, Asleep), (18, 20, Locked), (20, 25, Paused), (25, 30, Away), (30, 40, Active)]
        );
    }

    #[test]
    fn time_without_a_recorder_is_left_out() {
        let d = day(&[ev(Kind::Focus, 0, 10, "A", ""), ev(Kind::Focus, 100, 110, "A", "")]);
        assert_eq!(states(&d), [(0, 10, State::Active), (100, 110, State::Active)]);
        assert_eq!(d.totals.away_ms, 0);
    }

    #[test]
    fn days_are_cut_at_midnight() {
        let e = [ev(Kind::Focus, -30, 30, "A", ""), ev(Kind::Media, -30, 30, "Spotify", "Song")];
        let d = day(&e);
        assert_eq!((d.totals.active_ms, d.totals.media_ms, d.media[0].ms), (30 * M, 30 * M, 30 * M));
        assert_eq!(d.entries[0].start, 0);
    }

    #[test]
    fn groups_windows_of_one_app() {
        let d = day(&[
            ev(Kind::Focus, 0, 5, "Google Chrome", "Mail"),
            ev(Kind::Focus, 5, 15, "Google Chrome", "Docs"),
            ev(Kind::Focus, 15, 16, "VS Code", "main.rs"),
        ]);
        assert_eq!(d.entries.len(), 2);
        assert_eq!(d.entries[0].titles[0], Amount { name: "Docs".into(), ms: 10 * M });
        assert_eq!(d.first_app.unwrap().app, "Google Chrome");
    }

    #[test]
    fn the_last_of_several_quick_moods_counts() {
        let mood = |at, score| {
            let mut e = ev(Kind::Mood, at, at, "", "");
            e.extra.score = Some(score);
            e
        };
        let d = day(&[mood(0, 1), mood(1, 5), mood(1, 3), mood(60, 4)]);
        let moods: Vec<_> = d.moods.iter().map(|m| (m.at / M, m.score)).collect();
        assert_eq!(moods, [(1, 3), (60, 4)]);
    }

    #[test]
    fn songs_are_added_up_once() {
        let mut short = ev(Kind::Media, 50, 50, "Spotify", "Skipped");
        short.end += 3_000;
        let d = day(&[
            ev(Kind::Media, 0, 4, "Spotify", "Song"),
            ev(Kind::Media, 10, 14, "Spotify", "Song"),
            ev(Kind::Media, 12, 20, "Google Chrome", "Talk"),
            short,
        ]);
        assert_eq!(d.media.len(), 2);
        assert_eq!(d.media[0].ms, 8 * M);
        // 12 to 14 had two things playing.
        assert_eq!(d.totals.media_ms, 14 * M + 3_000);
    }
}
