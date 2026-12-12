//! The live accent: one small pad panel rendered under DualSense blue, red and green lightbars.

use omnipad_model::button as b;
use omnipad_ui::ty::{CAPTION, HEADING, txt};
use omnipad_ui::{
    Accent, Button, ButtonGlyph, Family, Field, Icon, LightbarSwatch, Meter, PadSilhouette,
    SegmentedControl, Slider, Sparkline, Status, StatusDot, StickPad, Switch, Theme, TriggerGauge,
    region, space,
};
use rune::{El, col, row};

use crate::State;

fn panel(s: &State, t: &Theme, name: &str, rgb: [u8; 3]) -> El {
    let c = &t.c;
    let head = row()
        .gap(space::S3)
        .center_y()
        .child(
            PadSilhouette::new(Family::PlayStation)
                .width(44.0)
                .lightbar(c.accent)
                .build(t),
        )
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(txt("DualSense", HEADING, c.text))
                .child(
                    row()
                        .gap(space::S2)
                        .center_y()
                        .child(StatusDot::new(Status::Ok).build(t))
                        .child(txt("USB · 1,000 Hz", CAPTION, c.text_2)),
                ),
        )
        .child(LightbarSwatch::new(Some(rgb)).hide_hex().build(t));
    let live =
        row()
            .gap(space::S5)
            .center_y()
            .child(
                StickPad::new([0.42, 0.31])
                    .raw([0.46, 0.35])
                    .deadzone(0.08)
                    .size(112.0)
                    .build(t),
            )
            .child(
                col()
                    .grow(1.0)
                    .gap(space::S3)
                    .child(
                        TriggerGauge::new("R2", 0.64)
                            .horizontal()
                            .resistance(0.3, 0.7, 0.7)
                            .length(170.0)
                            .build(t),
                    )
                    .child(row().gap(space::S2).children(
                        [b::SOUTH, b::EAST, b::WEST, b::NORTH].map(|i| {
                            ButtonGlyph::new(Family::PlayStation, i)
                                .pressed(i == b::SOUTH)
                                .size(24.0)
                                .build(t)
                        }),
                    )),
            );
    let fields = col()
        .child(
            Field::new("Haptics")
                .control(Switch::new(true).label("Haptics").build(t))
                .control_width(150.0)
                .build(t),
        )
        .child(
            Field::new("Gyro")
                .control(
                    SegmentedControl::new(format!("g-{name}"), ["Off", "Aim", "On"])
                        .selected(1)
                        .small()
                        .build(t),
                )
                .control_width(150.0)
                .divider(true)
                .build(t),
        )
        .child(
            Field::new("Sensitivity")
                .control(
                    Slider::new(format!("s-{name}"), 0.55)
                        .label("Sensitivity")
                        .width(100.0)
                        .readout("1.40×")
                        .readout_width(36.0)
                        .build(t),
                )
                .control_width(150.0)
                .divider(true)
                .build(t),
        );
    let actions = row()
        .gap(space::S2)
        .child(Button::new("Apply").primary().build(t))
        .child(Button::new("Rescan").icon(Icon::Refresh).ghost().build(t));
    col()
        .gap(space::S3)
        .child(txt(name, CAPTION, c.text_3))
        .child(
            region(t)
                .w_full()
                .child(head)
                .child(live)
                .child(
                    Sparkline::new(0.0, 64.0)
                        .fill_width()
                        .range(1.0)
                        .label("Gyro pitch")
                        .series(&s.gyro[0], c.accent)
                        .series(&s.gyro[1], c.tick)
                        .build(t),
                )
                .child(Meter::new(0.78).label("Battery").tone(Status::Ok).build(t))
                .child(fields)
                .child(actions),
        )
}

/// Arbitrary lightbars, including a dim one and a near-white one, and what they resolve to.
fn any_lightbar(t: &Theme) -> El {
    let bars: [(&str, [u8; 3]); 7] = [
        ("Violet", [0x80, 0x20, 0xff]),
        ("Cyan", [0x00, 0xc8, 0xe0]),
        ("Amber", [0xff, 0xa0, 0x00]),
        ("Pink", [0xff, 0x40, 0x90]),
        ("Lime", [0xa0, 0xff, 0x00]),
        ("Dim red", [0x30, 0x04, 0x02]),
        ("White", [0xf0, 0xf0, 0xff]),
    ];
    row().gap(space::S4).children(bars.map(|(name, rgb)| {
        let at = t.with_accent(Accent::from_rgb(rgb));
        col()
            .grow(1.0)
            .w(0.0)
            .gap(space::S3)
            .padding(space::S3)
            .radius(omnipad_ui::radius::LG)
            .fill(t.c.raised)
            .child(
                row()
                    .justify_between()
                    .center_y()
                    .child(txt(name, CAPTION, at.c.text_2))
                    .child(LightbarSwatch::new(Some(rgb)).hide_hex().build(&at)),
            )
            .child(
                row()
                    .gap(space::S2)
                    .center_y()
                    .child(Button::new("Apply").primary().small().build(&at))
                    .child(Switch::new(true).label(name).build(&at)),
            )
    }))
}

pub fn view(s: &State, t: &Theme) -> El {
    let panels = [
        ("Blue · 00 40 FF", [0x00, 0x40, 0xff]),
        ("Red · FF 20 10", [0xff, 0x20, 0x10]),
        ("Green · 10 D0 40", [0x10, 0xd0, 0x40]),
    ];
    let main = row()
        .gap(space::S6)
        .items_start()
        .children(panels.map(|(name, rgb)| {
            let at = t.with_accent(Accent::from_rgb(rgb));
            panel(s, &at, name, rgb).grow(1.0).w(0.0)
        }));
    col().gap(space::S8).child(main).child(crate::section(
        t,
        "Any lightbar",
        "hue and chroma survive; lightness is the theme's, so dim and white bars stay legible",
        any_lightbar(t),
    ))
}
