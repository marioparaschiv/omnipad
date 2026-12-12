//! Buttons: text buttons in four variants and two sizes, and square icon buttons.

use rune::{Color, El, IntoPressHandler, TxHandler, el, row};
use rune_kit::headless;

use crate::icons::{Icon, icon};
use crate::interaction::{Interaction, fill_states, finish};
use crate::tokens::{Theme, motion, radius, size, space};
use crate::typography::{BODY_STRONG, LABEL, txt};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Variant {
    /// The one main action in view: accent fill.
    Primary,
    /// Everything else: a tonal fill, no border.
    #[default]
    Secondary,
    /// Low-emphasis actions in dense rows and toolbars.
    Ghost,
    /// Destructive actions: muted red, never the loudest thing on screen.
    Danger,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Size {
    Sm,
    #[default]
    Md,
}

impl Size {
    fn height(self) -> f32 {
        match self {
            Size::Sm => size::SM,
            Size::Md => size::MD,
        }
    }
}

/// `(fill, hover, press, ink)` for a variant.
fn colors(t: &Theme, v: Variant) -> (Color, Color, Color, Color) {
    let c = &t.c;
    match v {
        Variant::Primary => (c.accent, c.accent_hover, c.accent_press, c.on_accent),
        Variant::Secondary => (c.control, c.control_hover, c.control_press, c.text),
        Variant::Ghost => (Color::TRANSPARENT, c.control, c.control_press, c.text_2),
        Variant::Danger => (
            c.danger.subtle,
            c.danger.subtle.mix(c.danger.fg, 0.14),
            c.danger.subtle.mix(c.danger.fg, 0.24),
            c.danger.fg,
        ),
    }
}

/// A text button, e.g. `Button::new("Save").primary().on_press(save).build(&t)`.
pub struct Button {
    label: String,
    key: Option<String>,
    variant: Variant,
    size: Size,
    icon: Option<Icon>,
    state: Interaction,
    press: Option<TxHandler>,
    full_width: bool,
}

impl Button {
    pub fn new(label: impl Into<String>) -> Button {
        Button {
            label: label.into(),
            key: None,
            variant: Variant::Secondary,
            size: Size::Md,
            icon: None,
            state: Interaction::Rest,
            press: None,
            full_width: false,
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn variant(mut self, v: Variant) -> Self {
        self.variant = v;
        self
    }

    pub fn primary(self) -> Self {
        self.variant(Variant::Primary)
    }

    pub fn secondary(self) -> Self {
        self.variant(Variant::Secondary)
    }

    pub fn ghost(self) -> Self {
        self.variant(Variant::Ghost)
    }

    pub fn danger(self) -> Self {
        self.variant(Variant::Danger)
    }

    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }

    pub fn small(self) -> Self {
        self.size(Size::Sm)
    }

    /// A leading icon.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    /// Forces a visual state (`Rest` keeps live interaction).
    pub fn state(mut self, state: Interaction) -> Self {
        self.state = state;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        if disabled {
            self.state = Interaction::Disabled;
        }
        self
    }

    pub fn on_press<M>(mut self, handler: impl IntoPressHandler<M>) -> Self {
        self.press = Some(handler.into_tx_handler());
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let (fill, hover, press, ink) = colors(t, self.variant);
        let h = self.size.height();
        let (font, pad, r, gap) = match self.size {
            Size::Sm => (LABEL, space::S3 - 2.0, radius::SM, space::S1 + 2.0),
            Size::Md => (
                BODY_STRONG,
                space::S4 - 2.0,
                radius::MD - 1.0,
                space::S2 - 2.0,
            ),
        };
        let pad_l = if self.icon.is_some() { pad - 3.0 } else { pad };
        let mut content = row().h(h).pl(pad_l).pr(pad).gap(gap).center().radius(r);
        if self.full_width {
            content = content.w_full();
        }
        if let Some(k) = self.key {
            content = content.key(k);
        }
        if let Some(i) = self.icon {
            content = content.child(icon(
                i,
                if self.size == Size::Sm {
                    14.0
                } else {
                    size::ICON
                },
                ink,
            ));
        }
        content = content.child(txt(self.label.clone(), font, ink).a11y_hidden());
        let content = fill_states(content, self.state, fill, hover, press);
        let content = if self.state == Interaction::Rest {
            content.press_scale(motion::PRESS_SCALE)
        } else {
            content
        };
        let content = finish(t, content, self.state, 2.0);
        let mut b = headless::Button::new(content)
            .label(self.label)
            .disabled(self.state.disabled());
        if let Some(p) = self.press {
            b = b.on_press(p);
        }
        b.build()
    }
}

/// A square icon-only button. Needs a `label` for screen readers.
pub struct IconButton {
    icon: Icon,
    label: String,
    key: Option<String>,
    variant: Variant,
    size: Size,
    active: bool,
    state: Interaction,
    press: Option<TxHandler>,
}

impl IconButton {
    pub fn new(icon: Icon, label: impl Into<String>) -> IconButton {
        IconButton {
            icon,
            label: label.into(),
            key: None,
            variant: Variant::Ghost,
            size: Size::Md,
            active: false,
            state: Interaction::Rest,
            press: None,
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn variant(mut self, v: Variant) -> Self {
        self.variant = v;
        self
    }

    pub fn secondary(self) -> Self {
        self.variant(Variant::Secondary)
    }

    pub fn primary(self) -> Self {
        self.variant(Variant::Primary)
    }

    pub fn small(mut self) -> Self {
        self.size = Size::Sm;
        self
    }

    /// A latched toggle (e.g. "hide from games" on): accent ink on an accent wash.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn state(mut self, state: Interaction) -> Self {
        self.state = state;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        if disabled {
            self.state = Interaction::Disabled;
        }
        self
    }

    pub fn on_press<M>(mut self, handler: impl IntoPressHandler<M>) -> Self {
        self.press = Some(handler.into_tx_handler());
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let (mut fill, mut hover, mut press, mut ink) = colors(t, self.variant);
        if self.active {
            fill = t.c.accent_subtle;
            hover = t.c.accent_subtle.mix(t.c.accent, 0.12);
            press = t.c.accent_subtle.mix(t.c.accent, 0.2);
            ink = t.c.accent_text;
        }
        let d = self.size.height();
        let mut content = el().size(d, d).center().radius(if self.size == Size::Sm {
            radius::SM
        } else {
            radius::MD - 1.0
        });
        if let Some(k) = self.key {
            content = content.key(k);
        }
        content = content.child(icon(
            self.icon,
            if self.size == Size::Sm {
                14.0
            } else {
                size::ICON
            },
            ink,
        ));
        let content = fill_states(content, self.state, fill, hover, press);
        let content = if self.state == Interaction::Rest {
            content.press_scale(0.94)
        } else {
            content
        };
        let content = finish(t, content, self.state, 2.0);
        let mut b = headless::Button::new(content)
            .label(self.label)
            .disabled(self.state.disabled());
        if self.active {
            b = b.pressed(true);
        }
        if let Some(p) = self.press {
            b = b.on_press(p);
        }
        b.build()
    }
}
