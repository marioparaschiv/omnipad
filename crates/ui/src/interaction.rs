//! Interaction states, live or forced. Live hover and press are paint-only in Rune (no view
//! rebuild); a forced state paints the same colours statically, so the gallery can show every
//! state side by side, as rune-kit's `.state(..)` does.

use rune::{Color, El};

use crate::tokens::{Theme, motion};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Interaction {
    /// Live: hover and press follow the pointer.
    #[default]
    Rest,
    Hover,
    Pressed,
    /// The keyboard focus ring, drawn statically.
    Focus,
    Disabled,
}

impl Interaction {
    pub const ALL: [Interaction; 5] = [
        Interaction::Rest,
        Interaction::Hover,
        Interaction::Pressed,
        Interaction::Focus,
        Interaction::Disabled,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Interaction::Rest => "Default",
            Interaction::Hover => "Hover",
            Interaction::Pressed => "Pressed",
            Interaction::Focus => "Focus",
            Interaction::Disabled => "Disabled",
        }
    }

    pub fn disabled(self) -> bool {
        self == Interaction::Disabled
    }
}

/// Fills `e` with `rest`, swapping to `hover` / `press` live, or paints the forced state.
pub(crate) fn fill_states(
    e: El,
    state: Interaction,
    rest: Color,
    hover: Color,
    press: Color,
) -> El {
    match state {
        Interaction::Hover => e.fill(hover),
        Interaction::Pressed => e.fill(press),
        Interaction::Disabled => e.fill(rest),
        Interaction::Rest | Interaction::Focus => e
            .fill(rest)
            .hover_fill(hover)
            .press_fill(press)
            .hover_motion(motion::FEEDBACK, motion::FEEDBACK),
    }
}

/// The keyboard focus ring (always attached; drawn statically when forced) and the disabled dim.
pub(crate) fn finish(t: &Theme, e: El, state: Interaction, offset: f32) -> El {
    let e = e.focus_ring(2.0, offset, t.c.focus);
    let e = if state == Interaction::Focus {
        e.outline(2.0, offset, t.c.focus)
    } else {
        e
    };
    if state.disabled() {
        e.layer_opacity(0.4)
    } else {
        e
    }
}
