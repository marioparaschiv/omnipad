//! `PadModel`: the whole controller, front view, drawn live. The family's body with its sticks,
//! d-pad and touchpad drawn in place; face, shoulder, trigger and system buttons are
//! [`ButtonGlyph`]s pinned where the family puts them. Everything held lights in the accent, the
//! sticks' caps move with their deflection and the triggers fill with travel.

use omnipad_model::{PadState, button as b};
use rune::{Color, El, Shape, canvas, el, row};

use crate::geom::{disc, ring};
use crate::glyphs::{ButtonGlyph, Family, Part, part_name};
use crate::silhouette::body_path;
use crate::tokens::Theme;

/// The body's grid (see `silhouette`), and the room above it for bumpers and triggers.
const GW: f32 = 64.0;
const GH: f32 = 40.0;
const TOP: f32 = 5.0;

/// Where a family puts its parts, in body-grid units.
struct Layout {
    dpad: [f32; 2],
    /// Arm length from the centre.
    dpad_r: f32,
    face: [f32; 2],
    /// Distance from the face cluster's centre to each button.
    face_d: f32,
    sticks: [Option<[f32; 2]>; 2],
    stick_r: f32,
    guide: [f32; 2],
    back: [f32; 2],
    start: [f32; 2],
    misc: Option<[f32; 2]>,
    touchpad: Option<[f32; 4]>,
    trackpads: Option<[[f32; 2]; 2]>,
}

fn layout(family: Family) -> Layout {
    match family {
        Family::PlayStation => Layout {
            dpad: [13.6, 15.6],
            dpad_r: 2.9,
            face: [50.4, 15.6],
            face_d: 3.3,
            sticks: [Some([24.0, 22.2]), Some([40.0, 22.2])],
            stick_r: 3.5,
            guide: [32.0, 20.0],
            back: [19.0, 8.0],
            start: [45.0, 8.0],
            misc: Some([32.0, 23.6]),
            touchpad: Some([22.6, 5.4, 18.8, 8.8]),
            trackpads: None,
        },
        Family::Xbox => Layout {
            dpad: [24.6, 22.0],
            dpad_r: 2.6,
            face: [47.2, 14.2],
            face_d: 3.1,
            sticks: [Some([16.8, 14.4]), Some([39.4, 22.0])],
            stick_r: 3.8,
            guide: [32.0, 9.0],
            back: [27.4, 14.4],
            start: [36.6, 14.4],
            misc: Some([32.0, 17.6]),
            touchpad: None,
            trackpads: None,
        },
        Family::Nintendo => Layout {
            dpad: [24.6, 22.0],
            dpad_r: 2.6,
            face: [47.2, 14.2],
            face_d: 3.1,
            sticks: [Some([16.8, 14.4]), Some([39.4, 22.0])],
            stick_r: 3.8,
            guide: [36.6, 14.6],
            back: [25.6, 9.6],
            start: [38.4, 9.6],
            misc: Some([27.4, 14.6]),
            touchpad: None,
            trackpads: None,
        },
        Family::Steam => Layout {
            dpad: [16.0, 15.0],
            dpad_r: 3.0,
            face: [40.4, 22.2],
            face_d: 2.4,
            sticks: [Some([24.4, 22.4]), None],
            stick_r: 2.8,
            guide: [32.0, 10.2],
            back: [26.4, 13.0],
            start: [37.6, 13.0],
            misc: None,
            touchpad: None,
            trackpads: Some([[16.0, 15.0], [48.0, 15.0]]),
        },
        Family::Generic => Layout {
            dpad: [15.6, 17.6],
            dpad_r: 2.8,
            face: [48.4, 17.6],
            face_d: 3.1,
            sticks: [Some([24.4, 23.6]), Some([39.6, 23.6])],
            stick_r: 3.4,
            guide: [32.0, 12.6],
            back: [27.0, 16.6],
            start: [37.0, 16.6],
            misc: None,
            touchpad: None,
            trackpads: None,
        },
    }
}

/// What a model of `family` holding `st` says to assistive tech.
pub(crate) fn describe(family: Family, st: &PadState) -> String {
    let held: Vec<&str> = (0..b::COUNT)
        .filter(|&i| st.pressed(i))
        .map(|i| part_name(family, Part::Button(i)))
        .collect();
    if held.is_empty() {
        format!("{} controller, nothing held", family.name())
    } else {
        format!("{} controller, holding {}", family.name(), held.join(", "))
    }
}

/// The touchpad's accessible element at `[x, y, w, h]`: drawn in the body, named here.
pub(crate) fn touchpad_el(st: &PadState, [x, y, w, h]: [f32; 4]) -> El {
    let n = st.touch.iter().filter(|f| f.down).count();
    let clicked = if st.pressed(b::TOUCHPAD) {
        ", clicked"
    } else {
        ""
    };
    el().key("touchpad")
        .role("image")
        .label(format!(
            "Touchpad, {n} finger{}{clicked}",
            if n == 1 { "" } else { "s" }
        ))
        .absolute(x, y)
        .size(w, h)
}

pub struct PadModel {
    family: Family,
    state: PadState,
    width: f32,
    touchpad: bool,
    paddles: bool,
    lightbar: Option<Color>,
}

impl PadModel {
    /// `state` is what to show held and moved (usually what games get).
    pub fn new(family: impl Into<Family>, state: &PadState) -> PadModel {
        PadModel {
            family: family.into(),
            state: *state,
            width: 400.0,
            touchpad: false,
            paddles: false,
            lightbar: None,
        }
    }

    /// Width in points; the height follows the grid.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }

    /// Draw the touchpad (PlayStation) with its fingers.
    pub fn touchpad(mut self, on: bool) -> Self {
        self.touchpad = on;
        self
    }

    /// Draw the four back paddles under the grips.
    pub fn paddles(mut self, on: bool) -> Self {
        self.paddles = on;
        self
    }

    /// Light the PlayStation lightbar in `color`.
    pub fn lightbar(mut self, color: Option<Color>) -> Self {
        self.lightbar = color;
        self
    }

    pub fn height(&self) -> f32 {
        self.width * (GH + TOP) / GW
    }

    pub fn build(self, t: &Theme) -> El {
        let u = self.width / GW;
        let l = layout(self.family);
        let st = &self.state;
        let body = self.body(t, &l, u);

        // A glyph centred on body-grid point `p` (negative y is above the body).
        let at = |p: [f32; 2], glyph: El| {
            let bx = 14.0 * u;
            row()
                .absolute(p[0] * u - bx / 2.0, (p[1] + TOP) * u - bx / 2.0)
                .size(bx, bx)
                .center()
                .child(glyph)
        };
        let g = |i: u32, size: f32| {
            ButtonGlyph::new(self.family, i)
                .pressed(st.pressed(i))
                .size(size)
                .build(t)
        };
        let mut parts = Vec::new();
        let fd = l.face_d;
        for (i, o) in [
            (b::SOUTH, [0.0, fd]),
            (b::EAST, [fd, 0.0]),
            (b::WEST, [-fd, 0.0]),
            (b::NORTH, [0.0, -fd]),
        ] {
            parts.push(at(
                [l.face[0] + o[0], l.face[1] + o[1]],
                g(i, fd * u * 1.12),
            ));
        }
        let trig = |right: bool, v: f32| {
            ButtonGlyph::trigger(self.family, right)
                .value(v)
                .size(5.6 * u)
                .build(t)
        };
        parts.push(at([11.5, -1.6], trig(false, st.left_trigger)));
        parts.push(at([52.5, -1.6], trig(true, st.right_trigger)));
        parts.push(at([12.0, 4.4], g(b::LEFT_SHOULDER, 5.4 * u)));
        parts.push(at([52.0, 4.4], g(b::RIGHT_SHOULDER, 5.4 * u)));
        parts.push(at(l.guide, g(b::GUIDE, 3.4 * u)));
        parts.push(at(l.back, g(b::BACK, 3.0 * u)));
        parts.push(at(l.start, g(b::START, 3.0 * u)));
        if let Some(m) = l.misc {
            parts.push(at(m, g(b::MISC1, 3.0 * u)));
        }
        if self.paddles {
            let paddle = |i: u32| {
                ButtonGlyph::new(self.family, i)
                    .pressed(st.pressed(i))
                    .size(3.6 * u)
                    .build(t)
            };
            parts.push(at([9.0, 31.0], paddle(b::LEFT_PADDLE1)));
            parts.push(at([55.0, 31.0], paddle(b::RIGHT_PADDLE1)));
            parts.push(at([12.0, 35.6], paddle(b::LEFT_PADDLE2)));
            parts.push(at([52.0, 35.6], paddle(b::RIGHT_PADDLE2)));
        }

        // The touchpad is drawn in the body; this names it for assistive tech and tests.
        let touch = match (self.touchpad, l.touchpad) {
            (true, Some([x, y, w, h])) => {
                Some(touchpad_el(st, [x * u, (y + TOP) * u, w * u, h * u]))
            }
            _ => None,
        };
        el().key("pad-model")
            .role("image")
            .label(describe(self.family, st))
            .size(self.width, self.height())
            .child(
                canvas(body.view_box(GW, GH))
                    .absolute(0.0, TOP * u)
                    .size(self.width, GH * u)
                    .a11y_hidden(),
            )
            .children(parts.into_iter().map(|p| p.a11y_hidden()))
            .children(touch)
    }

    /// The body, sticks, d-pad, touchpad and trackpads, on the body grid.
    fn body(&self, t: &Theme, l: &Layout, u: f32) -> Shape {
        let c = &t.c;
        let st = &self.state;
        let path = body_path(self.family);
        let line = (u * 0.2).clamp(1.0, 1.6);
        let mut s = Shape::new().fill_path(&path, c.surface).stroke_path(
            &path,
            line,
            rune::LineCap::Round,
            c.line,
        );

        if let Some(pads) = l.trackpads {
            for p in pads {
                s = ring(disc(s, p, 6.4, c.well), p, 6.4, line, c.hairline);
            }
        }
        if let (true, Some([x, y, w, h])) = (self.touchpad, l.touchpad) {
            let clicked = st.pressed(b::TOUCHPAD);
            s = s.rounded_rect_corners(
                [x, y, w, h],
                [0.6, 0.6, 2.4, 2.4],
                if clicked { c.accent_subtle } else { c.well },
            );
            for f in st.touch.iter().filter(|f| f.down) {
                s = disc(
                    s,
                    [
                        x + 0.9 + f.x.clamp(0.0, 1.0) * (w - 1.8),
                        y + 0.9 + f.y.clamp(0.0, 1.0) * (h - 1.8),
                    ],
                    0.85,
                    c.accent,
                );
            }
            if let Some(bar) = self.lightbar {
                s = s
                    .rounded_rect([x - 1.5, y + 0.6, 0.7, h - 1.6], 0.35, bar)
                    .rounded_rect([x + w + 0.8, y + 0.6, 0.7, h - 1.6], 0.35, bar);
            }
        }

        // D-pad: a cross whose held arms light.
        let [dx, dy] = l.dpad;
        let (r, a) = (l.dpad_r * 1.2, l.dpad_r * 0.8);
        s = s
            .rounded_rect([dx - r, dy - a / 2.0, r * 2.0, a], a * 0.25, c.control)
            .rounded_rect([dx - a / 2.0, dy - r, a, r * 2.0], a * 0.25, c.control);
        for (i, rect) in [
            (b::DPAD_UP, [dx - a / 2.0, dy - r, a, r - a / 2.0]),
            (b::DPAD_DOWN, [dx - a / 2.0, dy + a / 2.0, a, r - a / 2.0]),
            (b::DPAD_LEFT, [dx - r, dy - a / 2.0, r - a / 2.0, a]),
            (b::DPAD_RIGHT, [dx + a / 2.0, dy - a / 2.0, r - a / 2.0, a]),
        ] {
            if st.pressed(i) {
                s = s.rounded_rect(rect, a * 0.25, c.accent);
            }
        }
        if self.family == Family::Steam {
            // The left trackpad is the d-pad; the cross is only a hint.
            s = ring(s, l.dpad, r + 0.4, line * 0.6, c.hairline);
        }

        // Sticks: a socket, and a cap pushed by the deflection, lit when clicked.
        let sticks = [
            (st.left_stick, b::LEFT_STICK),
            (st.right_stick, b::RIGHT_STICK),
        ];
        for (centre, (v, click)) in l.sticks.iter().zip(sticks) {
            let Some(p) = *centre else { continue };
            let sr = l.stick_r;
            let cap = [
                p[0] + v[0].clamp(-1.0, 1.0) * sr * 0.36,
                p[1] - v[1].clamp(-1.0, 1.0) * sr * 0.36,
            ];
            let pressed = st.pressed(click);
            s = disc(s, p, sr, c.well);
            s = disc(
                s,
                cap,
                sr * 0.64,
                if pressed { c.accent } else { c.control },
            );
            s = ring(
                s,
                cap,
                sr * 0.42,
                line * 0.8,
                if pressed {
                    c.on_accent.alpha(0.5)
                } else {
                    c.tick
                },
            );
        }
        // The Steam right trackpad stands in for the right stick: a dot where the thumb is.
        if let (Some([_, rp]), None) = (l.trackpads, l.sticks[1]) {
            let v = st.right_stick;
            if v != [0.0, 0.0] {
                s = disc(s, [rp[0] + v[0] * 5.4, rp[1] - v[1] * 5.4], 0.9, c.accent);
            }
        }
        s
    }
}
