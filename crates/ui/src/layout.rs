//! Layout primitives: setting rows on a shared grid, section headers, tonal regions and the
//! sidebar's pad rows.

use rune::{El, IntoPressHandler, TxHandler, col, el, row};
use rune_kit::headless;

use crate::indicators::StatusDot;
use crate::interaction::{Interaction, fill_states, finish};
use crate::tokens::{Status, Theme, radius, size, space};
use crate::typography::{BODY_STRONG, CAPTION, HEADING, LABEL, txt};

/// A tonal region: lifted off the surface by tone alone, no border, no shadow.
pub fn region(t: &Theme) -> El {
    col()
        .padding(space::S5)
        .gap(space::S4)
        .radius(radius::LG)
        .fill(t.c.raised)
}

/// A hairline rule, horizontal.
pub fn rule(t: &Theme) -> El {
    el().w_full().h(t.hair).fill(t.c.hairline).a11y_hidden()
}

/// A setting row: name and description on the left, the control in a fixed column on the
/// right so every control in a group starts on the same line.
pub struct Field {
    label: String,
    description: Option<String>,
    control: Option<El>,
    control_w: f32,
    divider: bool,
}

impl Field {
    pub fn new(label: impl Into<String>) -> Field {
        Field {
            label: label.into(),
            description: None,
            control: None,
            control_w: 280.0,
            divider: false,
        }
    }

    pub fn description(mut self, d: impl Into<String>) -> Self {
        self.description = Some(d.into());
        self
    }

    pub fn control(mut self, control: El) -> Self {
        self.control = Some(control);
        self
    }

    /// Width of the control column (default 280).
    pub fn control_width(mut self, w: f32) -> Self {
        self.control_w = w;
        self
    }

    /// A hairline above the row, for long groups.
    pub fn divider(mut self, on: bool) -> Self {
        self.divider = on;
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let mut text_col =
            col()
                .grow(1.0)
                .shrink()
                .gap(2.0)
                .child(txt(self.label.clone(), BODY_STRONG, t.c.text));
        if let Some(d) = self.description {
            text_col = text_col.child(txt(d, CAPTION, t.c.text_2).wrap());
        }
        let r = row()
            .w_full()
            .min_h(size::ROW)
            .py(space::S3)
            .gap(space::S6)
            .center_y()
            .role("group")
            .label(self.label)
            .child(text_col)
            .child(row().w(self.control_w).center_y().children(self.control));
        if self.divider {
            col().w_full().child(rule(t)).child(r)
        } else {
            r
        }
    }
}

/// A section's title, an optional quiet count or note, and an optional trailing action.
pub struct SectionHeader {
    title: String,
    meta: Option<String>,
    trailing: Option<El>,
}

impl SectionHeader {
    pub fn new(title: impl Into<String>) -> SectionHeader {
        SectionHeader {
            title: title.into(),
            meta: None,
            trailing: None,
        }
    }

    pub fn meta(mut self, meta: impl Into<String>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    pub fn trailing(mut self, e: El) -> Self {
        self.trailing = Some(e);
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let left = row()
            .gap(space::S2)
            .items_baseline()
            .child(txt(self.title.clone(), HEADING, t.c.text).role("heading"))
            .children(self.meta.map(|m| txt(m, LABEL, t.c.text_3)));
        row()
            .w_full()
            .min_h(28.0)
            .center_y()
            .justify_between()
            .child(left)
            .children(self.trailing)
    }
}

/// A pad in the sidebar: its silhouette, name, one line of meta and a status dot.
pub struct SidebarItem {
    key: String,
    title: String,
    meta: Option<String>,
    leading: Option<El>,
    status: Option<Status>,
    selected: bool,
    state: Interaction,
    press: Option<TxHandler>,
}

impl SidebarItem {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> SidebarItem {
        SidebarItem {
            key: key.into(),
            title: title.into(),
            meta: None,
            leading: None,
            status: None,
            selected: false,
            state: Interaction::Rest,
            press: None,
        }
    }

    pub fn meta(mut self, meta: impl Into<String>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// The leading mark, usually a [`crate::PadSilhouette`] about 30 points wide.
    pub fn leading(mut self, e: El) -> Self {
        self.leading = Some(e);
        self
    }

    pub fn status(mut self, s: Status) -> Self {
        self.status = Some(s);
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    pub fn state(mut self, state: Interaction) -> Self {
        self.state = state;
        self
    }

    pub fn on_press<M>(mut self, h: impl IntoPressHandler<M>) -> Self {
        self.press = Some(h.into_tx_handler());
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let c = &t.c;
        let (rest, hover, press) = if self.selected {
            (c.raised, c.raised, c.raised)
        } else {
            (c.canvas, c.surface, c.control_press.mix(c.canvas, 0.6))
        };
        let mut text_col = col().grow(1.0).shrink().gap(1.0).child(
            txt(
                self.title.clone(),
                BODY_STRONG,
                if self.selected { c.text } else { c.text_2 },
            )
            .truncate(),
        );
        if let Some(m) = self.meta {
            text_col = text_col.child(txt(m, CAPTION, c.text_3).truncate());
        }
        let lead = self.leading.map(|e| el().w(34.0).center().child(e));
        let mut r = row()
            .key(self.key)
            .w_full()
            .h(52.0)
            .pl(space::S3)
            .pr(space::S3 + 2.0)
            .gap(space::S3)
            .center_y()
            .radius(radius::MD)
            .children(lead)
            .child(text_col)
            .children(self.status.map(|s| StatusDot::new(s).build(t)));
        if self.selected {
            // A short accent tick on the leading edge marks the live selection.
            r = r.child(
                el().absolute(0.0, 16.0)
                    .size(3.0, 20.0)
                    .corners([0.0, 2.0, 2.0, 0.0])
                    .fill(c.accent)
                    .a11y_hidden(),
            );
        }
        let r = fill_states(r, self.state, rest, hover, press);
        let r = finish(t, r, self.state, -1.0);
        let mut b = headless::Button::new(r)
            .label(self.title)
            .disabled(self.state.disabled())
            .pressed(self.selected);
        if let Some(p) = self.press {
            b = b.on_press(p);
        }
        b.build()
    }
}
