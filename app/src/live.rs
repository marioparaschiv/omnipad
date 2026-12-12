//! Live input: the controller itself, every part lighting as it's held or moved, over a mirrored
//! row of precise instruments (left stick and trigger, motion, right trigger and stick). The
//! ghost marks are what the pad sends; the accent marks are what games get.

use omnipad_model::button as b;
use omnipad_model::{PadKind, PadView};
use omnipad_ui::ty::{CAPTION, NUM_SM, signed, txt};
use omnipad_ui::{
    Family, PadModel, SectionHeader, SkinModel, Sparkline, StickPad, Theme, TriggerGauge, region,
    space,
};
use rune::{El, col, el, row};

use crate::labels;
use crate::{State, accent_of};

const STICK: f32 = 128.0;
const MODEL_W: f32 = 480.0;

fn differs(pad: &PadView) -> bool {
    let (r, m) = (&pad.raw, &pad.mapped);
    r.buttons != m.buttons
        || r.left_stick != m.left_stick
        || r.right_stick != m.right_stick
        || r.left_trigger != m.left_trigger
        || r.right_trigger != m.right_trigger
}

pub fn view(s: &State, pad: &PadView, t: &Theme) -> El {
    let fam = Family::from(pad.info.kind);
    let mapped = &pad.mapped;
    let lightbar = pad
        .game_output
        .lightbar
        .map(|_| t.with_accent(accent_of(Some(pad))).c.accent);
    let model = match SkinModel::new(pad.info.kind, mapped) {
        Some(m) => m
            .width(MODEL_W)
            .lightbar(lightbar)
            .player_leds(pad.game_output.player_leds)
            .build(t),
        None => PadModel::new(fam, mapped)
            .width(MODEL_W)
            .touchpad(pad.info.caps.touchpad)
            .paddles(matches!(
                pad.info.kind,
                PadKind::DualSenseEdge | PadKind::SteamController | PadKind::SteamController2026
            ))
            .lightbar(lightbar)
            .build(t),
    };

    let note = if differs(pad) {
        "dot: what games get · ring: what the pad sends"
    } else {
        "what games get"
    };
    let held = (0..b::COUNT).filter(|&i| mapped.pressed(i)).count();
    let held = txt(
        format!("{held} held"),
        NUM_SM,
        if held > 0 { t.c.text_2 } else { t.c.text_3 },
    )
    .key("held");
    region(t)
        .key("live-input")
        .w_full()
        .gap(space::S5)
        .child(
            SectionHeader::new("Live input")
                .meta(note)
                .trailing(held)
                .build(t),
        )
        .child(row().w_full().center().py(space::S2).child(model))
        .child(instruments(s, pad, t))
        .children(remapped(pad, t))
}

/// Left stick and trigger | motion | right trigger and stick, mirrored about the centre.
fn instruments(s: &State, pad: &PadView, t: &Theme) -> El {
    let fam = Family::from(pad.info.kind);
    let h = s.history.get(&pad.info.id);
    let (raw, mapped) = (&pad.raw, &pad.mapped);
    let trail = |side: Option<&std::collections::VecDeque<[f32; 2]>>| {
        side.map(|d| d.iter().copied().collect::<Vec<_>>())
            .unwrap_or_default()
    };
    let stick =
        |key: &str, name: &str, r: [f32; 2], m: [f32; 2], tr: Vec<[f32; 2]>, clicked: bool| {
            col()
                .gap(space::S2)
                .items_center()
                .child(
                    StickPad::new(m)
                        .key(key)
                        .raw(r)
                        .trail(&tr)
                        .pressed(clicked)
                        .size(STICK)
                        .build(t),
                )
                .child(txt(name, CAPTION, t.c.text_3))
        };
    let (l2, r2) = labels::triggers(fam);
    let zone = |e: Option<omnipad_model::TriggerEffect>| e.and_then(labels::trigger_zone);
    let gauge = |name: &str, r: f32, m: f32, z: Option<(f32, f32, f32)>| {
        let g = TriggerGauge::new(name, m).raw(r).length(STICK);
        match z {
            Some((a, e, k)) => g.resistance(a, e, k),
            None => g,
        }
        .build(t)
    };
    let left = row()
        .key("left-side")
        .gap(space::S5)
        .items_start()
        .child(stick(
            "left-stick",
            "Left stick",
            raw.left_stick,
            mapped.left_stick,
            trail(h.map(|h| &h.left)),
            raw.pressed(b::LEFT_STICK),
        ))
        .child(gauge(
            l2,
            raw.left_trigger,
            mapped.left_trigger,
            zone(pad.game_output.left_trigger),
        ));
    let right = row()
        .key("right-side")
        .gap(space::S5)
        .items_start()
        .child(gauge(
            r2,
            raw.right_trigger,
            mapped.right_trigger,
            zone(pad.game_output.right_trigger),
        ))
        .child(stick(
            "right-stick",
            "Right stick",
            raw.right_stick,
            mapped.right_stick,
            trail(h.map(|h| &h.right)),
            raw.pressed(b::RIGHT_STICK),
        ));
    let r = row()
        .key("instruments")
        .w_full()
        .gap(space::S8)
        .items_start();
    match motion(s, pad, t) {
        Some(middle) => r.child(left).child(middle).child(right),
        // No gyro: the two sides close in under the model instead of leaving a hole.
        None => r.center().child(left).child(el().w(120.0)).child(right),
    }
}

/// Gyro traces with their readings, for pads that have a gyro; fills the space between sides.
fn motion(s: &State, pad: &PadView, t: &Theme) -> Option<El> {
    let h = s.history.get(&pad.info.id).filter(|_| pad.info.caps.gyro)?;
    let c = &t.c;
    let colors = [c.accent, c.text_2, c.tick];
    let names = ["Pitch", "Yaw", "Roll"];
    let mut spark = Sparkline::new(0.0, 96.0)
        .fill_width()
        .range(1.0)
        .label("Gyro");
    for (trace, color) in h.gyro.iter().zip(colors) {
        spark = spark.series(trace, color);
    }
    let legend = row().w_full().justify_between().children((0..3).map(|i| {
        row()
            .gap(space::S1 + 2.0)
            .center_y()
            .child(el().size(10.0, 2.0).radius(1.0).fill(colors[i]))
            .child(txt(names[i], CAPTION, c.text_2))
            .child(txt(signed(pad.raw.gyro[i], 2), NUM_SM, c.text).w(38.0))
    }));
    Some(
        col()
            .key("motion")
            .grow(1.0)
            .min_w(160.0)
            .gap(space::S3)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(txt("Gyro", CAPTION, c.text_3))
                    .child(txt("rad/s", CAPTION, c.text_3)),
            )
            .child(spark.build(t))
            .child(legend),
    )
}

fn remapped(pad: &PadView, t: &Theme) -> Option<El> {
    let fam = Family::from(pad.info.kind);
    let st = &pad.mapped;
    (pad.raw.buttons != st.buttons).then(|| {
        let names: Vec<&str> = (0..b::COUNT)
            .filter(|&i| st.pressed(i))
            .map(|i| labels::button(fam, i))
            .collect();
        txt(
            format!(
                "Remapped: games get {}",
                if names.is_empty() {
                    "nothing".into()
                } else {
                    names.join(", ")
                }
            ),
            CAPTION,
            t.c.text_3,
        )
        .key("remapped")
    })
}
