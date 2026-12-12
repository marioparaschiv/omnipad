//! Triggers: the live trigger in the rail, Response (dead zone, full press) and, on a DualSense,
//! the resistance the trigger pushes back with when no game sets one.

use omnipad_model::{PadKind, Profile, TriggerEffect};
use omnipad_ui::{Family, SegmentedControl, Theme, TriggerGauge};
use rune::El;

use super::{Live, trigger};
use crate::kit::{CONTROL_W, RAIL_IN, columns, field, group, page, pct, slider};
use crate::{State, labels};

/// The effect modes offered, as DualSense simple-mode bytes. `None` is no effect.
const MODES: [(&str, Option<u8>); 4] = [
    ("Off", None),
    ("Resistance", Some(0x01)),
    ("Click", Some(0x02)),
    ("Vibration", Some(0x06)),
];

pub fn view(s: &State, p: &Profile, live: &Live, t: &Theme) -> El {
    let side = s.side.min(1);
    let tr = if side == 0 {
        p.left_trigger
    } else {
        p.right_trigger
    };
    let (l2, r2) = labels::triggers(Family::from(live.kind));
    let (raw, mapped) = if side == 0 {
        (live.raw.left_trigger, live.mapped.left_trigger)
    } else {
        (live.raw.right_trigger, live.mapped.right_trigger)
    };
    let scope = SegmentedControl::new("side", [l2, r2])
        .selected(side)
        .on_select(|s: &mut State, i| s.side = i)
        .build(t);

    let mut gauge = TriggerGauge::new(if side == 0 { l2 } else { r2 }, mapped)
        .raw(raw)
        .deadzone(tr.deadzone)
        .length(RAIL_IN * 0.6);
    if let Some((a, e, k)) = tr.effect.and_then(labels::trigger_zone) {
        gauge = gauge.resistance(a, e, k);
    }
    let rail = vec![gauge.build(t)];

    let dz = slider("Dead zone", tr.deadzone, 0.0..=0.5, pct(tr.deadzone))
        .step(0.01)
        .on_change(move |s: &mut State, v, _| s.edit(|p| trigger(p, side).deadzone = v))
        .build(t);
    let full = slider("Full press at", tr.outer, 0.5..=1.0, pct(tr.outer))
        .step(0.01)
        .on_change(move |s: &mut State, v, _| s.edit(|p| trigger(p, side).outer = v))
        .build(t);
    let mut groups = vec![group(
        t,
        "Response",
        None,
        vec![
            field(
                t,
                "Dead zone",
                Some("Presses this light don't count"),
                dz,
                false,
            ),
            field(t, "Full press at", None, full, true),
        ],
    )];
    if matches!(live.kind, PadKind::DualSense | PadKind::DualSenseEdge) || tr.effect.is_some() {
        groups.push(group(
            t,
            "Resistance",
            Some("When the game sets none".into()),
            effect_rows(tr.effect, side, t),
        ));
    }
    page(t, "Triggers", Some(scope), vec![columns(t, rail, groups)])
}

fn effect_rows(effect: Option<TriggerEffect>, side: usize, t: &Theme) -> Vec<El> {
    let mode = effect.map(|e| e.mode);
    let current = MODES.iter().position(|(_, m)| *m == mode).unwrap_or(0);
    let seg = SegmentedControl::new("effect", MODES.map(|(l, _)| l))
        .segment_width(((CONTROL_W - 4.0) / 4.0).floor())
        .selected(current)
        .on_select(move |s: &mut State, i| {
            s.edit(|p| {
                trigger(p, side).effect = MODES[i].1.map(|mode| TriggerEffect {
                    mode,
                    params: default_params(mode),
                });
            })
        })
        .build(t);
    let mut rows = vec![field(t, "Mode", None, seg, false)];
    let Some(e) = effect else { return rows };
    // Each simple mode keeps its numbers in fixed parameter bytes.
    let knobs: &[(&str, usize)] = match e.mode {
        0x01 => &[("Starts at", 0), ("Strength", 1)],
        0x02 => &[("Starts at", 0), ("Ends at", 1), ("Strength", 2)],
        0x06 => &[("Speed", 0), ("Strength", 1), ("Starts at", 2)],
        _ => &[],
    };
    for &(label, i) in knobs {
        let v = e.params[i] as f32 / 255.0;
        let sl = slider(label, v, 0.0..=1.0, pct(v))
            .step(0.01)
            .on_change(move |s: &mut State, v, _| {
                s.edit(|p| {
                    if let Some(e) = &mut trigger(p, side).effect {
                        e.params[i] = (v * 255.0).round() as u8;
                    }
                })
            })
            .build(t);
        rows.push(field(t, label, None, sl, true));
    }
    rows
}

fn default_params(mode: u8) -> [u8; 10] {
    let mut p = [0u8; 10];
    match mode {
        0x01 => p[..2].copy_from_slice(&[90, 160]),
        0x02 => p[..3].copy_from_slice(&[70, 160, 200]),
        0x06 => p[..3].copy_from_slice(&[30, 120, 40]),
        _ => {}
    }
    p
}
