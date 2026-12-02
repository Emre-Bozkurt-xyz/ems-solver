//! A minimal screen snipper: a transparent, borderless window over the monitor under the
//! cursor, where the user drags a thin outline. Nothing is dimmed. The monitor is captured
//! just before the window appears, and the selection is cut from that capture.

// Linux has no snipper; most of this module is unused there.
#![cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]

use std::sync::Mutex;

use serde::Deserialize;
use tauri::AppHandle;

use crate::api::Part;
use crate::platform::{Capability, Status};

pub const WINDOW: &str = "snip";
pub const CAPABILITY: &str = "Screen snipping";

/// What the user dragged, in the overlay page's CSS pixels.
#[derive(Debug, Deserialize)]
pub struct Selection {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    view_width: f64,
    view_height: f64,
    /// Shift was held on release: add to the buffer instead of sending.
    add: bool,
}

/// The capture waiting for the user's selection.
#[derive(Default)]
pub struct Pending(Mutex<Option<Shot>>);

struct Shot {
    image: image::RgbaImage,
    focus: focus::Token,
}

pub fn supported() -> bool {
    cfg!(any(windows, target_os = "macos"))
}

pub fn capability() -> Capability {
    if cfg!(windows) {
        Capability { name: CAPABILITY, status: Status::Available, detail: "built in".into(), fix: None }
    } else if cfg!(target_os = "macos") {
        if mac::screen_access() {
            Capability { name: CAPABILITY, status: Status::Available, detail: "built in".into(), fix: None }
        } else {
            Capability {
                name: CAPABILITY,
                status: Status::Limited,
                detail: "needs the Screen Recording permission".into(),
                fix: Some("allow ems-solver in System Settings → Privacy & Security → Screen Recording, then restart it".into()),
            }
        }
    } else {
        Capability {
            name: CAPABILITY,
            status: Status::Unavailable,
            detail: "not available on Linux".into(),
            fix: Some("take a screenshot to the clipboard with your desktop's tool, then press Send".into()),
        }
    }
}

/// Crops `selection` out of an image of the whole monitor. Works in fractions of the
/// overlay's size, so display scaling and points-vs-pixels never matter.
fn crop(image: &image::RgbaImage, s: &Selection) -> Option<image::RgbaImage> {
    if s.view_width <= 0.0 || s.view_height <= 0.0 {
        return None;
    }
    let (w, h) = (image.width() as f64, image.height() as f64);
    let left = (s.x / s.view_width * w).round().clamp(0.0, w);
    let top = (s.y / s.view_height * h).round().clamp(0.0, h);
    let right = ((s.x + s.width) / s.view_width * w).round().clamp(0.0, w);
    let bottom = ((s.y + s.height) / s.view_height * h).round().clamp(0.0, h);
    let (cw, ch) = ((right - left) as u32, (bottom - top) as u32);
    (cw >= 2 && ch >= 2).then(|| image::imageops::crop_imm(image, left as u32, top as u32, cw, ch).to_image())
}

#[cfg(any(windows, target_os = "macos"))]
pub use imp::{prepare, start};

#[cfg(not(any(windows, target_os = "macos")))]
pub fn prepare(_app: &AppHandle) -> tauri::Result<()> {
    Ok(())
}

#[cfg(not(any(windows, target_os = "macos")))]
pub async fn start(_app: &AppHandle) -> Result<(), String> {
    Err("Snipping isn't available on Linux. Take a screenshot to the clipboard with your desktop's tool, then press Send.".into())
}

/// Hides the overlay and gives focus back to the window the user was in.
fn finish_overlay(app: &AppHandle) -> Option<Shot> {
    use tauri::Manager;
    // Taken before hiding: hiding blurs the page, which sends a cancel.
    let shot = app.try_state::<Pending>().and_then(|pending| pending.0.lock().unwrap().take());
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.hide();
    }
    let shot = shot?;
    focus::restore(app, &shot.focus);
    Some(shot)
}

#[tauri::command]
pub async fn snip_finish(app: AppHandle, selection: Selection) -> Result<(), String> {
    let Some(shot) = finish_overlay(&app) else { return Ok(()) };
    let add = selection.add;
    let part = tauri::async_runtime::spawn_blocking(move || -> Result<Part, String> {
        let region = crop(&shot.image, &selection).ok_or("The selection was too small")?;
        let (width, height) = region.dimensions();
        crate::capture::encode_image(width, height, region.into_raw()).map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())??;
    crate::app::snipped(&app, part, add).await;
    Ok(())
}

#[tauri::command]
pub fn snip_cancel(app: AppHandle) {
    finish_overlay(&app);
}

#[cfg(any(windows, target_os = "macos"))]
mod imp {
    use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

    use super::{focus, Pending, Shot, WINDOW};

    /// Creates the hidden overlay at startup, so it appears instantly later.
    pub fn prepare(app: &AppHandle) -> tauri::Result<()> {
        app.manage(Pending::default());
        WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("snip.html".into()))
            .title("ems-solver snip")
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .visible(false)
            .focused(false)
            .build()?;
        Ok(())
    }

    struct Monitor {
        image: image::RgbaImage,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    }

    fn capture_under_cursor(app: &AppHandle) -> Result<Monitor, String> {
        #[cfg(target_os = "macos")]
        if !super::mac::screen_access() {
            super::mac::request_screen_access();
            return Err("ems-solver needs the Screen Recording permission to snip: allow it in System Settings → \
                        Privacy & Security → Screen Recording, then restart ems-solver."
                .into());
        }
        let (cx, cy) = cursor(app)?;
        let monitor = match xcap::Monitor::from_point(cx, cy) {
            Ok(m) => m,
            Err(_) => xcap::Monitor::all()
                .map_err(|e| format!("couldn't list the screens: {e}"))?
                .into_iter()
                .find(|m| m.is_primary().unwrap_or(false))
                .ok_or("couldn't find a screen to capture")?,
        };
        let geometry = (|| Ok::<_, xcap::XCapError>((monitor.x()?, monitor.y()?, monitor.width()?, monitor.height()?)))()
            .map_err(|e| format!("couldn't read the screen's position: {e}"))?;
        let image = monitor.capture_image().map_err(|e| format!("couldn't capture the screen: {e}"))?;
        let (x, y, width, height) = geometry;
        Ok(Monitor { image, x, y, width, height })
    }

    /// The cursor in the coordinates xcap uses: physical pixels on Windows, points on macOS.
    #[cfg(windows)]
    fn cursor(app: &AppHandle) -> Result<(i32, i32), String> {
        let p = app.cursor_position().map_err(|e| format!("couldn't find the cursor: {e}"))?;
        Ok((p.x.round() as i32, p.y.round() as i32))
    }

    #[cfg(target_os = "macos")]
    fn cursor(_app: &AppHandle) -> Result<(i32, i32), String> {
        let (x, y) = super::mac::cursor_points();
        Ok((x.round() as i32, y.round() as i32))
    }

    pub async fn start(app: &AppHandle) -> Result<(), String> {
        let window = app.get_webview_window(WINDOW).ok_or("the snipping window isn't ready")?;
        if window.is_visible().unwrap_or(false) {
            let _ = window.set_focus();
            return Ok(());
        }
        let focus = focus::current();
        let monitor = {
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || capture_under_cursor(&app)).await.map_err(|e| e.to_string())??
        };
        *app.state::<Pending>().0.lock().unwrap() = Some(Shot { image: monitor.image, focus });

        // Windows reports monitors in physical pixels, macOS in points.
        #[cfg(windows)]
        let (position, size) = (
            tauri::Position::Physical(tauri::PhysicalPosition::new(monitor.x, monitor.y)),
            tauri::Size::Physical(tauri::PhysicalSize::new(monitor.width, monitor.height)),
        );
        #[cfg(target_os = "macos")]
        let (position, size) = (
            tauri::Position::Logical(tauri::LogicalPosition::new(monitor.x as f64, monitor.y as f64)),
            tauri::Size::Logical(tauri::LogicalSize::new(monitor.width as f64, monitor.height as f64)),
        );
        let _ = window.set_position(position);
        let _ = window.set_size(size);
        let _ = window.emit_to(WINDOW, "snip:start", ());
        window.show().map_err(|e| e.to_string())?;
        // Moving onto a monitor with different scaling can resize the window; set it again.
        let _ = window.set_position(position);
        let _ = window.set_size(size);
        let _ = window.set_focus();
        Ok(())
    }
}

/// Remembers which window had focus, so the answer can be pasted back into it.
mod focus {
    use tauri::AppHandle;

    #[cfg(windows)]
    pub struct Token(isize);
    #[cfg(not(windows))]
    pub struct Token;

    #[cfg(windows)]
    pub fn current() -> Token {
        Token(unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() } as isize)
    }

    #[cfg(not(windows))]
    #[allow(dead_code)]
    pub fn current() -> Token {
        Token
    }

    #[cfg(windows)]
    pub fn restore(_app: &AppHandle, token: &Token) {
        if token.0 != 0 {
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(token.0 as _) };
        }
    }

    #[cfg(target_os = "macos")]
    pub fn restore(app: &AppHandle, _token: &Token) {
        // Hiding a menu-bar app hands focus back to the app the user was in.
        let _ = app.hide();
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    pub fn restore(_app: &AppHandle, _token: &Token) {}
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;

    #[repr(C)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGPreflightScreenCaptureAccess() -> bool;
        fn CGRequestScreenCaptureAccess() -> bool;
        fn CGEventCreate(source: *const c_void) -> *const c_void;
        fn CGEventGetLocation(event: *const c_void) -> CGPoint;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    pub fn screen_access() -> bool {
        unsafe { CGPreflightScreenCaptureAccess() }
    }

    pub fn request_screen_access() {
        unsafe { CGRequestScreenCaptureAccess() };
    }

    /// The cursor in global display points (origin at the top left of the main display).
    pub fn cursor_points() -> (f64, f64) {
        unsafe {
            let event = CGEventCreate(std::ptr::null());
            if event.is_null() {
                return (0.0, 0.0);
            }
            let p = CGEventGetLocation(event);
            CFRelease(event);
            (p.x, p.y)
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod mac {
    pub fn screen_access() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection(x: f64, y: f64, width: f64, height: f64) -> Selection {
        Selection { x, y, width, height, view_width: 1000.0, view_height: 500.0, add: false }
    }

    #[test]
    fn crop_scales_from_css_pixels_to_the_capture() {
        // A 2000×1000 capture shown in a 1000×500 CSS viewport (200% scaling).
        let image = image::RgbaImage::from_fn(2000, 1000, |x, y| image::Rgba([(x % 256) as u8, (y % 256) as u8, 0, 255]));
        let region = crop(&image, &selection(100.0, 50.0, 200.0, 100.0)).unwrap();
        assert_eq!(region.dimensions(), (400, 200));
        assert_eq!(region.get_pixel(0, 0), image.get_pixel(200, 100));
    }

    #[test]
    fn crop_clamps_to_the_screen_and_rejects_slivers() {
        let image = image::RgbaImage::new(1000, 500);
        assert_eq!(crop(&image, &selection(900.0, 400.0, 500.0, 500.0)).unwrap().dimensions(), (100, 100));
        assert!(crop(&image, &selection(10.0, 10.0, 0.5, 50.0)).is_none());
        let zero_view = Selection { view_width: 0.0, ..selection(0.0, 0.0, 10.0, 10.0) };
        assert!(crop(&image, &zero_view).is_none());
    }
}
