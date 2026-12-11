//! Physical controllers through SDL3.
//!
//! Threading contract: an [`InputHost`] is created, used and dropped on ONE thread (the service
//! thread). It is deliberately `!Send`. Every method returns promptly; only [`InputHost::wait`]
//! may block, and never longer than its timeout.

use std::time::Duration;

use omnipad_model::{PadId, PadInfo, PadOutput, PadState};

// The pure modules are only called by the Windows backend; their tests run everywhere.
#[cfg_attr(not(windows), allow(dead_code))]
mod ds5;
#[cfg_attr(not(windows), path = "unsupported.rs")]
mod host;
#[cfg_attr(not(windows), allow(dead_code))]
mod normalize;
#[cfg_attr(not(windows), allow(dead_code))]
mod virtual_filter;
#[cfg(windows)]
mod xusb;

#[derive(Clone, Debug, PartialEq)]
pub enum InputEvent {
    Added(PadInfo),
    Removed(PadId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputError {
    /// Not Windows.
    Unsupported,
    Sdl(String),
}

impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InputError::Unsupported => f.write_str("physical input is Windows-only"),
            InputError::Sdl(e) => write!(f, "SDL: {e}"),
        }
    }
}

impl std::error::Error for InputError {}

pub struct InputHost {
    host: host::Host,
    _not_send: std::marker::PhantomData<*const ()>,
}

impl InputHost {
    /// Start SDL's gamepad subsystem on the calling thread. Pads already connected are reported
    /// as [`InputEvent::Added`] by the first [`InputHost::wait`].
    pub fn new() -> Result<InputHost, InputError> {
        Ok(InputHost { host: host::Host::new()?, _not_send: std::marker::PhantomData })
    }

    /// Pump SDL until an event arrives or `timeout` passes, then return hotplug changes since the
    /// last call. Pad states are current after this returns. Virtual pads (ours or any other
    /// virtual-gamepad driver's) are never reported.
    pub fn wait(&mut self, timeout: Duration) -> Vec<InputEvent> {
        self.host.wait(timeout)
    }

    pub fn pads(&self) -> Vec<PadId> {
        self.host.pads()
    }

    pub fn info(&self, pad: PadId) -> Option<&PadInfo> {
        self.host.info(pad)
    }

    pub fn state(&self, pad: PadId) -> Option<&PadState> {
        self.host.state(pad)
    }

    /// SDL's device path for the pad (a HID interface path, or `XInput#n`), for diagnostics.
    pub fn path(&self, pad: PadId) -> Option<&str> {
        self.host.path(pad)
    }

    /// Apply the set fields of `out` to the physical pad. Unsupported fields are ignored.
    /// Fields equal to what was last applied are not re-sent; a rumble lasts until changed.
    pub fn apply(&mut self, pad: PadId, out: &PadOutput) -> Result<(), InputError> {
        self.host.apply(pad, out)
    }
}
