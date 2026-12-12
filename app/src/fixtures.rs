//! Fixture snapshots for headless scenes and tests. Headless runs skip `on_ready`, so no service
//! runs there; every scene starts from one of these.

use omnipad_model::button as b;
use omnipad_model::{
    Battery, Caps, Connection, DriverStatus, HiderStatus, PadInfo, PadKind, PadOutput, PadState,
    PadView, Power, Profile, Rumble, Snapshot, Touch, TriggerEffect, VirtualKind, VirtualStatus,
    VirtualView,
};

const ALL_CAPS: Caps = Caps {
    gyro: true,
    accel: true,
    touchpad: true,
    rumble: true,
    trigger_rumble: false,
    rgb_led: true,
    player_leds: true,
    adaptive_triggers: true,
};

fn profiles() -> Vec<Profile> {
    ["Default", "Elden Ring", "Forza Horizon 5", "Gyro aim"]
        .map(named)
        .to_vec()
}

fn named(name: &str) -> Profile {
    Profile {
        name: name.into(),
        ..Profile::default()
    }
}

fn ready() -> DriverStatus {
    DriverStatus::Ready {
        max_slots: 16,
        kinds: VirtualKind::ALL.to_vec(),
    }
}

fn info(
    id: u32,
    kind: PadKind,
    name: &str,
    connection: Connection,
    vid: u16,
    pid: u16,
    caps: Caps,
) -> PadInfo {
    PadInfo {
        id,
        kind,
        name: name.into(),
        connection,
        vid,
        pid,
        serial: None,
        caps,
    }
}

fn virtual_pad(kind: VirtualKind, slot: u32, status: VirtualStatus) -> Option<VirtualView> {
    Some(VirtualView { kind, slot, status })
}

/// A USB DualSense mid-game: sticks deflected, a few buttons held, a finger on the touchpad and
/// a game driving the lightbar, rumble and both adaptive triggers.
fn dualsense_pad(id: u32, connection: Connection) -> PadView {
    let raw = PadState {
        buttons: b::bit(b::SOUTH)
            | b::bit(b::RIGHT_SHOULDER)
            | b::bit(b::DPAD_UP)
            | b::bit(b::LEFT_STICK),
        left_stick: [-0.62, 0.48],
        right_stick: [0.31, -0.22],
        left_trigger: 0.36,
        right_trigger: 0.92,
        gyro: [0.21, -0.48, 0.03],
        accel: [0.4, 9.71, 1.2],
        touch: [
            Touch {
                down: true,
                x: 0.32,
                y: 0.44,
            },
            Touch {
                down: true,
                x: 0.74,
                y: 0.62,
            },
        ],
        battery: Battery {
            percent: Some(80),
            power: Power::Charging,
        },
    };
    // The profile adds gyro to the right stick and a trigger dead zone, so raw and mapped differ.
    let mapped = PadState {
        right_stick: [0.47, -0.05],
        left_trigger: 0.29,
        ..raw
    };
    let game_output = PadOutput {
        rumble: Some(Rumble {
            low: 0x9a00,
            high: 0x2c00,
        }),
        trigger_rumble: None,
        lightbar: Some([64, 132, 255]),
        player_leds: Some(0b00100),
        mic_led: Some(0),
        left_trigger: Some(TriggerEffect {
            mode: 0x21,
            params: [0xfe, 0x03, 0xf8, 0xff, 0xff, 0x3f, 0, 0, 0, 0],
        }),
        right_trigger: Some(TriggerEffect {
            mode: 0x25,
            params: [0x80, 0x01, 0x07, 0, 0, 0, 0, 0, 0, 0],
        }),
    };
    PadView {
        info: info(
            id,
            PadKind::DualSense,
            "DualSense Wireless Controller",
            connection,
            0x054c,
            0x0ce6,
            ALL_CAPS,
        ),
        raw,
        mapped,
        game_output,
        virtual_pad: virtual_pad(VirtualKind::XboxSeries, 0, VirtualStatus::Active),
        profile: "Elden Ring".into(),
    }
}

/// Fill each pad's history as if it had been moving for a few seconds: a gyro trace that ends
/// on the pad's current reading and a short stick trail into its current position.
pub fn seed_history(s: &mut crate::State) {
    use crate::history::{GYRO_SAMPLES, History};
    for pad in &s.snap.pads {
        let mut h = History::default();
        let end = pad.raw.gyro;
        for i in 0..GYRO_SAMPLES {
            let x = i as f32 * 0.09;
            let k = i as f32 / (GYRO_SAMPLES - 1) as f32;
            let wave = [
                0.55 * (x * 1.3).sin() + 0.12 * (x * 4.7).sin(),
                0.35 * (x * 0.7 + 1.2).sin() - 0.08 * (x * 3.1).cos(),
                0.18 * (x * 2.1 + 0.4).sin(),
            ];
            // Blend towards the live value so the newest sample matches the readout.
            let k = k.powi(6);
            if pad.info.caps.gyro {
                h.push_gyro(std::array::from_fn(|a| wave[a] * (1.0 - k) + end[a] * k));
            }
        }
        let mut view = pad.clone();
        for i in 0..14 {
            let k = i as f32 / 13.0;
            let ease = |p: [f32; 2]| {
                [
                    p[0] * (0.55 + 0.45 * k),
                    p[1] * (0.3 + 0.7 * k) + 0.08 * (1.0 - k),
                ]
            };
            view.mapped.left_stick = ease(pad.mapped.left_stick);
            view.mapped.right_stick = ease(pad.mapped.right_stick);
            let gyro_on = std::mem::replace(&mut view.info.caps.gyro, false);
            h.push(&view);
            view.info.caps.gyro = gyro_on;
        }
        s.history.insert(pad.info.id, h);
    }
}

/// No pads and no driver: a fresh install.
pub fn empty() -> Snapshot {
    Snapshot {
        seq: 1,
        driver: DriverStatus::NotInstalled,
        hider: HiderStatus::NotInstalled,
        input_error: None,
        pads: Vec::new(),
        profiles: vec![named("Default")],
        rate_hz: 0,
    }
}

pub fn dualsense() -> Snapshot {
    Snapshot {
        seq: 42,
        driver: ready(),
        hider: HiderStatus::Active,
        input_error: None,
        pads: vec![dualsense_pad(1, Connection::Usb)],
        profiles: profiles(),
        rate_hz: 250,
    }
}

/// A first launch with a DualSense plugged in: no driver, no HidHide, so no virtual pad and no
/// game output yet.
pub fn fresh() -> Snapshot {
    let mut pad = dualsense_pad(1, Connection::Usb);
    pad.virtual_pad = None;
    pad.game_output = PadOutput::default();
    pad.mapped = pad.raw;
    pad.profile = "Default".into();
    Snapshot {
        seq: 3,
        driver: DriverStatus::NotInstalled,
        hider: HiderStatus::NotInstalled,
        input_error: None,
        pads: vec![pad],
        profiles: vec![named("Default")],
        rate_hz: 250,
    }
}

/// Driver and HidHide installed, but HidHide not set up for this omnipad.
pub fn unhidden() -> Snapshot {
    Snapshot {
        hider: HiderStatus::Inactive,
        ..dualsense()
    }
}

/// Three pads; the Switch Pro's virtual pad waits for a slot.
pub fn multi() -> Snapshot {
    let mut ds = dualsense_pad(1, Connection::Bluetooth);
    ds.raw.battery = Battery {
        percent: Some(55),
        power: Power::OnBattery,
    };
    ds.mapped.battery = ds.raw.battery;

    let pro_state = PadState {
        buttons: b::bit(b::EAST),
        left_stick: [0.0, 0.0],
        right_stick: [0.0, 0.0],
        battery: Battery {
            percent: Some(90),
            power: Power::OnBattery,
        },
        ..PadState::default()
    };
    let pro = PadView {
        info: info(
            2,
            PadKind::SwitchPro,
            "Nintendo Switch Pro Controller",
            Connection::Bluetooth,
            0x057e,
            0x2009,
            Caps {
                gyro: true,
                accel: true,
                rumble: true,
                player_leds: true,
                ..Caps::default()
            },
        ),
        raw: pro_state,
        mapped: pro_state,
        game_output: PadOutput::default(),
        virtual_pad: virtual_pad(
            VirtualKind::SwitchPro,
            1,
            VirtualStatus::Pending("Waiting for a free driver slot".into()),
        ),
        profile: "Default".into(),
    };

    let xbox_state = PadState {
        left_stick: [0.12, -0.04],
        right_trigger: 0.4,
        battery: Battery {
            percent: None,
            power: Power::Wired,
        },
        ..PadState::default()
    };
    let xbox = PadView {
        info: info(
            3,
            PadKind::XboxOne,
            "Xbox Wireless Controller",
            Connection::Usb,
            0x045e,
            0x0b12,
            Caps {
                rumble: true,
                trigger_rumble: true,
                ..Caps::default()
            },
        ),
        raw: xbox_state,
        mapped: xbox_state,
        game_output: PadOutput {
            rumble: Some(Rumble {
                low: 0x4000,
                high: 0x4000,
            }),
            trigger_rumble: Some([0, 0x6000]),
            ..PadOutput::default()
        },
        virtual_pad: virtual_pad(VirtualKind::XboxSeries, 2, VirtualStatus::Active),
        profile: "Forza Horizon 5".into(),
    };

    Snapshot {
        seq: 77,
        driver: ready(),
        hider: HiderStatus::Active,
        input_error: None,
        pads: vec![ds, pro, xbox],
        profiles: profiles(),
        rate_hz: 500,
    }
}

/// One pad mid-game, Xbox virtual pad active, with `buttons` held, the sticks and triggers set
/// and `player_leds` lit by the game.
fn solo(
    info: PadInfo,
    buttons: u32,
    sticks: [[f32; 2]; 2],
    triggers: [f32; 2],
    player_leds: Option<u8>,
) -> Snapshot {
    let state = PadState {
        buttons,
        left_stick: sticks[0],
        right_stick: sticks[1],
        left_trigger: triggers[0],
        right_trigger: triggers[1],
        gyro: [0.12, -0.31, 0.05],
        accel: [0.2, 9.78, 0.9],
        battery: Battery {
            percent: Some(70),
            power: Power::OnBattery,
        },
        ..PadState::default()
    };
    let pad = PadView {
        info,
        raw: state,
        mapped: state,
        game_output: PadOutput {
            rumble: Some(Rumble {
                low: 0x3000,
                high: 0x1000,
            }),
            player_leds,
            ..PadOutput::default()
        },
        virtual_pad: virtual_pad(VirtualKind::XboxSeries, 0, VirtualStatus::Active),
        profile: "Default".into(),
    };
    Snapshot {
        seq: 12,
        driver: ready(),
        hider: HiderStatus::Active,
        input_error: None,
        pads: vec![pad],
        profiles: profiles(),
        rate_hz: 250,
    }
}

const MOTION_CAPS: Caps = Caps {
    gyro: true,
    accel: true,
    rumble: true,
    ..ALL_CAPS_OFF
};
const ALL_CAPS_OFF: Caps = Caps {
    gyro: false,
    accel: false,
    touchpad: false,
    rumble: false,
    trigger_rumble: false,
    rgb_led: false,
    player_leds: false,
    adaptive_triggers: false,
};

/// A 2015 Steam Controller: thumb on the right trackpad, A, d-pad right and a grip paddle held.
pub fn steam() -> Snapshot {
    let info = info(
        1,
        PadKind::SteamController,
        "Steam Controller",
        Connection::Usb,
        0x28de,
        0x1102,
        MOTION_CAPS,
    );
    let held =
        b::bit(b::SOUTH) | b::bit(b::DPAD_RIGHT) | b::bit(b::LEFT_PADDLE1) | b::bit(b::START);
    solo(info, held, [[-0.55, 0.42], [0.52, 0.38]], [0.0, 0.85], None)
}

/// A 2026 Steam Controller: B, d-pad up, Quick Access and a grip button held.
pub fn steam_2026() -> Snapshot {
    let info = info(
        1,
        PadKind::SteamController2026,
        "Steam Controller",
        Connection::Bluetooth,
        0x28de,
        0x1303,
        MOTION_CAPS,
    );
    let held = b::bit(b::EAST)
        | b::bit(b::DPAD_UP)
        | b::bit(b::MISC1)
        | b::bit(b::RIGHT_PADDLE2)
        | b::bit(b::BACK);
    solo(info, held, [[0.12, -0.2], [0.6, 0.45]], [0.7, 0.0], None)
}

/// A Switch Pro: the B cap (south), d-pad left, Plus, Capture and L held, ZR pulled, player 1 lit.
pub fn switch_pro() -> Snapshot {
    let caps = Caps {
        player_leds: true,
        ..MOTION_CAPS
    };
    let info = info(
        1,
        PadKind::SwitchPro,
        "Nintendo Switch Pro Controller",
        Connection::Bluetooth,
        0x057e,
        0x2009,
        caps,
    );
    let held = b::bit(b::SOUTH)
        | b::bit(b::DPAD_LEFT)
        | b::bit(b::START)
        | b::bit(b::MISC1)
        | b::bit(b::LEFT_SHOULDER);
    solo(
        info,
        held,
        [[0.5, 0.55], [-0.3, -0.4]],
        [0.0, 1.0],
        Some(0b0001),
    )
}

/// The driver refuses us and SDL can't read pads.
pub fn error() -> Snapshot {
    Snapshot {
        seq: 9,
        driver: DriverStatus::Error("Protocol mismatch: driver speaks v1, omnipad needs v2".into()),
        hider: HiderStatus::Inactive,
        input_error: Some("SDL could not open HIDAPI devices: access denied".into()),
        pads: Vec::new(),
        profiles: vec![named("Default")],
        rate_hz: 0,
    }
}
