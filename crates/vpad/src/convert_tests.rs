use super::*;

#[test]
fn every_model_button_maps_to_its_wire_bit() {
    for (bit, wire_bit) in BUTTONS {
        assert_eq!(buttons(button::bit(bit)), wire_bit, "{}", button::name(bit));
    }
    let all = BUTTONS.iter().fold(0, |m, (b, _)| m | button::bit(*b));
    assert_eq!(buttons(all).count_ones(), 21, "no two model buttons share a wire bit");
    assert_eq!(buttons(button::bit(button::MISC2) | button::bit(button::MISC6)), 0, "unmapped extras drop");
    assert_eq!(buttons(button::bit(button::GUIDE)), 0x400);
    assert_eq!(buttons(button::bit(button::RIGHT_PADDLE1)), 0x01_0000);
    assert_eq!(buttons(button::bit(button::LEFT_PADDLE2)), 0x08_0000);
}

#[test]
fn axes_scale_and_clamp() {
    assert_eq!(stick(1.0), 32767);
    assert_eq!(stick(-1.0), -32767);
    assert_eq!(stick(2.0), 32767);
    assert_eq!(stick(0.5), 16384);
    assert_eq!(stick(f32::NAN), 0);
    assert_eq!(trigger(1.0), 255);
    assert_eq!(trigger(-0.5), 0);
    assert_eq!(trigger(0.5), 128);
    assert_eq!(touch_coord(1.0), 65535);
    assert_eq!(touch_coord(0.0), 0);
}

#[test]
fn input_state_keeps_up_positive() {
    let s = PadState {
        buttons: button::bit(button::SOUTH),
        left_stick: [1.0, 1.0],
        right_stick: [-1.0, -0.5],
        left_trigger: 1.0,
        right_trigger: 0.0,
        ..Default::default()
    };
    let r = input_state(3, &s);
    assert_eq!(r.controller_id, 3);
    assert_eq!(r.buttons, wire::SOUTH);
    assert_eq!(r.left, [32767, 32767]);
    assert_eq!(r.right, [-32767, -16384]);
    assert_eq!((r.left_trigger, r.right_trigger), (255, 0));
}

#[test]
fn motion_units() {
    assert_eq!(accel_milli(9.80665), 9807);
    assert_eq!(gyro_milli(std::f32::consts::PI), 180_000);
    assert_eq!(gyro_milli(-1.0), -57_296);
}

#[test]
fn battery_states() {
    let b = |percent, power| battery(&Battery { percent, power });
    assert_eq!(b(None, Power::Unknown), (255, BatteryState::Unknown));
    assert_eq!(b(Some(40), Power::OnBattery), (40, BatteryState::Discharging));
    assert_eq!(b(Some(120), Power::Charging), (100, BatteryState::Charging));
    assert_eq!(b(Some(100), Power::Charged), (100, BatteryState::Full));
    assert_eq!(b(None, Power::Wired), (255, BatteryState::NotCharging));
}

fn plan(sync: &mut SlotSync, s: &PadState) -> Vec<Request> {
    let mut out = Vec::new();
    sync.plan(s, &mut out);
    out
}

fn touches(reqs: &[Request]) -> Vec<(u8, TouchEvent, u16, u16)> {
    reqs.iter()
        .filter_map(|r| match r {
            Request::Touch(t) => Some((t.contact, t.event, t.x, t.y)),
            _ => None,
        })
        .collect()
}

#[test]
fn xbox_gets_input_state_only() {
    let mut sync = SlotSync::new(0, VirtualKind::XboxSeries);
    let mut s = PadState { gyro: [1.0, 0.0, 0.0], ..Default::default() };
    s.touch[0].down = true;
    let reqs = plan(&mut sync, &s);
    assert_eq!(reqs, vec![Request::Input(input_state(0, &s))]);
}

#[test]
fn switch_gets_motion_and_battery_but_no_touch() {
    let mut sync = SlotSync::new(1, VirtualKind::SwitchPro);
    let mut s = PadState::default();
    s.touch[0].down = true;
    let reqs = plan(&mut sync, &s);
    assert!(touches(&reqs).is_empty());
    assert_eq!(reqs.len(), 4, "input, accel, gyro, battery: {reqs:?}");
}

#[test]
fn motion_and_battery_only_on_change() {
    let mut sync = SlotSync::new(2, VirtualKind::DualSense);
    let mut s = PadState { accel: [0.0, 9.8, 0.0], ..Default::default() };
    assert_eq!(plan(&mut sync, &s).len(), 4);
    assert_eq!(plan(&mut sync, &s).len(), 1, "unchanged: input state only");
    s.gyro[2] = 0.5;
    let reqs = plan(&mut sync, &s);
    assert_eq!(
        reqs[1],
        Request::Motion(MotionState { controller_id: 2, kind: MotionKind::Gyroscope, milli: [0, 0, 28_648] })
    );
    assert_eq!(reqs.len(), 2);
    s.battery.percent = Some(50);
    let reqs = plan(&mut sync, &s);
    assert_eq!(reqs[1], Request::Battery(BatteryRequest { controller_id: 2, percent: 50, state: BatteryState::Unknown }));
}

#[test]
fn touch_lifecycle_per_contact() {
    let mut sync = SlotSync::new(0, VirtualKind::DualShock4);
    let mut s = PadState::default();
    plan(&mut sync, &s);

    s.touch[1] = Touch { down: true, x: 0.5, y: 0.0 };
    assert_eq!(touches(&plan(&mut sync, &s)), vec![(1, TouchEvent::Down, 32768, 0)]);
    assert_eq!(touches(&plan(&mut sync, &s)), vec![], "still: nothing");

    s.touch[1].x = 1.0;
    s.touch[0] = Touch { down: true, x: 0.0, y: 1.0 };
    assert_eq!(
        touches(&plan(&mut sync, &s)),
        vec![(0, TouchEvent::Down, 0, 65535), (1, TouchEvent::Move, 65535, 0)]
    );

    s.touch[1] = Touch { down: false, x: 0.0, y: 0.0 };
    assert_eq!(touches(&plan(&mut sync, &s)), vec![(1, TouchEvent::Up, 65535, 0)], "up at the last position");
}

#[test]
fn resync_cancels_touch_and_resends_everything() {
    let mut sync = SlotSync::new(0, VirtualKind::SteamController);
    let mut s = PadState::default();
    s.touch[0].down = true;
    plan(&mut sync, &s);
    sync.resync();
    let reqs = plan(&mut sync, &s);
    assert_eq!(touches(&reqs), vec![(0, TouchEvent::CancelAll, 0, 0), (0, TouchEvent::Down, 0, 0)]);
    assert_eq!(reqs.len(), 6, "input, cancel, down, accel, gyro, battery");
}

#[test]
fn requests_encode_with_their_ioctl() {
    let mut buf = [0; 28];
    let r = Request::Battery(BatteryRequest { controller_id: 0, percent: 1, state: BatteryState::Full });
    assert_eq!(r.ioctl(), protocol::IOCTL_SUBMIT_BATTERY_STATE);
    assert_eq!(r.encode(&mut buf).len(), 16);
    let r = Request::Touch(TouchState { controller_id: 0, contact: 0, event: TouchEvent::Up, x: 0, y: 0, pressure: 0 });
    assert_eq!(r.ioctl(), protocol::IOCTL_SUBMIT_TOUCH_STATE);
    assert_eq!(r.encode(&mut buf).len(), 22);
    assert_eq!(Request::Input(InputState::default()).encode(&mut buf).len(), 28);
}

#[test]
fn generic_and_xbox_feedback() {
    let out = output(&Feedback::Generic { low: 1, high: 2, rgb: Some([3, 4, 5]) });
    assert_eq!(out, PadOutput { rumble: Some(Rumble { low: 1, high: 2 }), lightbar: Some([3, 4, 5]), ..Default::default() });
    let out = output(&Feedback::Generic { low: 1, high: 2, rgb: None });
    assert_eq!(out, PadOutput { rumble: Some(Rumble { low: 1, high: 2 }), ..Default::default() });
    let out = output(&Feedback::XboxRumble { low: 1, high: 2, left_trigger: 3, right_trigger: 4 });
    assert_eq!(out.trigger_rumble, Some([3, 4]));
    assert_eq!(out.rumble, Some(Rumble { low: 1, high: 2 }));
    assert!(output(&Feedback::None).is_empty());
    assert!(output(&Feedback::SteamHaptic { len: 3, report: [0; 12] }).is_empty());
}

#[test]
fn playstation_feedback_honours_valid_bits() {
    let left = TriggerProgram { mode: 0x02, params: [1; 10] };
    let right = TriggerProgram { mode: 0x06, params: [2; 10] };
    let ps = |valid| Feedback::PlayStation {
        low: 0x100,
        high: 0x200,
        rgb: [9, 8, 7],
        valid,
        player_leds: 0x24,
        mic_led: 1,
        left,
        right,
    };
    let out = output(&ps(0));
    assert_eq!(out, PadOutput { rumble: Some(Rumble { low: 0x100, high: 0x200 }), ..Default::default() });
    let out = output(&ps(0x0F));
    assert_eq!(out.lightbar, Some([9, 8, 7]));
    assert_eq!(out.left_trigger, Some(TriggerEffect { mode: 0x02, params: [1; 10] }));
    assert_eq!(out.right_trigger, Some(TriggerEffect { mode: 0x06, params: [2; 10] }));
    assert_eq!(out.player_leds, Some(0x04), "only the five LED bits");
    assert_eq!(out.mic_led, Some(1));
    let out = output(&ps(protocol::PS_MIC_LED_VALID));
    assert_eq!((out.lightbar, out.left_trigger, out.mic_led), (None, None, Some(1)));
}
