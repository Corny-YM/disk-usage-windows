//! The daily background scan, as a task of the Windows Task Scheduler.
//!
//! Registered through `schtasks.exe` with an XML file, so that everything worth
//! testing is plain text. Its messages change with the language of Windows and
//! are never read, only its exit code.

use std::ffi::{OsStr, c_void};
use std::io;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use anyhow::{Context, Result, bail};
use chrono::{Days, Local, NaiveDateTime, Timelike};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::System::Threading::{CREATE_NO_WINDOW, GetCurrentProcess, OpenProcessToken};
use windows::Win32::System::WindowsProgramming::GetUserNameW;
use windows::core::PWSTR;

use super::io_error;
use crate::settings::Schedule;

/// Where and what to register. One task per user, because accounts share the
/// list of tasks.
#[derive(Clone, Debug)]
pub struct Scheduler {
    name: String,
    exe: PathBuf,
    arguments: String,
    /// For the short-lived XML file.
    data_dir: PathBuf,
    schtasks: PathBuf,
}

impl Scheduler {
    /// `exe` is the app itself. With `apart`, a task of its own that works on
    /// `data_dir`, so that trying things out leaves the real one alone.
    pub fn new(exe: PathBuf, data_dir: PathBuf, apart: bool) -> Result<Self> {
        let windows = super::known_folders()
            .context("Không tìm được thư mục Windows")?
            .windows;
        let user = user_name().context("Không đọc được tên người dùng")?;
        let mut name = format!("DiskUsage-{user}");
        let mut arguments = "--background-scan".to_owned();
        if apart {
            name.push_str("-thu");
            arguments = format!("{arguments} --data-dir \"{}\"", data_dir.display());
        }
        Ok(Self {
            name,
            exe,
            arguments,
            data_dir,
            // By its full path, not by whatever PATH finds first.
            schtasks: windows.join(r"System32\schtasks.exe"),
        })
    }

    /// Make the task match `schedule`: there when it is on, gone when not. Does
    /// nothing when it matches already. Takes a moment, so not for the UI
    /// thread.
    pub fn apply(&self, schedule: &Schedule) -> Result<()> {
        self.apply_at(schedule, Local::now().naive_local())
    }

    fn apply_at(&self, schedule: &Schedule, now: NaiveDateTime) -> Result<()> {
        let registered = self.registered()?;
        if !schedule.is_on() {
            return match registered {
                Some(_) => self.delete(),
                None => Ok(()),
            };
        }
        if registered.is_some_and(|xml| self.matches(schedule, &xml)) {
            return Ok(());
        }
        let sid = user_sid().context("Không đọc được mã người dùng")?;
        let xml = self.xml(schedule, &sid, now);
        std::fs::create_dir_all(&self.data_dir).context("Không tạo được thư mục dữ liệu")?;
        let file = self
            .data_dir
            .join(format!("schedule.{}.xml", std::process::id()));
        std::fs::write(&file, utf16_file(&xml)).context("Không ghi được file lịch")?;
        let result = self.run(&[
            OsStr::new("/Create"),
            OsStr::new("/TN"),
            OsStr::new(&self.name),
            OsStr::new("/XML"),
            file.as_os_str(),
            OsStr::new("/F"),
        ]);
        let _ = std::fs::remove_file(&file);
        let result = result?;
        if !result.status.success() {
            bail!("Windows không nhận lịch này: {}", complaint(&result));
        }
        Ok(())
    }

    /// Remove the task if it starts this very `.exe`. Another copy of the app
    /// may have taken it over.
    pub fn remove(&self) -> Result<()> {
        match self.registered()? {
            Some(xml) if self.starts_this(&xml) => self.delete(),
            _ => Ok(()),
        }
    }

    /// The task as Windows has it now, `None` when there is none.
    fn registered(&self) -> Result<Option<String>> {
        let result = self.run(&["/Query", "/TN", &self.name, "/XML"].map(OsStr::new))?;
        Ok(result.status.success().then(|| decode(&result.stdout)))
    }

    fn delete(&self) -> Result<()> {
        let result = self.run(&["/Delete", "/TN", &self.name, "/F"].map(OsStr::new))?;
        if !result.status.success() {
            bail!("Không tắt được lịch: {}", complaint(&result));
        }
        Ok(())
    }

    fn run(&self, arguments: &[&OsStr]) -> Result<Output> {
        Command::new(&self.schtasks)
            .args(arguments)
            .stdin(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW.0)
            .output()
            .context("Không chạy được trình đặt lịch của Windows")
    }

    /// `docs/specs/06-lich-quet.md` says why each of these is as it is.
    fn xml(&self, schedule: &Schedule, sid: &str, now: NaiveDateTime) -> String {
        let mut triggers = String::new();
        for &hour in &schedule.hours {
            // Not in the past: Windows could take that for a missed start and
            // scan as soon as the schedule is saved.
            let day = if u32::from(hour) > now.hour() {
                now.date()
            } else {
                now.date() + Days::new(1)
            };
            triggers.push_str(&format!(
                "    <CalendarTrigger>\r\n      \
                 <StartBoundary>{day}T{hour:02}:00:00</StartBoundary>\r\n      \
                 <Enabled>true</Enabled>\r\n      \
                 <ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay>\r\n    \
                 </CalendarTrigger>\r\n"
            ));
        }
        let battery = schedule.skip_on_battery;
        let (exe, arguments) = (escape(&self.exe.to_string_lossy()), escape(&self.arguments));
        let sid = escape(sid);
        format!(
            r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Disk Usage: đo dung lượng vào giờ bạn chọn. Tắt trong app, màn Lịch tự quét.</Description>
  </RegistrationInfo>
  <Triggers>
{triggers}  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{sid}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>{battery}</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>{battery}</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <Enabled>true</Enabled>
    <ExecutionTimeLimit>PT1H</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>{arguments}</Arguments>
    </Exec>
  </Actions>
</Task>
"#
        )
    }

    /// Whether a registered task does what `schedule` says. Windows rewrites
    /// the XML, so only the parts that matter are compared.
    fn matches(&self, schedule: &Schedule, xml: &str) -> bool {
        let mut hours: Vec<&str> = values(xml, "StartBoundary")
            .filter_map(|at| at.split_once('T')?.1.get(..5))
            .collect();
        hours.sort_unstable();
        let wanted: Vec<String> = schedule
            .hours
            .iter()
            .map(|h| format!("{h:02}:00"))
            .collect();
        let settings = values(xml, "Settings").next().unwrap_or_default();
        // Left out by Windows when it equals the default, which is true.
        let battery = values(settings, "DisallowStartIfOnBatteries").next();
        let battery = battery.is_none_or(|v| v == "true");
        let enabled = values(settings, "Enabled").all(|v| v == "true");
        hours == wanted
            && enabled
            && battery == schedule.skip_on_battery
            && self.starts_this(xml)
            && says(xml, "Arguments", &self.arguments)
    }

    fn starts_this(&self, xml: &str) -> bool {
        says(xml, "Command", &self.exe.to_string_lossy())
    }
}

/// Whether the first `tag` holds `wanted`.
fn says(xml: &str, tag: &str, wanted: &str) -> bool {
    let found = values(xml, tag).next();
    found.is_some_and(|v| same_text(&unescape(v), wanted))
}

/// The texts between `<tag>` and `</tag>`.
fn values<'a>(xml: &'a str, tag: &str) -> impl Iterator<Item = &'a str> {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    xml.split(&open)
        .skip(1)
        .filter_map(move |rest| Some(rest.split_once(&close)?.0.trim()))
        .collect::<Vec<_>>()
        .into_iter()
}

/// `schtasks` prints in the old code page of the console, where Vietnamese
/// letters are lost. Everything around them must still agree.
fn same_text(printed: &str, wanted: &str) -> bool {
    let mut pieces = wanted.split(|c: char| !c.is_ascii()).peekable();
    let mut rest = printed;
    if let Some(first) = pieces.next() {
        let Some(after) = rest.strip_prefix(first) else {
            return false;
        };
        rest = after;
    }
    while let Some(piece) = pieces.next() {
        if pieces.peek().is_none() {
            return rest.ends_with(piece);
        }
        let Some(at) = rest.find(piece) else {
            return false;
        };
        rest = &rest[at + piece.len()..];
    }
    rest.is_empty()
}

fn decode(output: &[u8]) -> String {
    if output.starts_with(&[0xff, 0xfe]) || output.get(1) == Some(&0) {
        let units: Vec<u16> = output
            .as_chunks()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(output).into_owned()
}

/// What `schtasks` said, for a person to read.
fn complaint(result: &Output) -> String {
    let text = decode(&result.stderr);
    let text = text.trim();
    if text.is_empty() || text.contains('\u{fffd}') {
        format!("mã {}", result.status.code().unwrap_or(-1))
    } else {
        text.to_owned()
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        // Last, or "&amp;lt;" would turn into "<".
        .replace("&amp;", "&")
}

/// UTF-16 LE with its mark, which is what `schtasks` wants.
fn utf16_file(text: &str) -> Vec<u8> {
    let units = [0xfeff].into_iter().chain(text.encode_utf16());
    units.flat_map(u16::to_le_bytes).collect()
}

/// The account's own name, whatever the environment claims.
pub fn user_name() -> io::Result<String> {
    // UNLEN + 1
    let mut buffer = [0u16; 257];
    let mut size = buffer.len() as u32;
    // SAFETY: the buffer has room for `size` units.
    unsafe { GetUserNameW(Some(PWSTR(buffer.as_mut_ptr())), &mut size) }.map_err(io_error)?;
    Ok(super::from_wide(&buffer))
}

/// `S-1-5-21-…`: stays the same when the account is renamed.
fn user_sid() -> io::Result<String> {
    let mut token = HANDLE::default();
    // SAFETY: the current process' pseudo handle is always valid; `token` is
    // ours to close.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.map_err(io_error)?;
    // Aligned for TOKEN_USER, with room for the longest SID behind it.
    let mut buffer = [0u64; 32];
    let mut size = 0;
    // SAFETY: the token is open and the buffer as large as said.
    let read = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast::<c_void>()),
            size_of_val(&buffer) as u32,
            &mut size,
        )
    };
    // SAFETY: opened above and not used again.
    let _ = unsafe { CloseHandle(token) };
    read.map_err(io_error)?;
    // SAFETY: the call succeeded, so the buffer starts with a TOKEN_USER, and is
    // aligned for one. Its SID points into the same buffer.
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    let mut text = PWSTR::null();
    // SAFETY: the SID is valid as long as `buffer` lives.
    unsafe { ConvertSidToStringSidW(user.User.Sid, &mut text) }.map_err(io_error)?;
    // SAFETY: on success `text` is a null-terminated string.
    let sid = unsafe { text.to_string() };
    // SAFETY: allocated by the call above, freed once.
    unsafe { LocalFree(Some(HLOCAL(text.0.cast::<c_void>()))) };
    sid.map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> NaiveDateTime {
        "2026-12-24T09:05:00".parse().unwrap()
    }

    fn scheduler() -> Scheduler {
        Scheduler {
            name: "DiskUsage-Ánh".into(),
            exe: r"C:\Users\Ánh & Bình\Tải về\DiskUsage.exe".into(),
            arguments: "--background-scan".into(),
            data_dir: PathBuf::new(),
            schtasks: PathBuf::new(),
        }
    }

    fn schedule(hours: &[u8]) -> Schedule {
        Schedule {
            enabled: true,
            hours: hours.to_vec(),
            places: vec![r"D:\".into()],
            ..Schedule::default()
        }
    }

    #[test]
    fn xml_for_no_hour_one_and_all() {
        let all: Vec<u8> = (0..24).collect();
        for hours in [&[][..], &[9], &all] {
            let xml = scheduler().xml(&schedule(hours), "S-1-5-21-1", now());
            assert_eq!(xml.matches("<CalendarTrigger>").count(), hours.len());
            for hour in hours {
                let day = if *hour > 9 { 24 } else { 25 };
                let at = format!("<StartBoundary>2026-12-{day}T{hour:02}:00:00</StartBoundary>");
                assert!(xml.contains(&at));
            }
            assert!(
                xml.contains(r"<Command>C:\Users\Ánh &amp; Bình\Tải về\DiskUsage.exe</Command>")
            );
            assert!(scheduler().matches(&schedule(hours), &xml));
        }
        assert_eq!(unescape(&escape("<a & \"&lt;\">")), "<a & \"&lt;\">");
        let bytes = utf16_file("<é");
        assert_eq!(bytes, [0xff, 0xfe, b'<', 0, 0xe9, 0]);
    }

    #[test]
    fn a_task_that_differs_is_noticed() {
        let xml = scheduler().xml(&schedule(&[9, 21]), "S", now());
        let ours = |xml: &str| scheduler().matches(&schedule(&[9, 21]), xml);
        assert!(ours(&xml));
        // As printed: letters lost, defaults left out, another date.
        let printed = xml
            .replace(['Á', 'ì', 'ả', 'ề'], "?")
            .replace("2026-12-2", "2025-01-0");
        assert!(ours(&printed));
        let shorter = printed.replace(
            "<DisallowStartIfOnBatteries>true</DisallowStartIfOnBatteries>",
            "",
        );
        assert!(ours(&shorter));

        assert!(!scheduler().matches(&schedule(&[9]), &xml));
        assert!(!scheduler().matches(&schedule(&[9, 22]), &xml));
        assert!(!ours(&xml.replace("DiskUsage.exe", "Old.exe")));
        assert!(!ours(&xml.replace(r"C:\Users", r"D:\Users")));
        assert!(!ours(&xml.replace("--background-scan", "--other")));
        let off = "<Enabled>false</Enabled>\n    <ExecutionTimeLimit>";
        assert!(!ours(&xml.replace(
            "<Enabled>true</Enabled>\n    <ExecutionTimeLimit>",
            off
        )));
        let mut on_battery = schedule(&[9, 21]);
        on_battery.skip_on_battery = false;
        assert!(!scheduler().matches(&on_battery, &xml));
    }

    #[test]
    fn lost_letters() {
        assert!(same_text("a?b", "aéb") && same_text("a??b", "aéb"));
        assert!(same_text("ab", "ab") && !same_text("abc", "ab"));
        assert!(!same_text("a?c", "aéb") && !same_text("x?b", "aéb"));
        assert!(same_text("??", "éè") && same_text("a?", "aé"));
    }

    #[test]
    fn knows_who_runs_it() {
        assert!(!user_name().unwrap().is_empty());
        assert!(user_sid().unwrap().starts_with("S-1-"));
    }

    /// Registers a real task under a name of its own and removes it again.
    #[test]
    fn windows_accepts_the_task() {
        let tmp = tempfile::tempdir().unwrap();
        let mut scheduler = Scheduler::new(
            tmp.path().join("Ánh & Bình.exe"),
            tmp.path().join("dữ liệu"),
            true,
        )
        .unwrap();
        scheduler.name = format!("DiskUsage-test-{}", std::process::id());
        struct Remove(Scheduler);
        impl Drop for Remove {
            fn drop(&mut self) {
                let _ = self.0.delete();
            }
        }
        let task = Remove(scheduler.clone());
        // Far enough away not to start during the test.
        let mut wanted = schedule(&[3]);
        let far: NaiveDateTime = "2099-01-01T00:00:00".parse().unwrap();
        assert!(scheduler.registered().unwrap().is_none());
        scheduler.apply_at(&wanted, far).unwrap();
        let first = scheduler.registered().unwrap().unwrap();
        assert!(scheduler.matches(&wanted, &first), "{first}");
        wanted.hours = vec![3, 4];
        wanted.skip_on_battery = false;
        scheduler.apply_at(&wanted, far).unwrap();
        let second = scheduler.registered().unwrap().unwrap();
        assert!(scheduler.matches(&wanted, &second), "{second}");
        // The task of another copy is not ours to remove.
        let mut other = scheduler.clone();
        other.exe = tmp.path().join("other.exe");
        other.remove().unwrap();
        assert!(scheduler.registered().unwrap().is_some());
        scheduler.remove().unwrap();
        assert!(scheduler.registered().unwrap().is_none());
        scheduler.remove().unwrap();
        scheduler.apply_at(&wanted, far).unwrap();
        wanted.enabled = false;
        scheduler.apply_at(&wanted, far).unwrap();
        assert!(scheduler.registered().unwrap().is_none());
        // Nothing left to remove is fine too.
        scheduler.apply_at(&wanted, far).unwrap();
        assert_eq!(
            std::fs::read_dir(tmp.path().join("dữ liệu"))
                .unwrap()
                .count(),
            0
        );
        drop(task);
    }
}
