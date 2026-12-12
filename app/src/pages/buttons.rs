//! Buttons: the controller in the rail, lit as you press, and one row per button with what games
//! get when you press it: itself, another button, or nothing.

use omnipad_model::button as b;
use omnipad_model::{ButtonMap, PadKind, Profile};
use omnipad_ui::{Family, PadModel, Select, SkinModel, Theme};
use rune::El;

use super::Live;
use crate::kit::{CONTROL_W, RAIL_IN, columns, field, group, page};
use crate::{State, labels};

const SAME: &str = "same";
const OFF: &str = "off";

pub fn view(s: &State, p: &Profile, live: &Live, t: &Theme, layer: &mut Vec<El>) -> El {
    let fam = Family::from(live.kind);
    let picture = match SkinModel::new(live.kind, &live.mapped) {
        Some(m) => m.width(RAIL_IN).build(t),
        None => PadModel::new(fam, &live.mapped)
            .width(RAIL_IN)
            .touchpad(live.caps.touchpad)
            .build(t),
    };
    let mut system = vec![b::BACK, b::START, b::GUIDE];
    if matches!(
        live.kind,
        PadKind::DualSense | PadKind::DualSenseEdge | PadKind::XboxOne | PadKind::Generic
    ) {
        system.push(b::MISC1);
    }
    if live.caps.touchpad || live.kind == PadKind::Generic {
        system.push(b::TOUCHPAD);
    }
    let mut groups_spec: Vec<(&str, Vec<u32>)> = vec![
        ("Face buttons", vec![b::SOUTH, b::EAST, b::WEST, b::NORTH]),
        (
            "D-pad",
            vec![b::DPAD_UP, b::DPAD_DOWN, b::DPAD_LEFT, b::DPAD_RIGHT],
        ),
        (
            "Shoulders and sticks",
            vec![
                b::LEFT_SHOULDER,
                b::RIGHT_SHOULDER,
                b::LEFT_STICK,
                b::RIGHT_STICK,
            ],
        ),
        ("System", system),
    ];
    if matches!(
        live.kind,
        PadKind::DualSenseEdge | PadKind::SteamController | PadKind::SteamController2026
    ) {
        groups_spec.push((
            "Back buttons",
            vec![
                b::LEFT_PADDLE1,
                b::RIGHT_PADDLE1,
                b::LEFT_PADDLE2,
                b::RIGHT_PADDLE2,
            ],
        ));
    }
    // Every button a row can send: the same set the page lists.
    let targets: Vec<u32> = groups_spec
        .iter()
        .flat_map(|(_, v)| v.iter().copied())
        .collect();
    let groups = groups_spec
        .iter()
        .map(|(title, bits)| {
            let changed = bits.iter().filter(|&&i| current(p, i) != SAME).count();
            let rows = bits
                .iter()
                .enumerate()
                .map(|(n, &i)| row(s, p, fam, &targets, i, n > 0, t, layer))
                .collect();
            group(
                t,
                title,
                (changed > 0).then(|| format!("{changed} changed")),
                rows,
            )
        })
        .collect();
    page(t, "Buttons", None, vec![columns(t, vec![picture], groups)])
}

/// The row's choice id: `same`, `off`, or the target button's index.
fn current(p: &Profile, i: u32) -> String {
    match p.buttons.iter().rev().find(|m| m.from == i) {
        None => SAME.into(),
        Some(m) if m.to == 0 => OFF.into(),
        Some(m) if m.to == b::bit(i) => SAME.into(),
        Some(m) => m.to.trailing_zeros().to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
fn row(
    s: &State,
    p: &Profile,
    fam: Family,
    targets: &[u32],
    i: u32,
    divider: bool,
    t: &Theme,
    layer: &mut Vec<El>,
) -> El {
    let name = labels::button(fam, i);
    let mut options: Vec<(String, String)> = vec![(SAME.into(), name.to_owned())];
    options.extend(
        targets
            .iter()
            .filter(|&&j| j != i)
            .map(|&j| (j.to_string(), labels::button(fam, j).to_owned())),
    );
    options.push((OFF.into(), "Disabled".into()));
    let key = format!("button-{i}");
    let cur = current(p, i);
    let sel = Select::new(key.clone(), options)
        .label(name)
        .width(CONTROL_W)
        .current(Some(cur.as_str()))
        .open(s.is_open(&key))
        .on_toggle(move |s: &mut State| s.toggle(&key))
        .on_close(|s: &mut State| s.open = None)
        .on_choose(move |s: &mut State, id: &str| {
            s.open = None;
            let to = match id {
                SAME => None,
                OFF => Some(0),
                n => n.parse::<u32>().ok().map(b::bit),
            };
            s.edit(|p| {
                p.buttons.retain(|m| m.from != i);
                if let Some(to) = to {
                    p.buttons.push(ButtonMap { from: i, to });
                }
            });
        })
        .build(t, layer);
    field(t, name, None, sel, divider)
}
