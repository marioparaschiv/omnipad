//! Model units <-> the protocol's normalized units. Pure: [`SlotSync`] turns each `PadState` into
//! the requests a slot needs, and [`output`] turns a feedback event into a `PadOutput`.

use omnipad_model::{Battery, PadOutput, PadState, Power, Rumble, Touch, TriggerEffect, VirtualKind, button};

use crate::protocol::{
    self, BatteryRequest, BatteryState, Feedback, InputState, MotionKind, MotionState, TouchEvent, TouchState,
    TriggerProgram, buttons as wire,
};

/// Model button index (`SDL_GamepadButton`) -> protocol `button_mask` bit.
const BUTTONS: [(u32, u32); 21] = [
    (button::SOUTH, wire::SOUTH),
    (button::EAST, wire::EAST),
    (button::WEST, wire::WEST),
    (button::NORTH, wire::NORTH),
    (button::BACK, wire::BACK),
    (button::GUIDE, wire::HOME),
    (button::START, wire::START),
    (button::LEFT_STICK, wire::LEFT_STICK),
    (button::RIGHT_STICK, wire::RIGHT_STICK),
    (button::LEFT_SHOULDER, wire::LEFT_SHOULDER),
    (button::RIGHT_SHOULDER, wire::RIGHT_SHOULDER),
    (button::DPAD_UP, wire::DPAD_UP),
    (button::DPAD_DOWN, wire::DPAD_DOWN),
    (button::DPAD_LEFT, wire::DPAD_LEFT),
    (button::DPAD_RIGHT, wire::DPAD_RIGHT),
    (button::MISC1, wire::MISC),
    // The driver reads paddle_1..4 as R4, L4, R5, L5 (steam_controller.cpp), SDL's order.
    (button::RIGHT_PADDLE1, wire::PADDLE_1),
    (button::LEFT_PADDLE1, wire::PADDLE_2),
    (button::RIGHT_PADDLE2, wire::PADDLE_3),
    (button::LEFT_PADDLE2, wire::PADDLE_4),
    (button::TOUCHPAD, wire::TOUCHPAD),
];

pub fn buttons(model: u32) -> u32 {
    BUTTONS.iter().filter(|(bit, _)| model & button::bit(*bit) != 0).fold(0, |mask, (_, w)| mask | w)
}

/// -1..1, +up/right -> i16, +up/right (the protocol's convention; the driver converts per device).
pub fn stick(v: f32) -> i16 {
    (v.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

pub fn trigger(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

pub fn touch_coord(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0).round() as u16
}

/// m/s² -> m/s² × 1000.
pub fn accel_milli(v: f32) -> i32 {
    (f64::from(v) * 1000.0).round() as i32
}

/// rad/s -> deg/s × 1000.
pub fn gyro_milli(v: f32) -> i32 {
    (f64::from(v).to_degrees() * 1000.0).round() as i32
}

pub fn input_state(controller_id: u32, s: &PadState) -> InputState {
    InputState {
        controller_id,
        buttons: buttons(s.buttons),
        left: [stick(s.left_stick[0]), stick(s.left_stick[1])],
        right: [stick(s.right_stick[0]), stick(s.right_stick[1])],
        left_trigger: trigger(s.left_trigger),
        right_trigger: trigger(s.right_trigger),
    }
}

/// `(percent, battery_state)`; an unknown percent is sent as 255, which the driver ignores.
pub fn battery(b: &Battery) -> (u8, BatteryState) {
    let state = match b.power {
        Power::Unknown => BatteryState::Unknown,
        Power::OnBattery => BatteryState::Discharging,
        Power::Charging => BatteryState::Charging,
        Power::Charged => BatteryState::Full,
        Power::Wired => BatteryState::NotCharging,
    };
    (b.percent.map_or(u8::MAX, |p| p.min(100)), state)
}

/// What the driver accepts per profile beyond input state (driver.cpp `begin_state_update`):
/// Xbox has none, Switch Pro has motion and battery, PlayStation and Steam have all three.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Folds {
    pub touch: bool,
    pub motion: bool,
    pub battery: bool,
}

pub fn folds(kind: VirtualKind) -> Folds {
    let (touch, motion) = match kind {
        VirtualKind::XboxSeries | VirtualKind::XboxOne => (false, false),
        VirtualKind::SwitchPro => (false, true),
        VirtualKind::DualShock4 | VirtualKind::DualSense | VirtualKind::SteamController => (true, true),
    };
    Folds { touch, motion, battery: motion }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Input(InputState),
    Touch(TouchState),
    Motion(MotionState),
    Battery(BatteryRequest),
}

impl Request {
    pub fn ioctl(&self) -> u32 {
        match self {
            Request::Input(_) => protocol::IOCTL_SUBMIT_INPUT_STATE,
            Request::Touch(_) => protocol::IOCTL_SUBMIT_TOUCH_STATE,
            Request::Motion(_) => protocol::IOCTL_SUBMIT_MOTION_STATE,
            Request::Battery(_) => protocol::IOCTL_SUBMIT_BATTERY_STATE,
        }
    }

    /// The request's bytes, written into `buf`.
    pub fn encode<'a>(&self, buf: &'a mut [u8; 28]) -> &'a [u8] {
        fn put<const N: usize>(buf: &mut [u8; 28], b: [u8; N]) -> &[u8] {
            buf[..N].copy_from_slice(&b);
            &buf[..N]
        }
        match self {
            Request::Input(r) => put(buf, r.encode()),
            Request::Touch(r) => put(buf, r.encode()),
            Request::Motion(r) => put(buf, r.encode()),
            Request::Battery(r) => put(buf, r.encode()),
        }
    }
}

/// What one slot last sent, so touch, motion and battery go out only on change and touch gets a
/// proper down/move/up lifecycle per contact.
#[derive(Clone, Debug)]
pub struct SlotSync {
    slot: u32,
    kind: VirtualKind,
    /// Position of each contact the driver holds down.
    touch: [Option<(u16, u16)>; 2],
    /// The driver's touch state is unknown (a submit failed): start with `cancel_all`.
    touch_unknown: bool,
    accel: Option<[i32; 3]>,
    gyro: Option<[i32; 3]>,
    battery: Option<(u8, BatteryState)>,
}

impl SlotSync {
    /// A freshly created slot: no contacts down, nothing sent yet.
    pub fn new(slot: u32, kind: VirtualKind) -> SlotSync {
        SlotSync { slot, kind, touch: [None; 2], touch_unknown: false, accel: None, gyro: None, battery: None }
    }

    pub fn kind(&self) -> VirtualKind {
        self.kind
    }

    /// Forget what was sent (after a failed submit), so the next plan resends everything.
    pub fn resync(&mut self) {
        *self = SlotSync { touch_unknown: true, ..SlotSync::new(self.slot, self.kind) };
    }

    /// Appends the requests that bring the driver's slot to `s`: input state always, then touch,
    /// motion and battery when the profile folds them and they changed.
    pub fn plan(&mut self, s: &PadState, out: &mut Vec<Request>) {
        let id = self.slot;
        out.push(Request::Input(input_state(id, s)));
        let folds = folds(self.kind);
        if folds.touch {
            if std::mem::take(&mut self.touch_unknown) {
                let cancel = TouchState { controller_id: id, contact: 0, event: TouchEvent::CancelAll, x: 0, y: 0, pressure: 0 };
                out.push(Request::Touch(cancel));
            }
            for (contact, t) in s.touch.iter().enumerate() {
                if let Some(event) = self.touch_step(contact, t) {
                    out.push(Request::Touch(event));
                }
            }
        }
        if folds.motion {
            let accel = s.accel.map(accel_milli);
            if self.accel.replace(accel) != Some(accel) {
                out.push(Request::Motion(MotionState { controller_id: id, kind: MotionKind::Accelerometer, milli: accel }));
            }
            let gyro = s.gyro.map(gyro_milli);
            if self.gyro.replace(gyro) != Some(gyro) {
                out.push(Request::Motion(MotionState { controller_id: id, kind: MotionKind::Gyroscope, milli: gyro }));
            }
        }
        if folds.battery {
            let b = battery(&s.battery);
            if self.battery.replace(b) != Some(b) {
                out.push(Request::Battery(BatteryRequest { controller_id: id, percent: b.0, state: b.1 }));
            }
        }
    }

    fn touch_step(&mut self, contact: usize, t: &Touch) -> Option<TouchState> {
        let pos = (touch_coord(t.x), touch_coord(t.y));
        let held = &mut self.touch[contact];
        let event = match (*held, t.down) {
            (None, true) => TouchEvent::Down,
            (Some(last), true) if last != pos => TouchEvent::Move,
            (Some(_), false) => TouchEvent::Up,
            _ => return None,
        };
        let (x, y) = if event == TouchEvent::Up { held.expect("held") } else { pos };
        *held = t.down.then_some(pos);
        Some(TouchState { controller_id: self.slot, contact: contact as u8, event, x, y, pressure: 0 })
    }
}

fn effect(p: TriggerProgram) -> TriggerEffect {
    TriggerEffect { mode: p.mode, params: p.params }
}

/// What the game asked for. Types that carry nothing the model expresses (raw reports, Steam
/// haptics and settings) give an empty output.
pub fn output(fb: &Feedback) -> PadOutput {
    let mut out = PadOutput::default();
    match *fb {
        Feedback::Generic { low, high, rgb } => {
            out.rumble = Some(Rumble { low, high });
            out.lightbar = rgb;
        }
        Feedback::XboxRumble { low, high, left_trigger, right_trigger } => {
            out.rumble = Some(Rumble { low, high });
            out.trigger_rumble = Some([left_trigger, right_trigger]);
        }
        Feedback::PlayStation { low, high, rgb, valid, player_leds, mic_led, left, right } => {
            // The event has no rumble-valid bit: its motors are the report's current state.
            out.rumble = Some(Rumble { low, high });
            if valid & protocol::PS_LIGHTBAR_VALID != 0 {
                out.lightbar = Some(rgb);
            }
            if valid & protocol::PS_TRIGGERS_VALID != 0 {
                out.left_trigger = Some(effect(left));
                out.right_trigger = Some(effect(right));
            }
            if valid & protocol::PS_PLAYER_LEDS_VALID != 0 {
                out.player_leds = Some(player_leds & 0x1F);
            }
            if valid & protocol::PS_MIC_LED_VALID != 0 {
                out.mic_led = Some(mic_led);
            }
        }
        Feedback::None
        | Feedback::RawOutputReport { .. }
        | Feedback::SteamHaptic { .. }
        | Feedback::SteamSettings { .. } => {}
    }
    out
}

#[cfg(test)]
#[path = "convert_tests.rs"]
mod tests;
