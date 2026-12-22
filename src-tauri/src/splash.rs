//! Grey shapes of the window while it loads, on Windows.
//!
//! What draws the page there (WebView2) takes a few seconds to start, more on a
//! busy computer, and keeps the app's main thread waiting. So this is a window of
//! its own, on a thread of its own, that needs nothing but Windows. It draws the
//! same shapes as `index.html`: change both together.

use std::{
    f64::consts::PI,
    ptr::{null, null_mut},
    sync::{OnceLock, mpsc},
    thread,
    time::Instant,
};

use windows_sys::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
            Gdi::{
                BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush, DeleteDC,
                DeleteObject, EndPaint, GetStockObject, HDC, InvalidateRect, NULL_PEN, PAINTSTRUCT,
                RoundRect, SRCCOPY, SelectObject,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
                GetWindowRect, IDC_ARROW, IsZoomed, LoadCursorW, LoadIconW, MSG, PostMessageW,
                PostQuitMessage, RegisterClassExW, SPI_GETWORKAREA, SW_SHOW, SetTimer, ShowWindow,
                SystemParametersInfoW, WM_APP, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_PAINT, WM_TIMER,
                WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
            },
        },
    },
    core::w,
};

/// Tells the window that the real one is there.
const READY: u32 = WM_APP;
/// The app's icon, as `tauri-build` numbers it.
const ICON: usize = 32512;
/// Seconds from full colour to half of it.
const PULSE: f64 = 1.3;

/// When it was first drawn, and in which colours.
static LOOK: OnceLock<(Instant, Look)> = OnceLock::new();

#[derive(Clone, Copy)]
struct Look {
    back: [u8; 3],
    sheet: [u8; 3],
    shape: [u8; 3],
}

const LIGHT: Look = Look { back: [230, 231, 235], sheet: [244, 244, 246], shape: [220, 221, 227] };
const DARK: Look = Look { back: [42, 42, 45], sheet: [30, 30, 32], shape: [57, 57, 61] };

pub struct Splash {
    /// An `HWND`, which may not go to another thread, though it can be used there.
    window: usize,
}

/// Where the user has put it by now, in pixels.
pub struct Place {
    pub position: (i32, i32),
    pub inner_size: (u32, u32),
    pub is_maximized: bool,
}

impl Splash {
    /// `size` is that of the inside, as in `tauri.conf.json`.
    pub fn show(size: (f64, f64), dark: bool) -> Option<Self> {
        let _ = LOOK.set((Instant::now(), if dark { DARK } else { LIGHT }));
        let (send, window) = mpsc::channel();
        thread::spawn(move || unsafe {
            let window = create(size, dark);
            let _ = send.send(window as usize);
            let mut message: MSG = std::mem::zeroed();
            while !window.is_null() && GetMessageW(&raw mut message, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&raw const message);
            }
        });
        window.recv().ok().filter(|window| *window != 0).map(|window| Self { window })
    }

    pub fn place(&self) -> Place {
        let window = self.window as HWND;
        let mut inside = RECT::default();
        let mut outside = RECT::default();
        unsafe {
            GetClientRect(window, &raw mut inside);
            GetWindowRect(window, &raw mut outside);
        }
        Place {
            position: (outside.left, outside.top),
            inner_size: (inside.right.max(0) as u32, inside.bottom.max(0) as u32),
            is_maximized: unsafe { IsZoomed(window) } != 0,
        }
    }

    pub fn close(&self) {
        unsafe { PostMessageW(self.window as HWND, READY, 0, 0) };
    }
}

unsafe fn create((width, height): (f64, f64), dark: bool) -> HWND {
    unsafe {
        let program = GetModuleHandleW(null());
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(on_message),
            hInstance: program,
            hIcon: LoadIconW(program, ICON as *const u16),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: w!("BytescapeLoading"),
            ..std::mem::zeroed()
        };
        RegisterClassExW(&raw const class);

        let dpi = GetDpiForSystem();
        let pixels = |length: f64| (length * f64::from(dpi) / 96.0) as i32;
        let mut frame = RECT { left: 0, top: 0, right: pixels(width), bottom: pixels(height) };
        AdjustWindowRectExForDpi(&raw mut frame, WS_OVERLAPPEDWINDOW, 0, 0, dpi);
        let mut screen = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut screen).cast(), 0);
        let size = POINT {
            x: (frame.right - frame.left).min(screen.right - screen.left),
            y: (frame.bottom - frame.top).min(screen.bottom - screen.top),
        };
        let window = CreateWindowExW(
            0,
            class.lpszClassName,
            w!("Bytescape"),
            WS_OVERLAPPEDWINDOW,
            screen.left + (screen.right - screen.left - size.x) / 2,
            screen.top + (screen.bottom - screen.top - size.y) / 2,
            size.x,
            size.y,
            null_mut(),
            null_mut(),
            program,
            null(),
        );
        if !window.is_null() {
            let dark = i32::from(dark);
            DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&raw const dark).cast(), 4);
            // Shown only now, so that the title bar does not change its colour.
            ShowWindow(window, SW_SHOW);
            SetTimer(window, 1, 40, None);
        }
        window
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_ERASEBKGND => 1, // `paint` covers everything: no flicker
            WM_TIMER => i32::from(InvalidateRect(window, null(), 0) == 0) as LRESULT,
            WM_PAINT => {
                paint(window);
                0
            }
            // Closed by the user, who does not want to wait. Nothing is open yet.
            WM_CLOSE => std::process::exit(0),
            READY => i32::from(DestroyWindow(window) == 0) as LRESULT,
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(window, message, w, l),
        }
    }
}

unsafe fn paint(window: HWND) {
    let Some((began, look)) = LOOK.get() else { return };
    // Half gone at most, slow at both ends.
    let faded = (1.0 - (began.elapsed().as_secs_f64() / PULSE * PI).cos()) / 4.0;
    unsafe {
        let mut job: PAINTSTRUCT = std::mem::zeroed();
        let screen = BeginPaint(window, &raw mut job);
        let mut inside = RECT::default();
        GetClientRect(window, &raw mut inside);
        // Drawn out of sight first.
        let hidden = CreateCompatibleDC(screen);
        let picture = CreateCompatibleBitmap(screen, inside.right, inside.bottom);
        let before = SelectObject(hidden, picture);
        SelectObject(hidden, GetStockObject(NULL_PEN));

        let scale = f64::from(GetDpiForWindow(window)) / 96.0;
        let (width, height) = (f64::from(inside.right) / scale, f64::from(inside.bottom) / scale);
        for (area, radius, on, colour) in shapes(width, height, look) {
            let colour = if on == colour { colour } else { mix(colour, on, faded) };
            fill(hidden, area.map(|length| (length * scale).round() as i32), (radius * scale) as i32, colour);
        }

        BitBlt(screen, 0, 0, inside.right, inside.bottom, hidden, 0, 0, SRCCOPY);
        SelectObject(hidden, before);
        DeleteObject(picture);
        DeleteDC(hidden);
        EndPaint(window, &raw const job);
    }
}

type Shape = ([f64; 4], f64, [u8; 3], [u8; 3]);

/// Left, top, right and bottom; how round; what is behind it; its colour. Those
/// with the same two colours do not pulse.
fn shapes(width: f64, height: f64, look: &Look) -> Vec<Shape> {
    let Look { back, sheet, shape } = *look;
    let (side, right, bottom) = (224.0, width - 9.0, height - 9.0);
    let mut all = vec![
        ([0.0, 0.0, width + 1.0, height + 1.0], 0.0, back, back),
        ([side, 48.0, right, bottom], 16.0, sheet, sheet),
        ([right - 240.0, 8.0, right, 40.0], 9.0, back, shape),
        ([14.0, 70.0, 144.0, 100.0], 9.0, back, shape),
    ];
    for item in 0..5 {
        let top = 122.0 + 42.0 * f64::from(item);
        all.push(([14.0, top, side - 14.0, top + 30.0], 9.0, back, shape));
    }
    let middle = f64::midpoint(side, right);
    let mut top = f64::midpoint(48.0, bottom) - 118.0;
    for (wide, high, radius) in [(320.0, 34.0, 9.0), (440.0, 116.0, 16.0), (440.0, 50.0, 13.0)] {
        all.push(([middle - wide / 2.0, top, middle + wide / 2.0, top + high], radius, sheet, shape));
        top += high + 18.0;
    }
    all
}

fn mix(from: [u8; 3], to: [u8; 3], part: f64) -> [u8; 3] {
    std::array::from_fn(|i| {
        (f64::from(from[i]) + (f64::from(to[i]) - f64::from(from[i])) * part).round() as u8
    })
}

unsafe fn fill(on: HDC, [left, top, right, bottom]: [i32; 4], radius: i32, [red, green, blue]: [u8; 3]) {
    unsafe {
        let colour: COLORREF = u32::from_le_bytes([red, green, blue, 0]);
        let brush = CreateSolidBrush(colour);
        let before = SelectObject(on, brush);
        RoundRect(on, left, top, right, bottom, radius * 2, radius * 2);
        SelectObject(on, before);
        DeleteObject(brush);
    }
}
