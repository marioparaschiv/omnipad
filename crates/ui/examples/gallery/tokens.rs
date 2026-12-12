//! Tokens: surfaces, ink, the accent ramp, status tones, the type scale, space and radii.

use omnipad_ui::ty::{self, CAPTION, LABEL, MONO, NUM, NUM_LG, NUM_SM, txt};
use omnipad_ui::{Accent, Status, StatusDot, Theme, elevate_overlay, radius, space};
use rune::{Color, El, col, el, row};

use crate::{State, section};

fn swatch(t: &Theme, name: &str, color: Color, ink: Color) -> El {
    let l = color.to_oklab()[0];
    col()
        .gap(space::S2)
        .w(76.0)
        .child(
            el().w_full()
                .h(52.0)
                .radius(radius::MD)
                .fill(color)
                .border(t.hair, t.c.line.alpha(0.6))
                .child(txt("Aa", ty::BODY_STRONG, ink).absolute(8.0, 6.0)),
        )
        .child(col().child(txt(name, LABEL, t.c.text_2)).child(txt(
            format!("L {:.3}", l),
            NUM_SM,
            t.c.text_3,
        )))
}

fn surfaces(t: &Theme) -> El {
    let c = &t.c;
    let list = [
        ("well", c.well, c.text),
        ("canvas", c.canvas, c.text),
        ("surface", c.surface, c.text),
        ("raised", c.raised, c.text),
        ("overlay", c.overlay, c.text),
        ("control", c.control, c.text),
        ("track", c.track, c.text),
    ];
    row()
        .gap(space::S3)
        .children(list.map(|(n, col_, ink)| swatch(t, n, col_, ink)))
}

fn ink(t: &Theme) -> El {
    let c = &t.c;
    let list = [
        ("text", c.text),
        ("text 2", c.text_2),
        ("text 3", c.text_3),
        ("disabled", c.text_disabled),
        ("accent text", c.accent_text),
    ];
    row().gap(space::S5).children(list.map(|(n, k)| {
        col()
            .gap(space::S1)
            .child(txt("Ag", ty::TITLE, k))
            .child(txt(n, CAPTION, c.text_3))
    }))
}

fn accent_ramp(t: &Theme) -> El {
    let c = &t.c;
    let list = [
        ("accent", c.accent, c.on_accent),
        ("hover", c.accent_hover, c.on_accent),
        ("press", c.accent_press, c.on_accent),
        ("subtle", c.accent_subtle, c.accent_text),
        ("line", c.accent_line, c.on_accent),
    ];
    row()
        .gap(space::S3)
        .children(list.map(|(n, f, k)| swatch(t, n, f, k)))
}

fn lightbars(t: &Theme) -> El {
    let accents = [
        ("Blue", Accent::BLUE),
        ("Red", Accent::RED),
        ("Green", Accent::GREEN),
        ("Amber", Accent::AMBER),
        ("Violet", Accent::VIOLET),
    ];
    row().gap(space::S3).children(accents.map(|(n, a)| {
        let at = t.with_accent(a);
        col()
            .gap(space::S2)
            .w(76.0)
            .child(
                el().w_full()
                    .h(28.0)
                    .radius(radius::SM)
                    .fill(at.c.accent)
                    .center()
                    .child(txt("On", ty::LABEL, at.c.on_accent)),
            )
            .child(
                row()
                    .gap(space::S1)
                    .center_y()
                    .child(el().size(6.0, 6.0).radius(3.0).fill(at.c.accent_text))
                    .child(txt(n, CAPTION, at.c.accent_text)),
            )
    }))
}

fn status(t: &Theme) -> El {
    let list = [
        ("Connected", Status::Ok),
        ("Low battery", Status::Warn),
        ("Lost", Status::Danger),
        ("Pairing", Status::Pending),
        ("Live", Status::Accent),
        ("Idle", Status::Idle),
    ];
    row().gap(space::S2).children(list.map(|(n, s)| {
        let tone = t.tone(s);
        row()
            .h(26.0)
            .pl(space::S2)
            .pr(space::S3)
            .gap(space::S2)
            .center_y()
            .radius(radius::FULL)
            .fill(tone.subtle)
            .child(StatusDot::new(s).build(t))
            .child(txt(n, LABEL, tone.fg))
    }))
}

fn type_scale(t: &Theme) -> El {
    let c = &t.c;
    let spec = |s: rune::TextStyle| format!("{} / {}", s.size, s.weight as u32);
    let mut rows = col().gap(space::S3);
    for (name, style) in ty::SCALE {
        rows = rows.child(
            row()
                .gap(space::S4)
                .items_baseline()
                .child(col().w(96.0).child(txt(name, CAPTION, c.text_2)).child(txt(
                    spec(style),
                    NUM_SM,
                    c.text_3,
                )))
                .child(txt(
                    if style.size > 16.0 {
                        "DualSense Edge"
                    } else {
                        "Adaptive triggers push back from 40% travel"
                    },
                    style,
                    c.text,
                )),
        );
    }
    let nums = row()
        .gap(space::S4)
        .items_baseline()
        .child(
            col()
                .w(96.0)
                .child(txt("Figures", CAPTION, c.text_2))
                .child(txt("tabular", NUM_SM, c.text_3)),
        )
        .child(txt(
            format!("{}  {}", ty::signed(0.42, 2), ty::signed(-0.18, 2)),
            NUM_LG,
            c.text,
        ))
        .child(el().w(space::S2))
        .child(txt("1,000 Hz", NUM, c.text))
        .child(txt("78%", NUM_SM, c.text_2))
        .child(txt("31 7F 80 00", MONO, c.text_2));
    rows.child(nums)
}

fn space_scale(t: &Theme) -> El {
    let c = &t.c;
    let bars = row()
        .gap(space::S3)
        .items_end()
        .children(space::ALL.map(|s| {
            col()
                .gap(space::S1)
                .items_center()
                .child(
                    el().size(s, s)
                        .radius(1.5)
                        .fill(c.accent_subtle)
                        .border(t.hair, c.accent_line),
                )
                .child(txt(format!("{}", s as u32), NUM_SM, c.text_3))
        }));
    let radii = row().gap(space::S2).children(radius::ALL.map(|(n, r)| {
        col()
            .gap(space::S1)
            .items_center()
            .child(el().size(28.0, 28.0).radius(r).fill(c.control))
            .child(txt(n, NUM_SM, c.text_3))
    }));
    row().gap(space::S8).items_end().child(bars).child(radii)
}

fn elevation(t: &Theme) -> El {
    let c = &t.c;
    let card = elevate_overlay(
        t,
        col()
            .w(200.0)
            .padding(space::S3)
            .gap(space::S1)
            .radius(radius::LG - 1.0)
            .fill(c.overlay)
            .border(t.hair, c.hairline),
    )
    .child(txt("Overlay", ty::BODY_STRONG, c.text))
    .child(txt("Menus and popovers only", CAPTION, c.text_2));
    row()
        .w_full()
        .h(112.0)
        .center()
        .radius(radius::LG)
        .fill(c.canvas)
        .child(card)
}

pub fn view(_s: &State, t: &Theme) -> El {
    let left = col()
        .w(600.0)
        .gap(space::S8)
        .child(section(
            t,
            "Surfaces",
            "separated by tone, not borders",
            surfaces(t),
        ))
        .child(section(t, "Ink", "", ink(t)))
        .child(section(
            t,
            "Accent",
            "derived from the lightbar",
            col()
                .gap(space::S4)
                .child(accent_ramp(t))
                .child(lightbars(t)),
        ))
        .child(section(t, "Status", "muted, never the accent", status(t)));
    let right = col()
        .grow(1.0)
        .gap(space::S8)
        .child(section(
            t,
            "Type",
            "Inter, tracking per size",
            type_scale(t),
        ))
        .child(section(
            t,
            "Space and radius",
            "4-point grid",
            space_scale(t),
        ))
        .child(section(
            t,
            "Elevation",
            "shadows only where something floats",
            elevation(t),
        ));
    row().gap(space::S12).child(left).child(right)
}
