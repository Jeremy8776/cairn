//! Start-up and the message loop. Everything the program does is in [`cairn::app`].

#![windows_subsystem = "windows"]

use cairn::app::{self, App};
use cairn::menu::Command;
use cairn::news::pipe;
use cairn::{dialogs, registry, window};
use tray_icon::menu::MenuEvent;
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

fn main() {
    if pipe::command(&std::env::args().skip(1).collect::<Vec<_>>()) {
        return;
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // One signal does two jobs: whoever makes it is the running copy, and anyone who finds it
        // already there sets it, which asks the running copy to open its window.
        let Ok(open) = CreateEventW(None, false, false, w!("Local\\CairnOpenWindow")) else { return };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let _ = SetEvent(open);
            return;
        }
        let Some((path, config)) = app::settings() else { return };
        let size = GetSystemMetrics(SM_CXSMICON) as u32;
        let tray =
            Icon::from_resource(window::ICON, Some((size, size))).map_err(|e| e.to_string()).and_then(|i| {
                let tray = TrayIconBuilder::new().with_icon(i).with_menu_on_left_click(false);
                tray.build().map_err(|e| e.to_string())
            });
        let tray = match tray {
            Ok(t) => t,
            Err(e) => return dialogs::problem(None, &format!("The tray icon could not be made: {e}")),
        };
        let mut app = App::new(path, config, tray);
        if !std::env::args().any(|a| a == registry::QUIET) {
            app.open_window();
        }
        // A timer rather than a message from the worker: those get lost while a menu is open.
        SetTimer(None, 0, 500, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
            while let Ok(e) = MenuEvent::receiver().try_recv() {
                match Command::parse(&e.id.0) {
                    Some(Command::Quit) => return app.quit(),
                    Some(c) => app.choose(c),
                    None => {}
                }
            }
            while let Ok(e) = TrayIconEvent::receiver().try_recv() {
                let left = MouseButton::Left;
                if matches!(e, TrayIconEvent::Click { button, button_state: MouseButtonState::Up, .. } if button == left)
                {
                    app.open_window();
                }
            }
            if WaitForSingleObject(open, 0) == WAIT_OBJECT_0 {
                app.open_window();
            }
            app.catch_up();
        }
    }
}
