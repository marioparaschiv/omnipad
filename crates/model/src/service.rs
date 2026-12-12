//! What the service publishes to the UI ([`Snapshot`]) and what the UI asks of it ([`Command`]).

use serde::{Deserialize, Serialize};

use crate::{PadId, PadInfo, PadOutput, PadState, Profile, VirtualKind};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum DriverStatus {
    /// Not looked yet.
    #[default]
    Unknown,
    /// libvirtualgamepad's control device is absent.
    NotInstalled,
    Ready {
        max_slots: u32,
        kinds: Vec<VirtualKind>,
    },
    /// Present but unusable (wrong protocol, access denied, ...).
    Error(String),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum HiderStatus {
    #[default]
    Unknown,
    NotInstalled,
    /// Physical pads are hidden from games; our process is allowed through.
    Active,
    Inactive,
    Error(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum VirtualStatus {
    Active,
    /// Waiting to retry (slot busy, driver restarting, machine resumed).
    Pending(String),
    Error(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VirtualView {
    pub kind: VirtualKind,
    pub slot: u32,
    pub status: VirtualStatus,
}

/// One physical pad as the UI shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PadView {
    pub info: PadInfo,
    /// As the pad reports it.
    pub raw: PadState,
    /// After the profile: what the virtual pad receives.
    pub mapped: PadState,
    /// Latest of everything games sent the virtual pad.
    pub game_output: PadOutput,
    pub virtual_pad: Option<VirtualView>,
    pub profile: String,
}

/// The whole service state, published whole (latest wins).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// Increases with every publish.
    pub seq: u64,
    pub driver: DriverStatus,
    pub hider: HiderStatus,
    /// Why physical input is unavailable, if it is.
    pub input_error: Option<String>,
    pub pads: Vec<PadView>,
    /// Every saved profile, whole, so the UI can edit them.
    pub profiles: Vec<Profile>,
    /// Input frames processed per second, for the status bar.
    pub rate_hz: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Command {
    /// Use profile `name` for `pad`.
    UseProfile {
        pad: PadId,
        name: String,
    },
    /// Create or replace a profile.
    SaveProfile(Profile),
    DeleteProfile(String),
    /// Short rumble on the physical pad, to find which one it is.
    Identify(PadId),
    /// Re-scan for the driver and pads now instead of at the next retry.
    Rescan,
    Shutdown,
}
