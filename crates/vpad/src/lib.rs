//! Virtual controllers through libvirtualgamepad (github.com/nonary/libvirtualgamepad, MIT):
//! a UMDF2 driver on Windows' Virtual HID Framework, driven by METHOD_BUFFERED IOCTLs on its
//! private control device. Wire protocol version 2.
//!
//! Threading contract: a [`Driver`] is used from one thread at a time (`Send`, not `Sync`).
//! Every call is one synchronous, non-blocking IOCTL; [`Driver::poll_feedback`] never waits.

use omnipad_model::{PadOutput, PadState, VirtualKind};

pub mod convert;
pub mod protocol;
#[cfg(windows)]
mod win;
#[cfg(windows)]
use win as sys;

use convert::{Request, SlotSync};
use protocol::{Feedback, Profile, QueryInfo, win32};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VpadError {
    /// Not Windows.
    Unsupported,
    /// The driver's control device is not present.
    NotInstalled,
    /// Driver speaks another protocol version.
    RevisionMismatch,
    /// Slot occupied or still stopping; retry with backoff.
    Busy,
    /// Machine slept or the device restarted: destroy then create the slot again.
    DeviceRemoved,
    NotFound,
    NotSupported,
    Win32(u32),
}

impl std::fmt::Display for VpadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriverInfo {
    pub max_slots: u32,
    pub kinds: Vec<VirtualKind>,
}

/// Off Windows there is no device: `connect` fails, so no `Driver` is ever built.
#[cfg(not(windows))]
mod sys {
    use crate::VpadError;
    use crate::protocol::QueryInfo;

    pub enum Device {}

    impl Device {
        pub fn ioctl(&mut self, _code: u32, _input: &[u8], _output: &mut [u8]) -> Result<usize, u32> {
            match *self {}
        }
    }

    pub fn connect() -> Result<(Device, QueryInfo), VpadError> {
        Err(VpadError::Unsupported)
    }
}

/// One open connection to the driver. It owns the slots it creates; dropping it closes the
/// handle, and the driver then frees them.
pub struct Driver {
    dev: sys::Device,
    info: QueryInfo,
    slots: Vec<Option<SlotSync>>,
    requests: Vec<Request>,
}

impl Driver {
    /// Find and open the driver's control device and handshake.
    pub fn connect() -> Result<Driver, VpadError> {
        let (dev, info) = sys::connect()?;
        Ok(Driver { dev, info, slots: vec![None; info.max_controllers as usize], requests: Vec::new() })
    }

    pub fn info(&self) -> DriverInfo {
        DriverInfo { max_slots: self.info.max_controllers, kinds: protocol::kinds_in_mask(self.info.profiles) }
    }

    /// The raw handshake: protocol range, profile and feature masks.
    pub fn query_info(&self) -> QueryInfo {
        self.info
    }

    fn check_slot(&self, slot: u32) -> Result<usize, VpadError> {
        if slot < self.info.max_controllers {
            Ok(slot as usize)
        } else {
            Err(VpadError::Win32(win32::ERROR_INVALID_PARAMETER))
        }
    }

    fn ioctl(&mut self, code: u32, input: &[u8], output: &mut [u8]) -> Result<usize, VpadError> {
        self.dev.ioctl(code, input, output).map_err(protocol::map_error)
    }

    pub fn create(&mut self, slot: u32, kind: VirtualKind) -> Result<(), VpadError> {
        let index = self.check_slot(slot)?;
        let profile = Profile::from_kind(kind);
        if self.info.profiles & profile.bit() == 0 {
            return Err(VpadError::NotSupported);
        }
        self.ioctl(protocol::IOCTL_CREATE_CONTROLLER, &protocol::create_controller_request(slot, profile), &mut [])?;
        self.slots[index] = Some(SlotSync::new(slot, kind));
        if kind == VirtualKind::SteamController {
            // Report current firmware so Steam does not offer an update the virtual pad cannot
            // take. Best effort: a driver without the request keeps its captured (older) times.
            let _ = self.set_steam_attributes(&protocol::SteamAttributes::spoofed_current(slot));
        }
        Ok(())
    }

    /// Set the firmware a Steam Controller slot reports to Steam. `RevisionMismatch` from a
    /// driver that predates the request; `NotSupported` for another kind of slot.
    pub fn set_steam_attributes(&mut self, attributes: &protocol::SteamAttributes) -> Result<(), VpadError> {
        self.check_slot(attributes.controller_id)?;
        self.ioctl(protocol::IOCTL_SET_STEAM_CONTROLLER_ATTRIBUTES, &attributes.encode(), &mut [])?;
        Ok(())
    }

    pub fn destroy(&mut self, slot: u32) -> Result<(), VpadError> {
        let index = self.check_slot(slot)?;
        self.slots[index] = None;
        self.ioctl(protocol::IOCTL_DESTROY_CONTROLLER, &protocol::controller_id_request(slot), &mut [])?;
        Ok(())
    }

    /// Send `state` to the slot: buttons/sticks/triggers every call; touch, motion and battery
    /// when the slot's kind supports them and they changed since the last call for this slot.
    pub fn submit(&mut self, slot: u32, state: &PadState) -> Result<(), VpadError> {
        let index = self.check_slot(slot)?;
        let Some(sync) = self.slots[index].as_mut() else { return Err(VpadError::NotFound) };
        let mut requests = std::mem::take(&mut self.requests);
        requests.clear();
        sync.plan(state, &mut requests);
        let mut buf = [0u8; 28];
        let mut result = Ok(());
        for request in &requests {
            if let Err(e) = self.dev.ioctl(request.ioctl(), request.encode(&mut buf), &mut []) {
                result = Err(protocol::map_error(e));
                break;
            }
        }
        if result.is_err()
            && let Some(sync) = self.slots[index].as_mut()
        {
            // Some requests may not have landed: resend everything next time.
            sync.resync();
        }
        self.requests = requests;
        result
    }

    /// The newest raw feedback event for the slot, or `None` when nothing is new.
    pub fn poll_event(&mut self, slot: u32) -> Result<Option<Feedback>, VpadError> {
        self.check_slot(slot)?;
        let mut event = [0u8; protocol::FEEDBACK_EVENT_SIZE];
        match self.dev.ioctl(protocol::IOCTL_POLL_FEEDBACK, &protocol::controller_id_request(slot), &mut event) {
            Ok(n) => Feedback::decode(&event[..n], slot).map(Some),
            Err(win32::ERROR_NO_MORE_ITEMS) => Ok(None),
            Err(e) => Err(protocol::map_error(e)),
        }
    }

    /// The newest output a game sent this slot, or `None` when nothing is new.
    pub fn poll_feedback(&mut self, slot: u32) -> Result<Option<PadOutput>, VpadError> {
        Ok(self.poll_event(slot)?.map(|fb| convert::output(&fb)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn connect_is_unsupported_off_windows() {
        assert!(matches!(Driver::connect(), Err(VpadError::Unsupported)));
    }

    #[test]
    fn driver_is_send() {
        fn send<T: Send>() {}
        send::<Driver>();
    }
}
