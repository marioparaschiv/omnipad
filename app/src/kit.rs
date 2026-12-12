//! The page grid every settings page shares (docs: omnipad-design/RULES.md): a 40 pt title row,
//! a 336 pt rail on the left, groups with their heading above a region, and Field rows with a
//! 280 pt control column whose slider values end in one 56 pt slot.

use omnipad_ui::ty::{HEADING, LABEL, TITLE, txt};
use omnipad_ui::{Field, Slider, Theme, region, space};
use rune::{El, ScrollSpec, col, row};

pub const RAIL_W: f32 = 336.0;
pub const RAIL_IN: f32 = RAIL_W - 2.0 * space::S5;
pub const CONTROL_W: f32 = 280.0;
pub const VALUE_W: f32 = 56.0;
const TRACK_W: f32 = CONTROL_W - space::S3 - VALUE_W;
const HEAD_H: f32 = 28.0;

/// A page: the title row (title left, scope controls right), S6, then the body, scrolling.
pub fn page(t: &Theme, title: &str, scope: Option<El>, body: Vec<El>) -> El {
    let head = row()
        .key("page-head")
        .w_full()
        .h(40.0)
        .center_y()
        .justify_between()
        .child(
            txt(title, TITLE, t.c.text)
                .key("page-title")
                .role("heading"),
        )
        .children(scope);
    let content = col()
        .w_full()
        .px(space::S8)
        .pt(space::S8)
        .pb(space::S8)
        .gap(space::S6)
        .child(head)
        .children(body);
    col()
        .key("main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .scroll(ScrollSpec::default())
        .child(content)
}

/// The rail (live instrument) on the left and the settings column on the right.
pub fn columns(t: &Theme, rail: Vec<El>, groups: Vec<El>) -> El {
    let rail = region(t)
        .w(RAIL_W)
        .mt(HEAD_H + space::S2)
        .gap(space::S5)
        .items_center()
        .children(rail);
    row()
        .w_full()
        .gap(space::S6)
        .items_start()
        .child(rail)
        .child(col().grow(1.0).min_w(0.0).gap(space::S6).children(groups))
}

/// A group: its heading above its region.
pub fn group(t: &Theme, title: &str, meta: Option<String>, rows: Vec<El>) -> El {
    let head = row()
        .w_full()
        .h(HEAD_H)
        .px(space::S5)
        .gap(space::S2)
        .items_baseline()
        .child(txt(title, HEADING, t.c.text).role("heading"))
        .children(meta.map(|m| txt(m, LABEL, t.c.text_3)));
    col()
        .w_full()
        .gap(space::S2)
        .child(head)
        .child(region(t).w_full().gap(0.0).py(space::S2).children(rows))
}

/// A setting row on the 280 pt control column. `desc` only where it explains a term.
pub fn field(t: &Theme, label: &str, desc: Option<&str>, control: El, divider: bool) -> El {
    let mut f = Field::new(label)
        .control(control)
        .control_width(CONTROL_W)
        .divider(divider);
    if let Some(d) = desc {
        f = f.description(d);
    }
    f.build(t)
}

/// A slider sized for the control column, its value in the 56 pt slot.
pub fn slider(key: &str, v: f32, range: std::ops::RangeInclusive<f32>, readout: String) -> Slider {
    Slider::new(key, v)
        .range(range)
        .width(TRACK_W)
        .readout(readout)
        .readout_width(VALUE_W)
        .label(key.to_owned())
}

/// Right-aligns a control (switch, button) in the control column.
pub fn end(e: El) -> El {
    row().w_full().justify_end().center_y().child(e)
}

pub fn pct(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}
