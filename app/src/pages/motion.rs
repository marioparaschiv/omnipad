//! Motion: aim with the gyro. Mode (off, or which stick it adds to) first; then how far the stick
//! moves per turn, an optional hold-to-aim button and inversion.

use omnipad_model::button as b;
use omnipad_model::{GyroMode, Profile};
use omnipad_ui::ty::signed;
use omnipad_ui::{Family, SegmentedControl, Select, StickPad, Switch, Theme};
use rune::El;

use super::Live;
use crate::kit::{CONTROL_W, RAIL_IN, columns, end, field, group, page, slider};
use crate::{State, labels};

const MODES: [(&str, GyroMode); 3] = [
    ("Off", GyroMode::Off),
    ("Right stick", GyroMode::RightStick),
    ("Left stick", GyroMode::LeftStick),
];
const HOLD: [u32; 6] = [
    b::LEFT_SHOULDER,
    b::RIGHT_SHOULDER,
    b::LEFT_STICK,
    b::RIGHT_STICK,
    b::SOUTH,
    b::WEST,
];

pub fn view(s: &State, p: &Profile, live: &Live, t: &Theme, layer: &mut Vec<El>) -> El {
    let g = p.gyro;
    let fam = Family::from(live.kind);
    let target = match g.mode {
        GyroMode::LeftStick => (live.raw.left_stick, live.mapped.left_stick),
        _ => (live.raw.right_stick, live.mapped.right_stick),
    };
    let [pitch, yaw, _] = live.raw.gyro;
    let rail = vec![
        StickPad::new(target.1)
            .key("gyro-stick")
            .raw(target.0)
            .size(RAIL_IN)
            .build(t),
        omnipad_ui::ty::txt(
            format!("Pitch {}  ·  Yaw {}", signed(pitch, 2), signed(yaw, 2)),
            omnipad_ui::ty::NUM_SM,
            t.c.text_2,
        ),
    ];
    let current = MODES.iter().position(|(_, m)| *m == g.mode).unwrap_or(0);
    let mode = SegmentedControl::new("gyro-mode", MODES.map(|(l, _)| l))
        .segment_width(((CONTROL_W - 4.0) / 3.0).floor())
        .selected(current)
        .on_select(|s: &mut State, i| s.edit(|p| p.gyro.mode = MODES[i].1))
        .build(t);
    let mut rows = vec![field(
        t,
        "Mode",
        (g.mode == GyroMode::Off).then_some("The gyro moves nothing"),
        mode,
        false,
    )];
    if g.mode != GyroMode::Off {
        let sens = slider(
            "Sensitivity",
            g.sensitivity,
            0.005..=0.1,
            format!("{:.3}", g.sensitivity),
        )
        .step(0.001)
        .on_change(|s: &mut State, v, _| s.edit(|p| p.gyro.sensitivity = v))
        .build(t);
        rows.push(field(
            t,
            "Sensitivity",
            Some("Stick per degree a second"),
            sens,
            true,
        ));

        let mut options: Vec<(String, String)> = vec![("always".into(), "Always on".into())];
        options.extend(HOLD.iter().map(|&i| {
            (
                i.to_string(),
                format!("While {} is held", labels::button(fam, i)),
            )
        }));
        let cur = g.hold_button.map_or("always".to_owned(), |i| i.to_string());
        let hold = Select::new("gyro-hold", options)
            .label("Active")
            .width(CONTROL_W)
            .current(Some(cur.as_str()))
            .open(s.is_open("gyro-hold"))
            .on_toggle(|s: &mut State| s.toggle("gyro-hold"))
            .on_close(|s: &mut State| s.open = None)
            .on_choose(|s: &mut State, id: &str| {
                s.open = None;
                let hold = id.parse::<u32>().ok();
                s.edit(|p| p.gyro.hold_button = hold);
            })
            .build(t, layer);
        rows.push(field(t, "Active", None, hold, true));
        rows.push(field(
            t,
            "Invert horizontal",
            None,
            end(Switch::new(g.invert_x)
                .label("Invert horizontal")
                .on_toggle(|s: &mut State| s.edit(|p| p.gyro.invert_x = !p.gyro.invert_x))
                .build(t)),
            true,
        ));
        rows.push(field(
            t,
            "Invert vertical",
            None,
            end(Switch::new(g.invert_y)
                .label("Invert vertical")
                .on_toggle(|s: &mut State| s.edit(|p| p.gyro.invert_y = !p.gyro.invert_y))
                .build(t)),
            true,
        ));
    }
    page(
        t,
        "Motion",
        None,
        vec![columns(
            t,
            rail,
            vec![group(t, "Aim with the gyro", None, rows)],
        )],
    )
}
