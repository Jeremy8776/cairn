//! Windows' registry: whether Cairn starts with Windows, and the dark theme.

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR, w};

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: PCWSTR = w!("Cairn");
/// The word that tells the program to start in the tray without opening its window.
pub const QUIET: &str = "--tray";

fn own_command() -> String {
    format!("\"{}\" {QUIET}", std::env::current_exe().unwrap_or_default().display())
}

/// True only if the entry points at this copy of the program.
pub fn starts_with_windows() -> bool {
    let mut buffer = [0u16; 1024];
    let mut bytes = size_of_val(&buffer) as u32;
    let status = unsafe {
        let out = Some(buffer.as_mut_ptr().cast());
        RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, out, Some(&mut bytes))
    };
    // The size includes the closing zero.
    let length = (bytes as usize / 2).saturating_sub(1);
    status == ERROR_SUCCESS && String::from_utf16_lossy(&buffer[..length]) == own_command()
}

pub fn set_starts_with_windows(on: bool) -> Result<(), String> {
    let status = unsafe {
        if on {
            let v = HSTRING::from(own_command());
            let bytes = (v.len() as u32 + 1) * 2;
            RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(v.as_ptr().cast()), bytes)
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME)
        }
    };
    if status == ERROR_SUCCESS || (!on && status == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(format!("The start-up list could not be changed (error {})", status.0))
    }
}

/// Whether Windows is set to dark for apps.
pub fn dark_mode() -> bool {
    let mut light = 1u32;
    let mut bytes = size_of::<u32>() as u32;
    let path = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    unsafe {
        let out = Some((&raw mut light).cast());
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            path,
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            out,
            Some(&mut bytes),
        );
    }
    light == 0
}
