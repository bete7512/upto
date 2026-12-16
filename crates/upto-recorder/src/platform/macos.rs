//! macOS gives the app in use and the idle time freely. Window titles need the
//! user to allow Upto under Privacy & Security > Accessibility, and there is no
//! supported way to see what other apps are playing.

use std::ffi::c_void;
use std::ptr;

use anyhow::Result;
use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::{CFString, CFStringRef};
use objc2_app_kit::NSWorkspace;
use upto_core::filter::{self, Privacy, Window};

use super::Snapshot;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementCopyAttributeValue(element: CFTypeRef, attribute: CFStringRef, value: *mut CFTypeRef) -> i32;
    fn AXUIElementSetMessagingTimeout(element: CFTypeRef, seconds: f32) -> i32;
    fn CGEventSourceSecondsSinceLastEventType(state: i32, event_type: u32) -> f64;
    fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
}

const ANY_SESSION_STATE: i32 = 0; // kCGEventSourceStateCombinedSessionState
const ANY_INPUT: u32 = u32::MAX; // kCGAnyInputEventType

pub struct Platform;

impl Platform {
    pub fn new() -> Result<Self> {
        Ok(Self)
    }

    pub fn poll(&mut self) -> Result<Snapshot> {
        // SAFETY: takes two numbers and returns one.
        let idle = unsafe { CGEventSourceSecondsSinceLastEventType(ANY_SESSION_STATE, ANY_INPUT) };
        Ok(Snapshot { window: window(), idle_ms: (idle * 1000.0) as i64, locked: locked(), ..Snapshot::default() })
    }
}

fn window() -> Option<Window> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let name = filter::app_name(&app.localizedName()?.to_string());
    // Finder without a window is the desktop, but its title is empty either way.
    let title = title(app.processIdentifier()).unwrap_or_default();
    // Private browser windows can't be recognised here yet, so no page titles.
    Some(Window { app: name, title, privacy: Privacy::Unknown })
}

fn title(pid: i32) -> Option<String> {
    // SAFETY: functions with "Create" or "Copy" in their name return an object
    // we own, which `CFType` releases.
    unsafe {
        if AXIsProcessTrusted() == 0 {
            return None;
        }
        let app = owned(AXUIElementCreateApplication(pid))?;
        // An app that hangs must not stop the recorder.
        AXUIElementSetMessagingTimeout(app.as_CFTypeRef(), 1.0);
        let window = attribute(&app, "AXFocusedWindow")?;
        attribute(&window, "AXTitle")?.downcast::<CFString>().map(|s| s.to_string())
    }
}

unsafe fn attribute(element: &CFType, name: &str) -> Option<CFType> {
    let name = CFString::new(name);
    let mut value: CFTypeRef = ptr::null::<c_void>();
    unsafe {
        let error = AXUIElementCopyAttributeValue(element.as_CFTypeRef(), name.as_concrete_TypeRef(), &mut value);
        if error == 0 { owned(value) } else { None }
    }
}

unsafe fn owned(value: CFTypeRef) -> Option<CFType> {
    (!value.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(value) })
}

fn locked() -> bool {
    // SAFETY: returns a dictionary we own, or null without a login session. The
    // key is only there while the screen is locked.
    unsafe {
        let session = CGSessionCopyCurrentDictionary();
        if session.is_null() {
            return false;
        }
        let session: CFDictionary<CFString, CFType> = CFDictionary::wrap_under_create_rule(session);
        session
            .find(CFString::from_static_string("CGSSessionScreenIsLocked"))
            .and_then(|v| v.downcast::<CFBoolean>())
            .is_some_and(bool::from)
    }
}
