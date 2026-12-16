//! What is allowed to reach the database. Everything recorded passes through
//! here first, so private text is dropped before it is ever written.

use serde::{Deserialize, Serialize};

use crate::settings::Settings;

pub const PRIVATE_APP: &str = "Private";
pub const DESKTOP: &str = "Desktop";
pub const ADULT: &str = "adult";

const MAX_TEXT: usize = 300;

/// What Chrome reports instead of a title when an incognito window plays.
const HIDDEN_MEDIA: &str = "A site is playing media";

/// Window classes and media player names that need a nicer name.
const APP_NAMES: &[(&str, &str)] = &[
    ("chrome", "Google Chrome"),
    ("google-chrome", "Google Chrome"),
    ("chromium", "Chromium"),
    ("chromium-browser", "Chromium"),
    ("firefox", "Firefox"),
    ("mozilla firefox", "Firefox"),
    ("navigator", "Firefox"),
    ("brave-browser", "Brave"),
    ("microsoft-edge", "Microsoft Edge"),
    ("vivaldi-stable", "Vivaldi"),
    ("code", "VS Code"),
    ("gnome-terminal-server", "Terminal"),
    ("gnome-terminal", "Terminal"),
    ("org.gnome.nautilus", "Files"),
    ("org.gnome.texteditor", "Text Editor"),
    ("org.gnome.evince", "Document Viewer"),
    ("evince", "Document Viewer"),
    ("telegramdesktop", "Telegram"),
    ("totem", "Videos"),
    ("org.gnome.totem", "Videos"),
    ("vlc media player", "VLC"),
    ("vlc", "VLC"),
    ("mpv", "mpv"),
    ("gnome-control-center", "Settings"),
    ("jetbrains-goland", "GoLand"),
    ("jetbrains-idea", "IntelliJ IDEA"),
    ("jetbrains-webstorm", "WebStorm"),
    ("jetbrains-pycharm", "PyCharm"),
    ("upto-app", "Upto"),
    ("gjs", DESKTOP), // the desktop icons on Ubuntu
    ("msedge", "Microsoft Edge"),
    ("vivaldi", "Vivaldi"),
    ("brave", "Brave"),
    ("opera", "Opera"),
    ("safari", "Safari"),
    ("explorer", "File Explorer"),
    ("windowsterminal", "Terminal"),
    ("visual studio code", "VS Code"),
];

const BROWSERS: &[&str] = &[
    "Google Chrome",
    "Chromium",
    "Firefox",
    "Brave",
    "Microsoft Edge",
    "Vivaldi",
    "Opera",
    "Safari",
];

/// Browsers that name their windows the way `chrome_privacy` expects. Others
/// based on Chrome may differ, so their page titles aren't saved.
const CHROME_LIKE: &[&str] = &["Google Chrome", "Chromium"];

const VIDEO_PLAYERS: &[&str] = &["VLC", "mpv", "Videos", "Celluloid", "SMPlayer"];
const MUSIC_SITES: &[&str] = &["YouTube Music", "Spotify", "SoundCloud", "Deezer", "Tidal"];

/// Words that mark an adult page. Only the category is saved for these.
const ADULT_WORDS: &[&str] = &[
    "porn", "xvideos", "xnxx", "xhamster", "redtube", "youporn", "spankbang", "onlyfans",
    "chaturbate", "stripchat", "brazzers", "hentai", "rule34", "xxx",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Privacy {
    Normal,
    Private,
    /// Couldn't be confirmed. Treated the same as private.
    Unknown,
}

/// What may be saved about a window or a song.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Label {
    pub app: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub category: Option<String>,
}

pub fn app_name(raw: &str) -> String {
    let raw = raw.trim();
    let raw = raw.strip_suffix(".exe").unwrap_or(raw);
    // Some snaps say their name twice: "code_code".
    let raw = raw.split_once('_').filter(|(a, b)| a == b).map_or(raw, |(a, _)| a);
    let key = raw.to_lowercase();
    if let Some((_, name)) = APP_NAMES.iter().find(|(k, _)| *k == key) {
        return (*name).to_string();
    }
    // "org.gnome.Calculator" -> "Calculator", "some-app" -> "Some app"
    let is_reverse_domain = raw.matches('.').count() >= 2 && !raw.contains(' ');
    let short = if is_reverse_domain { raw.rsplit('.').next().unwrap_or(raw) } else { raw };
    let spaced = short.replace(['-', '_'], " ");
    let mut chars = spaced.trim().chars();
    match chars.next() {
        Some(first) => limit(&(first.to_uppercase().collect::<String>() + chars.as_str())),
        None => "Unknown app".to_string(),
    }
}

pub fn is_browser(app: &str) -> bool {
    BROWSERS.contains(&app)
}

pub fn is_chrome_like(app: &str) -> bool {
    CHROME_LIKE.contains(&app)
}

/// Decides whether a Chrome window is private from the names Chrome gives its
/// windows for accessibility tools. The normal window title doesn't say.
///
/// A normal window is named `Page - Audio playing - Google Chrome - Profile`
/// and an incognito one `Page - Google Chrome (Incognito)`, so what matters is
/// what follows the product name.
pub fn chrome_privacy(title: &str, frames: &[String]) -> Privacy {
    let known = CHROME_LIKE.iter().find_map(|p| {
        title.strip_suffix(p).map(|page| (page.strip_suffix(" - ").unwrap_or(page), Some(*p)))
    });
    let (page, product) = known.unwrap_or((title, None));
    let mut found = Privacy::Unknown;
    for frame in frames {
        let Some(rest) = frame.strip_prefix(page) else { continue };
        let private = match product {
            Some(p) => match rest.rfind(p) {
                Some(at) => rest[at + p.len()..].starts_with(" ("),
                None => continue,
            },
            None => rest.contains(" (") && rest.ends_with(')'),
        };
        if private {
            return Privacy::Private;
        }
        found = Privacy::Normal;
    }
    found
}

/// Firefox adds "Private Browsing" to the title, in the user's language. So
/// only the exact ending of a normal window counts as normal.
pub fn firefox_privacy(title: &str) -> Privacy {
    if title.ends_with("Mozilla Firefox") { Privacy::Normal } else { Privacy::Unknown }
}

/// A window exactly as the system reports it. Never saved in this form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub app: String,
    pub title: String,
    /// Only matters for browsers.
    pub privacy: Privacy,
}

/// Something playing, exactly as the system reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playing {
    pub app: String,
    pub title: String,
    pub artist: String,
}

pub fn window(w: &Window, settings: &Settings) -> Label {
    if settings.is_private(&w.app) {
        return Label { app: PRIVATE_APP.into(), ..Label::default() };
    }
    let mut label = Label { app: w.app.clone(), ..Label::default() };
    if is_browser(&w.app) {
        if !settings.browser_titles || w.privacy != Privacy::Normal {
            return label;
        }
        if is_adult(&w.title) {
            label.category = Some(ADULT.into());
            return label;
        }
    }
    label.title = clean_title(&w.app, &w.title);
    label
}

/// Chrome and Firefox already hide what plays in a private window.
pub fn media(p: &Playing, settings: &Settings) -> Label {
    if settings.is_private(&p.app) {
        return Label { app: PRIVATE_APP.into(), ..Label::default() };
    }
    let mut label = Label { app: p.app.clone(), ..Label::default() };
    if is_adult(&p.title) || is_adult(&p.artist) {
        label.category = Some(ADULT.into());
    } else if (!is_browser(&p.app) || settings.browser_titles) && p.title != HIDDEN_MEDIA {
        let text = |t: &str| Some(limit(t.trim())).filter(|t| !t.is_empty());
        label.title = text(&p.title);
        label.artist = text(&p.artist);
    }
    label
}

fn is_adult(text: &str) -> bool {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| ADULT_WORDS.iter().any(|a| word == *a || (a.len() > 3 && word.contains(a))))
}

/// Removes the parts of a title that change while nothing else does: unread
/// counts, spinners and unsaved markers. Otherwise each change would look like
/// a new window.
fn clean_title(app: &str, title: &str) -> Option<String> {
    let mut t = strip_app_suffix(title.trim());
    loop {
        let before = t;
        if let Some((count, rest)) = t.strip_prefix('(').and_then(|r| r.split_once(')'))
            && !count.is_empty()
            && count.chars().all(|c| c.is_ascii_digit() || c == '+')
        {
            t = rest.trim_start();
        }
        t = t.trim_start_matches(|c: char| c.is_whitespace() || is_marker(c));
        if t == before {
            break;
        }
    }
    let t = limit(t.trim());
    let just_the_app = ["Google Chrome", "Chromium", "Mozilla Firefox", app].contains(&t.as_str());
    (!t.is_empty() && !just_the_app).then_some(t)
}

fn strip_app_suffix(title: &str) -> &str {
    [" - Google Chrome", " - Chromium", " — Mozilla Firefox", " - Visual Studio Code"]
        .iter()
        .find_map(|s| title.strip_suffix(s))
        .unwrap_or(title)
}

fn is_marker(c: char) -> bool {
    matches!(c, '●' | '•' | '·' | '*' | '◐' | '◓' | '◑' | '◒')
        || ('\u{2800}'..='\u{28FF}').contains(&c) // braille spinners
        || ('\u{2720}'..='\u{274B}').contains(&c) // star spinners
}

fn limit(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(MAX_TEXT).collect()
}

/// Whether this is a video in the window being looked at, as opposed to music
/// in the background. It needs the unfiltered titles, so the recorder asks while
/// it still has them, and saves only the answer.
pub fn is_watching(w: &Window, p: &Playing) -> bool {
    if w.app != p.app {
        return false;
    }
    if VIDEO_PLAYERS.contains(&w.app.as_str()) {
        return true;
    }
    if !is_browser(&w.app) {
        return false;
    }
    if p.title == HIDDEN_MEDIA {
        return w.privacy == Privacy::Private;
    }
    let page = strip_app_suffix(&w.title);
    !p.title.trim().is_empty()
        && page.to_lowercase().contains(&p.title.trim().to_lowercase())
        && !MUSIC_SITES.iter().any(|s| page.ends_with(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn names_apps() {
        assert_eq!(app_name("Google-chrome"), "Google Chrome");
        assert_eq!(app_name("Chrome"), "Google Chrome");
        assert_eq!(app_name("org.gnome.Calculator"), "Calculator");
        assert_eq!(app_name("some-app"), "Some app");
        assert_eq!(app_name("code_code"), "VS Code");
        assert_eq!(app_name("firefox_firefox"), "Firefox");
        assert_eq!(app_name(""), "Unknown app");
    }

    #[test]
    fn recognises_incognito() {
        let t = "Secret Page - Google Chrome";
        let check = |f: &[&str]| chrome_privacy(t, &frames(f));
        assert_eq!(check(&["Secret Page - Google Chrome"]), Privacy::Normal);
        assert_eq!(check(&["Secret Page - Google Chrome (Incognito)"]), Privacy::Private);
        assert_eq!(
            check(&["Secret Page - Audio playing - High memory usage - 845 MB - Google Chrome - Sam"]),
            Privacy::Normal
        );
        assert_eq!(
            check(&["Secret Page - Audio playing - Google Chrome (Incognito)"]),
            Privacy::Private
        );
        // The same page open in both kinds of window can't be told apart.
        assert_eq!(
            check(&["Secret Page - Google Chrome", "Secret Page - Google Chrome (Incognito)"]),
            Privacy::Private
        );
        assert_eq!(check(&["Other page - Google Chrome"]), Privacy::Unknown);
        assert_eq!(check(&[]), Privacy::Unknown);
        // Brackets in the page title itself mean nothing.
        assert_eq!(
            chrome_privacy("Foo (Incognito) - Google Chrome", &frames(&["Foo (Incognito) - Google Chrome"])),
            Privacy::Normal
        );
    }

    fn win(app: &str, title: &str, privacy: Privacy) -> Window {
        Window { app: app.into(), title: title.into(), privacy }
    }

    fn song(app: &str, title: &str, artist: &str) -> Playing {
        Playing { app: app.into(), title: title.into(), artist: artist.into() }
    }

    #[test]
    fn private_windows_lose_their_title() {
        let s = Settings::default();
        let t = "Secret Page - Google Chrome";
        let title = |p| window(&win("Google Chrome", t, p), &s).title;
        assert_eq!(title(Privacy::Normal).as_deref(), Some("Secret Page"));
        assert_eq!(title(Privacy::Private), None);
        assert_eq!(title(Privacy::Unknown), None);

        assert_eq!(firefox_privacy("Page — Mozilla Firefox"), Privacy::Normal);
        assert_eq!(firefox_privacy("Page — Mozilla Firefox Private Browsing"), Privacy::Unknown);
        assert_eq!(firefox_privacy("Seite — Mozilla Firefox Privater Modus"), Privacy::Unknown);

        let off = Settings { browser_titles: false, ..Settings::default() };
        assert_eq!(window(&win("Google Chrome", t, Privacy::Normal), &off).title, None);
        assert_eq!(media(&song("Google Chrome", "Song", "Singer"), &off), Label { app: "Google Chrome".into(), ..Label::default() });
        assert_eq!(media(&song("Google Chrome", HIDDEN_MEDIA, ""), &s).title, None);
    }

    #[test]
    fn private_apps_lose_their_name() {
        let s = Settings { private_apps: vec!["telegram".into()], ..Settings::default() };
        let private = Label { app: "Private".into(), ..Label::default() };
        assert_eq!(window(&win("Telegram", "Someone", Privacy::Normal), &s), private);
        assert_eq!(media(&song("Telegram", "Voice note", "Someone"), &s), private);
    }

    #[test]
    fn adult_pages_keep_only_the_category() {
        let s = Settings::default();
        let l = window(&win("Google Chrome", "Anything - Pornhub.com - Google Chrome", Privacy::Normal), &s);
        assert_eq!((l.title, l.category.as_deref()), (None, Some("adult")));
        let l = media(&song("Google Chrome", "XXX clip", "Someone"), &s);
        assert_eq!((l.title, l.artist, l.category.as_deref()), (None, None, Some("adult")));
        // Not matched inside ordinary words.
        let l = window(&win("Google Chrome", "Foxxxy Cleopatra - Google Chrome", Privacy::Normal), &s);
        assert!(l.title.is_some());
    }

    #[test]
    fn cleans_changing_titles() {
        let c = |t| clean_title("Google Chrome", t);
        assert_eq!(c("(3) WhatsApp - Google Chrome").as_deref(), Some("WhatsApp"));
        assert_eq!(c("(2) (2) Inbox").as_deref(), Some("Inbox"));
        assert_eq!(c("(Live) Concert").as_deref(), Some("(Live) Concert"));
        assert_eq!(clean_title("Terminal", "⠂ build").as_deref(), Some("build"));
        assert_eq!(clean_title("Terminal", "✳ build").as_deref(), Some("build"));
        assert_eq!(clean_title("VS Code", "● main.rs - upto - Visual Studio Code").as_deref(), Some("main.rs - upto"));
        assert_eq!(c("Google Chrome"), None);
        assert_eq!(c("a\u{7}b").as_deref(), Some("ab"));
    }

    #[test]
    fn tells_video_from_background_music() {
        let w = |wa, wt, ma, mt| is_watching(&win(wa, wt, Privacy::Normal), &song(ma, mt, ""));
        assert!(w("Google Chrome", "(2) Rust talk - YouTube - Google Chrome", "Google Chrome", "Rust talk"));
        assert!(!w("Google Chrome", "Docs - Google Chrome", "Google Chrome", "Rust talk"));
        assert!(!w("Google Chrome", "Song | YouTube Music - Google Chrome", "Google Chrome", "Song"));
        assert!(!w("VS Code", "Song", "Google Chrome", "Song"));
        assert!(!w("Google Chrome", "Docs - Google Chrome", "Google Chrome", ""));
        assert!(w("VLC", "film.mkv", "VLC", "something else"));
        assert!(!w("Spotify", "Song", "Spotify", "Song"));
        // Incognito hides the title, so playing there at all counts.
        assert!(is_watching(&win("Google Chrome", "X - Google Chrome", Privacy::Private), &song("Google Chrome", HIDDEN_MEDIA, "")));
        assert!(!w("Google Chrome", "X - Google Chrome", "Google Chrome", HIDDEN_MEDIA));
    }
}
