use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use upto_core::filter::{self, Playing, Privacy, Window};
use x11rb::connection::Connection as _;
use x11rb::protocol::screensaver::ConnectionExt as _;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;
use zbus::blocking::{Connection, MessageIterator, Proxy, connection, fdo::DBusProxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

use super::Snapshot;

const MPRIS: &str = "org.mpris.MediaPlayer2";
const MPRIS_PATH: &str = "/org/mpris/MediaPlayer2";
/// Players announce changes. This is only a safety net.
const RESCAN_PLAYERS: Duration = Duration::from_secs(60);
/// How often to look again for a browser window that couldn't be identified.
const PRIVACY_TRIES: u32 = 5;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        _NET_ACTIVE_WINDOW,
        _NET_WM_NAME,
        _NET_WM_PID,
        UTF8_STRING,
    }
}

pub struct Platform {
    x: RustConnection,
    root: u32,
    atoms: Atoms,
    session: Connection,
    system: Option<Connection>,
    /// The bus for accessibility tools, where Chrome says what is incognito.
    a11y: Option<Connection>,
    players_changed: Arc<AtomicBool>,
    players_read: Option<Instant>,
    playing: Vec<Playing>,
    privacy: Option<PrivacyCheck>,
}

struct PrivacyCheck {
    window: u32,
    title: String,
    tries: u32,
    result: Privacy,
}

impl Platform {
    pub fn new() -> Result<Self> {
        if std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland") {
            bail!("Upto can't see windows on Wayland yet. On the login screen, choose \"Ubuntu on Xorg\".");
        }
        let (x, screen) = x11rb::connect(None).context("connecting to the X11 display")?;
        let root = x.setup().roots[screen].root;
        let atoms = Atoms::new(&x)?.reply()?;
        x.screensaver_query_version(1, 1)?.reply().context("this display can't report idle time")?;

        // An app that hangs must not stop the recorder.
        let connect = |b: zbus::Result<connection::Builder>| b?.method_timeout(Duration::from_secs(1)).build();
        let session = connect(connection::Builder::session()).context("connecting to D-Bus")?;
        let players_changed = Arc::new(AtomicBool::new(true));
        watch_players(players_changed.clone())?;
        Ok(Self {
            x,
            root,
            atoms,
            session,
            system: connect(connection::Builder::system()).ok(),
            a11y: None,
            players_changed,
            players_read: None,
            playing: Vec::new(),
            privacy: None,
        })
    }

    pub fn poll(&mut self) -> Result<Snapshot> {
        let idle: x11rb::protocol::screensaver::QueryInfoReply = self.x.screensaver_query_info(self.root)?.reply().context("the display closed")?;
        Ok(Snapshot {
            window: self.window()?,
            idle_ms: i64::from(idle.ms_since_user_input),
            playing: self.playing(),
            locked: self.locked(),
        })
    }

    fn window(&mut self) -> Result<Option<Window>> {
        let active: x11rb::cookie::Cookie<'_, RustConnection, x11rb::protocol::xproto::GetPropertyReply> = self.x.get_property(false, self.root, self.atoms._NET_ACTIVE_WINDOW, AtomEnum::ANY, 0, 1)?;
        let id = active.reply()?.value32().and_then(|mut v| v.next()).unwrap_or(0);
        // The window can close between these calls, which simply gives no text.
        let Some(class) = self.text(id, AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into())? else {
            return Ok(None);
        };
        let title = match self.text(id, self.atoms._NET_WM_NAME, self.atoms.UTF8_STRING)? {
            Some(t) => t,
            None => self.text(id, AtomEnum::WM_NAME.into(), AtomEnum::ANY.into())?.unwrap_or_default(),
        };
        // Two names separated by zero bytes: the instance, then the class.
        let class = class.split('\0').rfind(|s| !s.is_empty()).unwrap_or("").to_string();
        let app = filter::app_name(&class);
        if app == filter::DESKTOP {
            return Ok(None);
        }
        let privacy = match app.as_str() {
            "Firefox" => filter::firefox_privacy(&title),
            a if filter::is_chrome_like(a) => self.chrome_privacy(id, &title)?,
            _ => Privacy::Unknown,
        };
        Ok(Some(Window { app, title, privacy }))
    }

    fn text(&self, window: u32, property: Atom, kind: Atom) -> Result<Option<String>> {
        if window == 0 {
            return Ok(None);
        }
        let cookie = self.x.get_property(false, window, property, kind, 0, 1024)?;
        match cookie.reply() {
            Ok(r) if r.value.is_empty() => Ok(None),
            Ok(r) => Ok(Some(String::from_utf8_lossy(&r.value).into_owned())),
            Err(x11rb::errors::ReplyError::X11Error(_)) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Asks once per window and title. The two names may not change at the same
    /// moment, so an unclear answer is checked again a few times.
    fn chrome_privacy(&mut self, window: u32, title: &str) -> Result<Privacy> {
        let tries = match &self.privacy {
            Some(c) if c.window == window && c.title == title => {
                if c.result != Privacy::Unknown || c.tries >= PRIVACY_TRIES {
                    return Ok(c.result);
                }
                c.tries
            }
            _ => 0,
        };
        let pid = self.x.get_property(false, window, self.atoms._NET_WM_PID, AtomEnum::CARDINAL, 0, 1)?;
        let pid = pid.reply().ok().and_then(|r| r.value32()?.next()).unwrap_or(0);
        let result = match self.accessible_names(pid) {
            Ok(names) => filter::chrome_privacy(title, &names),
            Err(_) => {
                self.a11y = None;
                Privacy::Unknown
            }
        };
        self.privacy = Some(PrivacyCheck { window, title: title.to_string(), tries: tries + 1, result });
        Ok(result)
    }

    /// The names an app gives its windows for accessibility tools.
    fn accessible_names(&mut self, pid: u32) -> Result<Vec<String>> {
        const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
        if self.a11y.is_none() {
            let bus = Proxy::new(&self.session, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus")?;
            let address: String = bus.call("GetAddress", &())?;
            let builder = connection::Builder::address(address.as_str())?;
            self.a11y = Some(builder.method_timeout(Duration::from_secs(1)).build()?);
        }
        let bus = self.a11y.as_ref().context("no accessibility bus")?;
        let children = |name: &str, path: &str| -> zbus::Result<Vec<(String, OwnedObjectPath)>> {
            Proxy::new(bus, name.to_string(), path.to_string(), ACCESSIBLE)?.call("GetChildren", &())
        };
        let dbus = DBusProxy::new(bus)?;
        let mut names = Vec::new();
        for (app, path) in children("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")? {
            if app.is_empty() || dbus.get_connection_unix_process_id(app.as_str().try_into()?).ok() != Some(pid) {
                continue;
            }
            for (owner, window) in children(&app, &path)? {
                // Chrome also lists empty placeholders, which have no name.
                names.extend(get::<String>(bus, &owner, &window, ACCESSIBLE, "Name").ok());
            }
        }
        Ok(names)
    }

    fn playing(&mut self) -> Vec<Playing> {
        let stale = self.players_read.is_none_or(|t| t.elapsed() > RESCAN_PLAYERS);
        if self.players_changed.swap(false, Ordering::Relaxed) || stale {
            self.players_read = Some(Instant::now());
            self.playing = self.read_players().unwrap_or_default();
        }
        self.playing.clone()
    }

    fn read_players(&self) -> Result<Vec<Playing>> {
        let mut playing = Vec::new();
        for name in DBusProxy::new(&self.session)?.list_names()? {
            // "playerctld" only repeats what other players say.
            if name.starts_with(MPRIS) && !name.ends_with(".playerctld") {
                // A player can quit at any moment.
                playing.extend(self.read_player(&name).ok().flatten());
            }
        }
        Ok(playing)
    }

    fn read_player(&self, name: &str) -> Result<Option<Playing>> {
        let player = format!("{MPRIS}.Player");
        let status: String = get(&self.session, name, MPRIS_PATH, &player, "PlaybackStatus")?;
        if status != "Playing" {
            return Ok(None);
        }
        let identity: String = get(&self.session, name, MPRIS_PATH, MPRIS, "Identity")?;
        let mut data: HashMap<String, OwnedValue> = get(&self.session, name, MPRIS_PATH, &player, "Metadata")?;
        let title = data.remove("xesam:title").and_then(|v| String::try_from(v).ok());
        let artists = data.remove("xesam:artist").and_then(|v| Vec::<String>::try_from(v).ok());
        Ok(Some(Playing {
            app: filter::app_name(&identity),
            title: title.unwrap_or_default(),
            artist: artists.unwrap_or_default().join(", "),
        }))
    }

    fn locked(&self) -> bool {
        let Some(system) = &self.system else { return false };
        let session = "org.freedesktop.login1.Session";
        get(system, "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", session, "LockedHint").unwrap_or(false)
    }
}

/// Reads one property directly, without the cache a proxy would set up.
fn get<T>(bus: &Connection, name: &str, path: &str, interface: &str, property: &str) -> Result<T>
where
    T: TryFrom<OwnedValue>,
    T::Error: std::error::Error + Send + Sync + 'static,
{
    let reply = bus.call_method(
        Some(name),
        path,
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &(interface, property),
    )?;
    Ok(T::try_from(reply.body().deserialize::<OwnedValue>()?)?)
}

/// Sets the flag when a media player starts, stops or changes.
fn watch_players(changed: Arc<AtomicBool>) -> Result<()> {
    let bus = Connection::session()?;
    let dbus = DBusProxy::new(&bus)?;
    for rule in [
        format!("type='signal',path='{MPRIS_PATH}',interface='org.freedesktop.DBus.Properties'"),
        format!("type='signal',member='NameOwnerChanged',arg0namespace='{MPRIS}'"),
    ] {
        dbus.add_match_rule(rule.as_str().try_into()?)?;
    }
    std::thread::spawn(move || {
        for message in MessageIterator::from(&bus) {
            if message.is_err() {
                break;
            }
            changed.store(true, Ordering::Relaxed);
        }
    });
    Ok(())
}
