//! Lights: the lightbar colour to show while no game sets one, and whether games may drive the
//! lights, rumble and trigger effects at all.

use omnipad_model::Profile;
use omnipad_ui::{
    Accent, Family, LightbarSwatch, PadModel, SegmentedControl, SkinModel, Switch, Theme, radius,
    space,
};
use rune::{El, el, row};
use rune_kit::headless;

use super::Live;
use crate::State;
use crate::kit::{CONTROL_W, RAIL_IN, columns, end, field, group, page};

const COLOURS: [[u8; 3]; 8] = [
    [0, 64, 255],
    [0, 190, 255],
    [40, 200, 80],
    [255, 150, 0],
    [255, 40, 40],
    [230, 40, 160],
    [140, 60, 255],
    [255, 255, 255],
];

pub fn view(p: &Profile, live: &Live, t: &Theme) -> El {
    let lit = p
        .lightbar
        .map(|rgb| t.with_accent(Accent::from_rgb(rgb)).c.accent);
    let picture = match SkinModel::new(live.kind, &live.mapped) {
        Some(m) => m.width(RAIL_IN).lightbar(lit).build(t),
        None => PadModel::new(Family::from(live.kind), &live.mapped)
            .width(RAIL_IN)
            .lightbar(lit)
            .build(t),
    };
    let rail = vec![picture, LightbarSwatch::new(p.lightbar).build(t)];

    let mode = SegmentedControl::new("lightbar-mode", ["Game sets it", "Colour"])
        .segment_width(((CONTROL_W - 4.0) / 2.0).floor())
        .selected(p.lightbar.is_some() as usize)
        .on_select(|s: &mut State, i| {
            s.edit(|p| p.lightbar = (i == 1).then(|| p.lightbar.unwrap_or(COLOURS[0])))
        })
        .build(t);
    let mut rows = vec![field(t, "Mode", None, mode, false)];
    if let Some(cur) = p.lightbar {
        let swatches = row()
            .w_full()
            .justify_between()
            .center_y()
            .children(COLOURS.map(|rgb| swatch(t, rgb, rgb == cur)));
        rows.push(field(t, "Colour", None, swatches, true));
    }
    let feedback = Switch::new(p.forward_feedback)
        .label("Games control lights and rumble")
        .on_toggle(|s: &mut State| s.edit(|p| p.forward_feedback = !p.forward_feedback))
        .build(t);
    let games = vec![field(
        t,
        "Games control lights and rumble",
        Some("Off keeps your colour and no rumble"),
        end(feedback),
        false,
    )];
    page(
        t,
        "Lights",
        None,
        vec![columns(
            t,
            rail,
            vec![
                group(t, "Lightbar", None, rows),
                group(t, "Games", None, games),
            ],
        )],
    )
}

fn swatch(t: &Theme, rgb: [u8; 3], on: bool) -> El {
    let c = t.with_accent(Accent::from_rgb(rgb)).c.accent;
    let dot = el().size(22.0, 22.0).radius(radius::FULL).fill(c);
    let dot = if on {
        dot.outline(2.0, 2.0, t.c.text)
    } else {
        dot
    };
    let label = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
    headless::Button::new(el().padding(space::S0).child(dot))
        .label(label)
        .on_press(rune::TxHandler::new(
            move |s: &mut State, _: &mut rune::Tx| s.edit(|p| p.lightbar = Some(rgb)),
        ))
        .build()
}
