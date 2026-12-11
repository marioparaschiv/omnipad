use omnipad_core::physical_output;
use omnipad_model::{PadOutput, Profile, Rumble, TriggerEffect, TriggerSettings};

fn effect(mode: u8) -> TriggerEffect {
    TriggerEffect { mode, params: [mode; 10] }
}

fn profile(forward: bool) -> Profile {
    Profile {
        lightbar: Some([1, 2, 3]),
        left_trigger: TriggerSettings { effect: Some(effect(1)), ..Default::default() },
        right_trigger: TriggerSettings { effect: Some(effect(2)), ..Default::default() },
        forward_feedback: forward,
        ..Profile::default()
    }
}

#[test]
fn forwarding_passes_game_output_and_game_wins_over_profile() {
    let game = PadOutput {
        rumble: Some(Rumble { low: 5, high: 6 }),
        lightbar: Some([9, 9, 9]),
        left_trigger: Some(effect(6)),
        right_trigger: Some(effect(0x21)),
        player_leds: Some(3),
        ..Default::default()
    };
    assert_eq!(physical_output(&profile(true), &game), game);
}

#[test]
fn forwarding_fills_gaps_from_profile() {
    let game = PadOutput { rumble: Some(Rumble { low: 5, high: 6 }), ..Default::default() };
    let out = physical_output(&profile(true), &game);
    assert_eq!(out.rumble, game.rumble);
    assert_eq!(out.lightbar, Some([1, 2, 3]));
    assert_eq!(out.left_trigger, Some(effect(1)));
    assert_eq!(out.right_trigger, Some(effect(2)));
}

#[test]
fn not_forwarding_sends_only_profile_fields() {
    let game = PadOutput {
        rumble: Some(Rumble { low: 5, high: 6 }),
        lightbar: Some([9, 9, 9]),
        left_trigger: Some(effect(6)),
        mic_led: Some(1),
        ..Default::default()
    };
    let expected = PadOutput {
        lightbar: Some([1, 2, 3]),
        left_trigger: Some(effect(1)),
        right_trigger: Some(effect(2)),
        ..Default::default()
    };
    assert_eq!(physical_output(&profile(false), &game), expected);
}

#[test]
fn nothing_set_anywhere_yields_empty_output() {
    let p = Profile { forward_feedback: true, ..Profile::default() };
    assert!(physical_output(&p, &PadOutput::default()).is_empty());
}
