//! Controller-native button glyphs: each family's buttons drawn as that family draws them.
//! PlayStation gets its four shapes, Xbox and Nintendo their letters (in their own positions),
//! generic pads a positional diamond. Released glyphs are quiet; pressed ones light in the accent
//! (or, with [`ButtonGlyph::native_colors`], in the family's own colours).

use omnipad_model::{PadKind, button as b};
use rune::{Color, El, Shape, TextStyle, el, text};

use crate::geom::{closed, disc, polyline, ring, seg};
use crate::tokens::{Theme, ink_on};

/// A controller family: how its buttons are labelled and drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    PlayStation,
    Xbox,
    Nintendo,
    Steam,
    Generic,
}

impl Family {
    pub const ALL: [Family; 5] = [
        Family::PlayStation,
        Family::Xbox,
        Family::Nintendo,
        Family::Steam,
        Family::Generic,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Family::PlayStation => "PlayStation",
            Family::Xbox => "Xbox",
            Family::Nintendo => "Nintendo",
            Family::Steam => "Steam",
            Family::Generic => "Generic",
        }
    }
}

impl From<PadKind> for Family {
    fn from(kind: PadKind) -> Family {
        match kind {
            PadKind::DualSense | PadKind::DualSenseEdge | PadKind::DualShock4 => {
                Family::PlayStation
            }
            PadKind::Xbox360 | PadKind::XboxOne => Family::Xbox,
            PadKind::SwitchPro
            | PadKind::JoyConLeft
            | PadKind::JoyConRight
            | PadKind::JoyConPair => Family::Nintendo,
            PadKind::SteamController | PadKind::SteamController2026 => Family::Steam,
            PadKind::Generic => Family::Generic,
        }
    }
}

/// What a glyph draws: a button (a [`omnipad_model::button`] index) or an analog trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Button(u32),
    LeftTrigger,
    RightTrigger,
}

/// The name a family prints on `part`: "Cross", "A", "ZR", "Options".
pub fn part_name(family: Family, part: Part) -> &'static str {
    let i = match part {
        Part::LeftTrigger => return ["L2", "LT", "ZL", "LT", "L2"][family as usize],
        Part::RightTrigger => return ["R2", "RT", "ZR", "RT", "R2"][family as usize],
        Part::Button(i) => i,
    };
    let pick = |names: [&'static str; 5]| names[family as usize];
    match i {
        b::SOUTH => pick(["Cross", "A", "B", "A", "South"]),
        b::EAST => pick(["Circle", "B", "A", "B", "East"]),
        b::WEST => pick(["Square", "X", "Y", "X", "West"]),
        b::NORTH => pick(["Triangle", "Y", "X", "Y", "North"]),
        b::LEFT_SHOULDER => pick(["L1", "LB", "L", "LB", "L1"]),
        b::RIGHT_SHOULDER => pick(["R1", "RB", "R", "RB", "R1"]),
        b::LEFT_STICK => pick(["L3", "LS", "LS", "LS", "L3"]),
        b::RIGHT_STICK => pick(["R3", "RS", "RS", "RS", "R3"]),
        b::BACK => pick(["Create", "View", "Minus", "View", "Back"]),
        b::START => pick(["Options", "Menu", "Plus", "Menu", "Start"]),
        b::GUIDE => pick(["PS", "Guide", "Home", "Steam", "Guide"]),
        b::MISC1 => pick(["Mic", "Share", "Capture", "QAM", "Misc"]),
        _ => b::name(i),
    }
}

/// One button drawn in its family's style. `size` is the face-button diameter; bumpers,
/// triggers and the touchpad scale from it.
pub struct ButtonGlyph {
    family: Family,
    part: Part,
    pressed: bool,
    value: Option<f32>,
    size: f32,
    native: bool,
}

impl ButtonGlyph {
    pub fn new(family: impl Into<Family>, button: u32) -> ButtonGlyph {
        ButtonGlyph {
            family: family.into(),
            part: Part::Button(button),
            pressed: false,
            value: None,
            size: 28.0,
            native: false,
        }
    }

    /// An analog trigger; `.value(v)` fills it from the bottom.
    pub fn trigger(family: impl Into<Family>, right: bool) -> ButtonGlyph {
        let part = if right {
            Part::RightTrigger
        } else {
            Part::LeftTrigger
        };
        ButtonGlyph {
            part,
            ..ButtonGlyph::new(family, 0)
        }
    }

    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self
    }

    /// Trigger travel 0..1; past half it also reads as pressed.
    pub fn value(mut self, v: f32) -> Self {
        self.value = Some(v.clamp(0.0, 1.0));
        self.pressed |= v >= 0.5;
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// PlayStation's and Xbox's own face-button colours instead of the accent.
    pub fn native_colors(mut self, on: bool) -> Self {
        self.native = on;
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let ink = self.ink(t);
        let d = self.size;
        let e = match self.part {
            Part::LeftTrigger | Part::RightTrigger => self.trigger_el(t, &ink),
            Part::Button(i @ (b::SOUTH | b::EAST | b::WEST | b::NORTH)) => self.face(t, i, &ink),
            Part::Button(b::LEFT_SHOULDER | b::RIGHT_SHOULDER) => self.labelled(
                d * 1.5,
                d * 0.66,
                [d * 0.3, d * 0.3, d * 0.12, d * 0.12],
                &ink,
            ),
            Part::Button(i @ (b::LEFT_STICK | b::RIGHT_STICK)) => {
                self.stick(i == b::LEFT_STICK, &ink)
            }
            Part::Button(i @ (b::DPAD_UP | b::DPAD_DOWN | b::DPAD_LEFT | b::DPAD_RIGHT)) => {
                self.dpad(t, i, &ink)
            }
            Part::Button(b::TOUCHPAD) => {
                let (w, h) = (d * 1.8, d);
                let mark = Shape::new().line(
                    [w / 2.0, h * 0.22],
                    [w / 2.0, h * 0.78],
                    t.hair.max(1.0),
                    rune::LineCap::Round,
                    ink.mark.alpha(0.5),
                );
                el().size(w, h)
                    .corners([d * 0.18, d * 0.18, d * 0.42, d * 0.42])
                    .fill(ink.fill)
                    .shape(mark)
            }
            Part::Button(b::GUIDE) => self.guide(&ink),
            Part::Button(i @ (b::BACK | b::START | b::MISC1)) => self.small(i, &ink),
            Part::Button(_) => self.labelled(d * 1.25, d * 0.62, [d * 0.31; 4], &ink),
        };
        e.label(part_name(self.family, self.part)).role("image")
    }

    fn ink(&self, t: &Theme) -> Ink {
        let c = &t.c;
        let native = match (self.native, self.family, self.part) {
            (true, Family::PlayStation, Part::Button(i)) if i <= b::NORTH => {
                Some([250.0, 22.0, 340.0, 168.0][i as usize])
            }
            (true, Family::Xbox | Family::Steam, Part::Button(i)) if i <= b::NORTH => {
                Some([145.0, 25.0, 252.0, 88.0][i as usize])
            }
            _ => None,
        };
        match (native, self.pressed) {
            (Some(h), false) => Ink {
                fill: c.control,
                mark: rune::color::oklch_mapped(if t.dark { 0.76 } else { 0.56 }, 0.13, h),
            },
            (Some(h), true) => {
                let fill = rune::color::oklch_mapped(if t.dark { 0.74 } else { 0.6 }, 0.15, h);
                Ink {
                    fill,
                    mark: ink_on(fill, t.dark),
                }
            }
            (None, false) => Ink {
                fill: c.control,
                mark: c.text_2,
            },
            (None, true) => Ink {
                fill: c.accent,
                mark: c.on_accent,
            },
        }
    }

    fn face(&self, t: &Theme, i: u32, ink: &Ink) -> El {
        let d = self.size;
        let disc_el = el().size(d, d).radius(d / 2.0).fill(ink.fill).center();
        let w = (d * 0.075).max(1.5);
        let (cx, cy) = (d / 2.0, d / 2.0);
        match self.family {
            Family::PlayStation => {
                let s = Shape::new();
                let s = match i {
                    b::SOUTH => {
                        let k = d * 0.19;
                        seg(
                            seg(s, [cx - k, cy - k], [cx + k, cy + k], w, ink.mark),
                            [cx + k, cy - k],
                            [cx - k, cy + k],
                            w,
                            ink.mark,
                        )
                    }
                    b::EAST => ring(s, [cx, cy], d * 0.2, w, ink.mark),
                    b::WEST => {
                        let k = d * 0.175;
                        closed(
                            s,
                            vec![
                                [cx - k, cy - k],
                                [cx + k, cy - k],
                                [cx + k, cy + k],
                                [cx - k, cy + k],
                            ],
                            w,
                            ink.mark,
                        )
                    }
                    _ => {
                        let r = d * 0.235;
                        let oy = cy + d * 0.035;
                        let pts = (0..3)
                            .map(|k| {
                                let a = -std::f32::consts::FRAC_PI_2
                                    + k as f32 * std::f32::consts::TAU / 3.0;
                                [cx + r * a.cos(), oy + r * a.sin()]
                            })
                            .collect();
                        closed(s, pts, w, ink.mark)
                    }
                };
                disc_el.shape(s)
            }
            Family::Generic => {
                let s = Shape::new();
                let (r, off) = (d * 0.085, d * 0.24);
                let spots = [
                    (b::SOUTH, [0.0, off]),
                    (b::EAST, [off, 0.0]),
                    (b::WEST, [-off, 0.0]),
                    (b::NORTH, [0.0, -off]),
                ];
                let s = spots.iter().fold(s, |s, &(j, [dx, dy])| {
                    let c = [cx + dx, cy + dy];
                    if j == i {
                        disc(s, c, r * 1.15, ink.mark)
                    } else {
                        ring(s, c, r * 0.8, t.hair.max(1.0), ink.mark.alpha(0.55))
                    }
                });
                disc_el.shape(s)
            }
            _ => {
                let letter = part_name(self.family, Part::Button(i));
                let style = TextStyle::new((d * 0.5).round(), 600.0).lh(d * 0.6);
                disc_el.child(text(letter).font(style).color(ink.mark).a11y_hidden())
            }
        }
    }

    fn labelled(&self, w: f32, h: f32, corners: [f32; 4], ink: &Ink) -> El {
        let style = TextStyle::new((self.size * 0.38).round().max(10.0), 600.0)
            .tracking(0.2)
            .lh(h);
        el().size(w, h)
            .corners(corners)
            .fill(ink.fill)
            .center()
            .child(
                text(part_name(self.family, self.part))
                    .font(style)
                    .color(ink.mark)
                    .a11y_hidden(),
            )
    }

    fn trigger_el(&self, t: &Theme, ink: &Ink) -> El {
        let d = self.size;
        let (w, h) = (d * 1.2, d * 1.0);
        let corners = [w * 0.42, w * 0.42, d * 0.14, d * 0.14];
        let Some(v) = self.value else {
            return self.labelled(w, h, corners, ink);
        };
        // Travel fills from the bottom under the label.
        let fill = el()
            .absolute(0.0, h * (1.0 - v))
            .size(w, h * v)
            .fill(t.c.accent)
            .a11y_hidden();
        let style = TextStyle::new((d * 0.38).round().max(10.0), 600.0)
            .tracking(0.2)
            .lh(h);
        let mark = if v > 0.55 { t.c.on_accent } else { t.c.text_2 };
        el().size(w, h)
            .corners(corners)
            .clip_corners(corners)
            .fill(t.c.control)
            .center()
            .child(fill)
            .child(
                text(part_name(self.family, self.part))
                    .font(style)
                    .color(mark)
                    .a11y_hidden(),
            )
    }

    fn stick(&self, left: bool, ink: &Ink) -> El {
        let d = self.size * 1.15;
        let s = ring(
            Shape::new(),
            [d / 2.0, d / 2.0],
            d * 0.3,
            (d * 0.05).max(1.2),
            ink.mark.alpha(0.7),
        );
        let style = TextStyle::new((d * 0.3).round(), 600.0).lh(d * 0.4);
        el().size(d, d)
            .radius(d / 2.0)
            .fill(ink.fill)
            .center()
            .shape(s)
            .child(
                text(if left { "L" } else { "R" })
                    .font(style)
                    .color(ink.mark)
                    .a11y_hidden(),
            )
    }

    fn dpad(&self, t: &Theme, i: u32, ink: &Ink) -> El {
        let d = self.size * 1.15;
        let (a, r) = (d * 0.33, d * 0.5);
        let c0 = r - a / 2.0;
        let rr = a * 0.3;
        // Two rounded bars make the cross.
        let s = Shape::new()
            .rounded_rect([0.0, c0, d, a], rr, t.c.control)
            .rounded_rect([c0, 0.0, a, d], rr, t.c.control);
        // `u` runs from the named arm's tip (0) towards the centre.
        let arm = |u0: f32, u1: f32| -> [f32; 4] {
            match i {
                b::DPAD_UP => [c0, u0, a, u1 - u0],
                b::DPAD_DOWN => [c0, d - u1, a, u1 - u0],
                b::DPAD_LEFT => [u0, c0, u1 - u0, a],
                _ => [d - u1, c0, u1 - u0, a],
            }
        };
        let at = |u: f32, v: f32| -> [f32; 2] {
            match i {
                b::DPAD_UP => [r + v, u],
                b::DPAD_DOWN => [r + v, d - u],
                b::DPAD_LEFT => [u, r + v],
                _ => [d - u, r + v],
            }
        };
        let s = if self.pressed {
            s.rounded_rect(arm(0.0, c0 + 1.0), rr, ink.fill)
                .rect(arm(rr, c0 + 1.0), ink.fill)
        } else {
            s
        };
        // A centred arrow pointing out of the arm.
        let (k, m) = (a * 0.26, c0 * 0.52);
        let s = s.fill(
            vec![
                at(m - k * 0.7, 0.0),
                at(m + k * 0.55, -k),
                at(m + k * 0.55, k),
            ],
            ink.mark,
        );
        el().size(d, d).shape(s)
    }

    fn guide(&self, ink: &Ink) -> El {
        let d = self.size;
        let (cx, cy) = (d / 2.0, d / 2.0);
        let w = (d * 0.06).max(1.3);
        let s = match self.family {
            Family::Nintendo => {
                let k = d * 0.2;
                closed(
                    Shape::new(),
                    vec![
                        [cx, cy - k * 1.05],
                        [cx + k, cy - k * 0.1],
                        [cx + k * 0.72, cy - k * 0.1],
                        [cx + k * 0.72, cy + k * 0.9],
                        [cx - k * 0.72, cy + k * 0.9],
                        [cx - k * 0.72, cy - k * 0.1],
                        [cx - k, cy - k * 0.1],
                    ],
                    w,
                    ink.mark,
                )
            }
            _ => disc(
                ring(Shape::new(), [cx, cy], d * 0.22, w, ink.mark),
                [cx, cy],
                d * 0.07,
                ink.mark,
            ),
        };
        el().size(d, d).radius(d / 2.0).fill(ink.fill).shape(s)
    }

    fn small(&self, i: u32, ink: &Ink) -> El {
        let d = self.size;
        let (w, h) = (d * 1.05, d * 0.66);
        let (cx, cy) = (w / 2.0, h / 2.0);
        let lw = (d * 0.06).max(1.3);
        let k = h * 0.24;
        let s = Shape::new();
        let lines = |s: Shape| {
            (0..3).fold(s, |s, n| {
                seg(
                    s,
                    [cx - k * 1.1, cy + (n as f32 - 1.0) * k * 0.8],
                    [cx + k * 1.1, cy + (n as f32 - 1.0) * k * 0.8],
                    lw,
                    ink.mark,
                )
            })
        };
        let s = match (self.family, i) {
            (Family::Nintendo, b::BACK) => seg(s, [cx - k, cy], [cx + k, cy], lw, ink.mark),
            (Family::Nintendo, b::START) => seg(
                seg(s, [cx - k, cy], [cx + k, cy], lw, ink.mark),
                [cx, cy - k],
                [cx, cy + k],
                lw,
                ink.mark,
            ),
            (Family::Nintendo, _) => {
                let q = k * 1.1;
                ring(
                    closed(
                        s,
                        vec![
                            [cx - q, cy - q],
                            [cx + q, cy - q],
                            [cx + q, cy + q],
                            [cx - q, cy + q],
                        ],
                        lw,
                        ink.mark,
                    ),
                    [cx, cy],
                    q * 0.45,
                    lw,
                    ink.mark,
                )
            }
            (Family::PlayStation, b::BACK) => (0..3).fold(s, |s, n| {
                let a = -std::f32::consts::FRAC_PI_2 + (n as f32 - 1.0) * 0.75;
                seg(
                    s,
                    [cx + a.cos() * k * 0.5, cy + k * 0.9 + a.sin() * k * 0.5],
                    [cx + a.cos() * k * 1.7, cy + k * 0.9 + a.sin() * k * 1.7],
                    lw,
                    ink.mark,
                )
            }),
            (Family::PlayStation, b::MISC1) => {
                let s = closed(
                    s,
                    vec![
                        [cx - k * 0.4, cy - k * 1.1],
                        [cx + k * 0.4, cy - k * 1.1],
                        [cx + k * 0.4, cy + k * 0.2],
                        [cx - k * 0.4, cy + k * 0.2],
                    ],
                    lw,
                    ink.mark,
                );
                polyline(
                    s,
                    crate::geom::arc_pts(
                        [cx, cy - k * 0.1],
                        k * 0.85,
                        0.15,
                        std::f32::consts::PI - 0.15,
                    ),
                    lw,
                    ink.mark,
                )
            }
            (_, b::BACK) => {
                let q = k * 0.75;
                let s = closed(
                    s,
                    vec![
                        [cx - q * 1.5, cy - q * 0.5],
                        [cx + q * 0.5, cy - q * 0.5],
                        [cx + q * 0.5, cy + q * 1.3],
                        [cx - q * 1.5, cy + q * 1.3],
                    ],
                    lw,
                    ink.mark,
                );
                polyline(
                    s,
                    vec![
                        [cx - q * 0.5, cy - q * 0.5],
                        [cx - q * 0.5, cy - q * 1.3],
                        [cx + q * 1.5, cy - q * 1.3],
                        [cx + q * 1.5, cy + q * 0.5],
                        [cx + q * 0.5, cy + q * 0.5],
                    ],
                    lw,
                    ink.mark,
                )
            }
            (_, b::MISC1) => {
                let s = polyline(
                    s,
                    vec![
                        [cx - k, cy],
                        [cx - k, cy + k],
                        [cx + k, cy + k],
                        [cx + k, cy],
                    ],
                    lw,
                    ink.mark,
                );
                polyline(
                    seg(s, [cx, cy + k * 0.3], [cx, cy - k * 1.1], lw, ink.mark),
                    vec![
                        [cx - k * 0.5, cy - k * 0.6],
                        [cx, cy - k * 1.1],
                        [cx + k * 0.5, cy - k * 0.6],
                    ],
                    lw,
                    ink.mark,
                )
            }
            _ => lines(s),
        };
        el().size(w, h).radius(h / 2.0).fill(ink.fill).shape(s)
    }
}

struct Ink {
    fill: Color,
    mark: Color,
}
