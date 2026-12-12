//! Instruments with realistic values: sticks, triggers, meters, gyro traces, lightbar, player
//! LEDs, raw bytes and status.

use omnipad_model::button as b;
use omnipad_ui::ty::{CAPTION, LABEL, txt};
use omnipad_ui::{
    ButtonGlyph, Family, HexBytes, LightbarSwatch, Meter, PlayerLeds, Sparkline, Status, StatusDot,
    StickPad, Theme, TriggerGauge, region, space,
};
use rune::{El, col, row};

use crate::{State, section};

fn sticks(t: &Theme) -> El {
    let trail: Vec<[f32; 2]> = (0..14)
        .map(|i| {
            let a = 0.4 + i as f32 * 0.09;
            let r = 0.2 + i as f32 * 0.035;
            [r * a.cos(), r * a.sin()]
        })
        .collect();
    let left = StickPad::new([0.58, 0.47])
        .key("ls")
        .raw([0.62, 0.51])
        .deadzone(0.08)
        .trail(&trail)
        .size(184.0);
    let right = StickPad::new([0.0, 0.0])
        .key("rs")
        .raw([0.05, -0.04])
        .deadzone(0.1)
        .pressed(true)
        .size(184.0);
    let cap = |s: &str| txt(s, CAPTION, t.c.text_3);
    row()
        .gap(space::S8)
        .child(
            col()
                .gap(space::S2)
                .items_center()
                .child(left.build(t))
                .child(cap("Left · raw ghost, mapped dot")),
        )
        .child(
            col()
                .gap(space::S2)
                .items_center()
                .child(right.build(t))
                .child(cap("Right · inside dead zone, L3")),
        )
}

fn triggers(t: &Theme) -> El {
    row()
        .gap(space::S6)
        .items_end()
        .child(
            TriggerGauge::new("L2", 0.34)
                .raw(0.38)
                .deadzone(0.06)
                .length(184.0)
                .build(t),
        )
        .child(
            TriggerGauge::new("R2", 0.72)
                .resistance(0.35, 0.7, 0.8)
                .length(184.0)
                .build(t),
        )
        .child(
            col()
                .gap(space::S3)
                .w(180.0)
                .child(
                    TriggerGauge::new("Brake", 0.52)
                        .horizontal()
                        .resistance(0.2, 0.6, 0.4)
                        .length(180.0)
                        .build(t),
                )
                .child(
                    TriggerGauge::new("Throttle", 0.9)
                        .horizontal()
                        .length(180.0)
                        .build(t),
                ),
        )
}

fn gyro(s: &State, t: &Theme) -> El {
    let c = &t.c;
    let legend = |name: &str, color: rune::Color, v: f32| {
        row()
            .gap(space::S2)
            .center_y()
            .child(rune::el().size(10.0, 2.0).radius(1.0).fill(color))
            .child(txt(name, CAPTION, c.text_2))
            .child(txt(omnipad_ui::ty::signed(v, 2), omnipad_ui::ty::NUM_SM, c.text).w(40.0))
    };
    let colors = [c.accent, c.text_2, c.tick];
    let spark = Sparkline::new(560.0, 168.0)
        .range(1.0)
        .label("Gyro")
        .series(&s.gyro[0], colors[0])
        .series(&s.gyro[1], colors[1])
        .series(&s.gyro[2], colors[2])
        .build(t);
    let leg = row()
        .gap(space::S5)
        .child(legend("Pitch", colors[0], s.gyro[0].last().unwrap_or(0.0)))
        .child(legend("Yaw", colors[1], s.gyro[1].last().unwrap_or(0.0)))
        .child(legend("Roll", colors[2], s.gyro[2].last().unwrap_or(0.0)));
    col().gap(space::S3).child(spark).child(leg)
}

fn meters(t: &Theme) -> El {
    col()
        .w_full()
        .gap(space::S6)
        .child(Meter::new(0.78).label("Battery").tone(Status::Ok).build(t))
        .child(
            Meter::new(0.42)
                .label("Rumble L")
                .ghost(0.6)
                .readout("42%")
                .build(t),
        )
        .child(
            Meter::new(0.18)
                .label("Rumble R")
                .ghost(0.25)
                .readout("18%")
                .build(t),
        )
        .child(
            Meter::new(0.12)
                .label("Signal")
                .tone(Status::Warn)
                .readout("−71 dB")
                .build(t),
        )
        .child(
            Meter::new(0.5)
                .label("Mic")
                .tone(Status::Idle)
                .readout("−12 dB")
                .build(t),
        )
}

fn device(t: &Theme) -> El {
    let report = [
        0x31u8, 0x7f, 0x80, 0x82, 0x7e, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x5c, 0x1a, 0x00, 0xf3,
        0xff,
    ];
    let dots = row().gap(space::S5).children(
        [
            ("Connected", Status::Ok),
            ("Low", Status::Warn),
            ("Lost", Status::Danger),
            ("Pairing", Status::Pending),
            ("Live", Status::Accent),
            ("Idle", Status::Idle),
        ]
        .map(|(n, s)| StatusDot::new(s).label(n).build(t)),
    );
    let pair = |l: &str, e: El| {
        col()
            .gap(space::S2)
            .child(txt(l, LABEL, t.c.text_2))
            .child(e)
    };
    col()
        .gap(space::S5)
        .child(
            row()
                .gap(space::S10)
                .items_start()
                .child(pair(
                    "Lightbar",
                    LightbarSwatch::new(Some([0x00, 0x40, 0xff])).build(t),
                ))
                .child(pair("Lightbar off", LightbarSwatch::new(None).build(t)))
                .child(pair("Player", PlayerLeds::new(0b00100).build(t)))
                .child(pair("Player 3", PlayerLeds::new(0b10101).build(t))),
        )
        .child(pair(
            "Input report",
            HexBytes::new(&report).prefix("0x01").build(t),
        ))
        .child(dots)
}

/// The live input monitor: every button the pad reports, held ones lit.
fn held(t: &Theme) -> El {
    let f = Family::PlayStation;
    let g = |i: u32, on: bool| ButtonGlyph::new(f, i).pressed(on).build(t);
    let group = |cap: &str, items: Vec<El>| {
        col()
            .gap(space::S2)
            .child(txt(cap, CAPTION, t.c.text_3))
            .child(row().h(34.0).gap(space::S2).center_y().children(items))
    };
    row()
        .gap(space::S8)
        .items_start()
        .child(group(
            "Face",
            vec![
                g(b::SOUTH, true),
                g(b::EAST, false),
                g(b::WEST, false),
                g(b::NORTH, true),
            ],
        ))
        .child(group("D-pad", vec![g(b::DPAD_DOWN, true)]))
        .child(group(
            "Shoulders",
            vec![
                g(b::LEFT_SHOULDER, false),
                ButtonGlyph::trigger(f, false).value(0.34).build(t),
                ButtonGlyph::trigger(f, true).value(0.72).build(t),
                g(b::RIGHT_SHOULDER, true),
            ],
        ))
        .child(group(
            "Sticks",
            vec![g(b::LEFT_STICK, false), g(b::RIGHT_STICK, true)],
        ))
        .child(group(
            "System",
            vec![
                g(b::BACK, false),
                g(b::GUIDE, false),
                g(b::START, false),
                g(b::TOUCHPAD, false),
                g(b::MISC1, false),
            ],
        ))
        .child(
            col()
                .grow(1.0)
                .items_end()
                .pt(space::S5)
                .gap(space::S1)
                .child(txt("4 held", omnipad_ui::ty::NUM, t.c.text))
                .child(txt("updated 1 ms ago", CAPTION, t.c.text_3)),
        )
}

pub fn view(s: &State, t: &Theme) -> El {
    let top = row()
        .gap(space::S6)
        .child(region(t).child(section(t, "Sticks", "dead zone 8%", sticks(t))))
        .child(region(t).child(section(t, "Triggers", "resistance hatched", triggers(t))))
        .child(region(t).grow(1.0).child(section(
            t,
            "Levels",
            "ghost bar: what the game asked for",
            meters(t),
        )));
    let bottom = row()
        .gap(space::S6)
        .child(region(t).child(section(t, "Motion", "gyro, rad/s", gyro(s, t))))
        .child(
            region(t)
                .grow(1.0)
                .child(section(t, "Device", "", device(t))),
        );
    col()
        .gap(space::S6)
        .child(top)
        .child(bottom)
        .child(region(t).child(section(t, "Buttons", "held now", held(t))))
}
