//! The vocabulary every other crate shares. Plain data only: no I/O, no threads, no platform code.
//!
//! Conventions (every crate relies on them, so they are fixed here):
//! - Sticks are `-1.0..=1.0`, **+x right, +y up**. Input backends convert from their device's
//!   convention (SDL and HID are +y down); output backends convert to theirs.
//! - Triggers are `0.0..=1.0`.
//! - Gyro is radians/second, accel is metres/second², both in SDL's axis convention.
//! - Buttons are a `u32` bitset whose bit index equals `SDL_GamepadButton` (see [`button`]).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

pub mod button;
mod profile;
mod service;

pub use profile::{ButtonMap, GyroMode, GyroSettings, Profile, StickSettings, TriggerSettings};
pub use service::{
    Command, DriverStatus, HiderStatus, PadView, Snapshot, VirtualStatus, VirtualView,
};

/// A physical pad for as long as it stays connected (SDL's joystick instance id).
pub type PadId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PadKind {
    DualSense,
    DualSenseEdge,
    DualShock4,
    SwitchPro,
    JoyConLeft,
    JoyConRight,
    JoyConPair,
    Xbox360,
    XboxOne,
    /// The original 2015 Steam Controller.
    SteamController,
    /// The 2026 Steam Controller (codename Triton).
    SteamController2026,
    Generic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Connection {
    Usb,
    Bluetooth,
    #[default]
    Unknown,
}

/// What a physical pad can do, as its backend reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caps {
    pub gyro: bool,
    pub accel: bool,
    pub touchpad: bool,
    pub rumble: bool,
    pub trigger_rumble: bool,
    pub rgb_led: bool,
    pub player_leds: bool,
    /// DualSense trigger programs ([`TriggerEffect`]).
    pub adaptive_triggers: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PadInfo {
    pub id: PadId,
    pub kind: PadKind,
    pub name: String,
    pub connection: Connection,
    pub vid: u16,
    pub pid: u16,
    pub serial: Option<String>,
    pub caps: Caps,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Touch {
    pub down: bool,
    /// 0..=1 across the touchpad, origin top-left.
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Power {
    #[default]
    Unknown,
    OnBattery,
    Charging,
    Charged,
    Wired,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battery {
    pub percent: Option<u8>,
    pub power: Power,
}

/// One pad's whole input at one instant, normalized (see the crate docs for units).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PadState {
    pub buttons: u32,
    pub left_stick: [f32; 2],
    pub right_stick: [f32; 2],
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub gyro: [f32; 3],
    pub accel: [f32; 3],
    pub touch: [Touch; 2],
    pub battery: Battery,
}

impl PadState {
    pub fn pressed(&self, bit: u32) -> bool {
        self.buttons & (1 << bit) != 0
    }
}

/// Two motors, `low` is the heavy/left one. Full scale is `u16::MAX`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rumble {
    pub low: u16,
    pub high: u16,
}

/// A DualSense adaptive-trigger program exactly as the output report carries it: mode byte
/// (0x00 off, 0x01 feedback, 0x02 weapon, 0x06 vibration, or the extended 0x2x modes) and its
/// ten parameter bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerEffect {
    pub mode: u8,
    pub params: [u8; 10],
}

/// Output for a pad: what a game sent a virtual pad, or what we send a physical one. `None`
/// fields mean "leave as is".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PadOutput {
    pub rumble: Option<Rumble>,
    /// Xbox impulse triggers, left then right.
    pub trigger_rumble: Option<[u16; 2]>,
    pub lightbar: Option<[u8; 3]>,
    /// DualSense player LED bits 0..=4.
    pub player_leds: Option<u8>,
    /// 0 off, 1 on, 2 pulse.
    pub mic_led: Option<u8>,
    pub left_trigger: Option<TriggerEffect>,
    pub right_trigger: Option<TriggerEffect>,
}

impl PadOutput {
    /// Overlay `newer`'s set fields onto `self`, so `self` holds the latest of each.
    pub fn merge(&mut self, newer: &PadOutput) {
        macro_rules! take { ($($f:ident),*) => { $(if newer.$f.is_some() { self.$f = newer.$f; })* } }
        take!(
            rumble,
            trigger_rumble,
            lightbar,
            player_leds,
            mic_led,
            left_trigger,
            right_trigger
        );
    }

    pub fn is_empty(&self) -> bool {
        *self == PadOutput::default()
    }
}

/// The controller a game sees. Each maps to one libvirtualgamepad profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VirtualKind {
    XboxSeries,
    XboxOne,
    DualShock4,
    DualSense,
    SwitchPro,
    SteamController,
}

impl VirtualKind {
    pub const ALL: [VirtualKind; 6] = [
        VirtualKind::XboxSeries,
        VirtualKind::XboxOne,
        VirtualKind::DualShock4,
        VirtualKind::DualSense,
        VirtualKind::SwitchPro,
        VirtualKind::SteamController,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VirtualKind::XboxSeries => "Xbox Series",
            VirtualKind::XboxOne => "Xbox One",
            VirtualKind::DualShock4 => "DualShock 4",
            VirtualKind::DualSense => "DualSense",
            VirtualKind::SwitchPro => "Switch Pro",
            VirtualKind::SteamController => "Steam Controller",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_keeps_old_fields_and_takes_new_ones() {
        let mut out = PadOutput {
            lightbar: Some([1, 2, 3]),
            player_leds: Some(4),
            ..Default::default()
        };
        out.merge(&PadOutput {
            lightbar: Some([9, 9, 9]),
            rumble: Some(Rumble { low: 1, high: 2 }),
            ..Default::default()
        });
        assert_eq!(out.lightbar, Some([9, 9, 9]));
        assert_eq!(out.player_leds, Some(4));
        assert_eq!(out.rumble, Some(Rumble { low: 1, high: 2 }));
    }
}
