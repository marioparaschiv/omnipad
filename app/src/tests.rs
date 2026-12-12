use rune::{Env, Runtime};

use crate::{State, fixtures, labels, view};

const SIZE: (f32, f32) = (1180.0, 800.0);

fn runtime(snap: omnipad_model::Snapshot) -> Runtime<State> {
    let mut s = State {
        dark: Some(true),
        ..State::default()
    };
    s.apply(snap);
    let mut rt = Runtime::new(
        s,
        view,
        SIZE,
        Env {
            system_dark: true,
            scale: 2.0,
        },
    );
    rt.frame(0.0);
    rt
}

fn tap(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

fn label_of(rt: &mut Runtime<State>, key: &str) -> Option<String> {
    let tree = rt.accessibility_tree();
    tree.nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some(key))
        .and_then(|(_, n)| n.label().map(str::to_owned))
}

#[test]
fn selecting_a_pad_in_the_sidebar_switches_the_main_pane() {
    let mut rt = runtime(fixtures::multi());
    assert_eq!(rt.state.selected, Some(1), "the first pad starts selected");
    assert!(
        rt.find("touchpad").is_some(),
        "the DualSense shows its touchpad"
    );

    tap(&mut rt, "pad-2");
    assert_eq!(rt.state.selected, Some(2));
    assert_eq!(
        rt.state.pad().unwrap().info.name,
        "Nintendo Switch Pro Controller"
    );
    assert!(
        rt.find("touchpad").is_none(),
        "the Switch Pro has no touchpad"
    );
    assert!(rt.find("output-empty").is_some(), "and no game output yet");

    tap(&mut rt, "pad-3");
    assert_eq!(rt.state.selected, Some(3));
    assert!(
        rt.find("rumble").is_some(),
        "the Xbox pad shows the game's rumble"
    );
}

#[test]
fn no_pads_shows_the_empty_state_and_a_new_snapshot_selects_the_pad() {
    let mut rt = runtime(fixtures::empty());
    assert!(rt.find("empty-state").is_some());
    assert!(rt.find("live-input").is_none());

    rt.update(|s, _| s.apply(fixtures::dualsense()));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.selected, Some(1));
    assert!(rt.find("empty-state").is_none());
    assert!(rt.find("live-input").is_some());
}

#[test]
fn a_pad_that_disconnects_moves_the_selection_and_drops_its_history() {
    let mut rt = runtime(fixtures::multi());
    tap(&mut rt, "pad-3");
    let mut snap = fixtures::multi();
    snap.pads.retain(|p| p.info.id != 3);
    rt.update(move |s, _| s.apply(snap));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.selected, Some(1));
    assert!(!rt.state.history.contains_key(&3));
}

#[test]
fn each_snapshot_extends_the_gyro_trace_of_pads_with_a_gyro() {
    let mut s = State::default();
    for _ in 0..3 {
        s.apply(fixtures::multi());
    }
    assert_eq!(s.history[&1].gyro[0].len(), 3, "the DualSense has a gyro");
    assert_eq!(s.history[&3].gyro[0].len(), 0, "the Xbox pad doesn't");
    assert_eq!(s.history[&1].left.len(), 3);
}

#[test]
fn choosing_a_profile_shows_it_at_once() {
    let mut rt = runtime(fixtures::dualsense());
    rt.update(|s, _| s.use_profile(1, "Gyro aim"));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.pad().unwrap().profile, "Gyro aim");
    assert!(!rt.state.profile_open);
}

#[test]
fn the_sidebar_reports_driver_and_input_errors() {
    let mut rt = runtime(fixtures::error());
    let driver = label_of(&mut rt, "driver-status").unwrap();
    assert!(
        driver.starts_with("Driver error: Protocol mismatch"),
        "{driver}"
    );
    let input = label_of(&mut rt, "input-error").unwrap();
    assert!(input.contains("access denied"), "{input}");
}

#[test]
fn a_fresh_install_offers_one_click_setup() {
    let mut rt = runtime(fixtures::fresh());
    assert_eq!(
        label_of(&mut rt, "setup-driver").as_deref(),
        Some("Virtual controller driver: Will install")
    );
    assert_eq!(
        label_of(&mut rt, "setup-hidhide").as_deref(),
        Some("HidHide: Will install")
    );
    assert!(
        rt.find("driver-banner").is_none(),
        "the card replaces the not-installed banner"
    );

    tap(&mut rt, "setup-install");
    let p = rt.state.setup.clone().expect("a run starts");
    assert!(p.plan.driver && p.plan.hidhide && p.plan.configure);
    assert_eq!(p.done, None);
    tap(&mut rt, "setup-install");
    assert_eq!(rt.state.setup.as_ref(), Some(&p), "Installing… is disabled");
}

#[test]
fn only_missing_pieces_are_installed() {
    let mut rt = runtime(fixtures::unhidden());
    assert_eq!(
        label_of(&mut rt, "setup-driver").as_deref(),
        Some("Virtual controller driver: Installed")
    );
    assert_eq!(
        label_of(&mut rt, "setup-hide").as_deref(),
        Some("Hide your controllers: Will turn on")
    );
    assert!(
        runtime(fixtures::dualsense()).find("setup").is_none(),
        "nothing to set up, no card"
    );
}

#[test]
fn a_reboot_can_wait_until_later() {
    let mut rt = runtime(fixtures::fresh());
    let plan = rt.state.setup_plan();
    rt.update(move |s, _| {
        s.setup = Some(omnipad_setup::Progress::parse(
            plan,
            "@@ driver reboot Installed\n@@ done reboot\n",
        ))
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.find("setup-restart").is_some());
    tap(&mut rt, "setup-later");
    assert!(rt.find("setup").is_none());
}

#[test]
fn the_lightbar_sets_the_accent() {
    let snap = fixtures::dualsense();
    let blue = crate::accent_of(snap.pads.first());
    let mut red = snap.pads[0].clone();
    red.game_output.lightbar = Some([255, 20, 10]);
    let red = crate::accent_of(Some(&red));
    assert!(
        (blue.hue - red.hue).abs() > 90.0,
        "blue {} vs red {}",
        blue.hue,
        red.hue
    );
}

#[test]
fn trigger_programs_decode_to_their_resistance_zone() {
    use omnipad_model::TriggerEffect;
    // Weapon: zones 2 to 7, strength byte 7 (full).
    let weapon = TriggerEffect {
        mode: 0x25,
        params: [0x84, 0x00, 0x07, 0, 0, 0, 0, 0, 0, 0],
    };
    let (start, end, strength) = labels::trigger_zone(weapon).unwrap();
    assert_eq!((start, end, strength), (0.2, 0.8, 1.0));
    // Feedback over zones 1..=9.
    let feedback = TriggerEffect {
        mode: 0x21,
        params: [0xfe, 0x03, 0xf8, 0xff, 0xff, 0x3f, 0, 0, 0, 0],
    };
    let (start, end, _) = labels::trigger_zone(feedback).unwrap();
    assert_eq!((start, end), (0.1, 1.0));
    // Vibration has no zone.
    assert!(
        labels::trigger_zone(TriggerEffect {
            mode: 0x26,
            params: [0; 10]
        })
        .is_none()
    );
}
