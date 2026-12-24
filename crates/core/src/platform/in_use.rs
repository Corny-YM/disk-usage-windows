//! Which programs hold a file open, through the Restart Manager.

use std::cmp::Reverse;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_SUCCESS};
use windows::Win32::System::RestartManager::{
    CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmCritical, RmEndSession, RmExplorer, RmGetList,
    RmRegisterResources, RmService, RmStartSession,
};
use windows::core::{PCWSTR, PWSTR};

use super::{EntryKind, from_wide, list_dir, wide};

/// The Restart Manager takes files, not folders, and slows down with many.
const MOST_FILES: usize = 500;
/// Folders looked into to find them.
const MOST_DIRS: usize = 5000;

/// Parts of Windows that have windows of their own but that nobody can close
/// for good. The Restart Manager takes them for ordinary programs.
const PARTS_OF_WINDOWS: [&str; 7] = [
    "PhoneExperienceHost.exe",
    "SearchHost.exe",
    "ShellExperienceHost.exe",
    "ShellHost.exe",
    "StartMenuExperienceHost.exe",
    "TextInputHost.exe",
    "Widgets.exe",
];

/// The process id of the kernel, on every computer.
const SYSTEM_PROCESS: u32 = 4;

/// A program that has something open.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Program {
    pub name: String,
    /// Whether asking the user to close it makes sense. Not for this app
    /// itself, services and parts of Windows.
    pub closable: bool,
}

/// The programs using `path` or something in it. Empty when none could be
/// found, which does not mean that there is none.
pub fn programs_using(path: &Path) -> Vec<Program> {
    let files = if path.is_dir() {
        likely_open(path)
    } else {
        vec![path.to_path_buf()]
    };
    if files.is_empty() {
        return Vec::new();
    }
    let programs = Session::start().map(|session| session.users_of(&files));
    let mut programs = programs.unwrap_or_default();
    programs.sort_unstable();
    programs.dedup();
    programs
}

/// The files most likely to be open: programs, databases, then the newest.
fn likely_open(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<(bool, Option<SystemTime>, PathBuf)> = Vec::new();
    let mut waiting = vec![folder.to_path_buf()];
    let mut seen = 0;
    while let Some(dir) = waiting.pop() {
        seen += 1;
        if seen > MOST_DIRS {
            break;
        }
        // What cannot be read cannot be asked about either.
        let _ = list_dir(&dir, false, |entry| {
            let path = dir.join(&entry.name);
            match entry.kind {
                EntryKind::Dir => waiting.push(path),
                EntryKind::File => {
                    let first = path.extension().is_some_and(|ext| {
                        ["exe", "dll", "db", "node", "log"]
                            .iter()
                            .any(|known| ext.eq_ignore_ascii_case(known))
                    });
                    found.push((first, entry.touched, path));
                }
                EntryKind::Link | EntryKind::CloudOnlyDir => {}
            }
            ControlFlow::Continue(())
        });
    }
    found.sort_unstable_by_key(|(first, touched, _)| Reverse((*first, *touched)));
    found.truncate(MOST_FILES);
    found.into_iter().map(|(.., path)| path).collect()
}

struct Session(u32);

impl Session {
    fn start() -> Option<Self> {
        let mut handle = 0;
        let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
        // SAFETY: `key` has the length Windows asks for, terminator included.
        let result = unsafe { RmStartSession(&mut handle, None, PWSTR(key.as_mut_ptr())) };
        (result == ERROR_SUCCESS).then_some(Self(handle))
    }

    fn users_of(&self, files: &[PathBuf]) -> Vec<Program> {
        // It does not take the `\\?\` prefix.
        let names: Vec<Vec<u16>> = files
            .iter()
            .map(|file| wide(super::plain(file).as_os_str()))
            .collect();
        let pointers: Vec<PCWSTR> = names.iter().map(|name| PCWSTR(name.as_ptr())).collect();
        // SAFETY: every pointer leads to a null-terminated name in `names`,
        // which outlives the call; Windows copies them.
        let result = unsafe { RmRegisterResources(self.0, Some(&pointers), None, None) };
        if result != ERROR_SUCCESS {
            return Vec::new();
        }
        let mut found = vec![RM_PROCESS_INFO::default(); 16];
        // Programs can start between two calls; do not chase them forever.
        for _ in 0..4 {
            let (mut needed, mut count, mut reasons) = (0, found.len() as u32, 0);
            // SAFETY: `count` says how many records `found` has room for.
            let result = unsafe {
                RmGetList(
                    self.0,
                    &mut needed,
                    &mut count,
                    Some(found.as_mut_ptr()),
                    &mut reasons,
                )
            };
            if result == ERROR_SUCCESS {
                found.truncate(count as usize);
                return found.iter().map(program).collect();
            }
            if result != ERROR_MORE_DATA {
                break;
            }
            found.resize(needed as usize + 4, RM_PROCESS_INFO::default());
        }
        Vec::new()
    }
}

fn program(info: &RM_PROCESS_INFO) -> Program {
    let name = from_wide(&info.strAppName);
    let id = info.Process.dwProcessId;
    let fixed = [RmCritical, RmExplorer, RmService].contains(&info.ApplicationType)
        || id == SYSTEM_PROCESS
        || id == std::process::id()
        || PARTS_OF_WINDOWS
            .iter()
            .any(|part| part.eq_ignore_ascii_case(&name));
    Program {
        name,
        closable: !fixed,
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: ends the session started by this value, once.
        let _ = unsafe { RmEndSession(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::RestartManager::RmMainWindow;

    use super::*;

    #[test]
    fn finds_this_very_program() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("a");
        std::fs::create_dir(&folder).unwrap();
        let _open = std::fs::File::create(folder.join("open.db")).unwrap();
        std::fs::write(folder.join("closed.txt"), "x").unwrap();
        for path in [&folder, &folder.join("open.db")] {
            let programs = programs_using(path);
            assert_eq!(programs.len(), 1, "{programs:?}");
            // Nobody should be told to close the app they are using.
            assert!(!programs[0].closable);
        }
        assert!(programs_using(&folder.join("closed.txt")).is_empty());
    }

    #[test]
    fn parts_of_windows_cannot_be_closed() {
        let closable = |name: &str, kind, id| {
            let mut info = RM_PROCESS_INFO {
                ApplicationType: kind,
                ..Default::default()
            };
            info.Process.dwProcessId = id;
            for (to, from) in info.strAppName.iter_mut().zip(name.encode_utf16()) {
                *to = from;
            }
            program(&info).closable
        };
        // Never the id of a real process: those are multiples of four.
        assert!(closable("Trò chơi", RmMainWindow, 7));
        assert!(!closable("textinputhost.exe", RmMainWindow, 7));
        assert!(!closable("Windows Explorer", RmExplorer, 7));
        assert!(!closable("Print Spooler", RmService, 7));
        assert!(!closable("System", RmMainWindow, SYSTEM_PROCESS));
    }
}
