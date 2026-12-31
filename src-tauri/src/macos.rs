//! Calls into macOS: permissions, the front app, the clipboard, keys and the floating panel.

use crate::tap::{Key, TapDetector};
use block2::RcBlock;
use core_foundation::base::{CFRelease, CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::{CFString, CFStringRef};
use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, ProtocolObject};
use objc2::{class, msg_send};
use objc2_app_kit::{
    NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSPanel, NSPasteboard, NSPasteboardContentsOptions,
    NSPasteboardItem, NSPasteboardTypeString, NSPasteboardWriting, NSWindow, NSWindowCollectionBehavior,
    NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{NSArray, NSData, NSString};
use std::cell::RefCell;
use std::ptr::NonNull;
use std::rc::Rc;

const RIGHT_OPTION_KEY: u16 = 61;
/** Device dependent modifier bits from IOKit. */
const LEFT_OPTION_BIT: usize = 0x20;
const RIGHT_OPTION_BIT: usize = 0x40;
const V_KEY: u16 = 9;
const RIGHT_ARROW_KEY: u16 = 124;
/** Key codes of the digits 1 to 9. */
const DIGIT_KEYS: [u16; 9] = [18, 19, 20, 21, 23, 22, 26, 28, 25];
const ESCAPE_KEY: u16 = 53;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    static kAXTrustedCheckOptionPrompt: CFStringRef;
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> u8;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementCopyAttributeValue(element: CFTypeRef, attribute: CFStringRef, value: *mut CFTypeRef) -> i32;
}

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVMediaTypeAudio: &'static NSString;
}

/** @return true while a password field or secure keyboard entry is active */
pub fn secure_input() -> bool {
    unsafe { IsSecureEventInputEnabled() != 0 }
}

/** @param prompt ask macOS to show its dialog @return whether Accessibility is granted */
pub fn trusted(prompt: bool) -> bool {
    let key = unsafe { CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt) };
    let options = CFDictionary::from_CFType_pairs(&[(key.as_CFType(), CFBoolean::from(prompt).as_CFType())]);
    unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef()) != 0 }
}

/** @return true if the user refused, or may not grant, the microphone */
pub fn mic_denied() -> bool {
    let status: isize =
        unsafe { msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: AVMediaTypeAudio] };
    status == 1 || status == 2
}

/** @param element an accessibility element @param name attribute name @return the owned value */
fn attribute(element: CFTypeRef, name: &str) -> Option<CFTypeRef> {
    let mut value: CFTypeRef = std::ptr::null();
    let name = CFString::new(name);
    let status = unsafe { AXUIElementCopyAttributeValue(element, name.as_concrete_TypeRef(), &mut value) };
    (status == 0 && !value.is_null()).then_some(value)
}

/** @param element an accessibility element @param name attribute name @return the value as a string */
fn string_attribute(element: CFTypeRef, name: &str) -> Option<String> {
    let value = unsafe { CFType::wrap_under_create_rule(attribute(element, name)?) };
    value.downcast::<CFString>().map(|s| s.to_string())
}

/** @param pid a process @param child an element attribute of the app @param name @return name of that element */
fn child_string(pid: i32, child: &str, name: &str) -> Option<String> {
    let app = unsafe { AXUIElementCreateApplication(pid) };
    if app.is_null() {
        return None;
    }
    let element = attribute(app, child);
    unsafe { CFRelease(app) };
    let element = element?;
    let value = string_attribute(element, name);
    unsafe { CFRelease(element) };
    value
}

/** @return the accessibility role of the focused element in the front app */
pub fn focused_role() -> Option<String> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    child_string(app.processIdentifier(), "AXFocusedUIElement", "AXRole")
}

/** @return the name of the app in front and the title of its window, empty when unknown */
pub fn front_app() -> (String, String) {
    let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() else { return Default::default() };
    let name = app.localizedName().map(|s| s.to_string()).unwrap_or_default();
    (name, child_string(app.processIdentifier(), "AXFocusedWindow", "AXTitle").unwrap_or_default())
}

/** Everything on a clipboard: for each item, its types and bytes. */
pub type Saved = Vec<Vec<(Retained<NSString>, Retained<NSData>)>>;

/** @param pb a pasteboard @return a copy of its contents */
pub fn save_clipboard(pb: &NSPasteboard) -> Saved {
    let Some(items) = pb.pasteboardItems() else { return Vec::new() };
    items
        .iter()
        .map(|item| item.types().iter().filter_map(|t| item.dataForType(&t).map(|d| (t, d))).collect())
        .collect()
}

/**
 * Puts text on a pasteboard for this Mac only, so Universal Clipboard does not send it on.
 * @param pb a pasteboard @param text the text @return the change count after writing
 */
pub fn write_clipboard(pb: &NSPasteboard, text: &str) -> isize {
    pb.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
    pb.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
    pb.changeCount()
}

/**
 * Puts the saved contents back, unless something else has written to the pasteboard since.
 * @param pb a pasteboard @param saved earlier contents @param expected change count of our own write
 */
pub fn restore_clipboard(pb: &NSPasteboard, saved: Saved, expected: isize) {
    if pb.changeCount() != expected {
        return;
    }
    pb.clearContents();
    let items: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = saved
        .into_iter()
        .map(|types| {
            let item = NSPasteboardItem::new();
            for (kind, data) in types {
                item.setData_forType(&data, &kind);
            }
            ProtocolObject::from_retained(item)
        })
        .collect();
    if !items.is_empty() {
        pb.writeObjects(&NSArray::from_retained_slice(&items));
    }
}

/** @param code a virtual key @param flags held modifiers */
fn send_key(code: u16, flags: CGEventFlags) -> Result<(), String> {
    let failed = |_| "could not send the keystroke".to_string();
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState).map_err(failed)?;
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.clone(), code, down).map_err(failed)?;
        event.set_flags(flags);
        event.post(CGEventTapLocation::HID);
    }
    Ok(())
}

/** Sends Command+V to the app in front. */
pub fn send_paste() -> Result<(), String> {
    send_key(V_KEY, CGEventFlags::CGEventFlagCommand)
}

/** Sends Command+digit to the app in front. @param n 1 to 9 */
pub fn send_tab(n: u8) -> Result<(), String> {
    let code = DIGIT_KEYS.get(usize::from(n).wrapping_sub(1)).ok_or("no such tab")?;
    send_key(*code, CGEventFlags::CGEventFlagCommand)
}

/** Sends Control+Right, which moves to the next desktop space. */
pub fn send_next_screen() -> Result<(), String> {
    let flags = CGEventFlags::CGEventFlagControl
        | CGEventFlags::CGEventFlagSecondaryFn
        | CGEventFlags::CGEventFlagNumericPad;
    send_key(RIGHT_ARROW_KEY, flags)
}

/** @return the names of installed apps, without the .app suffix */
pub fn installed_apps() -> Vec<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let folders = [
        "/Applications".to_string(),
        "/System/Applications".to_string(),
        "/System/Applications/Utilities".to_string(),
        format!("{home}/Applications"),
    ];
    let found = folders
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.strip_suffix(".app").map(String::from));
    // Finder lives outside those folders.
    found.chain(["Finder".to_string()]).collect()
}

/** @param args arguments for the macOS open command, passed without a shell */
pub fn open(args: &[&str]) -> Result<(), String> {
    let status = std::process::Command::new("/usr/bin/open").args(args).status().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("could not open {}", args.last().unwrap_or(&"")));
    }
    Ok(())
}

/** @param event an input event @return what it means to the tap detector */
fn classify(event: &NSEvent) -> Key {
    if event.r#type() != NSEventType::FlagsChanged || event.keyCode() != RIGHT_OPTION_KEY {
        return Key::Other;
    }
    let flags = event.modifierFlags();
    if flags.0 & RIGHT_OPTION_BIT == 0 {
        return Key::Up;
    }
    let others = NSEventModifierFlags::Shift | NSEventModifierFlags::Control | NSEventModifierFlags::Command;
    Key::Down { alone: !flags.intersects(others) && flags.0 & LEFT_OPTION_BIT == 0 }
}

/**
 * Calls back on each tap of right Option and each press of Esc. Must run on the main thread, once.
 * Other apps' keys are only seen once Accessibility is granted.
 * @param on_tap called for a tap @param on_escape called for Esc, which still reaches the front app
 */
pub fn watch_keys(on_tap: impl Fn() + 'static, on_escape: impl Fn() + 'static) {
    let detector = Rc::new(RefCell::new(TapDetector::default()));
    let on_tap = Rc::new(on_tap);
    let feed = Rc::new(move |event: &NSEvent| {
        if event.r#type() == NSEventType::KeyDown && event.keyCode() == ESCAPE_KEY {
            on_escape();
        }
        if detector.borrow_mut().feed(classify(event)) {
            on_tap();
        }
    });
    let mask = NSEventMask::FlagsChanged
        | NSEventMask::KeyDown
        | NSEventMask::LeftMouseDown
        | NSEventMask::RightMouseDown;
    let global_feed = feed.clone();
    let global = RcBlock::new(move |e: NonNull<NSEvent>| global_feed(unsafe { e.as_ref() }));
    let local = RcBlock::new(move |e: NonNull<NSEvent>| {
        feed(unsafe { e.as_ref() });
        e.as_ptr()
    });
    let monitors: [Option<Retained<AnyObject>>; 2] = [
        NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global),
        unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) },
    ];
    // The monitors live as long as the app.
    std::mem::forget(monitors);
}

/**
 * Turns a window into a floating panel that never activates the app when clicked.
 * @param ns_window pointer to the NSWindow, on the main thread
 */
pub unsafe fn make_floating_panel(ns_window: *mut std::ffi::c_void) {
    unsafe extern "C" {
        fn object_setClass(object: *mut AnyObject, class: *const AnyClass) -> *const AnyClass;
    }
    unsafe {
        object_setClass(ns_window.cast(), class!(NSPanel));
        let panel: &NSPanel = &*ns_window.cast();
        panel.setHidesOnDeactivate(false);
        let window: &NSWindow = panel;
        window.setStyleMask(window.styleMask() | NSWindowStyleMask::NonactivatingPanel);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        window.setLevel(objc2_app_kit::NSStatusWindowLevel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(pb: &NSPasteboard) -> Option<String> {
        pb.stringForType(unsafe { NSPasteboardTypeString }).map(|s| s.to_string())
    }

    #[test]
    fn clipboard_is_restored_unless_someone_else_wrote_to_it() {
        let pb = NSPasteboard::pasteboardWithUniqueName();
        write_clipboard(&pb, "yours");
        let saved = save_clipboard(&pb);
        let ours = write_clipboard(&pb, "dictated");
        restore_clipboard(&pb, saved, ours);
        assert_eq!(read(&pb).as_deref(), Some("yours"));

        let saved = save_clipboard(&pb);
        let ours = write_clipboard(&pb, "dictated");
        write_clipboard(&pb, "copied meanwhile");
        restore_clipboard(&pb, saved, ours);
        assert_eq!(read(&pb).as_deref(), Some("copied meanwhile"));
    }

    #[test]
    fn finds_installed_apps() {
        let apps = installed_apps();
        for name in ["Safari", "Terminal", "Finder"] {
            assert!(apps.iter().any(|a| a == name), "{name}");
        }
    }
}
