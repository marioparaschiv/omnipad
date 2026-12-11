//! libvirtualgamepad's wire contract (include/libvirtualgamepad/protocol.h, version 2), byte-exact:
//! packed little-endian structs encoded and decoded field by field, the IOCTL codes, and the
//! profile and error vocabularies. Pure; no I/O.

use omnipad_model::VirtualKind;

use crate::VpadError;

pub const PROTOCOL_VERSION: u16 = 2;
pub const MAX_CONTROLLERS: u32 = 16;

/// The source device's private control interface (never the HID child):
/// {27debbf5-1d1e-4e9c-906d-d104b1418b2b}.
pub const INTERFACE_GUID: (u32, u16, u16, [u8; 8]) =
    (0x27de_bbf5, 0x1d1e, 0x4e9c, [0x90, 0x6d, 0xd1, 0x04, 0xb1, 0x41, 0x8b, 0x2b]);

/// `CTL_CODE(FILE_DEVICE_UNKNOWN, function, METHOD_BUFFERED, FILE_READ_DATA | FILE_WRITE_DATA)`.
pub const fn ctl_code(function: u32) -> u32 {
    const FILE_DEVICE_UNKNOWN: u32 = 0x22;
    const METHOD_BUFFERED: u32 = 0;
    const ACCESS: u32 = 0x1 | 0x2;
    (FILE_DEVICE_UNKNOWN << 16) | (ACCESS << 14) | (function << 2) | METHOD_BUFFERED
}

pub const IOCTL_QUERY_INFO: u32 = ctl_code(0x800);
pub const IOCTL_CREATE_CONTROLLER: u32 = ctl_code(0x801);
pub const IOCTL_DESTROY_CONTROLLER: u32 = ctl_code(0x802);
pub const IOCTL_SUBMIT_INPUT_STATE: u32 = ctl_code(0x803);
pub const IOCTL_POLL_FEEDBACK: u32 = ctl_code(0x804);
pub const IOCTL_SUBMIT_TOUCH_STATE: u32 = ctl_code(0x805);
pub const IOCTL_SUBMIT_MOTION_STATE: u32 = ctl_code(0x806);
pub const IOCTL_SUBMIT_BATTERY_STATE: u32 = ctl_code(0x807);
/// Additive (no protocol bump): older drivers fail it with `ERROR_REVISION_MISMATCH`.
pub const IOCTL_SET_STEAM_CONTROLLER_ATTRIBUTES: u32 = ctl_code(0x808);

/// Win32 codes the client contract speaks (client.h).
pub mod win32 {
    pub const ERROR_INVALID_FUNCTION: u32 = 1;
    pub const ERROR_INVALID_HANDLE: u32 = 6;
    pub const ERROR_INVALID_DATA: u32 = 13;
    pub const ERROR_NOT_READY: u32 = 21;
    pub const ERROR_NOT_SUPPORTED: u32 = 50;
    pub const ERROR_INVALID_PARAMETER: u32 = 87;
    pub const ERROR_BUSY: u32 = 170;
    pub const ERROR_NO_MORE_ITEMS: u32 = 259;
    pub const ERROR_NOT_FOUND: u32 = 1168;
    pub const ERROR_REVISION_MISMATCH: u32 = 1306;
    pub const ERROR_DEVICE_REMOVED: u32 = 1617;
    pub const ERROR_INVALID_USER_BUFFER: u32 = 1784;
}

/// A failed IOCTL's Win32 code as client.cpp reports it, then as our error.
pub fn map_error(code: u32) -> VpadError {
    use win32::*;
    match code {
        // We build every buffer ourselves, so an "invalid" one means another protocol generation.
        ERROR_INVALID_USER_BUFFER | ERROR_REVISION_MISMATCH => VpadError::RevisionMismatch,
        ERROR_BUSY => VpadError::Busy,
        ERROR_DEVICE_REMOVED => VpadError::DeviceRemoved,
        ERROR_NOT_FOUND => VpadError::NotFound,
        ERROR_NOT_SUPPORTED => VpadError::NotSupported,
        other => VpadError::Win32(other),
    }
}

/// `connect`'s result: no control interface at all (client.cpp's initial `ERROR_NOT_FOUND`)
/// means the driver is not installed.
pub fn map_connect_error(code: u32) -> VpadError {
    match code {
        win32::ERROR_NOT_FOUND => VpadError::NotInstalled,
        other => map_error(other),
    }
}

/// `lvg::profile`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Profile {
    GenericHid = 1,
    Xbox360 = 2,
    XboxOne = 3,
    XboxSeries = 4,
    DualShock4 = 5,
    DualSense = 6,
    SwitchPro = 7,
    GenericPid = 8,
    SteamController = 9,
}

impl Profile {
    pub fn from_kind(kind: VirtualKind) -> Profile {
        match kind {
            VirtualKind::XboxSeries => Profile::XboxSeries,
            VirtualKind::XboxOne => Profile::XboxOne,
            VirtualKind::DualShock4 => Profile::DualShock4,
            VirtualKind::DualSense => Profile::DualSense,
            VirtualKind::SwitchPro => Profile::SwitchPro,
            VirtualKind::SteamController => Profile::SteamController,
        }
    }

    pub fn kind(self) -> Option<VirtualKind> {
        Some(match self {
            Profile::XboxSeries => VirtualKind::XboxSeries,
            Profile::XboxOne => VirtualKind::XboxOne,
            Profile::DualShock4 => VirtualKind::DualShock4,
            Profile::DualSense => VirtualKind::DualSense,
            Profile::SwitchPro => VirtualKind::SwitchPro,
            Profile::SteamController => VirtualKind::SteamController,
            Profile::GenericHid | Profile::Xbox360 | Profile::GenericPid => return None,
        })
    }

    /// `profile_bit`.
    pub const fn bit(self) -> u32 {
        1 << (self as u16 - 1)
    }
}

/// The kinds a driver's `available_profiles` mask offers, in [`VirtualKind::ALL`] order.
pub fn kinds_in_mask(mask: u32) -> Vec<VirtualKind> {
    VirtualKind::ALL.into_iter().filter(|k| mask & Profile::from_kind(*k).bit() != 0).collect()
}

/// `button_mask`.
pub mod buttons {
    pub const DPAD_UP: u32 = 0x00_0001;
    pub const DPAD_DOWN: u32 = 0x00_0002;
    pub const DPAD_LEFT: u32 = 0x00_0004;
    pub const DPAD_RIGHT: u32 = 0x00_0008;
    pub const START: u32 = 0x00_0010;
    pub const BACK: u32 = 0x00_0020;
    pub const LEFT_STICK: u32 = 0x00_0040;
    pub const RIGHT_STICK: u32 = 0x00_0080;
    pub const LEFT_SHOULDER: u32 = 0x00_0100;
    pub const RIGHT_SHOULDER: u32 = 0x00_0200;
    pub const HOME: u32 = 0x00_0400;
    pub const SOUTH: u32 = 0x00_1000;
    pub const EAST: u32 = 0x00_2000;
    pub const WEST: u32 = 0x00_4000;
    pub const NORTH: u32 = 0x00_8000;
    pub const PADDLE_1: u32 = 0x01_0000;
    pub const PADDLE_2: u32 = 0x02_0000;
    pub const PADDLE_3: u32 = 0x04_0000;
    pub const PADDLE_4: u32 = 0x08_0000;
    pub const TOUCHPAD: u32 = 0x10_0000;
    pub const MISC: u32 = 0x20_0000;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TouchEvent {
    Hover = 0,
    Down = 1,
    Up = 2,
    Move = 3,
    Cancel = 4,
    CancelAll = 5,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MotionKind {
    Accelerometer = 1,
    Gyroscope = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BatteryState {
    Unknown = 0,
    NotPresent = 1,
    Discharging = 2,
    Charging = 3,
    Full = 4,
    NotCharging = 5,
}

/// Little-endian writer for one fixed-size request, header included.
struct Writer<const N: usize> {
    buf: [u8; N],
    at: usize,
}

impl<const N: usize> Writer<N> {
    /// Starts with `request_header { size: N, version: 2, reserved: 0 }`.
    fn request() -> Self {
        let mut w = Writer { buf: [0; N], at: 0 };
        w.u32(N as u32).u16(PROTOCOL_VERSION).u16(0);
        w
    }

    fn bytes(&mut self, b: &[u8]) -> &mut Self {
        self.buf[self.at..self.at + b.len()].copy_from_slice(b);
        self.at += b.len();
        self
    }
    fn u8(&mut self, v: u8) -> &mut Self {
        self.bytes(&[v])
    }
    fn u16(&mut self, v: u16) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }
    fn i16(&mut self, v: i16) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }
    fn u32(&mut self, v: u32) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }
    fn i32(&mut self, v: i32) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }

    fn finish(&self) -> [u8; N] {
        assert_eq!(self.at, N, "request fields must fill the struct exactly");
        self.buf
    }
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}
fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// `valid_request`: the header names exactly this struct and protocol 2.
fn header_valid(b: &[u8], size: usize) -> bool {
    b.len() == size && u32_at(b, 0) as usize == size && u16_at(b, 4) == PROTOCOL_VERSION && u16_at(b, 6) == 0
}

/// `query_info_request` (8 bytes): the device-wide handshake.
pub fn query_info_request() -> [u8; 8] {
    Writer::<8>::request().finish()
}

/// `controller_id_request` (12 bytes): destroy and poll_feedback.
pub fn controller_id_request(controller_id: u32) -> [u8; 12] {
    Writer::<12>::request().u32(controller_id).finish()
}

/// `create_controller_request` (16 bytes).
pub fn create_controller_request(controller_id: u32, profile: Profile) -> [u8; 16] {
    Writer::<16>::request().u32(controller_id).u16(profile as u16).u16(0).finish()
}

pub const QUERY_INFO_RESPONSE_SIZE: usize = 28;
pub const FEEDBACK_EVENT_SIZE: usize = 48;

/// `query_info_response`, accepted only as client.cpp's `query_info` accepts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryInfo {
    pub min_version: u16,
    pub max_version: u16,
    pub profiles: u32,
    pub features: u32,
    pub max_controllers: u32,
}

impl QueryInfo {
    /// Anything but a well-formed protocol-2 device answer is the other generation
    /// (`ERROR_REVISION_MISMATCH`), including non-zero counters on the device query.
    pub fn decode(b: &[u8]) -> Result<QueryInfo, VpadError> {
        if !header_valid(b, QUERY_INFO_RESPONSE_SIZE) {
            return Err(VpadError::RevisionMismatch);
        }
        let info = QueryInfo {
            min_version: u16_at(b, 8),
            max_version: u16_at(b, 10),
            profiles: u32_at(b, 12),
            features: u32_at(b, 16),
            max_controllers: u32_at(b, 20),
        };
        let counters = u32_at(b, 24);
        if info.min_version > PROTOCOL_VERSION
            || info.max_version < PROTOCOL_VERSION
            || info.max_controllers == 0
            || info.max_controllers > MAX_CONTROLLERS
            || counters != 0
        {
            return Err(VpadError::RevisionMismatch);
        }
        Ok(info)
    }
}

/// `input_state_request` (28 bytes). Sticks positive up/right, triggers 0..255.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputState {
    pub controller_id: u32,
    pub buttons: u32,
    pub left: [i16; 2],
    pub right: [i16; 2],
    pub left_trigger: u8,
    pub right_trigger: u8,
}

impl InputState {
    pub fn encode(&self) -> [u8; 28] {
        Writer::<28>::request()
            .u32(self.controller_id)
            .u32(self.buttons)
            .i16(self.left[0])
            .i16(self.left[1])
            .i16(self.right[0])
            .i16(self.right[1])
            .u8(self.left_trigger)
            .u8(self.right_trigger)
            .u16(0)
            .finish()
    }
}

/// `touch_state_request` (22 bytes). Coordinates and pressure 0..65535.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TouchState {
    pub controller_id: u32,
    pub contact: u8,
    pub event: TouchEvent,
    pub x: u16,
    pub y: u16,
    pub pressure: u16,
}

impl TouchState {
    pub fn encode(&self) -> [u8; 22] {
        Writer::<22>::request()
            .u32(self.controller_id)
            .u8(self.contact)
            .u8(self.event as u8)
            .u16(self.x)
            .u16(self.y)
            .u16(self.pressure)
            .u16(0)
            .finish()
    }
}

/// `motion_state_request` (28 bytes). Accel m/s² × 1000, gyro deg/s × 1000.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotionState {
    pub controller_id: u32,
    pub kind: MotionKind,
    pub milli: [i32; 3],
}

impl MotionState {
    pub fn encode(&self) -> [u8; 28] {
        Writer::<28>::request()
            .u32(self.controller_id)
            .u8(self.kind as u8)
            .bytes(&[0; 3])
            .i32(self.milli[0])
            .i32(self.milli[1])
            .i32(self.milli[2])
            .finish()
    }
}

/// `battery_state_request` (16 bytes). `percent` above 100 leaves the level unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatteryRequest {
    pub controller_id: u32,
    pub percent: u8,
    pub state: BatteryState,
}

impl BatteryRequest {
    pub fn encode(&self) -> [u8; 16] {
        Writer::<16>::request().u32(self.controller_id).u8(self.percent).u8(self.state as u8).u16(0).finish()
    }
}

/// `steam_controller_attribute_flags`: which fields of [`SteamAttributes`] the driver applies.
pub const SC_ATTR_FIRMWARE_BUILD_TIME: u32 = 0x01;
pub const SC_ATTR_BOOTLOADER_BUILD_TIME: u32 = 0x02;

/// `steam_controller_attributes_request` (80 bytes): the firmware a Steam Controller slot reports
/// to Steam (GET_ATTRIBUTES_VALUES). Steam offers a firmware update when the build times are older
/// than the firmware it ships. Only flagged fields change; the strings stay the driver's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SteamAttributes {
    pub controller_id: u32,
    pub flags: u32,
    pub firmware_build_time: u32,
    pub bootloader_build_time: u32,
}

impl SteamAttributes {
    /// Build times far past any firmware Steam ships (2038-01-19, the largest positive i32 Unix
    /// time), so Steam never offers to update a controller that does not exist.
    pub fn spoofed_current(controller_id: u32) -> SteamAttributes {
        SteamAttributes {
            controller_id,
            flags: SC_ATTR_FIRMWARE_BUILD_TIME | SC_ATTR_BOOTLOADER_BUILD_TIME,
            firmware_build_time: 0x7FFF_FFFF,
            bootloader_build_time: 0x7FFF_FFFF,
        }
    }

    pub fn encode(&self) -> [u8; 80] {
        Writer::<80>::request()
            .u32(self.controller_id)
            .u32(self.flags)
            .u32(self.firmware_build_time)
            .u32(self.bootloader_build_time)
            .u32(0) // board_revision
            .u32(0) // capabilities
            .bytes(&[0; 48]) // build_id, unit_serial, board_serial
            .finish()
    }
}

/// `trigger_effect_feedback`: a DualSense adaptive-trigger program.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TriggerProgram {
    pub mode: u8,
    pub params: [u8; 10],
}

pub const PS_LIGHTBAR_VALID: u8 = 0x01;
pub const PS_TRIGGERS_VALID: u8 = 0x02;
pub const PS_PLAYER_LEDS_VALID: u8 = 0x04;
pub const PS_MIC_LED_VALID: u8 = 0x08;

/// `feedback_event`'s payload by `feedback_type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feedback {
    None,
    /// `generic_rumble_rgb` (1) and, with `rgb: None`, `generic_rumble` (3).
    Generic { low: u16, high: u16, rgb: Option<[u8; 3]> },
    /// `raw_output_report` (2).
    RawOutputReport { operation: u8, report_id: u8, data: [u8; 12], len: u8 },
    /// `xbox_rumble` (4).
    XboxRumble { low: u16, high: u16, left_trigger: u16, right_trigger: u16 },
    /// `playstation_output` (5); `valid` holds the `PS_*_VALID` bits.
    PlayStation {
        low: u16,
        high: u16,
        rgb: [u8; 3],
        valid: u8,
        player_leds: u8,
        mic_led: u8,
        left: TriggerProgram,
        right: TriggerProgram,
    },
    /// `steam_haptic` (6): the host's haptic report, id first.
    SteamHaptic { len: u8, report: [u8; 12] },
    /// `steam_settings` (7).
    SteamSettings { command: u8, count: u8, triples: [u8; 27] },
}

/// `feedback_payload_size`; `None` for a type this protocol does not define.
pub fn feedback_payload_size(feedback_type: u16) -> Option<u16> {
    Some(match feedback_type {
        0 => 0,
        1 | 3 => 8,
        2 => 16,
        4 => 8,
        5 => 32,
        6 => 16,
        7 => 32,
        _ => return None,
    })
}

fn trigger_at(p: &[u8], at: usize) -> TriggerProgram {
    let mut params = [0; 10];
    params.copy_from_slice(&p[at + 1..at + 11]);
    TriggerProgram { mode: p[at], params }
}

impl Feedback {
    /// Decodes one 48-byte `feedback_event` with client.cpp's validation: exact size, valid
    /// header, the polled slot, a known type, and a payload size equal to that type's struct.
    /// Anything else is `ERROR_INVALID_DATA`.
    pub fn decode(b: &[u8], controller_id: u32) -> Result<Feedback, VpadError> {
        let invalid = Err(VpadError::Win32(win32::ERROR_INVALID_DATA));
        if !header_valid(b, FEEDBACK_EVENT_SIZE) || u32_at(b, 8) != controller_id {
            return invalid;
        }
        let ty = u16_at(b, 12);
        let size = u16_at(b, 14);
        if size > 32 || feedback_payload_size(ty) != Some(size) {
            return invalid;
        }
        let p = &b[16..48];
        let arr12 = |at: usize| -> [u8; 12] { p[at..at + 12].try_into().expect("12 bytes") };
        Ok(match ty {
            0 => Feedback::None,
            1 | 3 => Feedback::Generic {
                low: u16_at(p, 0),
                high: u16_at(p, 2),
                rgb: (ty == 1).then(|| [p[4], p[5], p[6]]),
            },
            2 => Feedback::RawOutputReport { operation: p[0], report_id: p[1], len: p[2], data: arr12(4) },
            4 => Feedback::XboxRumble {
                low: u16_at(p, 0),
                high: u16_at(p, 2),
                left_trigger: u16_at(p, 4),
                right_trigger: u16_at(p, 6),
            },
            5 => Feedback::PlayStation {
                low: u16_at(p, 0),
                high: u16_at(p, 2),
                rgb: [p[4], p[5], p[6]],
                valid: p[7],
                player_leds: p[8],
                mic_led: p[9],
                left: trigger_at(p, 10),
                right: trigger_at(p, 21),
            },
            6 => Feedback::SteamHaptic { len: p[0], report: arr12(4) },
            7 => Feedback::SteamSettings {
                command: p[0],
                count: p[1],
                triples: p[5..32].try_into().expect("27 bytes"),
            },
            _ => unreachable!("feedback_payload_size rejected unknown types"),
        })
    }
}

#[cfg(test)]
#[path = "protocol_tests.rs"]
mod tests;
