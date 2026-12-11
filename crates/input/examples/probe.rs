//! Lists physical pads and prints their normalized state at 5 Hz.
//!
//!   probe [--seconds N]     print state for N seconds (default 5)
//!   probe --selftest        cycle each pad's outputs: lightbar, player LEDs, rumble, and on a
//!                           DualSense the adaptive triggers

use std::time::{Duration, Instant};

use omnipad_input::{InputEvent, InputHost};
use omnipad_model::{PadId, PadOutput, PadState, Rumble, TriggerEffect};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let selftest = args.iter().any(|a| a == "--selftest");
    let seconds: u64 = args
        .iter()
        .position(|a| a == "--seconds")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(5);

    let mut host = match InputHost::new() {
        Ok(host) => host,
        Err(e) => {
            eprintln!("probe: {e}");
            std::process::exit(1);
        }
    };
    // Let SDL enumerate (HIDAPI drivers finish opening asynchronously).
    pump(&mut host, Duration::from_millis(500));
    let pads = host.pads();
    println!("{} pad(s)", pads.len());
    for &id in &pads {
        println!("{:#?}", host.info(id).expect("info"));
        println!("  path: {}", host.path(id).unwrap_or("-"));
    }

    if selftest {
        for &id in &pads {
            selftest_pad(&mut host, id);
        }
        return;
    }

    let end = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < end {
        pump(&mut host, Duration::from_millis(200));
        for id in host.pads() {
            if let Some(state) = host.state(id) {
                println!("{id}: {}", format_state(state));
            }
        }
    }
}

/// Wait for `total`, printing hotplug events.
fn pump(host: &mut InputHost, total: Duration) {
    let end = Instant::now() + total;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        for event in host.wait(left.min(Duration::from_millis(10))) {
            match event {
                InputEvent::Added(info) => println!("+ {} {} ({:?})", info.id, info.name, info.kind),
                InputEvent::Removed(id) => println!("- {id}"),
            }
        }
    }
}

fn step(host: &mut InputHost, id: PadId, label: &str, out: PadOutput, hold: Duration) {
    println!("  {label}");
    if let Err(e) = host.apply(id, &out) {
        println!("    error: {e}");
    }
    pump(host, hold);
}

fn selftest_pad(host: &mut InputHost, id: PadId) {
    let Some(info) = host.info(id).cloned() else { return };
    println!("selftest {} {} caps {:?}", id, info.name, info.caps);
    let half = Duration::from_millis(700);
    if info.caps.rgb_led {
        for (name, rgb) in [("red", [255, 0, 0]), ("green", [0, 255, 0]), ("blue", [0, 0, 255])] {
            step(host, id, &format!("lightbar {name}"), PadOutput { lightbar: Some(rgb), ..Default::default() }, half);
        }
    }
    if info.caps.player_leds {
        for leds in [0b00100, 0b01010, 0b10101, 0b11011, 0b11111, 0] {
            step(host, id, &format!("player LEDs {leds:05b}"), PadOutput { player_leds: Some(leds), ..Default::default() }, Duration::from_millis(400));
        }
    }
    if info.caps.rumble {
        let on = PadOutput { rumble: Some(Rumble { low: 0xc000, high: 0xc000 }), ..Default::default() };
        step(host, id, "rumble 300 ms", on, Duration::from_millis(300));
        step(host, id, "rumble off", PadOutput { rumble: Some(Rumble::default()), ..Default::default() }, Duration::ZERO);
    }
    if info.caps.adaptive_triggers {
        // Raw mode 0x01 feedback: resistance from `start` with `force`.
        let feedback = TriggerEffect { mode: 0x01, params: [0x30, 0xff, 0, 0, 0, 0, 0, 0, 0, 0] };
        // Raw mode 0x02 weapon: a click between `start` and `end` with `force`.
        let weapon = TriggerEffect { mode: 0x02, params: [0x40, 0xa0, 0xff, 0, 0, 0, 0, 0, 0, 0] };
        let on = PadOutput { right_trigger: Some(feedback), left_trigger: Some(weapon), ..Default::default() };
        step(host, id, "triggers: R2 feedback, L2 weapon for 3 s (press them)", on, Duration::from_secs(3));
        let off = PadOutput {
            right_trigger: Some(TriggerEffect::default()),
            left_trigger: Some(TriggerEffect::default()),
            ..Default::default()
        };
        step(host, id, "triggers off", off, Duration::from_millis(100));
    }
}

fn format_state(s: &PadState) -> String {
    let touch: Vec<String> = s.touch.iter().filter(|t| t.down).map(|t| format!("({:.2},{:.2})", t.x, t.y)).collect();
    format!(
        "btn {:08x} L [{:+.2} {:+.2}] R [{:+.2} {:+.2}] LT {:.2} RT {:.2} gyro [{:+.2} {:+.2} {:+.2}] accel [{:+.1} {:+.1} {:+.1}] touch [{}] battery {:?}",
        s.buttons,
        s.left_stick[0],
        s.left_stick[1],
        s.right_stick[0],
        s.right_stick[1],
        s.left_trigger,
        s.right_trigger,
        s.gyro[0],
        s.gyro[1],
        s.gyro[2],
        s.accel[0],
        s.accel[1],
        s.accel[2],
        touch.join(" "),
        s.battery,
    )
}
