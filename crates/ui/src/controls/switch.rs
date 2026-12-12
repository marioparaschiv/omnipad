//! The switch: a lit key. Off, a graphite track with a pale knob; on, the track fills with the
//! accent and the knob takes the accent's ink, so "on" reads at a glance in both themes.

use rune::{El, TxHandler, el};
use rune_kit::headless;

use crate::interaction::{Interaction, finish};
use crate::tokens::{Theme, motion};

pub struct Switch {
    on: bool,
    key: Option<String>,
    label: Option<String>,
    state: Interaction,
    toggle: Option<TxHandler>,
}

const W: f32 = 34.0;
const H: f32 = 20.0;
const KNOB: f32 = 14.0;

impl Switch {
    pub fn new(on: bool) -> Switch {
        Switch {
            on,
            key: None,
            label: None,
            state: Interaction::Rest,
            toggle: None,
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// The accessible name; a [`crate::Field`] shows the visible one.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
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

    /// Called on click, Space or Enter: flip your own state there.
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.toggle = Some(TxHandler::new(move |s: &mut S, _: &mut rune::Tx| f(s)));
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let c = &t.c;
        let (track, hover, knob) = if self.on {
            (c.accent, c.accent_hover, c.on_accent)
        } else {
            (c.track, c.track.mix(c.text, 0.08), c.knob)
        };
        // Pressed, the knob stretches toward the far side, as a finger pushes it.
        let stretch = if self.state == Interaction::Pressed {
            4.0
        } else {
            0.0
        };
        let inset = (H - KNOB) / 2.0;
        let x = if self.on {
            W - inset - KNOB - stretch
        } else {
            inset
        };
        let knob_el = el()
            .key("knob")
            .size(KNOB + stretch, KNOB)
            .absolute(x, inset)
            .radius(KNOB / 2.0)
            .fill(knob)
            .shadow(
                t.elevation.contact.0,
                t.elevation.contact.1,
                t.elevation.contact.2,
            )
            .motion(motion::CONTROL)
            .a11y_hidden();
        let mut track_el = el()
            .size(W, H)
            .radius(H / 2.0)
            .motion(motion::CONTROL)
            .child(knob_el);
        track_el = match self.state {
            Interaction::Hover => track_el.fill(hover),
            Interaction::Rest | Interaction::Focus => track_el
                .fill(track)
                .hover_fill(hover)
                .hover_motion(motion::FEEDBACK, motion::FEEDBACK),
            _ => track_el.fill(track),
        };
        if let Some(k) = self.key {
            track_el = track_el.key(k);
        }
        let track_el = finish(t, track_el, self.state, 2.0);
        let mut sw = headless::Switch::new(self.on, track_el).disabled(self.state.disabled());
        if let Some(l) = self.label {
            sw = sw.label(l);
        }
        if let Some(h) = self.toggle {
            sw = sw.on_toggle_handler(h);
        }
        sw.build()
    }
}
