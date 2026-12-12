//! `TriggerGauge` (a trigger's travel, with an optional adaptive-trigger resistance zone) and
//! `Meter` (a thin labelled bar).

use rune::{Color, El, Shape, col, el, row};

use crate::geom::seg;
use crate::tokens::{Status, Theme, space};
use crate::typography::{LABEL, NUM_SM, percent, txt};

/// Where an adaptive trigger pushes back: `start..end` of travel at `strength` 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resistance {
    pub start: f32,
    pub end: f32,
    pub strength: f32,
}

pub struct TriggerGauge {
    label: String,
    value: f32,
    raw: Option<f32>,
    deadzone: f32,
    resistance: Option<Resistance>,
    horizontal: bool,
    length: f32,
}

const THICK: f32 = 14.0;
const GUTTER: f32 = 10.0;

impl TriggerGauge {
    /// `value` is what games see, 0..1.
    pub fn new(label: impl Into<String>, value: f32) -> TriggerGauge {
        TriggerGauge {
            label: label.into(),
            value: value.clamp(0.0, 1.0),
            raw: None,
            deadzone: 0.0,
            resistance: None,
            horizontal: false,
            length: 120.0,
        }
    }

    /// The pad's own reading, marked when it differs.
    pub fn raw(mut self, raw: f32) -> Self {
        self.raw = Some(raw.clamp(0.0, 1.0));
        self
    }

    pub fn deadzone(mut self, dz: f32) -> Self {
        self.deadzone = dz.clamp(0.0, 1.0);
        self
    }

    pub fn resistance(mut self, start: f32, end: f32, strength: f32) -> Self {
        self.resistance = Some(Resistance {
            start: start.clamp(0.0, 1.0),
            end: end.clamp(0.0, 1.0),
            strength: strength.clamp(0.0, 1.0),
        });
        self
    }

    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }

    /// Travel length in points.
    pub fn length(mut self, l: f32) -> Self {
        self.length = l;
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let c = &t.c;
        let l = self.length;
        // Work along `u` (travel, 0 at rest) and `v` (across); map to x/y at the end.
        let hz = self.horizontal;
        let pt = move |u: f32, v: f32| if hz { [u * l, v] } else { [v, l - u * l] };
        let rect = move |u0: f32, u1: f32, v0: f32, v1: f32| {
            let (a, b) = (pt(u0, v0), pt(u1, v1));
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                (a[0] - b[0]).abs(),
                (a[1] - b[1]).abs(),
            ]
        };
        let mut s = Shape::new().rounded_rect(rect(0.0, 1.0, 0.0, THICK), 4.0, c.well);
        if self.deadzone > 0.0 {
            s = hatch(s, &pt, 0.0, self.deadzone, 0.0, THICK, l, c.line);
            s = seg(
                s,
                pt(self.deadzone, 0.0),
                pt(self.deadzone, THICK),
                1.0,
                c.tick,
            );
        }
        if let Some(z) = self.resistance {
            let col = c.warn.fg;
            s = hatch(
                s,
                &pt,
                z.start,
                z.end,
                0.0,
                THICK,
                l,
                col.alpha(0.25 + 0.4 * z.strength),
            );
            // Bracket in the gutter beside the track.
            let v = THICK + 4.0;
            s = seg(s, pt(z.start, v), pt(z.end, v), 2.0, col);
            s = seg(s, pt(z.start, v - 2.0), pt(z.start, v + 2.0), 1.5, col);
            s = seg(s, pt(z.end, v - 2.0), pt(z.end, v + 2.0), 1.5, col);
        }
        if self.value > 0.0 {
            s = s.rounded_rect(rect(0.0, self.value, 2.0, THICK - 2.0), 2.5, c.accent);
            // Where the fill runs through the resistance zone, darker stripes keep the zone legible.
            if let Some(z) = self.resistance.filter(|z| z.start < self.value) {
                s = hatch(
                    s,
                    &pt,
                    z.start,
                    z.end.min(self.value),
                    2.0,
                    THICK - 2.0,
                    l,
                    c.on_accent.alpha(0.35),
                );
            }
        }
        if let Some(raw) = self.raw.filter(|r| (r - self.value).abs() > 0.01) {
            s = seg(s, pt(raw, -2.0), pt(raw, THICK + 2.0), 1.5, c.text_2);
        }
        // Scale: quarters, in the gutter on the far side.
        for q in 0..=4 {
            let u = q as f32 / 4.0;
            s = seg(
                s,
                pt(u, -GUTTER + 3.0),
                pt(u, -3.0),
                1.0,
                if q % 2 == 0 { c.tick } else { c.line },
            );
        }
        let (gw, gh) = if hz {
            (l, THICK + GUTTER * 2.0)
        } else {
            (THICK + GUTTER * 2.0, l)
        };
        // Shift the shape by the gutter on the `v` axis.
        let gauge = el().size(gw, gh).child(
            el().absolute(if hz { 0.0 } else { GUTTER }, if hz { GUTTER } else { 0.0 })
                .size(if hz { l } else { THICK }, if hz { THICK } else { l })
                .shape(s),
        );
        let gauge = gauge
            .role("meter")
            .label(format!("{} {}", self.label, percent(self.value)));
        let lab = txt(self.label, LABEL, c.text_2).a11y_hidden();
        let val = txt(percent(self.value), NUM_SM, c.text).a11y_hidden();
        if hz {
            col()
                .gap(space::S1)
                .child(row().w(l).justify_between().child(lab).child(val))
                .child(gauge)
        } else {
            col()
                .gap(space::S2)
                .items_center()
                .child(gauge)
                .child(col().items_center().child(lab).child(val))
        }
    }
}

/// Diagonal stripes across `u0..u1` of the travel.
#[allow(clippy::too_many_arguments)]
fn hatch(
    mut s: Shape,
    pt: &impl Fn(f32, f32) -> [f32; 2],
    u0: f32,
    u1: f32,
    v0: f32,
    v1: f32,
    l: f32,
    color: Color,
) -> Shape {
    let (a, b) = (u0.min(u1) * l, u0.max(u1) * l);
    let pitch = 5.0;
    let span = v1 - v0;
    let mut x = a - span;
    while x < b {
        // A stripe from (x, v0) to (x + span, v1), clipped to [a, b] along the travel.
        let (mut p0, mut p1) = ((x, v0), (x + span, v1));
        if p0.0 < a {
            p0 = (a, v0 + (a - x));
        }
        if p1.0 > b {
            p1 = (b, v1 - (x + span - b));
        }
        if p1.0 > p0.0 {
            s = seg(s, pt(p0.0 / l, p0.1), pt(p1.0 / l, p1.1), 1.0, color);
        }
        x += pitch;
    }
    s
}

/// A thin labelled bar with its value.
pub struct Meter {
    label: Option<String>,
    value: f32,
    ghost: Option<f32>,
    readout: Option<String>,
    tone: Option<Status>,
    width: Option<f32>,
}

impl Meter {
    pub fn new(value: f32) -> Meter {
        Meter {
            label: None,
            value: value.clamp(0.0, 1.0),
            ghost: None,
            readout: None,
            tone: None,
            width: None,
        }
    }

    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = Some(l.into());
        self
    }

    /// A second, fainter value under the bar (e.g. raw before mapping).
    pub fn ghost(mut self, v: f32) -> Self {
        self.ghost = Some(v.clamp(0.0, 1.0));
        self
    }

    /// The value text (default: a percentage).
    pub fn readout(mut self, r: impl Into<String>) -> Self {
        self.readout = Some(r.into());
        self
    }

    /// Bar colour from a status instead of the accent; `Status::Idle` is neutral.
    pub fn tone(mut self, s: Status) -> Self {
        self.tone = Some(s);
        self
    }

    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let c = &t.c;
        let color = match self.tone {
            None => c.accent,
            Some(Status::Idle) => c.text_2,
            Some(s) => t.tone(s).fg,
        };
        let bar = el()
            .h(4.0)
            .radius(2.0)
            .fill(c.well)
            .children(self.ghost.map(|g| {
                el().absolute(0.0, 0.0)
                    .h_full()
                    .w_frac(g)
                    .radius(2.0)
                    .fill(color.alpha(0.3))
            }))
            .child(
                el().absolute(0.0, 0.0)
                    .h_full()
                    .w_frac(self.value)
                    .radius(2.0)
                    .fill(color),
            );
        let bar = match self.width {
            Some(w) => bar.w(w),
            None => bar.grow(1.0),
        };
        let readout = self.readout.unwrap_or_else(|| percent(self.value));
        let r = if self.width.is_none() {
            row().w_full()
        } else {
            row()
        };
        r.gap(space::S3)
            .center_y()
            .role("meter")
            .label(format!(
                "{} {readout}",
                self.label.clone().unwrap_or_default()
            ))
            .children(
                self.label
                    .map(|l| txt(l, LABEL, c.text_2).w(56.0).a11y_hidden()),
            )
            .child(bar.a11y_hidden())
            .child(
                txt(readout, NUM_SM, c.text)
                    .w(40.0)
                    .align(rune::Align::End)
                    .a11y_hidden(),
            )
    }
}
