//! Glyphs: every family's buttons released and pressed, controller silhouettes and the icon set.

use omnipad_model::button as b;
use omnipad_ui::ty::{CAPTION, LABEL, txt};
use omnipad_ui::{ButtonGlyph, Family, Icon, PadSilhouette, Part, Theme, icon, part_name, space};
use rune::{El, col, el, row};

use crate::{State, section};

const FAMILIES: [Family; 3] = [Family::PlayStation, Family::Xbox, Family::Nintendo];
const NAME_W: f32 = 104.0;

/// Groups of parts drawn per family, with a column caption.
const GROUP_W: [f32; 6] = [136.0, 136.0, 196.0, 76.0, 156.0, 112.0];

fn groups() -> [(&'static str, Vec<Part>, bool); 6] {
    let btn = |v: &[u32]| v.iter().map(|i| Part::Button(*i)).collect::<Vec<_>>();
    [
        ("Face", btn(&[b::SOUTH, b::EAST, b::WEST, b::NORTH]), false),
        (
            "Pressed",
            btn(&[b::SOUTH, b::EAST, b::WEST, b::NORTH]),
            true,
        ),
        (
            "Shoulders",
            vec![
                Part::Button(b::LEFT_SHOULDER),
                Part::LeftTrigger,
                Part::RightTrigger,
                Part::Button(b::RIGHT_SHOULDER),
            ],
            false,
        ),
        ("Sticks", btn(&[b::LEFT_STICK, b::RIGHT_STICK]), false),
        (
            "D-pad",
            btn(&[b::DPAD_UP, b::DPAD_RIGHT, b::DPAD_DOWN, b::DPAD_LEFT]),
            false,
        ),
        ("System", btn(&[b::BACK, b::GUIDE, b::START]), false),
    ]
}

fn glyph(t: &Theme, f: Family, p: Part, pressed: bool) -> El {
    let g = match p {
        Part::Button(idx) => ButtonGlyph::new(f, idx)
            .pressed(pressed || (idx == b::DPAD_RIGHT) || idx == b::RIGHT_STICK),
        Part::LeftTrigger => ButtonGlyph::trigger(f, false).value(0.3),
        Part::RightTrigger => ButtonGlyph::trigger(f, true).value(0.8),
    };
    g.build(t)
}

fn families(t: &Theme) -> El {
    let gs = groups();
    let mut head = row()
        .h(20.0)
        .gap(space::S8)
        .child(el().w(NAME_W - space::S8));
    for ((cap, _, _), w) in gs.iter().zip(GROUP_W) {
        head = head.child(txt(*cap, CAPTION, t.c.text_3).w(w));
    }
    let mut rows = col().gap(space::S5);
    for f in FAMILIES {
        let mut r = row()
            .gap(space::S8)
            .center_y()
            .child(txt(f.name(), LABEL, t.c.text_2).w(NAME_W - space::S8));
        for ((_, parts, pressed), w) in gs.iter().zip(GROUP_W) {
            r = r.child(
                row()
                    .w(w)
                    .gap(space::S2)
                    .center_y()
                    .children(parts.iter().map(|p| glyph(t, f, *p, *pressed))),
            );
        }
        rows = rows.child(r);
    }
    let native = row()
        .gap(space::S8)
        .center_y()
        .child(txt("Native", LABEL, t.c.text_2).w(NAME_W - space::S8))
        .child(row().w(GROUP_W[0]).gap(space::S2).children(
            [b::SOUTH, b::EAST, b::WEST, b::NORTH].map(|i| {
                ButtonGlyph::new(Family::PlayStation, i)
                    .native_colors(true)
                    .build(t)
            }),
        ))
        .child(row().w(GROUP_W[1]).gap(space::S2).children(
            [b::SOUTH, b::EAST, b::WEST, b::NORTH].map(|i| {
                ButtonGlyph::new(Family::Xbox, i)
                    .native_colors(true)
                    .build(t)
            }),
        ))
        .child(txt(
            format!(
                "{} and {} in their printed colours, opt-in for prompts that must match the pad",
                part_name(Family::PlayStation, Part::Button(b::SOUTH)),
                part_name(Family::Xbox, Part::Button(b::SOUTH))
            ),
            CAPTION,
            t.c.text_3,
        ));
    col().gap(space::S3).child(head).child(rows.child(native))
}

fn silhouettes(t: &Theme) -> El {
    row()
        .gap(space::S10)
        .items_end()
        .children(Family::ALL.map(|f| {
            let s = PadSilhouette::new(f).width(112.0);
            let s = if f == Family::PlayStation {
                s.lightbar(t.c.accent)
            } else {
                s
            };
            col()
                .gap(space::S3)
                .items_center()
                .child(s.build(t))
                .child(txt(f.name(), CAPTION, t.c.text_2))
        }))
}

fn icons(t: &Theme) -> El {
    let cell = |i: Icon| {
        col()
            .w(96.0)
            .gap(space::S2)
            .items_center()
            .child(icon(i, 20.0, t.c.text))
            .child(txt(i.name(), CAPTION, t.c.text_3))
    };
    let all = Icon::ALL;
    col()
        .gap(space::S4)
        .child(row().children(all[..10].iter().map(|i| cell(*i))))
        .child(row().children(all[10..].iter().map(|i| cell(*i))))
}

/// One glyph and one silhouette across the sizes the app uses, from inline prompt to hero.
fn sizes(t: &Theme) -> El {
    let sz = [20.0, 24.0, 28.0, 36.0, 44.0];
    let glyphs = |f: Family, i: u32, pressed: bool| {
        row()
            .gap(space::S3)
            .center_y()
            .children(sz.map(|d| ButtonGlyph::new(f, i).size(d).pressed(pressed).build(t)))
    };
    row()
        .gap(space::S10)
        .items_end()
        .child(glyphs(Family::PlayStation, b::NORTH, false))
        .child(glyphs(Family::Xbox, b::SOUTH, true))
        .child(row().gap(space::S5).center_y().children(
            [24.0, 32.0, 48.0, 64.0].map(|w| PadSilhouette::new(Family::Xbox).width(w).build(t)),
        ))
}

pub fn view(_s: &State, t: &Theme) -> El {
    col()
        .gap(space::S10)
        .child(section(
            t,
            "Buttons",
            "released and pressed; triggers at 30% and 80%",
            families(t),
        ))
        .child(section(
            t,
            "Silhouettes",
            "one per family; the lightbar takes the accent",
            silhouettes(t),
        ))
        .child(section(
            t,
            "Icons",
            "24-point grid, 1.5-point stroke",
            icons(t),
        ))
        .child(section(
            t,
            "Sizes",
            "20 to 44 points; strokes stay in points as glyphs scale",
            sizes(t),
        ))
}
