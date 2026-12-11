//! Windows: the elevated relaunch and its progress, the elevated side running the script, and
//! HidHide's state.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use omnipad_model::HiderStatus;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, ERROR_SERVICE_DOES_NOT_EXIST, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS, SERVICE_RUNNING,
    SERVICE_STATUS,
};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

use crate::{Outcome, Plan, Progress, script_command, work_dir};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const POLL_MS: u32 = 250;
/// The longest omnipad waits for a run, downloads included.
const LIMIT: Duration = Duration::from_secs(20 * 60);

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}

pub fn hider_status() -> HiderStatus {
    match service_running("HidHide") {
        Err(ERROR_SERVICE_DOES_NOT_EXIST) => return HiderStatus::NotInstalled,
        Err(code) => return HiderStatus::Error(format!("can't query HidHide's service (Windows error {code})")),
        Ok(false) => return HiderStatus::Error("HidHide isn't running; restart Windows to finish installing it".into()),
        Ok(true) => {}
    }
    let marker = std::fs::read(work_dir().join("hidhide-apps.txt")).unwrap_or_default();
    match std::env::current_exe() {
        Ok(exe) if crate::listed(&String::from_utf8_lossy(&marker), &exe.to_string_lossy()) => HiderStatus::Active,
        _ => HiderStatus::Inactive,
    }
}

fn service_running(name: &str) -> Result<bool, u32> {
    let name = wide(OsStr::new(name));
    // SAFETY: SCM calls on handles opened and closed here; `status` outlives the query.
    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return Err(GetLastError());
        }
        let svc = OpenServiceW(scm, name.as_ptr(), SERVICE_QUERY_STATUS);
        let result = if svc.is_null() {
            Err(GetLastError())
        } else {
            let mut status: SERVICE_STATUS = std::mem::zeroed();
            let r = if QueryServiceStatus(svc, &mut status) != 0 { Ok(status.dwCurrentState == SERVICE_RUNNING) } else { Err(GetLastError()) };
            CloseServiceHandle(svc);
            r
        };
        CloseServiceHandle(scm);
        result
    }
}

/// The worker: relaunch elevated, then follow the log until the process exits.
pub(crate) fn run_elevated(plan: Plan, publish: &dyn Fn(Progress)) {
    let finish = |outcome: Outcome| {
        let mut p = Progress::new(plan);
        p.done = Some(outcome);
        publish(p);
    };
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => return finish(Outcome::Failed(format!("Can't find omnipad's own executable: {e}"))),
    };
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let log = work_dir().join("logs").join(format!("setup-{stamp}-{}.log", std::process::id()));
    let mut params = format!("--setup \"{}\"", log.display());
    for flag in plan.flags() {
        params.push(' ');
        params.push_str(flag);
    }
    let process = match run_as_admin(&exe, &params) {
        Ok(h) => h,
        Err(ERROR_CANCELLED) => return finish(Outcome::Cancelled),
        Err(code) => return finish(Outcome::Failed(format!("Windows couldn't start the setup (error {code})"))),
    };
    let started = Instant::now();
    let mut last: Option<Progress> = None;
    loop {
        // SAFETY: `process` stays open until the CloseHandle below.
        let exited = unsafe { WaitForSingleObject(process, POLL_MS) } == WAIT_OBJECT_0;
        let text = std::fs::read(&log).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let mut p = Progress::parse(plan, &text);
        p.log = Some(log.clone());
        if exited || started.elapsed() > LIMIT {
            if p.done.is_none() {
                p.done = Some(Outcome::Failed(if exited {
                    format!("Setup stopped before finishing (exit code {})", exit_code(process))
                } else {
                    "Setup is taking too long. It may still finish in the background.".into()
                }));
            }
            publish(p);
            break;
        }
        if last.as_ref() != Some(&p) {
            last = Some(p.clone());
            publish(p);
        }
    }
    // SAFETY: opened by ShellExecuteExW for us; closed once.
    unsafe { CloseHandle(process) };
}

fn exit_code(process: HANDLE) -> u32 {
    let mut code = 0u32;
    // SAFETY: `process` is a valid process handle and `code` outlives the call.
    unsafe { GetExitCodeProcess(process, &mut code) };
    code
}

/// ShellExecuteExW "runas": the UAC prompt, then the process handle. Blocks until answered.
fn run_as_admin(exe: &Path, params: &str) -> Result<HANDLE, u32> {
    let verb = wide(OsStr::new("runas"));
    let file = wide(exe.as_os_str());
    let params = wide(OsStr::new(params));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: params.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    // SAFETY: every pointer in `info` points into a buffer that outlives the call.
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        return Err(unsafe { GetLastError() });
    }
    if info.hProcess.is_null() { Err(0) } else { Ok(info.hProcess) }
}

/// The elevated side: PowerShell reads the script on stdin; its output goes to `log_path`,
/// which opens at the first line (the script makes its folder admin-only before printing).
pub(crate) fn run_script(log_path: &Path, switches: &str) -> i32 {
    let mut log: Option<File> = None;
    let mut write = |line: &str| {
        if log.is_none() {
            if let Some(dir) = log_path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            log = File::create(log_path).ok();
        }
        if let Some(f) = log.as_mut() {
            let _ = write!(f, "{line}\r\n");
            let _ = f.flush();
        }
    };
    match powershell(switches, &mut write) {
        Ok(code) => code,
        Err(e) => {
            write(&format!("@@ setup fail Couldn't run PowerShell: {e}"));
            1
        }
    }
}

fn powershell(switches: &str, write: &mut dyn FnMut(&str)) -> io::Result<i32> {
    let exe = std::env::current_exe()?;
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let mut child = Command::new(root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    let mut stdin = child.stdin.take().expect("piped stdin");
    stdin.write_all(script_command(switches, &exe.to_string_lossy()).as_bytes())?;
    drop(stdin);
    let mut stderr = child.stderr.take().expect("piped stderr");
    let errors = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf);
        buf
    });
    let mut out = BufReader::new(child.stdout.take().expect("piped stdout"));
    let mut line = Vec::new();
    while out.read_until(b'\n', &mut line)? > 0 {
        write(String::from_utf8_lossy(&line).trim_end());
        line.clear();
    }
    let status = child.wait()?;
    let errors = errors.join().unwrap_or_default();
    for l in String::from_utf8_lossy(&errors).lines().filter(|l| !l.trim().is_empty()) {
        write(&format!("stderr: {l}"));
    }
    Ok(status.code().unwrap_or(1))
}

pub fn open_log(log: &Path) -> io::Result<()> {
    Command::new("notepad.exe").arg(log).spawn().map(drop)
}

pub fn restart_windows() -> io::Result<()> {
    Command::new("shutdown.exe").args(["/r", "/t", "0"]).creation_flags(CREATE_NO_WINDOW).spawn().map(drop)
}
