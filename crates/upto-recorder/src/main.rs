mod platform;
mod recorder;
mod tray;

use std::fs::{File, TryLockError};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use chrono::{Local, NaiveDate, TimeZone};
use clap::{Parser, Subcommand, ValueEnum};
use interprocess::local_socket::prelude::*;
use upto_core::control::{self, Command, Status};
use upto_core::{autostart, day, now_ms, store, store::Store};

use platform::Platform;
use recorder::Recorder;
use tray::Tray;

/// See what you've really been up to on your computer.
#[derive(Parser)]
#[command(name = "upto", version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Record until stopped
    Run,
    /// Show a day (today, if no date is given)
    Today {
        /// For example 2026-12-31
        #[arg(long)]
        date: Option<NaiveDate>,
    },
    /// Save how you feel, from 1 (low) to 5 (great)
    #[command(alias = "mood")]
    Checkin {
        #[arg(value_parser = clap::value_parser!(u8).range(1..=5))]
        score: u8,
    },
    /// Stop recording for now
    Pause,
    /// Start recording again after a pause
    Resume,
    /// Say whether Upto is recording
    Status,
    /// Stop the recorder
    Stop,
    /// Start recording when you log in: on or off (shows the setting if neither is given)
    Autostart { set: Option<Switch> },
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Switch {
    On,
    Off,
}

/// A command for the recorder, and where to send its new status.
pub struct Request {
    pub command: Command,
    pub reply: Option<Sender<Status>>,
}

fn main() {
    let result = match Cli::parse().command.unwrap_or(Cmd::Today { date: None }) {
        Cmd::Run => run(),
        Cmd::Today { date } => show_day(date.unwrap_or_else(day::today)),
        Cmd::Checkin { score } => check_in(score),
        Cmd::Pause => ask(Command::Pause),
        Cmd::Resume => ask(Command::Resume),
        Cmd::Status => ask(Command::Status),
        Cmd::Stop => ask(Command::Stop),
        Cmd::Autostart { set } => start_at_login(set),
    };
    if let Err(e) = result {
        eprintln!("upto: {e:#}");
        std::process::exit(1);
    }
}

fn ask(command: Command) -> Result<()> {
    let Some(status) = control::send(&store::default_dir()?, command)? else {
        println!("Upto isn't recording. Start it with: upto run");
        return Ok(());
    };
    println!("{}", match (command, status.paused) {
        (Command::Stop, _) => "Stopped.",
        (_, true) => "Paused. Continue with: upto resume",
        (_, false) => "Recording.",
    });
    Ok(())
}

fn start_at_login(set: Option<Switch>) -> Result<()> {
    if let Some(switch) = set {
        autostart::set(switch == Switch::On)?;
    }
    println!("{}", if autostart::is_on()? {
        "Upto starts recording when you log in."
    } else {
        "Upto doesn't start when you log in."
    });
    Ok(())
}

fn check_in(score: u8) -> Result<()> {
    Store::open_default()?.add_mood(score, now_ms())?;
    println!("Saved: {score}/5");
    Ok(())
}

fn run() -> Result<()> {
    let dir = store::default_dir()?;
    store::create_dir(&dir)?;
    let lock = File::create(dir.join("upto.lock"))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => bail!("already recording"),
        Err(TryLockError::Error(e)) => return Err(e).context("locking the data folder"),
    }

    let (tx, rx) = mpsc::channel();
    serve_control(&dir, tx.clone())?;
    let on_signal = tx.clone();
    ctrlc::set_handler(move || {
        let _ = on_signal.send(Request { command: Command::Stop, reply: None });
    })?;

    #[cfg(target_os = "linux")]
    {
        // Upto promises to be visible while it records, so say if it can't be.
        let tray = Tray::new(tx)
            .inspect_err(|e| eprintln!("upto: no tray icon ({e}). Use \"upto status\" and \"upto stop\"."))
            .ok();
        let result = record(&dir, rx, tray.as_ref());
        #[cfg(unix)]
        let _ = std::fs::remove_file(dir.join("upto.sock"));
        result
    }
    #[cfg(not(target_os = "linux"))]
    tray::run_event_loop(tx, move |tray| {
        let _lock = lock;
        match record(&dir, rx, Some(&tray)) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("upto: {e:#}");
                1
            }
        }
    })
}

fn serve_control(dir: &Path, tx: Sender<Request>) -> Result<()> {
    let listener = control::listen(dir)?;
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                // A bad request only affects the program that sent it.
                let _ = control::serve(stream, |command| {
                    let (reply, answer) = mpsc::channel();
                    tx.send(Request { command, reply: Some(reply) }).ok()?;
                    answer.recv().ok()
                });
            });
        }
    });
    Ok(())
}

fn record(dir: &Path, rx: Receiver<Request>, tray: Option<&Tray>) -> Result<()> {
    let mut platform = Platform::new()?;
    let store = Store::open(dir)?;
    if let Ok(seconds) = sysinfo::System::boot_time() {
        store.record_boot(seconds as i64 * 1000)?;
    }
    let mut recorder = Recorder::new(store, now_ms())?;
    println!("Recording to {}. Stop with Ctrl+C or: upto stop", dir.display());

    let mut next = Instant::now();
    loop {
        match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(request) => {
                match request.command {
                    Command::Pause => recorder.set_paused(true, now_ms())?,
                    Command::Resume => recorder.set_paused(false, now_ms())?,
                    Command::Reload => recorder.reload_settings()?,
                    Command::Stop => recorder.close_all(now_ms())?,
                    Command::Status => {}
                }
                // Look right away, so resuming doesn't wait for the next turn.
                next = Instant::now();
                let status = recorder.status();
                if let Some(tray) = tray {
                    tray.set_paused(status.paused);
                }
                if let Some(reply) = request.reply {
                    let _ = reply.send(status);
                }
                if request.command == Command::Stop {
                    // Let the answer reach whoever asked.
                    std::thread::sleep(Duration::from_millis(50));
                    return Ok(());
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                let snapshot = match platform.poll() {
                    Ok(s) => s,
                    Err(e) => {
                        // Usually the user logging out.
                        recorder.close_all(now_ms())?;
                        return Err(e);
                    }
                };
                recorder.step(&snapshot, now_ms())?;
                // Look less often when nobody seems to be there.
                let away = snapshot.locked || snapshot.idle_ms > 60_000 || recorder.status().paused;
                next = Instant::now() + Duration::from_secs(if away { 3 } else { 1 });
            }
            Err(RecvTimeoutError::Disconnected) => bail!("the control thread stopped"),
        }
    }
}

fn show_day(date: NaiveDate) -> Result<()> {
    let d = day::load(&Store::open_default()?, date)?;
    if d.segments.is_empty() && d.moods.is_empty() {
        println!("Nothing recorded on {date}. Start with: upto run");
        return Ok(());
    }
    let mut lines: Vec<(i64, String)> = Vec::new();
    lines.extend(d.boots.iter().map(|&t| (t, "Computer on".to_string())));
    lines.extend(d.moods.iter().map(|m| (m.at, format!("Check-in: {}/5", m.score))));
    let shown = d.entries.iter().filter(|e| e.ms >= 60_000);
    lines.extend(shown.clone().map(|e| {
        let title = e.titles.first().map(|t| format!(", {}", t.name)).unwrap_or_default();
        (e.start, format!("{}{title} ({})", e.app, duration(e.ms)))
    }));
    lines.sort_by_key(|(t, _)| *t);
    for (t, text) in lines {
        println!("{}  {text}", clock(t));
    }
    let short = d.entries.len() - shown.count();
    if short > 0 {
        println!("       and {short} visits under a minute");
    }
    println!("\nApps");
    for a in d.apps.iter().take(8) {
        println!("  {:>8}  {}", duration(a.ms), a.name);
    }
    let t = &d.totals;
    println!(
        "\nActive {} | Watching {} | Away {} | Music and video {}",
        duration(t.active_ms), duration(t.watching_ms), duration(t.away_ms), duration(t.media_ms),
    );
    Ok(())
}

fn clock(ms: i64) -> String {
    Local.timestamp_millis_opt(ms).single().map(|t| t.format("%H:%M").to_string()).unwrap_or_default()
}

fn duration(ms: i64) -> String {
    let m = ms / 60_000;
    match (m / 60, m % 60) {
        (0, 0) => format!("{}s", ms / 1000),
        (0, m) => format!("{m}m"),
        (h, m) => format!("{h}h {m:02}m"),
    }
}
