// Without this, Windows opens a console next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use anyhow::{Context, anyhow};
use chrono::NaiveDate;
use tauri::State;
use upto_core::autostart;
use upto_core::control::{self, Command, Status};
use upto_core::day::{self, Day};
use upto_core::settings::Settings;
use upto_core::store::{self, Store};
use upto_core::now_ms;

struct App {
    dir: PathBuf,
    store: Mutex<Store>,
}

impl App {
    fn store(&self) -> MutexGuard<'_, Store> {
        // A panic in another command leaves the database itself fine.
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Errors reach the page as plain text.
type Reply<T> = Result<T, String>;

fn text(e: anyhow::Error) -> String {
    format!("{e:#}")
}

#[tauri::command(async)]
fn get_day(app: State<App>, date: Option<NaiveDate>) -> Reply<Day> {
    day::load(&app.store(), date.unwrap_or_else(day::today)).map_err(text)
}

/// `None` when the recorder isn't running.
#[tauri::command(async)]
fn get_status(app: State<App>) -> Reply<Option<Status>> {
    control::send(&app.dir, Command::Status).map_err(text)
}

#[tauri::command(async)]
fn set_paused(app: State<App>, paused: bool) -> Reply<Option<Status>> {
    control::send(&app.dir, if paused { Command::Pause } else { Command::Resume }).map_err(text)
}

#[tauri::command(async)]
fn start_recorder(app: State<App>) -> Reply<Status> {
    start(&app.dir).map_err(text)
}

/// Starts the recorder, which keeps going after this program closes.
fn start(dir: &Path) -> anyhow::Result<Status> {
    if let Some(status) = control::send(dir, Command::Status)? {
        return Ok(status);
    }
    let log = dir.join("recorder.log");
    control::start_detached(&control::sibling("upto")?, &["run"], Some(&log))?;
    for _ in 0..30 {
        std::thread::sleep(Duration::from_millis(100));
        if let Ok(Some(status)) = control::send(dir, Command::Status) {
            return Ok(status);
        }
    }
    let reason = std::fs::read_to_string(&log).context("the recorder didn't start")?;
    let reason = reason.lines().last().unwrap_or("the recorder didn't start");
    Err(anyhow!("{}", reason.trim_start_matches("upto: ")))
}

#[tauri::command(async)]
fn add_mood(app: State<App>, score: u8) -> Reply<()> {
    app.store().add_mood(score, now_ms()).map(drop).map_err(text)
}

#[tauri::command(async)]
fn delete_mood(app: State<App>, id: String) -> Reply<()> {
    app.store().delete_mood(&id).map_err(text)
}

#[tauri::command(async)]
fn delete_app(app: State<App>, name: String, from: i64, to: i64) -> Reply<()> {
    app.store().delete_app(&name, from, to).map_err(text)
}

#[tauri::command(async)]
fn delete_media(
    app: State<App>,
    name: String,
    title: Option<String>,
    artist: Option<String>,
    from: i64,
    to: i64,
) -> Reply<()> {
    app.store().delete_media(&name, title.as_deref(), artist.as_deref(), from, to).map_err(text)
}

#[tauri::command(async)]
fn get_settings(app: State<App>) -> Reply<Settings> {
    app.store().settings().map_err(text)
}

#[tauri::command(async)]
fn save_settings(app: State<App>, settings: Settings) -> Reply<Settings> {
    let saved = {
        let store = app.store();
        store.save_settings(&settings).and_then(|()| store.settings()).map_err(text)?
    };
    control::send(&app.dir, Command::Reload).map_err(text)?;
    Ok(saved)
}

#[tauri::command(async)]
fn get_autostart() -> Reply<bool> {
    autostart::is_on().map_err(text)
}

#[tauri::command(async)]
fn set_autostart(on: bool) -> Reply<()> {
    autostart::set(on).map_err(text)
}

fn main() -> anyhow::Result<()> {
    let dir = store::default_dir()?;
    let store = Mutex::new(Store::open(&dir)?);
    if std::env::args().nth(1).as_deref() == Some(autostart::RECORD) {
        return start(&dir).map(drop);
    }
    tauri::Builder::default()
        .manage(App { dir, store })
        .invoke_handler(tauri::generate_handler![
            get_day,
            get_status,
            set_paused,
            start_recorder,
            add_mood,
            delete_mood,
            delete_app,
            delete_media,
            get_settings,
            save_settings,
            get_autostart,
            set_autostart,
        ])
        .run(tauri::generate_context!())?;
    Ok(())
}
