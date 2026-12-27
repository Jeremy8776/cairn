//! The programs that run at the moment, and whether Base Camp is one of them.

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub id: u32,
    /// The program that started it, which may have ended since.
    pub parent: u32,
    /// The file name, without its folder.
    pub name: String,
}

/// Empty if Windows does not answer.
pub fn list() -> Vec<Program> {
    let mut all = Vec::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return all };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut e).is_ok();
        while more {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..len]);
            all.push(Program { id: e.th32ProcessID, parent: e.th32ParentProcessID, name });
            more = Process32NextW(snapshot, &mut e).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    all
}

/// Two programs must not drive the keyboard at once, so the worker stands by while this is true.
pub fn base_camp_runs() -> bool {
    const NAMES: [&str; 3] = ["BaseCamp.Service.exe", "Base Camp.exe", "BaseCamp.UI.exe"];
    list().iter().any(|p| NAMES.iter().any(|n| n.eq_ignore_ascii_case(&p.name)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn this_test_is_among_them() {
        assert!(super::list().iter().any(|p| p.id == std::process::id()));
    }
}
