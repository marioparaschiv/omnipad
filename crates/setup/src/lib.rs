//! One-click setup: installs what omnipad needs (the virtual pad driver, HidHide) and hides the
//! physical pads, behind a single UAC prompt.
//!
//! The app relaunches its own executable elevated (`omnipad.exe --setup <log> [--driver]
//! [--hidhide] [--configure]`). That process ([`child_main`]) feeds `setup.ps1` to PowerShell on
//! stdin, so no script file exists that an unelevated process could swap, and copies its output
//! into the log. The app's [`Job`] reads the log back and parses the `@@ <step> <state> <text>`
//! progress lines into a [`Progress`].
//!
//! Threading: a [`Job`] runs on a worker thread of its own. It shares one `Mutex<Progress>` with
//! the UI, locked only to assign or clone, and calls `wake` after unlocking. Every wait in the
//! worker is bounded.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use omnipad_model::{DriverStatus, HiderStatus};

#[cfg(not(windows))]
mod other;
#[cfg(windows)]
mod win;
#[cfg(not(windows))]
use other as sys;
#[cfg(windows)]
use win as sys;
#[cfg(test)]
mod tests;

pub use sys::{hider_status, open_log, restart_windows};

/// The script, embedded so the setup never runs a file from disk.
pub const SCRIPT: &str = include_str!("setup.ps1");

/// What a setup run installs or configures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub driver: bool,
    pub hidhide: bool,
    /// Let omnipad through HidHide and hide the physical pads.
    pub configure: bool,
}

impl Plan {
    /// What's missing, judging by the service's last look.
    pub fn needed(driver: &DriverStatus, hider: &HiderStatus) -> Plan {
        Plan {
            driver: matches!(driver, DriverStatus::NotInstalled | DriverStatus::Error(_)),
            hidhide: *hider == HiderStatus::NotInstalled,
            configure: matches!(hider, HiderStatus::NotInstalled | HiderStatus::Inactive),
        }
    }

    pub fn is_empty(&self) -> bool {
        !(self.driver || self.hidhide || self.configure)
    }

    /// The elevated process's arguments after `--setup <log>`.
    pub fn flags(&self) -> Vec<&'static str> {
        [(self.driver, "--driver"), (self.hidhide, "--hidhide"), (self.configure, "--configure")]
            .into_iter()
            .filter_map(|(on, flag)| on.then_some(flag))
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Driver,
    HidHide,
    Hide,
}

impl Step {
    pub const ALL: [Step; 3] = [Step::Driver, Step::HidHide, Step::Hide];

    fn index(self) -> usize {
        self as usize
    }

    fn from_wire(s: &str) -> Option<Step> {
        match s {
            "driver" => Some(Step::Driver),
            "hidhide" => Some(Step::HidHide),
            "hide" => Some(Step::Hide),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepState {
    /// Not part of this run: already in place.
    NotNeeded,
    /// Part of this run, not reached yet.
    Waiting,
    Running(String),
    Done(String),
    /// Done, takes effect after a restart.
    Reboot(String),
    /// Found already in place.
    Skipped(String),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ok { reboot: bool },
    Failed(String),
    /// The UAC prompt was declined; nothing changed.
    Cancelled,
}

/// A setup run as the UI shows it. `done` is `None` while it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub plan: Plan,
    /// Indexed like [`Step::ALL`].
    pub steps: [StepState; 3],
    pub done: Option<Outcome>,
    pub log: Option<PathBuf>,
}

impl Progress {
    pub fn new(plan: Plan) -> Progress {
        let state = |on: bool| if on { StepState::Waiting } else { StepState::NotNeeded };
        Progress {
            plan,
            steps: [state(plan.driver), state(plan.hidhide), state(plan.configure)],
            done: None,
            log: None,
        }
    }

    pub fn step(&self, step: Step) -> &StepState {
        &self.steps[step.index()]
    }

    /// `plan`'s progress after the log `text` (the whole log so far).
    pub fn parse(plan: Plan, text: &str) -> Progress {
        let mut p = Progress::new(plan);
        for line in text.lines() {
            if let Some(rest) = line.trim_end().strip_prefix("@@ ") {
                p.apply(rest);
            }
        }
        p
    }

    fn apply(&mut self, line: &str) {
        let mut parts = line.splitn(3, ' ');
        let (Some(step), Some(state)) = (parts.next(), parts.next()) else { return };
        let text = parts.next().unwrap_or("").to_owned();
        if step == "done" {
            self.done = Some(Outcome::Ok { reboot: state == "reboot" });
            return;
        }
        if state == "fail" {
            // The script stops at its first failure.
            self.done = Some(Outcome::Failed(text.clone()));
        }
        let Some(step) = Step::from_wire(step) else { return };
        let slot = &mut self.steps[step.index()];
        *slot = match state {
            "start" => StepState::Running(text),
            "ok" => StepState::Done(text),
            "reboot" => StepState::Reboot(text),
            "skip" => StepState::Skipped(text),
            "fail" => StepState::Failed(text),
            _ => return,
        };
    }
}

/// A setup run in progress. Dropping it detaches the worker; the elevated process finishes on
/// its own.
pub struct Job {
    progress: Arc<Mutex<Progress>>,
}

impl Job {
    /// Start `plan` elevated. Windows shows its UAC prompt; `wake` runs (from the worker, with
    /// no lock held) whenever [`Job::progress`] changes, and must return at once.
    pub fn start(plan: Plan, wake: impl Fn() + Send + 'static) -> Job {
        let progress = Arc::new(Mutex::new(Progress::new(plan)));
        let shared = progress.clone();
        let publish = move |p: Progress| {
            *shared.lock().unwrap_or_else(|e| e.into_inner()) = p;
            wake();
        };
        std::thread::Builder::new()
            .name("omnipad-setup".into())
            .spawn(move || sys::run_elevated(plan, &publish))
            .expect("spawn setup thread");
        Job { progress }
    }

    pub fn progress(&self) -> Progress {
        self.progress.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// Call first thing in `main`: when this process is the elevated setup (`--setup <log>
/// [--driver] [--hidhide] [--configure] [--dry-run] [--uninstall]`), runs it and returns the exit
/// code to exit with. `None` for a normal launch.
pub fn child_main() -> Option<i32> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("--setup") {
        return None;
    }
    Some(match script_switches(args) {
        Some((log, switches)) => sys::run_script(&log, &switches),
        None => 2,
    })
}

/// The log path and the script's switches from the arguments after `--setup`.
fn script_switches(mut args: impl Iterator<Item = String>) -> Option<(PathBuf, String)> {
    let log = PathBuf::from(args.next()?);
    let mut switches = String::new();
    for arg in args {
        switches.push_str(match arg.as_str() {
            "--driver" => " -Driver",
            "--hidhide" => " -HidHide",
            "--configure" => " -Configure",
            "--dry-run" => " -DryRun",
            "--uninstall" => " -Uninstall",
            _ => return None,
        });
    }
    Some((log, switches))
}

#[cfg_attr(not(windows), allow(dead_code))]
/// The one line PowerShell reads on stdin: decode the embedded script and run it.
fn script_command(switches: &str, app_path: &str) -> String {
    format!(
        "[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); \
         & ([ScriptBlock]::Create([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{}')))){switches} -AppPath '{}'\n",
        base64(SCRIPT.as_bytes()),
        app_path.replace('\'', "''"),
    )
}

#[cfg_attr(not(windows), allow(dead_code))]
fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

#[cfg_attr(not(windows), allow(dead_code))]
/// `%ProgramData%\omnipad`, where the script keeps its downloads, logs and HidHide marker.
fn work_dir() -> PathBuf {
    let base = std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    base.join("omnipad")
}

#[cfg_attr(not(windows), allow(dead_code))]
/// Whether `exe` is listed in the marker the script writes after configuring HidHide for it.
fn listed(marker: &str, exe: &str) -> bool {
    let exe = exe.to_lowercase();
    marker.trim_start_matches('\u{feff}').lines().any(|l| l.trim().to_lowercase() == exe)
}
