//! Sticks: the live stick to scale in the rail (dead zone and outer edge drawn), Response and
//! Axes groups for the side picked in the title row.

use omnipad_model::Profile;
use omnipad_ui::{SegmentedControl, StickPad, Switch, Theme};
use rune::El;

use super::{Live, stick};
use crate::State;
use crate::kit::{RAIL_IN, columns, end, field, group, page, pct, slider};

pub fn view(s: &State, p: &Profile, live: &Live, t: &Theme) -> El {
    let side = s.side.min(1);
    let st = if side == 0 {
        p.left_stick
    } else {
        p.right_stick
    };
    let (raw, mapped) = if side == 0 {
        (live.raw.left_stick, live.mapped.left_stick)
    } else {
        (live.raw.right_stick, live.mapped.right_stick)
    };
    let scope = SegmentedControl::new("side", ["Left stick", "Right stick"])
        .selected(side)
        .on_select(|s: &mut State, i| s.side = i)
        .build(t);
    let rail = vec![
        StickPad::new(mapped)
            .key("stick")
            .raw(raw)
            .deadzone(st.deadzone)
            .outer(st.outer)
            .size(RAIL_IN)
            .build(t),
    ];

    let dz = slider("Dead zone", st.deadzone, 0.0..=0.5, pct(st.deadzone))
        .step(0.01)
        .on_change(move |s: &mut State, v, _| s.edit(|p| stick(p, side).deadzone = v))
        .build(t);
    let outer = slider("Outer edge", st.outer, 0.5..=1.0, pct(st.outer))
        .step(0.01)
        .on_change(move |s: &mut State, v, _| s.edit(|p| stick(p, side).outer = v))
        .build(t);
    let curve = slider(
        "Response curve",
        st.curve,
        0.5..=3.0,
        format!("{:.2}×", st.curve),
    )
    .step(0.05)
    .on_change(move |s: &mut State, v, _| s.edit(|p| stick(p, side).curve = v))
    .build(t);
    let response = vec![
        field(
            t,
            "Dead zone",
            Some("Ignore small movements near centre"),
            dz,
            false,
        ),
        field(
            t,
            "Outer edge",
            Some("Full output before the rim"),
            outer,
            true,
        ),
        field(
            t,
            "Response curve",
            Some("Above 1× is finer near centre"),
            curve,
            true,
        ),
    ];

    let invert = |label: &'static str, on: bool, y: bool| {
        end(Switch::new(on)
            .label(label)
            .on_toggle(move |s: &mut State| {
                s.edit(|p| {
                    let st = stick(p, side);
                    if y {
                        st.invert_y = !st.invert_y;
                    } else {
                        st.invert_x = !st.invert_x;
                    }
                })
            })
            .build(t))
    };
    let axes = vec![
        field(
            t,
            "Invert horizontal",
            None,
            invert("Invert horizontal", st.invert_x, false),
            false,
        ),
        field(
            t,
            "Invert vertical",
            None,
            invert("Invert vertical", st.invert_y, true),
            true,
        ),
    ];
    let groups = vec![
        group(t, "Response", None, response),
        group(t, "Axes", None, axes),
    ];
    page(t, "Sticks", Some(scope), vec![columns(t, rail, groups)])
}
