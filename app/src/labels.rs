//! Human-readable names and decoded values for model types.

use omnipad_model::button as b;
use omnipad_model::{
    Battery, Connection, PadKind, PadView, Power, TriggerEffect, VirtualKind, VirtualStatus,
    VirtualView,
};
use omnipad_ui::{Family, Status};

/// Short product name for the sidebar and header; a generic pad keeps its own name.
pub fn display_name(pad: &PadView) -> String {
    let name = match pad.info.kind {
        PadKind::DualSense => "DualSense",
        PadKind::DualSenseEdge => "DualSense Edge",
        PadKind::DualShock4 => "DualShock 4",
        PadKind::SwitchPro => "Switch Pro Controller",
        PadKind::JoyConLeft => "Joy-Con (L)",
        PadKind::JoyConRight => "Joy-Con (R)",
        PadKind::JoyConPair => "Joy-Con pair",
        PadKind::Xbox360 => "Xbox 360 Controller",
        PadKind::XboxOne => "Xbox Controller",
        PadKind::SteamController => "Steam Controller",
        PadKind::SteamController2026 => "Steam Controller (2026)",
        PadKind::Generic => return pad.info.name.clone(),
    };
    name.to_owned()
}

/// The family a virtual pad presents as.
pub fn virtual_family(kind: VirtualKind) -> Family {
    match kind {
        VirtualKind::XboxSeries | VirtualKind::XboxOne => Family::Xbox,
        VirtualKind::DualShock4 | VirtualKind::DualSense => Family::PlayStation,
        VirtualKind::SwitchPro => Family::Nintendo,
        VirtualKind::SteamController => Family::Steam,
    }
}

/// Button name as printed on this family's pads.
pub fn button(family: Family, bit: u32) -> &'static str {
    match (family, bit) {
        (Family::PlayStation, b::SOUTH) => "Cross",
        (Family::PlayStation, b::EAST) => "Circle",
        (Family::PlayStation, b::WEST) => "Square",
        (Family::PlayStation, b::NORTH) => "Triangle",
        (Family::PlayStation, b::BACK) => "Create",
        (Family::PlayStation, b::GUIDE) => "PS",
        (Family::PlayStation, b::START) => "Options",
        (Family::PlayStation, b::MISC1) => "Mic",
        (Family::PlayStation, b::LEFT_SHOULDER) => "L1",
        (Family::PlayStation, b::RIGHT_SHOULDER) => "R1",
        (Family::Nintendo, b::SOUTH) => "B",
        (Family::Nintendo, b::EAST) => "A",
        (Family::Nintendo, b::WEST) => "Y",
        (Family::Nintendo, b::NORTH) => "X",
        (Family::Nintendo, b::BACK) => "Minus",
        (Family::Nintendo, b::GUIDE) => "Home",
        (Family::Nintendo, b::START) => "Plus",
        (Family::Nintendo, b::MISC1) => "Capture",
        (Family::Nintendo, b::LEFT_SHOULDER) => "L",
        (Family::Nintendo, b::RIGHT_SHOULDER) => "R",
        (_, b::SOUTH) => "A",
        (_, b::EAST) => "B",
        (_, b::WEST) => "X",
        (_, b::NORTH) => "Y",
        (_, b::BACK) => "View",
        (_, b::GUIDE) => "Guide",
        (_, b::START) => "Menu",
        (_, b::MISC1) => "Share",
        (_, b::LEFT_SHOULDER) => "LB",
        (_, b::RIGHT_SHOULDER) => "RB",
        (_, b::DPAD_UP) => "Up",
        (_, b::DPAD_DOWN) => "Down",
        (_, b::DPAD_LEFT) => "Left",
        (_, b::DPAD_RIGHT) => "Right",
        (_, other) => b::name(other),
    }
}

/// Trigger names as printed: L2/R2, ZL/ZR or LT/RT.
pub fn triggers(family: Family) -> (&'static str, &'static str) {
    match family {
        Family::PlayStation => ("L2", "R2"),
        Family::Nintendo => ("ZL", "ZR"),
        _ => ("LT", "RT"),
    }
}

pub fn connection(c: Connection) -> &'static str {
    match c {
        Connection::Usb => "USB",
        Connection::Bluetooth => "Bluetooth",
        Connection::Unknown => "Connected",
    }
}

pub fn battery(bat: Battery) -> Option<String> {
    let pct = bat.percent.map(|p| format!("{p}%"));
    match (bat.power, pct) {
        (Power::Wired, _) => Some("Wired".into()),
        (Power::Charged, _) => Some("Charged".into()),
        (Power::Charging, Some(p)) => Some(format!("{p} charging")),
        (Power::Charging, None) => Some("Charging".into()),
        (_, Some(p)) => Some(p),
        (_, None) => None,
    }
}

/// DualSense trigger program name for a mode byte.
pub fn trigger_mode(mode: u8) -> &'static str {
    match mode {
        0x00 | 0x05 => "Off",
        0x01 => "Resistance",
        0x02 => "Trigger",
        0x06 => "Vibration",
        0x21 => "Feedback",
        0x22 => "Bow",
        0x23 => "Galloping",
        0x25 => "Weapon",
        0x26 => "Vibration",
        0x27 => "Machine",
        0xfc => "Calibration",
        _ => "Custom",
    }
}

/// Where a DualSense trigger program pushes back: `(start, end, strength)`, each `0..=1`.
/// `None` for programs without a resistance zone (vibration, off, unknown).
pub fn trigger_zone(e: TriggerEffect) -> Option<(f32, f32, f32)> {
    let p = e.params;
    let zones = u16::from_le_bytes([p[0], p[1]]) & 0x3ff;
    let span = || {
        let first = zones.trailing_zeros() as f32;
        let last = (15 - zones.leading_zeros()) as f32;
        (first / 10.0, (last + 1.0) / 10.0)
    };
    match e.mode {
        // Simple resistance: start position and force.
        0x01 => Some((p[0] as f32 / 255.0, 1.0, p[1] as f32 / 255.0)),
        // Simple trigger: start, end and force.
        0x02 => Some((
            p[0] as f32 / 255.0,
            (p[1] as f32 / 255.0).max(p[0] as f32 / 255.0),
            p[2] as f32 / 255.0,
        )),
        // Feedback: per-zone 3-bit strengths packed after the zone mask; report their peak.
        0x21 if zones != 0 => {
            let packed = u32::from_le_bytes([p[2], p[3], p[4], p[5]]);
            let peak = (0..10)
                .filter(|i| zones & (1 << i) != 0)
                .map(|i| (packed >> (3 * i)) & 7)
                .max()
                .unwrap_or(0);
            let (s, end) = span();
            Some((s, end, (peak + 1) as f32 / 8.0))
        }
        // Weapon: the mask marks the start and end zones; strength is one byte, 0..=7.
        0x25 if zones != 0 => {
            let (s, end) = span();
            Some((s, end, ((p[2] & 7) + 1) as f32 / 8.0))
        }
        _ => None,
    }
}

/// What the virtual pad is doing, as a status and a short phrase.
pub fn virtual_status(v: Option<&VirtualView>) -> (Status, String) {
    match v {
        None => (Status::Idle, "Passthrough".into()),
        Some(v) => match &v.status {
            VirtualStatus::Active => (Status::Ok, format!("Active · slot {}", v.slot + 1)),
            VirtualStatus::Pending(_) => (Status::Pending, "Starting".into()),
            VirtualStatus::Error(_) => (Status::Danger, "Failed".into()),
        },
    }
}
