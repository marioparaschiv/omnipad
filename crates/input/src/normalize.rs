//! Pure conversions from SDL's raw values to the model's units (see `omnipad_model` crate docs).
//! No SDL types here, so every rule is unit-tested on any OS.

use omnipad_model::{Battery, Connection, PadKind, Power, Touch};

/// The SDL gamepad type, mirrored so the mapping stays testable without SDL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdlType {
    Unknown,
    Xbox360,
    XboxOne,
    Ps4,
    Ps5,
    SwitchPro,
    JoyConLeft,
    JoyConRight,
    JoyConPair,
    Steam,
    Other,
}

/// SDL's power state, mirrored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdlPower {
    Unknown,
    OnBattery,
    NoBattery,
    Charging,
    Charged,
}

/// SDL's joystick connection state, mirrored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdlConnection {
    Unknown,
    Wired,
    Wireless,
}

const SONY: u16 = 0x054c;
const VALVE: u16 = 0x28de;
const DUALSENSE_EDGE_PID: u16 = 0x0df2;
/// The 2026 Steam Controller: wired, Bluetooth LE and its dongle.
const STEAM_2026_PIDS: [u16; 3] = [0x1302, 0x1303, 0x1304];

/// A stick axis (`-32768..=32767`) as `-1..=1`.
pub fn axis(v: i16) -> f32 {
    (v as f32 / 32767.0).clamp(-1.0, 1.0)
}

/// A stick from SDL's (+y down) axes to the model's +y up.
pub fn stick(x: i16, y: i16) -> [f32; 2] {
    [axis(x), -axis(y)]
}

/// A trigger axis (`0..=32767`) as `0..=1`.
pub fn trigger(v: i16) -> f32 {
    (v as f32 / 32767.0).clamp(0.0, 1.0)
}

/// Bit `i` set when `pressed(i)`, for SDL buttons `0..count` (model bit index = SDL button).
pub fn buttons(count: u32, mut pressed: impl FnMut(u32) -> bool) -> u32 {
    (0..count.min(32)).filter(|&i| pressed(i)).fold(0, |acc, i| acc | (1 << i))
}

pub fn touch(down: bool, x: f32, y: f32) -> Touch {
    Touch { down, x: x.clamp(0.0, 1.0), y: y.clamp(0.0, 1.0) }
}

pub fn battery(state: SdlPower, percent: i32) -> Battery {
    let power = match state {
        SdlPower::Unknown => Power::Unknown,
        SdlPower::OnBattery => Power::OnBattery,
        SdlPower::NoBattery => Power::Wired,
        SdlPower::Charging => Power::Charging,
        SdlPower::Charged => Power::Charged,
    };
    let percent = (0..=100).contains(&percent).then_some(percent as u8);
    Battery { percent, power }
}

pub fn connection(state: SdlConnection) -> Connection {
    match state {
        SdlConnection::Wired => Connection::Usb,
        SdlConnection::Wireless => Connection::Bluetooth,
        SdlConnection::Unknown => Connection::Unknown,
    }
}

pub fn kind(ty: SdlType, vid: u16, pid: u16) -> PadKind {
    match ty {
        _ if vid == VALVE && STEAM_2026_PIDS.contains(&pid) => PadKind::SteamController2026,
        SdlType::Ps5 if vid == SONY && pid == DUALSENSE_EDGE_PID => PadKind::DualSenseEdge,
        SdlType::Ps5 => PadKind::DualSense,
        SdlType::Ps4 => PadKind::DualShock4,
        SdlType::SwitchPro => PadKind::SwitchPro,
        SdlType::JoyConLeft => PadKind::JoyConLeft,
        SdlType::JoyConRight => PadKind::JoyConRight,
        SdlType::JoyConPair => PadKind::JoyConPair,
        SdlType::Xbox360 => PadKind::Xbox360,
        SdlType::XboxOne => PadKind::XboxOne,
        SdlType::Steam => PadKind::SteamController,
        SdlType::Unknown | SdlType::Other if vid == VALVE => PadKind::SteamController,
        SdlType::Unknown | SdlType::Other => PadKind::Generic,
    }
}

/// Whether a pad of `kind` takes DualSense effect packets (adaptive triggers, raw player LEDs).
pub fn is_dualsense(kind: PadKind) -> bool {
    matches!(kind, PadKind::DualSense | PadKind::DualSenseEdge)
}

/// Player LED bits (DualSense layout) as an SDL player index for pads that only take an index:
/// one lit LED is player 1, two are player 2, ...; none is "no player" (-1).
pub fn player_index(leds: u8) -> i32 {
    (leds & 0x1f).count_ones() as i32 - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sticks_are_unit_range_with_y_up() {
        assert_eq!(stick(0, 0), [0.0, 0.0]);
        assert_eq!(stick(32767, -32768), [1.0, 1.0]);
        assert_eq!(stick(-32768, 32767), [-1.0, -1.0]);
        assert!((axis(16384) - 0.5).abs() < 0.001);
    }

    #[test]
    fn triggers_are_zero_to_one() {
        assert_eq!(trigger(0), 0.0);
        assert_eq!(trigger(32767), 1.0);
        assert_eq!(trigger(-5), 0.0);
    }

    #[test]
    fn button_bit_is_sdl_index() {
        let bits = buttons(26, |i| i == 0 || i == 15 || i == 25);
        assert_eq!(bits, 1 | 1 << 15 | 1 << 25);
        assert_eq!(buttons(3, |_| true), 0b111);
    }

    #[test]
    fn touch_is_clamped() {
        assert_eq!(touch(true, 1.2, -0.1), Touch { down: true, x: 1.0, y: 0.0 });
    }

    #[test]
    fn battery_maps_power_and_percent() {
        assert_eq!(battery(SdlPower::OnBattery, 55), Battery { percent: Some(55), power: Power::OnBattery });
        assert_eq!(battery(SdlPower::NoBattery, -1), Battery { percent: None, power: Power::Wired });
        assert_eq!(battery(SdlPower::Unknown, 101).percent, None);
    }

    #[test]
    fn connection_maps() {
        assert_eq!(connection(SdlConnection::Wired), Connection::Usb);
        assert_eq!(connection(SdlConnection::Wireless), Connection::Bluetooth);
    }

    #[test]
    fn kinds_from_type_and_ids() {
        assert_eq!(kind(SdlType::Ps5, SONY, 0x0ce6), PadKind::DualSense);
        assert_eq!(kind(SdlType::Ps5, SONY, 0x0df2), PadKind::DualSenseEdge);
        assert_eq!(kind(SdlType::Ps4, SONY, 0x09cc), PadKind::DualShock4);
        assert_eq!(kind(SdlType::Other, VALVE, 0x1102), PadKind::SteamController);
        assert_eq!(kind(SdlType::Unknown, 0x1234, 1), PadKind::Generic);
        assert_eq!(kind(SdlType::XboxOne, 0x045e, 0x0b13), PadKind::XboxOne);
    }

    #[test]
    fn the_2026_steam_controller_is_told_apart_by_product_id() {
        for pid in [0x1302, 0x1303, 0x1304] {
            assert_eq!(kind(SdlType::Steam, VALVE, pid), PadKind::SteamController2026);
            assert_eq!(kind(SdlType::Unknown, VALVE, pid), PadKind::SteamController2026);
        }
        assert_eq!(kind(SdlType::Steam, VALVE, 0x1142), PadKind::SteamController);
        assert_eq!(kind(SdlType::Other, 0x1234, 0x1302), PadKind::Generic);
    }

    #[test]
    fn player_index_counts_lit_leds() {
        assert_eq!(player_index(0), -1);
        assert_eq!(player_index(0b00100), 0);
        assert_eq!(player_index(0b01010), 1);
        assert_eq!(player_index(0b11111), 4);
    }
}
