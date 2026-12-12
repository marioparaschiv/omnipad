//! A slider for dead zones and sensitivity: a thin track, an accent fill, a round knob, an
//! optional scale of ticks and a tabular readout that does not jitter as the value moves.

use std::ops::RangeInclusive;

use rune::{El, GridTrack, Shape, Tx, el, row};
use rune_kit::headless;

use crate::interaction::Interaction;
use crate::tokens::{Theme, motion, space};
use crate::typography::{NUM, txt};

type Change = Box<dyn FnOnce(headless::Slider) -> headless::Slider>;

pub struct Slider {
    key: String,
    value: f32,
    range: RangeInclusive<f32>,
    step: f32,
    width: f32,
    ticks: usize,
    readout: Option<String>,
    readout_w: f32,
    label: Option<String>,
    state: Interaction,
    change: Option<Change>,
}

const HIT: f32 = 24.0;
const BAR: f32 = 4.0;
const KNOB: f32 = 16.0;

impl Slider {
    pub fn new(key: impl Into<String>, value: f32) -> Slider {
        Slider {
            key: key.into(),
            value,
            range: 0.0..=1.0,
            step: 0.0,
            width: 200.0,
            ticks: 0,
            readout: None,
            readout_w: 44.0,
            label: None,
            state: Interaction::Rest,
            change: None,
        }
    }

    pub fn range(mut self, range: RangeInclusive<f32>) -> Self {
        self.range = range;
        self
    }

    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    /// Track width in points, readout excluded.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }

    /// `n` evenly spaced scale marks under the track (`n >= 2`).
    pub fn ticks(mut self, n: usize) -> Self {
        self.ticks = n;
        self
    }

    /// The value as shown beside the track, e.g. `"12%"`.
    pub fn readout(mut self, text: impl Into<String>) -> Self {
        self.readout = Some(text.into());
        self
    }

    /// The readout column's width, sized for the widest value it shows.
    pub fn readout_width(mut self, w: f32) -> Self {
        self.readout_w = w;
        self
    }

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

    /// `done` is false during a drag and true on release, keys and assistive actions.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, f32, bool) + 'static) -> Self {
        self.change = Some(Box::new(move |h: headless::Slider| {
            h.on_change_tx(move |s: &mut S, v, done, _: &mut Tx| f(s, v, done))
        }));
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let c = &t.c;
        let mut h = headless::Slider::new(self.key.clone(), self.value)
            .range(self.range.clone())
            .step(self.step)
            .knob_size(KNOB)
            .disabled(self.state.disabled());
        if let Some(l) = &self.label {
            h = h.label(l.clone());
        }
        if let Some(r) = &self.readout {
            h = h.value_text(r.clone());
        }
        let spec = h.spec();
        let frac = spec.frac(spec.value);
        let track_y = (HIT - BAR) / 2.0;
        let knob_y = (HIT - KNOB) / 2.0;

        let track = el()
            .grid_place(0, 3, 0, 1)
            .h(BAR)
            .mt(track_y)
            .radius(BAR / 2.0)
            .fill(c.track)
            .a11y_hidden();
        let fill = el()
            .key(format!("{}-fill", self.key))
            .grid_place(0, 2, 0, 1)
            .h(BAR)
            .mt(track_y)
            .mr(KNOB / 2.0)
            .radius(BAR / 2.0)
            .fill(c.accent)
            .a11y_hidden();
        let knob_fill = match self.state {
            Interaction::Hover => c.knob.mix(c.accent, 0.12),
            Interaction::Pressed => c.knob.mix(c.accent, 0.22),
            _ => c.knob,
        };
        let mut knob = el()
            .key(format!("{}-knob", self.key))
            .grid_place(1, 1, 0, 1)
            .size(KNOB, KNOB)
            .mt(knob_y)
            .radius(KNOB / 2.0)
            .fill(knob_fill)
            .border(t.hair.max(0.5) * 2.0, c.accent)
            .shadow(
                t.elevation.contact.0,
                t.elevation.contact.1,
                t.elevation.contact.2,
            )
            .focus_ring(2.0, 2.0, c.focus)
            .a11y_hidden();
        if self.state == Interaction::Rest {
            knob = knob
                .hover_scale(1.08)
                .hover_motion(motion::FEEDBACK, motion::FEEDBACK);
        }
        if self.state == Interaction::Focus {
            knob = knob.outline(2.0, 2.0, c.focus);
        }
        // Ticks sit under the knob's travel, centred on each stop.
        let ticks = if self.ticks >= 2 {
            let n = self.ticks;
            let travel = self.width - KNOB;
            let s = (0..n).fold(Shape::new(), |s, i| {
                let x = KNOB / 2.0 + travel * i as f32 / (n - 1) as f32;
                let tall = i == 0 || i == n - 1 || (n % 2 == 1 && i == n / 2);
                s.rect(
                    [x - 0.5, HIT - 1.0, 1.0, if tall { 4.0 } else { 3.0 }],
                    if tall { c.tick } else { c.line },
                )
            });
            Some(
                el().grid_place(0, 3, 0, 1)
                    .h(HIT + 4.0)
                    .shape(s)
                    .a11y_hidden(),
            )
        } else {
            None
        };
        let visual = el()
            .w(self.width)
            .h(HIT)
            .motion(motion::CONTROL)
            .grid_columns(&[
                GridTrack::new(0.0, frac * 2.0),
                GridTrack::fixed(KNOB),
                GridTrack::new(0.0, (1.0 - frac).max(0.0) * 2.0),
            ])
            .children(ticks)
            .child(track)
            .child(fill)
            .child(knob);
        if let Some(f) = self.change {
            h = f(h);
        }
        let control = h.content(visual).build();
        let control = if self.state.disabled() {
            control.layer_opacity(0.4)
        } else {
            control
        };
        match self.readout {
            Some(r) => row().gap(space::S3).center_y().child(control).child(
                txt(
                    r,
                    NUM,
                    if self.state.disabled() {
                        c.text_3
                    } else {
                        c.text
                    },
                )
                .w(self.readout_w)
                .align(rune::Align::End)
                .a11y_hidden(),
            ),
            None => control,
        }
    }
}
