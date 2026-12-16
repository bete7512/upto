use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::settings::Settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A window in use.
    Focus,
    /// No keyboard or mouse input. Starts at the last input.
    Idle,
    /// Something playing.
    Media,
    /// A video playing where it can be seen, and the window it plays in. Version
    /// 0.1.0 saved these without a window, for the window in use only.
    Video,
    Lock,
    /// The computer was asleep.
    Sleep,
    /// Recording was paused by the user.
    Pause,
    Boot,
    Mood,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Kind::Focus => "focus",
            Kind::Idle => "idle",
            Kind::Media => "media",
            Kind::Video => "video",
            Kind::Lock => "lock",
            Kind::Sleep => "sleep",
            Kind::Pause => "pause",
            Kind::Boot => "boot",
            Kind::Mood => "mood",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        use Kind::*;
        [Focus, Idle, Media, Video, Lock, Sleep, Pause, Boot, Mood].into_iter().find(|k| k.as_str() == s)
    }
}

/// The parts only some events have, stored as JSON.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extra {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<u8>,
}

/// Something that happened, with a start and an end. Events are raw facts:
/// "away" or "watching" is worked out later, in `day`.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub id: String,
    pub kind: Kind,
    pub start: i64,
    pub end: i64,
    pub app: Option<String>,
    pub title: Option<String>,
    pub extra: Extra,
}

impl Event {
    pub fn new(kind: Kind, start: i64, end: i64) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            kind,
            start,
            end: end.max(start),
            app: None,
            title: None,
            extra: Extra::default(),
        }
    }
}

/// A mood chosen this soon after another one corrects it.
pub const MOOD_CORRECTION: i64 = 10 * 60_000;

pub struct Store {
    conn: Connection,
    device_id: String,
}

/// Where the data lives: `~/.local/share/upto` on Linux, `Application Support`
/// on macOS, `AppData\\Local` on Windows.
pub fn default_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("UPTO_DATA_DIR") {
        return Ok(dir.into());
    }
    Ok(dirs::data_local_dir().context("no folder for app data")?.join("upto"))
}

/// Creates the data folder so that only this user can open it. On Windows,
/// `AppData` is already private to the user.
pub fn create_dir(dir: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir).with_context(|| format!("creating {}", dir.display()))
}

/// Creates the file if needed, readable only by this user. SQLite gives its
/// extra files the same permissions.
fn create_private_file(path: &Path) -> Result<()> {
    let mut options = fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path).with_context(|| format!("opening {}", path.display()))?;
    #[cfg(unix)]
    fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    Ok(())
}

impl Store {
    pub fn open_default() -> Result<Self> {
        Self::open(&default_dir()?)
    }

    /// Opens the database, creating it so that only this user can read it.
    pub fn open(dir: &Path) -> Result<Self> {
        create_dir(dir)?;
        let path = dir.join("upto.db");
        create_private_file(&path)?;

        let mut conn = Connection::open(&path).with_context(|| format!("opening {}", path.display()))?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        // Deleted entries are overwritten, not just marked as free.
        conn.pragma_update(None, "secure_delete", "ON")?;
        let device_id = migrate(&mut conn)?;
        Ok(Self { conn, device_id })
    }

    pub fn insert(&self, e: &Event) -> Result<()> {
        insert(&self.conn, &self.device_id, e)
    }

    /// Moves the end of events that are still going on. Returns the ids that no
    /// longer exist, because the user deleted them.
    pub fn extend(&mut self, ids: &[String], end: i64) -> Result<Vec<String>> {
        let tx = self.conn.transaction()?;
        let mut gone = Vec::new();
        {
            let mut stmt = tx.prepare_cached("UPDATE events SET end_ms = MAX(start_ms, ?2) WHERE id = ?1")?;
            for id in ids {
                if stmt.execute(params![id, end])? == 0 {
                    gone.push(id.clone());
                }
            }
        }
        tx.commit()?;
        Ok(gone)
    }

    /// Records a computer start once, however often the recorder starts. The
    /// reported time can shift a little when the clock is corrected.
    pub fn record_boot(&self, at: i64) -> Result<()> {
        let known: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM events WHERE kind = 'boot' AND start_ms BETWEEN ?1 AND ?2)",
            params![at - 60_000, at + 60_000],
            |r| r.get(0),
        )?;
        if known { Ok(()) } else { self.insert(&Event::new(Kind::Boot, at, at)) }
    }

    /// Saves how the user feels. Choosing again soon after corrects the earlier
    /// choice instead of adding another.
    pub fn add_mood(&self, score: u8, at: i64) -> Result<String> {
        if !(1..=5).contains(&score) {
            bail!("mood goes from 1 (low) to 5 (great)");
        }
        let mut e = Event::new(Kind::Mood, at, at);
        e.extra.score = Some(score);
        let tx = self.conn.unchecked_transaction()?;
        delete_moods(&tx, at)?;
        insert(&tx, &self.device_id, &e)?;
        tx.commit()?;
        Ok(e.id)
    }

    /// Events that touch the given time range, oldest first.
    pub fn events(&self, from: i64, to: i64) -> Result<Vec<Event>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, kind, start_ms, end_ms, app, title, extra FROM events
             WHERE start_ms < ?2 AND end_ms >= ?1 ORDER BY start_ms, rowid",
        )?;
        let rows = stmt.query_map(params![from, to], read_event)?;
        // A kind written by a newer version is skipped, not an error.
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().flatten().collect())
    }

    pub fn delete_mood(&mut self, id: &str) -> Result<()> {
        let at: Option<i64> = self
            .conn
            .query_row("SELECT start_ms FROM events WHERE id = ?1 AND kind = 'mood'", [id], |r| r.get(0))
            .optional()?;
        // The day doesn't show the choices this one corrected, so they go too.
        if let Some(at) = at {
            delete_moods(&self.conn, at)?;
        }
        self.flush_deleted()
    }

    /// Deletes an app's time in a range, and anything it played meanwhile.
    pub fn delete_app(&mut self, app: &str, from: i64, to: i64) -> Result<()> {
        self.cut(from, to, |e| {
            matches!(e.kind, Kind::Focus | Kind::Media | Kind::Video) && e.app.as_deref() == Some(app)
        })
    }

    /// Deletes one song or video in a range.
    pub fn delete_media(&mut self, app: &str, title: Option<&str>, artist: Option<&str>, from: i64, to: i64) -> Result<()> {
        self.cut(from, to, |e| {
            e.kind == Kind::Media
                && e.app.as_deref() == Some(app)
                && e.title.as_deref() == title
                && e.extra.artist.as_deref() == artist
        })
    }

    /// Removes a time range from matching events, keeping what lies outside it.
    ///
    /// Only a part after the range keeps the original id. If nothing is left
    /// after it, the recorder finds its open event gone and starts a new one.
    /// Otherwise it would stretch the old event back over the deleted time.
    fn cut(&mut self, from: i64, to: i64, matches: impl Fn(&Event) -> bool) -> Result<()> {
        let hits: Vec<Event> = self.events(from, to)?.into_iter().filter(matches).collect();
        let tx = self.conn.transaction()?;
        for e in hits {
            if e.start < from {
                let mut before = e.clone();
                before.id = Uuid::new_v4().to_string();
                before.end = from;
                insert(&tx, &self.device_id, &before)?;
            }
            if e.end > to {
                tx.execute("UPDATE events SET start_ms = ?2 WHERE id = ?1", params![e.id, to])?;
            } else {
                tx.execute("DELETE FROM events WHERE id = ?1", [&e.id])?;
            }
        }
        tx.commit()?;
        self.flush_deleted()
    }

    /// Clears the write-ahead log, which can still hold deleted text. If the
    /// recorder is busy, SQLite does it at the next checkpoint instead.
    fn flush_deleted(&self) -> Result<()> {
        self.conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }

    pub fn settings(&self) -> Result<Settings> {
        let json: Option<String> = self
            .conn
            .query_row("SELECT value FROM meta WHERE key = 'settings'", [], |r| r.get(0))
            .optional()?;
        match json {
            Some(j) => Ok(serde_json::from_str::<Settings>(&j).context("reading settings")?.sanitized()),
            None => Ok(Settings::default()),
        }
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        let json = serde_json::to_string(&settings.clone().sanitized())?;
        self.conn.execute(
            "INSERT INTO meta (key, value) VALUES ('settings', ?1)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [json],
        )?;
        Ok(())
    }
}

/// Deletes the mood chosen at this time and those it corrected.
fn delete_moods(conn: &Connection, at: i64) -> Result<()> {
    conn.execute(
        "DELETE FROM events WHERE kind = 'mood' AND start_ms > ?1 AND start_ms <= ?2",
        [at - MOOD_CORRECTION, at],
    )?;
    Ok(())
}

fn insert(conn: &Connection, device_id: &str, e: &Event) -> Result<()> {
    conn.prepare_cached(
        "INSERT INTO events (id, device_id, kind, start_ms, end_ms, app, title, extra)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?
    .execute(params![
        e.id,
        device_id,
        e.kind.as_str(),
        e.start,
        e.end,
        e.app,
        e.title,
        (e.extra != Extra::default()).then(|| serde_json::to_string(&e.extra)).transpose()?,
    ])?;
    Ok(())
}

fn read_event(r: &Row) -> rusqlite::Result<Option<Event>> {
    let Some(kind) = Kind::parse(&r.get::<_, String>(1)?) else { return Ok(None) };
    let extra: Option<String> = r.get(6)?;
    Ok(Some(Event {
        id: r.get(0)?,
        kind,
        start: r.get(2)?,
        end: r.get(3)?,
        app: r.get(4)?,
        title: r.get(5)?,
        extra: extra.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default(),
    }))
}

/// Creates the tables on first use, and returns this computer's id. The device
/// id and random event ids let another device's log be merged in later.
fn migrate(conn: &mut Connection) -> Result<String> {
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version > 1 {
        bail!("this database was made by a newer version of Upto");
    }
    if version == 0 {
        tx.execute_batch(
            "CREATE TABLE events (
                 id        TEXT PRIMARY KEY NOT NULL,
                 device_id TEXT NOT NULL,
                 kind      TEXT NOT NULL,
                 start_ms  INTEGER NOT NULL, -- UTC
                 end_ms    INTEGER NOT NULL, -- UTC
                 app       TEXT,
                 title     TEXT,
                 extra     TEXT              -- JSON
             ) STRICT;
             CREATE INDEX events_start ON events (start_ms);
             CREATE INDEX events_end ON events (end_ms);
             CREATE TABLE meta (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL) STRICT;",
        )?;
        tx.execute("INSERT INTO meta VALUES ('device_id', ?1)", [Uuid::new_v4().to_string()])?;
        tx.pragma_update(None, "user_version", 1)?;
    }
    // Up to 0.1.1, VS Code installed as a snap was saved under this name.
    tx.execute("UPDATE events SET app = 'VS Code' WHERE app = 'Code code'", [])?;
    tx.execute(
        r#"UPDATE meta SET value = replace(value, '"Code code"', '"VS Code"') WHERE key = 'settings'"#,
        [],
    )?;
    let id = tx.query_row("SELECT value FROM meta WHERE key = 'device_id'", [], |r| r.get(0))?;
    tx.commit()?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(&dir.path().join("data")).unwrap();
        (dir, s)
    }

    fn focus(app: &str, title: &str, start: i64, end: i64) -> Event {
        let mut e = Event::new(Kind::Focus, start, end);
        e.app = Some(app.into());
        e.title = Some(title.into());
        e
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_can_read_the_files() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, s) = store();
        s.insert(&focus("A", "t", 0, 1)).unwrap();
        let data = dir.path().join("data");
        assert_eq!(fs::metadata(&data).unwrap().permissions().mode() & 0o777, 0o700);
        for f in fs::read_dir(&data).unwrap() {
            let f = f.unwrap();
            assert_eq!(f.metadata().unwrap().permissions().mode() & 0o777, 0o600, "{:?}", f.path());
        }
    }

    #[test]
    fn corrects_an_old_app_name() {
        let (dir, s) = store();
        s.insert(&focus("Code code", "main.rs", 0, 5)).unwrap();
        s.save_settings(&Settings { private_apps: vec!["Code code".into()], ..Settings::default() }).unwrap();
        drop(s);
        let s = Store::open(&dir.path().join("data")).unwrap();
        assert_eq!(s.events(0, 10).unwrap()[0].app.as_deref(), Some("VS Code"));
        assert_eq!(s.settings().unwrap().private_apps, ["VS Code"]);
    }

    #[test]
    fn keeps_its_device_id_and_settings() {
        let (dir, s) = store();
        let set = Settings { away_after_min: 0, private_apps: vec![" Telegram ".into(), "".into()], ..Settings::default() };
        s.save_settings(&set).unwrap();
        let id = s.device_id.clone();
        drop(s);
        let s = Store::open(&dir.path().join("data")).unwrap();
        assert_eq!(s.device_id, id);
        let got = s.settings().unwrap();
        assert_eq!((got.away_after_min, got.private_apps), (1, vec!["Telegram".to_string()]));
    }

    #[test]
    fn records_each_boot_once() {
        let (_d, s) = store();
        s.record_boot(1_000_000).unwrap();
        s.record_boot(1_002_000).unwrap();
        s.record_boot(9_000_000).unwrap();
        assert_eq!(s.events(0, 10_000_000).unwrap().len(), 2);
    }

    #[test]
    fn choosing_a_mood_again_corrects_it() {
        let (_dir, mut s) = store();
        let m = 60_000;
        s.add_mood(2, 0).unwrap();
        s.add_mood(5, 30 * m).unwrap();
        s.add_mood(1, 31 * m).unwrap();
        let id = s.add_mood(4, 32 * m).unwrap();
        let moods = |s: &Store| -> Vec<_> {
            s.events(0, 60 * m).unwrap().iter().map(|e| (e.start / m, e.extra.score.unwrap())).collect()
        };
        assert_eq!(moods(&s), [(0, 2), (32, 4)]);
        s.delete_mood(&id).unwrap();
        s.delete_mood(&id).unwrap();
        assert_eq!(moods(&s), [(0, 2)]);
    }

    #[test]
    fn rejects_bad_moods() {
        let (_d, s) = store();
        assert!(s.add_mood(0, 1).is_err());
        assert!(s.add_mood(6, 1).is_err());
        assert!(s.add_mood(5, 1).is_ok());
    }

    #[test]
    fn deleting_cuts_only_the_chosen_range() {
        let (_d, mut s) = store();
        let e = focus("A", "t", 0, 100);
        s.insert(&e).unwrap();
        s.insert(&focus("B", "t", 100, 200)).unwrap();
        s.delete_app("A", 40, 60).unwrap();
        let got = s.events(0, 1000).unwrap();
        let spans: Vec<_> = got.iter().map(|e| (e.app.clone().unwrap(), e.start, e.end)).collect();
        assert_eq!(spans, [("A".into(), 0, 40), ("A".into(), 60, 100), ("B".into(), 100, 200)]);
        // The later part keeps the id, so an open event carries on from there.
        assert_eq!(got[1].id, e.id);
        assert!(s.extend(&[e.id], 150).unwrap().is_empty());
    }

    #[test]
    fn deleting_up_to_now_tells_the_recorder() {
        let (_d, mut s) = store();
        let e = focus("A", "t", 0, 100);
        s.insert(&e).unwrap();
        s.delete_app("A", 50, 100).unwrap();
        assert_eq!(s.extend(std::slice::from_ref(&e.id), 130).unwrap(), [e.id]);
        assert_eq!(s.events(0, 1000).unwrap()[0].end, 50);
    }

    #[test]
    fn deleted_text_is_gone_from_disk() {
        let (dir, mut s) = store();
        s.insert(&focus("A", "findme-secret", 0, 100)).unwrap();
        s.delete_app("A", 0, 100).unwrap();
        for f in fs::read_dir(dir.path().join("data")).unwrap() {
            let bytes = fs::read(f.unwrap().path()).unwrap();
            assert!(!bytes.windows(13).any(|w| w == b"findme-secret"));
        }
    }
}
