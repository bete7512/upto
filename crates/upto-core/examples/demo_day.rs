//! Fills a new data folder with a made-up day, for trying the window and for
//! screenshots. It won't touch a folder that already exists:
//!
//!   UPTO_DATA_DIR=/tmp/upto-demo cargo run -p upto-core --example demo_day

use anyhow::{Context, Result, bail};
use upto_core::day;
use upto_core::store::{Event, Kind, Store};

const MINUTE: i64 = 60_000;

fn main() -> Result<()> {
    let dir = std::env::var_os("UPTO_DATA_DIR").context("set UPTO_DATA_DIR to a new folder")?;
    let dir = std::path::Path::new(&dir);
    if dir.exists() {
        bail!("{} already exists", dir.display());
    }
    let store = Store::open(dir)?;
    let (midnight, _) = day::bounds(day::today())?;
    let at = |h: i64, m: i64| midnight + (h * 60 + m) * MINUTE;

    let add = |kind, start, end, app: &str, title: &str, artist: &str| {
        let text = |t: &str| Some(t.to_string()).filter(|t| !t.is_empty());
        let mut e = Event::new(kind, start, end);
        (e.app, e.title, e.extra.artist) = (text(app), text(title), text(artist));
        store.insert(&e)
    };

    store.record_boot(at(8, 52))?;
    let windows = [
        (8, 54, 9, 16, "Google Chrome", "Morning news roundup - YouTube"),
        (9, 16, 9, 24, "Telegram", "Family"),
        (9, 24, 10, 30, "VS Code", "timeline.rs - garden-planner"),
        (10, 30, 10, 42, "Google Chrome", "rust - How to merge overlapping intervals"),
        (10, 42, 12, 10, "VS Code", "timeline.rs - garden-planner"),
        (12, 10, 12, 11, "Files", "Downloads"),
        (12, 11, 12, 30, "Terminal", "cargo test"),
        (13, 20, 13, 31, "Google Chrome", "Inbox"),
        (13, 31, 13, 46, "Google Chrome", "rust - How to merge overlapping intervals"),
        (13, 46, 13, 52, "Google Chrome", "Drip irrigation basics"),
        (13, 52, 15, 35, "VS Code", "sync.rs - garden-planner"),
        (15, 35, 15, 50, "Telegram", "Book club"),
        (15, 50, 16, 30, "Document Viewer", "irrigation-manual.pdf"),
        (16, 30, 17, 40, "VS Code", "sync.rs - garden-planner"),
        (19, 30, 21, 5, "Google Chrome", "Deep sea documentary - YouTube"),
    ];
    for (h1, m1, h2, m2, app, title) in windows {
        add(Kind::Focus, at(h1, m1), at(h2, m2), app, title, "")?;
    }
    add(Kind::Idle, at(11, 20), at(11, 34), "", "", "")?;
    add(Kind::Lock, at(12, 30), at(13, 20), "", "", "")?;
    add(Kind::Idle, at(14, 40), at(14, 49), "", "", "")?;
    add(Kind::Sleep, at(17, 40), at(19, 30), "", "", "")?;
    add(Kind::Idle, at(19, 33), at(20, 25), "", "", "")?;
    add(Kind::Video, at(19, 31), at(21, 4), "Google Chrome", "Deep sea documentary - YouTube", "")?;

    add(Kind::Media, at(8, 55), at(9, 15), "Google Chrome", "Morning news roundup", "Example News")?;
    add(Kind::Media, at(9, 30), at(10, 28), "Spotify", "Rainy Window", "The Sample Band")?;
    add(Kind::Media, at(10, 45), at(11, 18), "Spotify", "Slow Tide", "Demo Quartet")?;
    add(Kind::Media, at(19, 31), at(21, 4), "Google Chrome", "Deep sea documentary", "Example Channel")?;

    store.add_mood(4, at(9, 25))?;
    store.add_mood(3, at(17, 38))?;
    println!("Made-up day saved to {}", dir.display());
    Ok(())
}
