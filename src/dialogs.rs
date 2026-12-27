//! The few standard Windows dialogs Cairn needs, and opening things the way Windows would.

use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

/// What a file dialog is for: its title, and the kinds of file it lists.
pub struct Kind {
    title: PCWSTR,
    files: PCWSTR,
    extension: PCWSTR,
}

pub const PICTURE: Kind = Kind {
    title: w!("Choose a picture"),
    files: w!("Pictures\0*.png;*.jpg;*.jpeg;*.bmp\0\0"),
    extension: PCWSTR::null(),
};
pub const PROGRAM: Kind = Kind {
    title: w!("Choose a program or file"),
    files: w!("Programs\0*.exe;*.lnk;*.bat;*.cmd\0All files\0*.*\0\0"),
    extension: PCWSTR::null(),
};
pub const BACKUP: Kind =
    Kind { title: w!("Cairn settings"), files: w!("Cairn settings\0*.json\0\0"), extension: w!("json") };

pub fn choose_file(owner: Option<HWND>, kind: &Kind) -> Option<PathBuf> {
    ask_for_file(owner, kind, "", OFN_FILEMUSTEXIST | OFN_HIDEREADONLY, |o| unsafe { GetOpenFileNameW(o) })
}

/// Asks where to save. Windows checks before an existing file is replaced.
pub fn save_file(owner: Option<HWND>, kind: &Kind, name: &str) -> Option<PathBuf> {
    ask_for_file(owner, kind, name, OFN_OVERWRITEPROMPT | OFN_HIDEREADONLY, |o| unsafe {
        GetSaveFileNameW(o)
    })
}

fn ask_for_file(
    owner: Option<HWND>,
    kind: &Kind,
    name: &str,
    flags: OPEN_FILENAME_FLAGS,
    ask: impl Fn(*mut OPENFILENAMEW) -> BOOL,
) -> Option<PathBuf> {
    let mut file = [0u16; 1024];
    for (to, from) in file.iter_mut().take(200).zip(name.encode_utf16()) {
        *to = from;
    }
    let mut o = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner.unwrap_or_default(),
        lpstrFilter: kind.files,
        lpstrFile: PWSTR(file.as_mut_ptr()),
        nMaxFile: file.len() as u32,
        lpstrTitle: kind.title,
        lpstrDefExt: kind.extension,
        Flags: flags | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    ask(&mut o).as_bool().then(|| {
        let len = file.iter().position(|&c| c == 0).unwrap_or(file.len());
        std::ffi::OsString::from_wide(&file[..len]).into()
    })
}

pub fn choose_folder(owner: Option<HWND>) -> Option<PathBuf> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        d.Show(owner).ok()?;
        let name = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(name.0.cast()));
        path
    }
}

pub fn confirm(owner: Option<HWND>, text: &str) -> bool {
    let flags = MB_OKCANCEL | MB_ICONQUESTION | MB_SETFOREGROUND;
    unsafe { MessageBoxW(owner, &HSTRING::from(text), w!("Cairn"), flags) == IDOK }
}

pub fn problem(owner: Option<HWND>, text: &str) {
    let flags = MB_OK | MB_ICONWARNING | MB_SETFOREGROUND;
    unsafe { MessageBoxW(owner, &HSTRING::from(text), w!("Cairn"), flags) };
}

/// Opens a folder or web page with whatever Windows uses for it.
pub fn open(target: &Path) {
    let _ = launch(target);
}

/// Opens a program, file, folder or web address, and says so when that fails.
pub fn launch(target: &Path) -> Result<(), String> {
    launch_with(target, "")
}

pub fn launch_with(target: &Path, arguments: &str) -> Result<(), String> {
    let (what, arguments) = (HSTRING::from(target.as_os_str()), HSTRING::from(arguments));
    let r = unsafe { ShellExecuteW(None, w!("open"), &what, &arguments, None, SW_SHOWNORMAL) };
    // ShellExecute reports success as any value above 32.
    if r.0 as usize > 32 { Ok(()) } else { Err(format!("Windows could not open {}.", target.display())) }
}
