//! What a user configures per pad (and later per game). `omnipad-core` evaluates it.

use serde::{Deserialize, Serialize};

use crate::{TriggerEffect, VirtualKind};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    /// The pad games see. `None` passes the physical pad through untouched (no virtual pad).
    pub virtual_kind: Option<VirtualKind>,
    pub left_stick: StickSettings,
    pub right_stick: StickSettings,
    pub left_trigger: TriggerSettings,
    pub right_trigger: TriggerSettings,
    /// Applied in order; a source bit with no entry keeps its own position.
    pub buttons: Vec<ButtonMap>,
    pub gyro: GyroSettings,
    /// Lightbar colour to show while no game sets one.
    pub lightbar: Option<[u8; 3]>,
    /// Forward the game's rumble, lights and trigger programs to the physical pad.
    pub forward_feedback: bool,
    /// Executable names (`game.exe`) that switch to this profile when focused.
    pub games: Vec<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            name: "Default".into(),
            virtual_kind: Some(VirtualKind::XboxSeries),
            left_stick: StickSettings::default(),
            right_stick: StickSettings::default(),
            left_trigger: TriggerSettings::default(),
            right_trigger: TriggerSettings::default(),
            buttons: Vec::new(),
            gyro: GyroSettings::default(),
            lightbar: None,
            forward_feedback: true,
            games: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StickSettings {
    /// Radial dead zone, 0..1 of full deflection.
    pub deadzone: f32,
    /// Deflection at or past this reads as full, 0..1.
    pub outer: f32,
    /// Response exponent: 1 linear, >1 finer near centre.
    pub curve: f32,
    pub invert_x: bool,
    pub invert_y: bool,
}

impl Default for StickSettings {
    fn default() -> Self {
        StickSettings {
            deadzone: 0.05,
            outer: 1.0,
            curve: 1.0,
            invert_x: false,
            invert_y: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TriggerSettings {
    pub deadzone: f32,
    pub outer: f32,
    /// A user trigger program, sent when the game sets none (DualSense only).
    pub effect: Option<TriggerEffect>,
}

impl Default for TriggerSettings {
    fn default() -> Self {
        TriggerSettings {
            deadzone: 0.0,
            outer: 1.0,
            effect: None,
        }
    }
}

/// `from` (a [`crate::button`] index) drives every bit in `to` (a bitset; 0 disables it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ButtonMap {
    pub from: u32,
    pub to: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GyroMode {
    #[default]
    Off,
    /// Gyro adds to the right stick.
    RightStick,
    /// Gyro adds to the left stick.
    LeftStick,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GyroSettings {
    pub mode: GyroMode,
    /// Stick deflection per degree/second.
    pub sensitivity: f32,
    /// Gyro only while this button (a [`crate::button`] index) is held; `None` always on.
    pub hold_button: Option<u32>,
    pub invert_x: bool,
    pub invert_y: bool,
}

impl Default for GyroSettings {
    fn default() -> Self {
        GyroSettings {
            mode: GyroMode::Off,
            sensitivity: 0.02,
            hold_button: None,
            invert_x: false,
            invert_y: false,
        }
    }
}
