//! Non-Windows stand-in: physical input is Windows-only.

use std::time::Duration;

use omnipad_model::{PadId, PadInfo, PadOutput, PadState};

use crate::{InputError, InputEvent};

pub struct Host;

impl Host {
    pub fn new() -> Result<Host, InputError> {
        Err(InputError::Unsupported)
    }

    pub fn wait(&mut self, timeout: Duration) -> Vec<InputEvent> {
        std::thread::sleep(timeout);
        Vec::new()
    }

    pub fn pads(&self) -> Vec<PadId> {
        Vec::new()
    }

    pub fn info(&self, _pad: PadId) -> Option<&PadInfo> {
        None
    }

    pub fn state(&self, _pad: PadId) -> Option<&PadState> {
        None
    }

    pub fn path(&self, _pad: PadId) -> Option<&str> {
        None
    }

    pub fn apply(&mut self, _pad: PadId, _out: &PadOutput) -> Result<(), InputError> {
        Ok(())
    }
}
