//! Controls: a state matrix (default, hover, pressed, focus, disabled), then the same controls
//! composed into setting rows and a sidebar.

use omnipad_ui::ty::{CAPTION, LABEL, txt};
use omnipad_ui::{
    Button, Family, Field, Icon, IconButton, Interaction, PadSilhouette, SegmentedControl, Select,
    SidebarItem, Slider, Status, Switch, Theme, Variant, radius, region, space,
};
use rune::{El, col, el, row};

use crate::{State, section};

const LABEL_W: f32 = 112.0;
const CELL_W: f32 = 176.0;

fn matrix_row(t: &Theme, name: &str, cell: impl Fn(Interaction) -> El) -> El {
    row()
        .h(40.0)
        .center_y()
        .child(txt(name, LABEL, t.c.text_2).w(LABEL_W))
        .children(Interaction::ALL.map(|st| row().w(CELL_W).center_y().child(cell(st))))
}

fn matrix(t: &Theme) -> El {
    let head = row()
        .h(24.0)
        .center_y()
        .child(el().w(LABEL_W))
        .children(Interaction::ALL.map(|st| txt(st.name(), CAPTION, t.c.text_3).w(CELL_W)));
    let variants = [
        ("Primary", Variant::Primary),
        ("Secondary", Variant::Secondary),
        ("Ghost", Variant::Ghost),
        ("Danger", Variant::Danger),
    ];
    let mut m = col().child(head);
    for (name, v) in variants {
        let label = match v {
            Variant::Danger => "Forget pad",
            Variant::Primary => "Apply",
            _ => "Calibrate",
        };
        m = m.child(matrix_row(t, name, |st| {
            Button::new(label).variant(v).state(st).build(t)
        }));
    }
    m.child(matrix_row(t, "Small, icon", |st| {
        Button::new("Rescan")
            .icon(Icon::Refresh)
            .secondary()
            .small()
            .state(st)
            .build(t)
    }))
    .child(matrix_row(t, "Icon button", |st| {
        row()
            .gap(space::S3)
            .center_y()
            .child(
                IconButton::new(Icon::Settings, "Settings")
                    .state(st)
                    .build(t),
            )
            .child(
                IconButton::new(Icon::Eye, "Show raw")
                    .active(true)
                    .state(st)
                    .build(t),
            )
            .child(
                IconButton::new(Icon::Plus, "Add")
                    .secondary()
                    .small()
                    .state(st)
                    .build(t),
            )
    }))
    .child(matrix_row(t, "Switch", |st| {
        row()
            .gap(space::S3)
            .child(Switch::new(true).label("On").state(st).build(t))
            .child(Switch::new(false).label("Off").state(st).build(t))
    }))
    .child(matrix_row(t, "Segmented", |st| {
        SegmentedControl::new(format!("seg-{}", st.name()), ["Off", "Aim", "Always"])
            .selected(1)
            .small()
            .segment_width(54.0)
            .state(st)
            .build(t)
    }))
    .child(matrix_row(t, "Slider", |st| {
        Slider::new(format!("sl-{}", st.name()), 0.62)
            .width(110.0)
            .readout("62%")
            .readout_width(34.0)
            .state(st)
            .build(t)
    }))
    .child(matrix_row(t, "Select", |st| {
        let mut layer = Vec::new();
        Select::new(format!("se-{}", st.name()), [("fps", "Shooter")])
            .current(Some("fps"))
            .width(150.0)
            .state(st)
            .build(t, &mut layer)
    }))
}

fn settings(s: &State, t: &Theme, layer: &mut Vec<El>) -> El {
    let profiles = [
        ("default", "Default"),
        ("fps", "Shooter"),
        ("racing", "Racing"),
        ("desktop", "Desktop mouse"),
    ];
    let select = Select::new("profile", profiles)
        .detail("fps", "Gyro aim, short dead zone")
        .detail("racing", "Wide trigger range")
        .detail("desktop", "Right stick moves the pointer")
        .current(Some(s.profile.as_str()))
        .open(s.profile_open)
        .label("Profile")
        .width(200.0)
        .on_toggle(|s: &mut State| s.profile_open = !s.profile_open)
        .on_close(|s: &mut State| s.profile_open = false)
        .on_choose(|s: &mut State, id: &str| {
            s.profile = id.to_owned();
            s.profile_open = false;
        })
        .build(t, layer);
    let w = 200.0;
    region(t)
        .w(560.0)
        .gap(0.0)
        .py(space::S2)
        .child(
            Field::new("Profile")
                .description("What this pad does when a game is focused")
                .control(select)
                .control_width(w)
                .build(t),
        )
        .child(
            Field::new("Haptics")
                .description("Pass rumble through to the pad")
                .control(
                    Switch::new(s.haptics)
                        .key("haptics")
                        .label("Haptics")
                        .on_toggle(|s: &mut State| s.haptics = !s.haptics)
                        .build(t),
                )
                .control_width(w)
                .divider(true)
                .build(t),
        )
        .child(
            Field::new("Sensitivity")
                .description("Right stick, applied after the curve")
                .control(
                    Slider::new("sensitivity", s.sensitivity)
                        .range(0.25..=3.0)
                        .step(0.05)
                        .width(140.0)
                        .readout(format!("{:.2}×", s.sensitivity))
                        .label("Sensitivity")
                        .on_change(|s: &mut State, v, _| s.sensitivity = v)
                        .build(t),
                )
                .control_width(w)
                .divider(true)
                .build(t),
        )
        .child(
            Field::new("Gyro")
                .description("When the gyro steers the camera")
                .control(
                    SegmentedControl::new("mode", ["Off", "Aim", "Always"])
                        .selected(s.mode)
                        .on_select(|s: &mut State, i| s.mode = i)
                        .build(t),
                )
                .control_width(w)
                .divider(true)
                .build(t),
        )
}

/// An open select whose menu hangs below its trigger.
fn menu(s: &State, t: &Theme, layer: &mut Vec<El>) -> El {
    let curves = [
        ("linear", "Linear"),
        ("smooth", "Smooth"),
        ("precise", "Precise"),
        ("aggressive", "Aggressive"),
    ];
    Select::new("curve", curves)
        .detail("smooth", "Gentle near centre")
        .detail("precise", "Slow first half")
        .current(Some("smooth"))
        .open(s.select_open)
        .label("Response curve")
        .width(200.0)
        .on_toggle(|s: &mut State| s.select_open = !s.select_open)
        .on_close(|s: &mut State| s.select_open = false)
        .on_choose(|s: &mut State, _: &str| s.select_open = false)
        .build(t, layer)
}

fn sidebar(t: &Theme) -> El {
    let pad = |f: Family| PadSilhouette::new(f).width(30.0);
    col()
        .w(280.0)
        .padding(space::S2)
        .gap(space::S1)
        .radius(radius::LG)
        .fill(t.c.canvas)
        .child(
            SidebarItem::new("p1", "DualSense")
                .meta("USB · 1,000 Hz")
                .leading(pad(Family::PlayStation).lightbar(t.c.accent).build(t))
                .status(Status::Ok)
                .selected(true)
                .build(t),
        )
        .child(
            SidebarItem::new("p2", "Xbox Wireless")
                .meta("Bluetooth · 62%")
                .leading(pad(Family::Xbox).build(t))
                .status(Status::Warn)
                .state(Interaction::Hover)
                .build(t),
        )
        .child(
            SidebarItem::new("p3", "Switch Pro")
                .meta("Pairing…")
                .leading(pad(Family::Nintendo).build(t))
                .status(Status::Pending)
                .build(t),
        )
}

pub fn view(s: &State, t: &Theme, layer: &mut Vec<El>) -> El {
    col()
        .gap(space::S8)
        .child(section(
            t,
            "States",
            "forced, so they sit side by side",
            matrix(t),
        ))
        .child(
            row()
                .gap(space::S10)
                .items_start()
                .child(section(
                    t,
                    "Setting rows",
                    "label left, control column right",
                    settings(s, t, layer),
                ))
                .child(section(
                    t,
                    "Sidebar",
                    "selected, hovered, pending",
                    sidebar(t),
                ))
                .child(section(
                    t,
                    "Menu",
                    "open, anchored, keyboard-driven",
                    menu(s, t, layer),
                )),
        )
}
