//! `Sparkline`: a few live signals (gyro axes, a trigger over time) in a recessed well, and
//! `Trace`, the fixed-size ring buffer that feeds it.

use std::collections::VecDeque;

use rune::{Color, El, Shape, el};

use crate::geom::{disc, polyline, seg};
use crate::tokens::{Theme, radius};

/// A fixed-capacity history of one signal, oldest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace {
    cap: usize,
    buf: VecDeque<f32>,
}

impl Trace {
    pub fn new(cap: usize) -> Trace {
        Trace {
            cap: cap.max(2),
            buf: VecDeque::with_capacity(cap.max(2)),
        }
    }

    /// Appends `v`, dropping the oldest sample once full.
    pub fn push(&mut self, v: f32) {
        if self.buf.len() == self.cap {
            self.buf.pop_front();
        }
        self.buf.push_back(v);
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.cap
    }

    /// Samples, oldest to newest.
    pub fn iter(&self) -> impl Iterator<Item = f32> + '_ {
        self.buf.iter().copied()
    }

    pub fn last(&self) -> Option<f32> {
        self.buf.back().copied()
    }
}

/// Live traces over a symmetric range `-max..max`, newest at the right edge.
pub struct Sparkline {
    w: Option<f32>,
    h: f32,
    max: f32,
    series: Vec<(Vec<f32>, usize, Color)>,
    label: String,
}

impl Sparkline {
    pub fn new(w: f32, h: f32) -> Sparkline {
        Sparkline {
            w: Some(w),
            h,
            max: 1.0,
            series: Vec::new(),
            label: "Signal".into(),
        }
    }

    /// Fills its container's width instead of a fixed one.
    pub fn fill_width(mut self) -> Self {
        self.w = None;
        self
    }

    /// The value drawn at the top edge (and `-max` at the bottom).
    pub fn range(mut self, max: f32) -> Self {
        self.max = max.abs().max(f32::EPSILON);
        self
    }

    /// Adds a trace in `color`. The first series draws on top.
    pub fn series(mut self, trace: &Trace, color: Color) -> Self {
        self.series
            .push((trace.iter().collect(), trace.capacity(), color));
        self
    }

    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = l.into();
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let c = &t.c;
        let (hair, hairline, line) = (t.hair, c.hairline, c.line);
        let (max, series) = (self.max, self.series);
        let draw = move |[w, h]: [f32; 2], _scale: f32| {
            let pad = 6.0;
            let mid = h / 2.0;
            let y = |v: f32| mid - (v / max).clamp(-1.0, 1.0) * (mid - pad);
            let mut s = Shape::new();
            // Half-scale guides, then the zero line.
            for v in [-0.5, 0.5] {
                s = seg(s, [0.0, y(v * max)], [w, y(v * max)], hair, hairline);
            }
            s = seg(s, [0.0, mid], [w, mid], 1.0, line);
            for (vals, cap, color) in series.iter().rev() {
                if vals.len() < 2 {
                    continue;
                }
                let step = (w - pad * 2.0) / (*cap - 1) as f32;
                let x0 = w - pad - step * (vals.len() - 1) as f32;
                let pts: Vec<[f32; 2]> = vals
                    .iter()
                    .enumerate()
                    .map(|(i, v)| [x0 + step * i as f32, y(*v)])
                    .collect();
                let last = *pts.last().unwrap_or(&[0.0, 0.0]);
                s = polyline(s, pts, 1.5, *color);
                s = disc(s, last, 2.5, *color);
            }
            s
        };
        let e = el()
            .h(self.h)
            .radius(radius::MD)
            .fill(c.well)
            .clip_rounded(radius::MD)
            .shape_with(draw)
            .role("img")
            .label(self.label);
        match self.w {
            Some(w) => e.w(w),
            None => e.w_full(),
        }
    }
}
