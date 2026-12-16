//! The icon that shows Upto is recording, with Pause and Quit.

use std::sync::mpsc::Sender;

use upto_core::control::{self, Command};

use crate::Request;

pub const OPEN: &str = "Open Upto";
pub const QUIT: &str = "Stop recording and quit";

pub fn pause_label(paused: bool) -> &'static str {
    if paused { "Resume recording" } else { "Pause recording" }
}

pub fn status_label(paused: bool) -> &'static str {
    if paused { "Upto: paused" } else { "Upto: recording" }
}

fn send(tx: &Sender<Request>, command: Command) {
    let _ = tx.send(Request { command, reply: None });
}

fn open_window() {
    if let Err(e) = control::sibling("upto-app").and_then(|app| control::start_detached(&app, &[], None)) {
        eprintln!("upto: can't open the window: {e:#}");
    }
}

const SIZE: i32 = 32;

/// A ring with a dot while recording, or with two bars while paused. Drawn here
/// so it looks the same whatever icon theme is in use. Red, green, blue, alpha.
fn icon(paused: bool) -> Vec<u8> {
    let color = if paused { [0x9c, 0xa3, 0xaf] } else { [0x2d, 0xd4, 0xbf] };
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (dx, dy) = (x as f32 + 0.5 - SIZE as f32 / 2.0, y as f32 + 0.5 - SIZE as f32 / 2.0);
            let r = dx.hypot(dy);
            let ring = 2.0 - (r - 12.0).abs();
            let mark = if paused {
                (1.8 - (dx.abs() - 3.5).abs()).min(5.5 - dy.abs())
            } else {
                5.5 - r
            };
            let alpha = (ring.max(mark) + 0.5).clamp(0.0, 1.0);
            pixels.extend(color);
            pixels.push((alpha * 255.0) as u8);
        }
    }
    pixels
}

#[cfg(target_os = "linux")]
pub use linux::Tray;

#[cfg(target_os = "linux")]
mod linux {
    use ksni::blocking::{Handle, TrayMethods};
    use ksni::menu::{MenuItem, StandardItem};

    use super::*;

    pub struct Tray(Handle<Item>);

    struct Item {
        paused: bool,
        tx: Sender<Request>,
    }

    impl Tray {
        pub fn new(tx: Sender<Request>) -> anyhow::Result<Self> {
            // When Upto starts at login, the top bar may not be there yet.
            Ok(Self(Item { paused: false, tx }.assume_sni_available(true).spawn()?))
        }

        pub fn set_paused(&self, paused: bool) {
            self.0.update(|t| t.paused = paused);
        }
    }

    impl ksni::Tray for Item {
        /// Nothing shows tray icons right now. Stays ready, so the icon appears
        /// as soon as something does.
        fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
            eprintln!("upto: no place for the tray icon yet. Use \"upto status\" and \"upto stop\".");
            true
        }

        // A left click opens the menu too, instead of doing nothing.
        const MENU_ON_ACTIVATE: bool = true;

        fn id(&self) -> String {
            "upto".into()
        }

        fn title(&self) -> String {
            status_label(self.paused).into()
        }

        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            let mut data = icon(self.paused);
            data.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.rotate_right(1)); // RGBA to ARGB
            vec![ksni::Icon { width: SIZE, height: SIZE, data }]
        }

        fn menu(&self) -> Vec<MenuItem<Self>> {
            let item = |label: &str, run: fn(&mut Self)| -> MenuItem<Self> {
                StandardItem { label: label.into(), activate: Box::new(run), ..Default::default() }.into()
            };
            vec![
                StandardItem { label: status_label(self.paused).into(), enabled: false, ..Default::default() }.into(),
                MenuItem::Separator,
                item(OPEN, |_| open_window()),
                item(pause_label(self.paused), |t| {
                    send(&t.tx, if t.paused { Command::Resume } else { Command::Pause });
                }),
                MenuItem::Separator,
                item(QUIT, |t| send(&t.tx, Command::Stop)),
            ]
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub use desktop::{Tray, run_event_loop};

/// macOS and Windows only show a tray icon from the program's first thread, and
/// that thread must handle window events. So recording runs on another one.
#[cfg(not(target_os = "linux"))]
mod desktop {
    use tao::event::{Event, StartCause};
    use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
    use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

    use super::*;

    pub enum Update {
        Menu(MenuId),
        Paused(bool),
        Exit(i32),
    }

    #[derive(Clone)]
    pub struct Tray(EventLoopProxy<Update>);

    impl Tray {
        pub fn set_paused(&self, paused: bool) {
            let _ = self.0.send_event(Update::Paused(paused));
        }

        pub fn exit(&self, code: i32) {
            let _ = self.0.send_event(Update::Exit(code));
        }
    }

    struct Shown {
        icon: TrayIcon,
        status: MenuItem,
        open: MenuItem,
        pause: MenuItem,
        quit: MenuItem,
        paused: bool,
    }

    impl Shown {
        fn new() -> anyhow::Result<Self> {
            let item = |label, enabled| MenuItem::new(label, enabled, None);
            let (status, open) = (item(status_label(false), false), item(OPEN, true));
            let (pause, quit) = (item(pause_label(false), true), item(QUIT, true));
            let menu = Menu::with_items(&[
                &status,
                &PredefinedMenuItem::separator(),
                &open,
                &pause,
                &PredefinedMenuItem::separator(),
                &quit,
            ])?;
            let icon = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip(status_label(false))
                .with_icon(image(false)?)
                .build()?;
            Ok(Self { icon, status, open, pause, quit, paused: false })
        }

        fn set_paused(&mut self, paused: bool) -> anyhow::Result<()> {
            self.paused = paused;
            self.status.set_text(status_label(paused));
            self.pause.set_text(pause_label(paused));
            self.icon.set_tooltip(Some(status_label(paused)))?;
            self.icon.set_icon(Some(image(paused)?))?;
            Ok(())
        }
    }

    fn image(paused: bool) -> anyhow::Result<Icon> {
        Ok(Icon::from_rgba(icon(paused), SIZE as u32, SIZE as u32)?)
    }

    /// Shows the icon and starts `record` on its own thread. Never returns.
    pub fn run_event_loop(tx: Sender<Request>, record: impl FnOnce(Tray) -> i32 + Send + 'static) -> ! {
        #[allow(unused_mut)]
        let mut events = EventLoopBuilder::<Update>::with_user_event().build();
        #[cfg(target_os = "macos")]
        {
            // No Dock icon, and don't take the focus from the app in use.
            use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
            events.set_activation_policy(ActivationPolicy::Accessory);
            events.set_activate_ignoring_other_apps(false);
        }
        let tray = Tray(events.create_proxy());
        let proxy = events.create_proxy();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            let _ = proxy.send_event(Update::Menu(e.id));
        })));

        let mut shown: Option<Shown> = None;
        let mut record = Some(record);
        events.run(move |event, _, flow| {
            *flow = ControlFlow::Wait;
            match event {
                Event::NewEvents(StartCause::Init) => {
                    match Shown::new() {
                        Ok(s) => shown = Some(s),
                        Err(e) => {
                            // Upto promises to be visible while it records.
                            eprintln!("upto: can't show the tray icon: {e:#}");
                            *flow = ControlFlow::ExitWithCode(1);
                            return;
                        }
                    }
                    if let Some(record) = record.take() {
                        let tray = tray.clone();
                        std::thread::spawn(move || {
                            let code = record(tray.clone());
                            tray.exit(code);
                        });
                    }
                }
                Event::UserEvent(Update::Menu(id)) => {
                    let Some(s) = &shown else { return };
                    if id == *s.open.id() {
                        open_window();
                    } else if id == *s.pause.id() {
                        send(&tx, if s.paused { Command::Resume } else { Command::Pause });
                    } else if id == *s.quit.id() {
                        send(&tx, Command::Stop);
                    }
                }
                Event::UserEvent(Update::Paused(paused)) => {
                    if let Some(Err(e)) = shown.as_mut().map(|s| s.set_paused(paused)) {
                        eprintln!("upto: can't update the tray icon: {e:#}");
                    }
                }
                Event::UserEvent(Update::Exit(code)) => {
                    shown = None;
                    *flow = ControlFlow::ExitWithCode(code);
                }
                _ => {}
            }
        })
    }
}
