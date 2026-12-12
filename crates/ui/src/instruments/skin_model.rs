//! `SkinModel`: the controller drawn from its skin's artwork (see [`crate::skin`]). Held buttons
//! take their pressed pose and the accent, the sticks' caps move with their deflection, the
//! triggers sink and tint with travel, fingers show on the touchpad, a dot shows the thumb on a
//! trackpad that stands in for the right stick, and the lightbar and player lights show what the
//! game set.

use omnipad_model::{PadKind, PadState, button as b};
use rune::{Color, El, Shape, canvas, el};

use super::pad_model::{describe, touchpad_el};
use crate::geom::disc;
use crate::glyphs::Family;
use crate::skin::{Draw, Item, Layer, Pose, Role, Skin, Slot};
use crate::tokens::Theme;

pub struct SkinModel {
    skin: &'static Skin,
    family: Family,
    state: PadState,
    width: f32,
    lightbar: Option<Color>,
    player_leds: Option<u8>,
}

impl SkinModel {
    /// The model for `kind`, or None when it has no skin (draw a [`super::PadModel`] instead).
    pub fn new(kind: PadKind, state: &PadState) -> Option<SkinModel> {
        let skin = Skin::get(kind)?;
        Some(SkinModel {
            skin,
            family: kind.into(),
            state: *state,
            width: 400.0,
            lightbar: None,
            player_leds: None,
        })
    }

    /// Width in points; the height follows the artwork.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }

    /// Light the lightbar in `color`; dark without one.
    pub fn lightbar(mut self, color: Option<Color>) -> Self {
        self.lightbar = color;
        self
    }

    /// Light player lights by bit (0 is the leftmost); dark without.
    pub fn player_leds(mut self, bits: Option<u8>) -> Self {
        self.player_leds = bits;
        self
    }

    pub fn height(&self) -> f32 {
        self.width * self.skin.bounds[3] / self.skin.bounds[2]
    }

    pub fn build(self, t: &Theme) -> El {
        let skin = self.skin;
        let st = &self.state;
        let u = self.width / skin.bounds[2];
        let [ox, oy] = [skin.bounds[0], skin.bounds[1]];
        let accent = t.c.accent;
        let [sw, sh] = skin.size;
        // One canvas per layer, the whole skin's size, shifted so the artwork's bounds sit at 0.
        let layer = |shape: Shape, [dx, dy]: [f32; 2]| {
            canvas(shape.view_box(sw, sh))
                .absolute((dx - ox) * u, (dy - oy) * u)
                .size(sw * u, sh * u)
                .a11y_hidden()
        };
        // A right trackpad with no right stick beside it is the right stick (the 2015 Steam
        // Controller); SDL reports no touches for the others, so they stay still.
        let pad_stick = skin.layer(Slot::Stick(1)).is_none();
        let mut els = Vec::new();
        for l in &skin.layers {
            let (shape, at) = match l.slot {
                Slot::Static => (paint(Shape::new(), l, Pose::Rest, u, |_, c| c), [0.0, 0.0]),
                Slot::Button(i) => {
                    let on = st.pressed(i);
                    let mut s = paint(Shape::new(), l, pose(l, on), u, |r, c| {
                        lit(r, c, accent, on as u8 as f32)
                    });
                    if i == b::TOUCHPAD {
                        s = fingers(s, l, st, accent);
                    }
                    (s, [0.0, 0.0])
                }
                Slot::Stick(k) => {
                    let (v, click) = if k == 0 {
                        (st.left_stick, b::LEFT_STICK)
                    } else {
                        (st.right_stick, b::RIGHT_STICK)
                    };
                    let on = st.pressed(click);
                    // The cap travels about a sixth of its width, as the real one does in its socket.
                    let reach = l.bounds[2] * 0.16;
                    let at = [
                        v[0].clamp(-1.0, 1.0) * reach,
                        -v[1].clamp(-1.0, 1.0) * reach,
                    ];
                    (
                        paint(Shape::new(), l, pose(l, on), u, |r, c| {
                            lit(r, c, accent, on as u8 as f32)
                        }),
                        at,
                    )
                }
                Slot::Trackpad(k) => {
                    let stick = (k == 1 && pad_stick).then_some(st.right_stick);
                    let on = stick.is_some() && st.pressed(b::RIGHT_STICK);
                    let mut s = paint(Shape::new(), l, Pose::Rest, u, |r, c| {
                        lit(r, c, accent, on as u8 as f32)
                    });
                    if let Some(v) = stick {
                        s = thumb(s, l, v, accent);
                    }
                    (s, [0.0, 0.0])
                }
                Slot::Trigger(k) => {
                    let v = if k == 0 {
                        st.left_trigger
                    } else {
                        st.right_trigger
                    }
                    .clamp(0.0, 1.0);
                    // Pulled, a trigger swings back and down, out from under the shoulder.
                    (
                        paint(Shape::new(), l, Pose::Rest, u, |r, c| lit(r, c, accent, v)),
                        [0.0, v * l.bounds[3] * 0.08],
                    )
                }
                Slot::Lightbar => match self.lightbar {
                    Some(bar) => (
                        paint(Shape::new(), l, Pose::Rest, u, |_, c| Color {
                            a: c.a,
                            ..bar
                        }),
                        [0.0, 0.0],
                    ),
                    None => continue,
                },
                Slot::PlayerLed(n) => match self.player_leds {
                    Some(bits) if bits & (1 << n) != 0 => {
                        (paint(Shape::new(), l, Pose::Rest, u, |_, c| c), [0.0, 0.0])
                    }
                    _ => continue,
                },
            };
            els.push(layer(shape, at));
        }
        let touch = (skin.layer(Slot::Button(b::TOUCHPAD))).map(|l| {
            let [x, y, w, h] = l.bounds;
            touchpad_el(st, [(x - ox) * u, (y - oy) * u, w * u, h * u])
        });
        el().key("pad-model")
            .role("image")
            .label(describe(self.family, st))
            .size(self.width, self.height())
            .children(els)
            .children(touch)
    }
}

/// The pose to draw: pressed only where the skin has one.
fn pose(l: &Layer, on: bool) -> Pose {
    if on && l.has_pressed_pose() {
        Pose::Pressed
    } else {
        Pose::Rest
    }
}

/// A part `k` of the way to held: the cap's face takes some accent, its outline all of it.
fn lit(role: Role, c: Color, accent: Color, k: f32) -> Color {
    match role {
        _ if k <= 0.0 => c,
        Role::Background => c.mix(Color { a: c.a, ..accent }, 0.45 * k),
        Role::Border => c.mix(Color { a: c.a, ..accent }, k.max(0.6)),
        Role::Icon | Role::Other => c,
    }
}

/// `l`'s items in `pose` (and those in every pose), each colour through `tint`.
fn paint(
    mut s: Shape,
    l: &Layer,
    pose: Pose,
    u: f32,
    tint: impl Fn(Role, Color) -> Color,
) -> Shape {
    for Item {
        pose: p,
        role,
        draw,
    } in &l.items
    {
        if *p != Pose::Any && *p != pose {
            continue;
        }
        s = match draw {
            Draw::Fill(area, c) => s.fill_area(area, tint(*role, *c)),
            Draw::FillGradient(area, ramp) => {
                let stops: Vec<_> = ramp
                    .stops
                    .iter()
                    .map(|&(o, c)| (o, tint(*role, c)))
                    .collect();
                s.fill_area_gradient(area, ramp.gradient(&stops))
            }
            Draw::Stroke(path, w, style, c, dash) if dash.is_empty() => {
                s.stroke_path_styled(path, w * u, style, tint(*role, *c))
            }
            Draw::Stroke(path, w, style, c, dash) => {
                let style = style
                    .clone()
                    .with_dash_array(dash.iter().map(|d| d * u).collect::<Vec<_>>());
                s.stroke_path_styled(path, w * u, &style, tint(*role, *c))
            }
        };
    }
    s
}

/// The thumb on a trackpad that stands in for a stick: an accent dot, `v` from the centre
/// (+y up), none at rest.
fn thumb(s: Shape, l: &Layer, v: [f32; 2], accent: Color) -> Shape {
    if v == [0.0, 0.0] {
        return s;
    }
    let [x, y, w, h] = l.bounds;
    let r = w.min(h) * 0.07;
    let reach = [w / 2.0 - r * 1.5, h / 2.0 - r * 1.5];
    let at = [
        x + w / 2.0 + v[0].clamp(-1.0, 1.0) * reach[0],
        y + h / 2.0 - v[1].clamp(-1.0, 1.0) * reach[1],
    ];
    disc(s, at, r, accent)
}

/// Fingers on the touchpad: accent dots where they are.
fn fingers(mut s: Shape, l: &Layer, st: &PadState, accent: Color) -> Shape {
    let [x, y, w, h] = l.bounds;
    let r = h * 0.06;
    for f in st.touch.iter().filter(|f| f.down) {
        s = disc(
            s,
            [
                x + r * 1.5 + f.x.clamp(0.0, 1.0) * (w - r * 3.0),
                y + r * 1.5 + f.y.clamp(0.0, 1.0) * (h - r * 3.0),
            ],
            r,
            accent,
        );
    }
    s
}
