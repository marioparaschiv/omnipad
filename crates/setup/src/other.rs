//! Not Windows: nothing to set up. Lets the app build and run its scenes elsewhere.

use std::io;
use std::path::Path;

use omnipad_model::HiderStatus;

use crate::{Outcome, Plan, Progress};

pub fn hider_status() -> HiderStatus {
    HiderStatus::Error("HidHide is Windows-only".into())
}

pub(crate) fn run_elevated(plan: Plan, publish: &dyn Fn(Progress)) {
    let mut p = Progress::new(plan);
    p.done = Some(Outcome::Failed("Setup runs on Windows only".into()));
    publish(p);
}

pub(crate) fn run_script(_log: &Path, _switches: &str) -> i32 {
    eprintln!("omnipad: setup runs on Windows only");
    1
}

pub fn open_log(_log: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

pub fn restart_windows() -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}
