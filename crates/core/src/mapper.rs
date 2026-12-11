//! Per-frame profile evaluation: sticks, triggers, button remaps and gyro.

use omnipad_model::{ButtonMap, GyroMode, GyroSettings, PadState, Profile, StickSettings, TriggerSettings};

/// Per-pad mapping state that persists between frames. Every current rule is stateless, so it is
/// empty; it stays the place for gyro smoothing, toggles and turbo phase.
#[derive(Debug, Default)]
pub struct Mapper {}

impl Mapper {
    pub fn new() -> Self {
        Mapper::default()
    }

    /// The state the virtual pad should receive for `raw` under `profile`. `dt` is seconds since
    /// the previous call for this pad.
    pub fn map(&mut self, profile: &Profile, raw: &PadState, dt: f32) -> PadState {
        let _ = dt;
        let mut out = *raw;
        out.left_stick = stick(&profile.left_stick, raw.left_stick);
        out.right_stick = stick(&profile.right_stick, raw.right_stick);
        out.left_trigger = trigger(&profile.left_trigger, raw.left_trigger);
        out.right_trigger = trigger(&profile.right_trigger, raw.right_trigger);
        out.buttons = remap(&profile.buttons, raw.buttons);
        if let Some(delta) = gyro_deflection(&profile.gyro, raw) {
            let target = match profile.gyro.mode {
                GyroMode::Off => None,
                GyroMode::RightStick => Some(&mut out.right_stick),
                GyroMode::LeftStick => Some(&mut out.left_stick),
            };
            if let Some(target) = target {
                *target = clamp_unit([target[0] + delta[0], target[1] + delta[1]]);
            }
        }
        out
    }
}

/// `value` mapped from `lo..hi` onto `0..1`, clamped. A degenerate range acts as a step at `lo`.
fn rescale(value: f32, lo: f32, hi: f32) -> f32 {
    if hi <= lo {
        return if value > lo { 1.0 } else { 0.0 };
    }
    ((value - lo) / (hi - lo)).clamp(0.0, 1.0)
}

/// Radial dead zone and outer clamp, rescaled so output magnitude runs 0..1 continuously, then
/// the response curve on magnitude, then inversion. Direction is preserved.
fn stick(s: &StickSettings, raw: [f32; 2]) -> [f32; 2] {
    let [x, y] = raw;
    let len = x.hypot(y);
    if !len.is_finite() || len <= 0.0 {
        return [0.0, 0.0];
    }
    let mut mag = rescale(len, s.deadzone.max(0.0), s.outer.min(1.0));
    if s.curve > 0.0 && s.curve != 1.0 {
        mag = mag.powf(s.curve);
    }
    let scale = mag / len;
    let mut out = [x * scale, y * scale];
    if s.invert_x {
        out[0] = -out[0];
    }
    if s.invert_y {
        out[1] = -out[1];
    }
    out
}

fn trigger(t: &TriggerSettings, raw: f32) -> f32 {
    if !raw.is_finite() {
        return 0.0;
    }
    rescale(raw, t.deadzone.max(0.0), t.outer.min(1.0))
}

/// Every mapped source bit is cleared and its pressed state ORed onto its `to` bits; unmapped
/// bits keep their position.
fn remap(maps: &[ButtonMap], raw: u32) -> u32 {
    let mut out = raw;
    for m in maps.iter().filter(|m| m.from < 32) {
        out &= !(1 << m.from);
    }
    for m in maps.iter().filter(|m| m.from < 32) {
        if raw & (1 << m.from) != 0 {
            out |= m.to;
        }
    }
    out
}

/// Stick deflection the gyro adds this frame, or `None` when gyro is off or not held.
///
/// SDL's gyro is right-handed with +x right, +y up, +z toward the player, so turning the pad
/// right is negative yaw (`gyro[1]`) and tilting its far edge up is positive pitch (`gyro[0]`).
/// Turning right moves the stick right and tilting up moves it up (+y up).
fn gyro_deflection(g: &GyroSettings, raw: &PadState) -> Option<[f32; 2]> {
    if g.mode == GyroMode::Off {
        return None;
    }
    if let Some(hold) = g.hold_button
        && (hold >= 32 || !raw.pressed(hold))
    {
        return None;
    }
    let [pitch, yaw, _] = raw.gyro;
    let mut x = -yaw.to_degrees() * g.sensitivity;
    let mut y = pitch.to_degrees() * g.sensitivity;
    if g.invert_x {
        x = -x;
    }
    if g.invert_y {
        y = -y;
    }
    (x.is_finite() && y.is_finite()).then_some([x, y])
}

fn clamp_unit([x, y]: [f32; 2]) -> [f32; 2] {
    let len = x.hypot(y);
    if len > 1.0 { [x / len, y / len] } else { [x, y] }
}
