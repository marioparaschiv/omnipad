//! `StickPad`: a stick's field. A recessed disc with a scale on its rim, the dead zone, the raw
//! position as a hollow ghost, the mapped position as the lit dot, and an optional short trail.

use rune::{El, Shape, col, el, row};

use crate::geom::{dashed_ring, disc, ring, seg};
use crate::tokens::{Theme, space};
use crate::typography::{NUM_SM, signed, txt};

pub struct StickPad {
    key: Option<String>,
    raw: [f32; 2],
    mapped: [f32; 2],
    deadzone: f32,
    outer: f32,
    trail: Vec<[f32; 2]>,
    pressed: bool,
    size: f32,
    readout: bool,
}

impl StickPad {
    /// `mapped` is what games see; sticks are -1..1 with +y up.
    pub fn new(mapped: [f32; 2]) -> StickPad {
        StickPad {
            key: None,
            raw: mapped,
            mapped,
            deadzone: 0.0,
            outer: 1.0,
            trail: Vec::new(),
            pressed: false,
            size: 128.0,
            readout: true,
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// The position before the profile; shown as a ghost when it differs.
    pub fn raw(mut self, raw: [f32; 2]) -> Self {
        self.raw = raw;
        self
    }

    /// Radial dead zone, 0..1.
    pub fn deadzone(mut self, dz: f32) -> Self {
        self.deadzone = dz.clamp(0.0, 1.0);
        self
    }

    /// Deflection that reads as full, 0..1 (drawn when below 1).
    pub fn outer(mut self, outer: f32) -> Self {
        self.outer = outer.clamp(0.0, 1.0);
        self
    }

    /// Recent mapped positions, oldest first.
    pub fn trail(mut self, pts: &[[f32; 2]]) -> Self {
        self.trail = pts.to_vec();
        self
    }

    /// The stick is clicked in (L3/R3).
    pub fn pressed(mut self, on: bool) -> Self {
        self.pressed = on;
        self
    }

    pub fn size(mut self, d: f32) -> Self {
        self.size = d;
        self
    }

    pub fn hide_readout(mut self) -> Self {
        self.readout = false;
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let c = &t.c;
        let d = self.size;
        let r = d / 2.0;
        let ctr = [r, r];
        let dot_r = (d * 0.045).max(4.5);
        let reach = r - dot_r - 5.0;
        let at = |v: [f32; 2]| {
            [
                r + v[0].clamp(-1.0, 1.0) * reach,
                r - v[1].clamp(-1.0, 1.0) * reach,
            ]
        };
        let hair = t.hair.max(0.75);

        let mut s = disc(Shape::new(), ctr, r, c.well);
        s = ring(
            s,
            ctr,
            r - hair / 2.0,
            hair,
            if self.pressed {
                c.accent_line
            } else {
                c.hairline
            },
        );
        // Rim scale: majors on the axes, minors between.
        for k in 0..16 {
            let a = k as f32 * std::f32::consts::TAU / 16.0;
            let (len, col, w) = if k % 4 == 0 {
                (6.0, c.tick, 1.25)
            } else if k % 2 == 0 {
                (4.0, c.line, 1.0)
            } else {
                (2.5, c.line, 1.0)
            };
            let (ca, sa) = (a.cos(), a.sin());
            let r0 = r - 3.0;
            s = seg(
                s,
                [r + ca * r0, r + sa * r0],
                [r + ca * (r0 - len), r + sa * (r0 - len)],
                w,
                col,
            );
        }
        // Half-deflection ring and centre cross.
        s = dashed_ring(s, ctr, reach * 0.5, hair, [2.0, 4.0], c.line);
        if self.outer < 0.999 {
            s = dashed_ring(s, ctr, reach * self.outer, hair * 1.5, [3.0, 3.0], c.tick);
        }
        if self.deadzone > 0.0 {
            let dz = (reach * self.deadzone).max(2.0);
            s = disc(s, ctr, dz, c.track.mix(c.well, 0.45));
            s = ring(s, ctr, dz, hair, c.tick);
        }
        s = seg(
            seg(s, [r - 4.0, r], [r + 4.0, r], 1.0, c.tick),
            [r, r - 4.0],
            [r, r + 4.0],
            1.0,
            c.tick,
        );

        // Trail: oldest faintest.
        let n = self.trail.len();
        for (i, w) in self.trail.windows(2).enumerate() {
            let k = (i + 1) as f32 / n as f32;
            s = seg(
                s,
                at(w[0]),
                at(w[1]),
                1.0 + k * 1.5,
                c.accent.alpha(0.08 + 0.5 * k * k),
            );
        }
        let (m, g) = (at(self.mapped), at(self.raw));
        let dist = ((m[0] - g[0]).powi(2) + (m[1] - g[1]).powi(2)).sqrt();
        if dist > 1.5 {
            s = seg(s, g, m, 1.0, c.text_3.alpha(0.6));
            s = ring(s, g, dot_r - 0.5, 1.5, c.text_3);
        }
        s = disc(s, m, dot_r, c.accent);
        s = disc(s, m, dot_r * 0.38, c.on_accent.alpha(0.5));

        let mut field = el().size(d, d).shape(s).role("image").label(format!(
            "Stick {}, {}{}",
            signed(self.mapped[0], 2),
            signed(self.mapped[1], 2),
            if self.pressed { ", pressed" } else { "" }
        ));
        if let Some(k) = self.key {
            field = field.key(k);
        }
        if !self.readout {
            return field;
        }
        let axis = |name: &str, v: f32| {
            row()
                .gap(space::S1)
                .items_baseline()
                .child(txt(name, NUM_SM, c.text_3))
                .child(
                    txt(signed(v, 2), NUM_SM, c.text)
                        .w(36.0)
                        .align(rune::Align::End),
                )
        };
        col().gap(space::S2).items_center().child(field).child(
            row()
                .gap(space::S3)
                .child(axis("X", self.mapped[0]))
                .child(axis("Y", self.mapped[1]))
                .a11y_hidden(),
        )
    }
}
