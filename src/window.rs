//! The settings window: a plain Windows window filled by the WebView2 that comes with Windows.
//!
//! It exists only while it is open, so the tray program stays small the rest of the time.

use std::num::NonZeroIsize;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::CreateSolidBrush;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, w};
use wry::raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

const CLASS: PCWSTR = w!("CairnWindow");
/// Sizes at 100% scaling.
const SIZE: (i32, i32) = (1120, 860);
const SMALLEST: (i32, i32) = (880, 700);
/// The number `build.rs` gives the icon.
pub const ICON: u16 = 1;

/// Set by the close button and taken by [`Window::close_requested`].
static CLOSE: AtomicBool = AtomicBool::new(false);

pub struct Window {
    // Dropped in this order: the page, then what it lives in.
    page: Option<WebView>,
    _context: Box<WebContext>,
    hwnd: HWND,
}

struct Host(HWND);

impl HasWindowHandle for Host {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let hwnd = NonZeroIsize::new(self.0.0 as isize).ok_or(HandleError::Unavailable)?;
        // SAFETY: `Window` keeps the window alive for longer than anything built on this handle.
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(hwnd))) })
    }
}

impl Window {
    /// Opens the window with `html`. What the page posts goes to `inbox`, and `data` is the folder
    /// WebView2 keeps its own files in. It stays hidden until [`Window::bring_forward`].
    pub fn open(html: String, data: &Path, dark: bool, inbox: Sender<String>) -> Result<Window, String> {
        CLOSE.store(false, Ordering::Relaxed);
        let hwnd = create(dark).map_err(|e| e.message())?;
        let mut context = Box::new(WebContext::new(Some(data.to_path_buf())));
        let desk = if dark { (0x1b, 0x1d, 0x1f, 0xff) } else { (0xcd, 0xd0, 0xd2, 0xff) };
        let page = WebViewBuilder::new_with_web_context(&mut context)
            .with_html(html)
            .with_background_color(desk)
            .with_devtools(false)
            // Otherwise F5 would load the page again while a macro is being recorded.
            .with_browser_accelerator_keys(false)
            // The page is the only thing ever shown here, even if a file is dropped on it.
            .with_navigation_handler(|to| to.starts_with("data:") || to.starts_with("about:"))
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_ipc_handler(move |r| drop(inbox.send(r.into_body())))
            .build(&Host(hwnd));
        match page {
            Ok(page) => Ok(Window { page: Some(page), _context: context, hwnd }),
            Err(e) => {
                unsafe { DestroyWindow(hwnd) }.ok();
                Err(format!("The window needs Microsoft Edge WebView2, which did not start: {e}"))
            }
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn bring_forward(&self) {
        unsafe {
            let how = if IsIconic(self.hwnd).as_bool() { SW_RESTORE } else { SW_SHOW };
            let _ = ShowWindow(self.hwnd, how);
            let _ = SetForegroundWindow(self.hwnd);
        }
        if let Some(p) = &self.page {
            let _ = p.focus();
        }
    }

    pub fn close_requested(&self) -> bool {
        CLOSE.swap(false, Ordering::Relaxed)
    }

    pub fn page(&self) -> &WebView {
        self.page.as_ref().expect("the page lives until the window is dropped")
    }

    /// Calls `window.cairn.<function>` in the page with one value.
    pub fn call(&self, function: &str, value: &impl serde::Serialize) {
        if let Ok(json) = serde_json::to_string(value) {
            let _ = self.page().evaluate_script(&format!("window.cairn && cairn.{function}({json})"));
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.page = None;
        unsafe { DestroyWindow(self.hwnd) }.ok();
    }
}

fn create(dark: bool) -> windows::core::Result<HWND> {
    unsafe {
        let program: HINSTANCE = GetModuleHandleW(None)?.into();
        let icon = LoadIconW(Some(program), PCWSTR(ICON as usize as *const u16)).unwrap_or_default();
        let class = WNDCLASSW {
            lpfnWndProc: Some(handle),
            hInstance: program,
            hIcon: icon,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: CreateSolidBrush(COLORREF(if dark { 0x001f_1d1b } else { 0x00d2_d0cd })),
            lpszClassName: CLASS,
            ..Default::default()
        };
        // Fails when the class is already there from the last time, which is fine.
        RegisterClassW(&class);
        let dpi = GetDpiForSystem();
        let mut r = RECT { left: 0, top: 0, right: scale(SIZE.0, dpi), bottom: scale(SIZE.1, dpi) };
        AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0), dpi)?;
        let (wide, high) = (r.right - r.left, r.bottom - r.top);
        let mut area = RECT::default();
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut area).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )?;
        let (wide, high) = (wide.min(area.right - area.left), high.min(area.bottom - area.top));
        let x = area.left + (area.right - area.left - wide) / 2;
        let y = area.top + (area.bottom - area.top - high) / 2;
        let (style, ex) = (WS_OVERLAPPEDWINDOW, WINDOW_EX_STYLE(0));
        let hwnd = CreateWindowExW(
            ex,
            CLASS,
            w!("Cairn"),
            style,
            x,
            y,
            wide,
            high,
            None,
            None,
            Some(program),
            None,
        )?;
        let dark = BOOL::from(dark);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark).cast(),
            size_of::<BOOL>() as u32,
        );
        Ok(hwnd)
    }
}

fn scale(v: i32, dpi: u32) -> i32 {
    v * dpi as i32 / 96
}

/// Handles the window's own messages. The page fills the window and follows its size by itself.
unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_CLOSE => {
                CLOSE.store(true, Ordering::Relaxed);
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                let dpi = GetDpiForWindow(hwnd);
                // SAFETY: Windows passes a MINMAXINFO with this message.
                let info = &mut *(l.0 as *mut MINMAXINFO);
                info.ptMinTrackSize.x = scale(SMALLEST.0, dpi);
                info.ptMinTrackSize.y = scale(SMALLEST.1, dpi);
                LRESULT(0)
            }
            WM_DPICHANGED => {
                // SAFETY: Windows passes the size it suggests for the new screen.
                let r = *(l.0 as *const RECT);
                let flags = SWP_NOZORDER | SWP_NOACTIVATE;
                let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, flags);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, message, w, l),
        }
    }
}
