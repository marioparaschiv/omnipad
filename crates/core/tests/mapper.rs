use omnipad_core::Mapper;
use omnipad_model::button::{self, bit};
use omnipad_model::{ButtonMap, GyroMode, GyroSettings, PadState, Profile, StickSettings, TriggerSettings};

const EPS: f32 = 1e-5;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < EPS
}

fn map(profile: &Profile, raw: PadState) -> PadState {
    Mapper::new().map(profile, &raw, 0.004)
}

fn with_left(s: StickSettings) -> Profile {
    Profile { left_stick: s, ..Profile::default() }
}

fn left(profile: &Profile, x: f32, y: f32) -> [f32; 2] {
    map(profile, PadState { left_stick: [x, y], ..Default::default() }).left_stick
}

fn stick(deadzone: f32, outer: f32, curve: f32) -> StickSettings {
    StickSettings { deadzone, outer, curve, invert_x: false, invert_y: false }
}

#[test]
fn stick_inside_dead_zone_reads_zero() {
    let p = with_left(stick(0.2, 1.0, 1.0));
    assert_eq!(left(&p, 0.1, 0.1), [0.0, 0.0]);
    assert_eq!(left(&p, 0.0, 0.2), [0.0, 0.0]);
}

#[test]
fn dead_zone_is_radial_not_per_axis() {
    // 0.15 on x alone is inside, but with 0.15 on y too the magnitude (0.212) leaves the zone.
    let p = with_left(stick(0.2, 1.0, 1.0));
    assert_eq!(left(&p, 0.15, 0.0), [0.0, 0.0]);
    let out = left(&p, 0.15, 0.15);
    assert!(out[0] > 0.0 && close(out[0], out[1]));
}

#[test]
fn rescale_is_continuous_at_dead_zone_edge_and_reaches_full_at_outer() {
    let p = with_left(stick(0.2, 0.9, 1.0));
    let just_out = left(&p, 0.2 + 1e-4, 0.0);
    assert!(just_out[0] > 0.0 && just_out[0] < 1e-3);
    assert!(close(left(&p, 0.55, 0.0)[0], 0.5));
    assert!(close(left(&p, 0.9, 0.0)[0], 1.0));
    assert!(close(left(&p, 1.0, 0.0)[0], 1.0));
}

#[test]
fn rescale_preserves_direction() {
    let p = with_left(stick(0.1, 1.0, 1.0));
    let [x, y] = left(&p, -0.3, 0.4); // magnitude 0.5
    assert!(close(x / y, -0.75));
    assert!(close(x.hypot(y), (0.5 - 0.1) / 0.9));
}

#[test]
fn outer_clamps_diagonals_to_unit_circle() {
    let p = with_left(stick(0.0, 0.8, 1.0));
    let [x, y] = left(&p, 0.9, 0.9);
    assert!(close(x.hypot(y), 1.0));
    assert!(close(x, y));
}

#[test]
fn curve_applies_to_magnitude() {
    let p = with_left(stick(0.0, 1.0, 2.0));
    let [x, y] = left(&p, 0.3, 0.4);
    assert!(close(x.hypot(y), 0.25));
    assert!(close(x / y, 0.75));
    assert!(close(left(&p, 1.0, 0.0)[0], 1.0));
}

#[test]
fn invert_flips_each_axis_independently() {
    let mut s = stick(0.0, 1.0, 1.0);
    s.invert_y = true;
    assert_eq!(left(&with_left(s), 0.5, 0.25), [0.5, -0.25]);
    s.invert_x = true;
    s.invert_y = false;
    assert_eq!(left(&with_left(s), 0.5, 0.25), [-0.5, 0.25]);
}

#[test]
fn sticks_use_their_own_settings() {
    let p = Profile { left_stick: stick(0.5, 1.0, 1.0), right_stick: stick(0.0, 1.0, 1.0), ..Profile::default() };
    let out = map(&p, PadState { left_stick: [0.3, 0.0], right_stick: [0.3, 0.0], ..Default::default() });
    assert_eq!(out.left_stick, [0.0, 0.0]);
    assert!(close(out.right_stick[0], 0.3));
}

#[test]
fn trigger_dead_zone_and_outer_rescale() {
    let t = TriggerSettings { deadzone: 0.1, outer: 0.9, effect: None };
    let p = Profile { right_trigger: t, ..Profile::default() };
    let rt = |v: f32| map(&p, PadState { right_trigger: v, ..Default::default() }).right_trigger;
    assert_eq!(rt(0.1), 0.0);
    assert!(close(rt(0.5), 0.5));
    assert_eq!(rt(0.95), 1.0);
    // The left trigger keeps the default (identity) settings.
    assert!(close(map(&p, PadState { left_trigger: 0.05, ..Default::default() }).left_trigger, 0.05));
}

fn buttons(maps: Vec<ButtonMap>, raw: u32) -> u32 {
    let p = Profile { buttons: maps, ..Profile::default() };
    map(&p, PadState { buttons: raw, ..Default::default() }).buttons
}

#[test]
fn remap_moves_source_and_passes_unmapped_bits() {
    let maps = vec![ButtonMap { from: button::SOUTH, to: bit(button::EAST) }];
    assert_eq!(buttons(maps.clone(), bit(button::SOUTH) | bit(button::START)), bit(button::EAST) | bit(button::START));
    assert_eq!(buttons(maps, 0), 0);
}

#[test]
fn remap_swap_does_not_leak() {
    let maps = vec![
        ButtonMap { from: button::SOUTH, to: bit(button::EAST) },
        ButtonMap { from: button::EAST, to: bit(button::SOUTH) },
    ];
    assert_eq!(buttons(maps.clone(), bit(button::SOUTH)), bit(button::EAST));
    assert_eq!(buttons(maps, bit(button::EAST)), bit(button::SOUTH));
}

#[test]
fn remap_to_zero_disables_the_button() {
    let maps = vec![ButtonMap { from: button::GUIDE, to: 0 }];
    assert_eq!(buttons(maps, bit(button::GUIDE) | bit(button::NORTH)), bit(button::NORTH));
}

#[test]
fn remap_one_source_drives_several_targets() {
    let to = bit(button::LEFT_SHOULDER) | bit(button::RIGHT_SHOULDER);
    assert_eq!(buttons(vec![ButtonMap { from: button::LEFT_PADDLE1, to }], bit(button::LEFT_PADDLE1)), to);
}

#[test]
fn remap_several_sources_or_onto_one_target() {
    let maps = vec![
        ButtonMap { from: button::LEFT_PADDLE1, to: bit(button::SOUTH) },
        ButtonMap { from: button::RIGHT_PADDLE1, to: bit(button::SOUTH) },
    ];
    assert_eq!(buttons(maps.clone(), bit(button::LEFT_PADDLE1)), bit(button::SOUTH));
    assert_eq!(buttons(maps.clone(), bit(button::RIGHT_PADDLE1) | bit(button::LEFT_PADDLE1)), bit(button::SOUTH));
    // A target that is also pressed physically and unmapped stays pressed.
    assert_eq!(buttons(maps, bit(button::SOUTH)), bit(button::SOUTH));
}

fn gyro_profile(mode: GyroMode, hold: Option<u32>) -> Profile {
    Profile {
        gyro: GyroSettings { mode, sensitivity: 0.01, hold_button: hold, invert_x: false, invert_y: false },
        ..Profile::default()
    }
}

/// Pad turning right at 10 deg/s and tilting up at 20 deg/s.
fn turning(buttons: u32) -> PadState {
    PadState { gyro: [20f32.to_radians(), -10f32.to_radians(), 0.0], buttons, ..Default::default() }
}

#[test]
fn gyro_moves_right_stick_right_and_up() {
    let out = map(&gyro_profile(GyroMode::RightStick, None), turning(0));
    assert!(close(out.right_stick[0], 0.1));
    assert!(close(out.right_stick[1], 0.2));
    assert_eq!(out.left_stick, [0.0, 0.0]);
}

#[test]
fn gyro_left_stick_mode_and_invert() {
    let mut p = gyro_profile(GyroMode::LeftStick, None);
    p.gyro.invert_x = true;
    p.gyro.invert_y = true;
    let out = map(&p, turning(0));
    assert!(close(out.left_stick[0], -0.1));
    assert!(close(out.left_stick[1], -0.2));
    assert_eq!(out.right_stick, [0.0, 0.0]);
}

#[test]
fn gyro_off_ignores_motion() {
    assert_eq!(map(&gyro_profile(GyroMode::Off, None), turning(0)).right_stick, [0.0, 0.0]);
}

#[test]
fn gyro_only_while_hold_button_held() {
    let p = gyro_profile(GyroMode::RightStick, Some(button::LEFT_SHOULDER));
    assert_eq!(map(&p, turning(0)).right_stick, [0.0, 0.0]);
    let held = map(&p, turning(bit(button::LEFT_SHOULDER)));
    assert!(close(held.right_stick[0], 0.1));
}

#[test]
fn gyro_adds_to_stick_and_clamps_to_unit_circle() {
    let p = gyro_profile(GyroMode::RightStick, None);
    let mut raw = turning(0);
    raw.right_stick = [0.0, 0.5];
    let out = map(&p, raw);
    assert!(out.right_stick[1] > 0.5);
    raw.right_stick = [1.0, 0.0];
    let [x, y] = map(&p, raw).right_stick;
    assert!(close(x.hypot(y), 1.0));
}

#[test]
fn gyro_is_not_eaten_by_stick_dead_zone() {
    let mut p = gyro_profile(GyroMode::RightStick, None);
    p.right_stick = stick(0.3, 1.0, 1.0);
    assert!(close(map(&p, turning(0)).right_stick[0], 0.1));
}
