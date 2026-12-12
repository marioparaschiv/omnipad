//! Controller skins: front-view artwork for one controller, one SVG each (`crates/ui/skins`),
//! resolved once by `usvg` into Rune paths and split into the layers [`SkinModel`] lights and
//! moves.
//!
//! A skin names its parts by group id: `BUTTON_<n>` (DirectInput numbering: 1 south, 2 east,
//! 3 west, 4 north, 5/6 bumpers, 7 back, 8 start, 9/10 stick clicks, 11 guide, 12 touchpad or
//! Share, 13 mute, 14-17 Edge Fn buttons and paddles), `BUTTON_DPAD_<UP|DOWN|LEFT|RIGHT>`,
//! `BUTTON_LEFT_TRIGGER`, `BUTTON_RIGHT_TRIGGER`, and `TRACKPAD_<LEFT|RIGHT>` (Steam's
//! trackpads; a right one with no right stick beside it stands in for it). A button group may hold a `…Rest` and a `…Pressed` pose; paths whose
//! id says `Background`, `Border` or `Icon` take the accent differently. `LedColor` and
//! `LedGradient` are the lightbar, `PlayerLed1`..`5` the player lights. The `Colors` swatches
//! and the `…Zones` boxes aren't drawn.
//!
//! [`SkinModel`]: crate::instruments::SkinModel

use std::sync::OnceLock;

use omnipad_model::{PadKind, button as b};
use rune::color::srgb_decode;
use rune::{
    Area, Color, FillRule, LineCap, LineJoin, Path, ShapeGradient as Gradient, StrokeStyle,
};
use tiny_skia_path::PathSegment;
use usvg::{Node, Paint as SvgPaint, Transform};

/// Which controller a skin draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinKind {
    DualSense,
    DualSenseEdge,
    DualShock4,
    Xbox,
    SteamController,
    SteamController2026,
    SwitchPro,
}

impl SkinKind {
    const COUNT: usize = 7;

    pub fn of(kind: PadKind) -> Option<SkinKind> {
        match kind {
            PadKind::DualSense => Some(SkinKind::DualSense),
            PadKind::DualSenseEdge => Some(SkinKind::DualSenseEdge),
            PadKind::DualShock4 => Some(SkinKind::DualShock4),
            PadKind::Xbox360 | PadKind::XboxOne => Some(SkinKind::Xbox),
            PadKind::SteamController => Some(SkinKind::SteamController),
            PadKind::SteamController2026 => Some(SkinKind::SteamController2026),
            PadKind::SwitchPro => Some(SkinKind::SwitchPro),
            _ => None,
        }
    }

    fn source(self) -> &'static str {
        match self {
            SkinKind::DualSense => include_str!("../skins/dualsense.svg"),
            SkinKind::DualSenseEdge => include_str!("../skins/dualsense-edge.svg"),
            SkinKind::DualShock4 => include_str!("../skins/dualshock4.svg"),
            SkinKind::Xbox => include_str!("../skins/xbox-series.svg"),
            SkinKind::SteamController => include_str!("../skins/steam-controller.svg"),
            SkinKind::SteamController2026 => include_str!("../skins/steam-controller-2026.svg"),
            SkinKind::SwitchPro => include_str!("../skins/switch-pro.svg"),
        }
    }

    fn playstation(self) -> bool {
        matches!(
            self,
            SkinKind::DualSense | SkinKind::DualSenseEdge | SkinKind::DualShock4
        )
    }
}

/// What a layer is to the live state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    Static,
    /// A [`omnipad_model::button`] index.
    Button(u32),
    /// 0 left, 1 right; its click is the stick's button.
    Stick(usize),
    Trigger(usize),
    /// A Steam trackpad, 0 left, 1 right.
    Trackpad(usize),
    Lightbar,
    /// Player light 0..5, left to right.
    PlayerLed(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pose {
    Any,
    Rest,
    Pressed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Background,
    Border,
    Icon,
    Other,
}

/// A gradient kept apart from its stops, so they can be tinted per frame.
pub(crate) struct Ramp {
    /// `[x1, y1, x2, y2]` linear, or `[cx, cy, r, 0]` radial (`radial` set), before `affine`.
    geom: [f32; 4],
    radial: bool,
    affine: [f32; 6],
    pub stops: Vec<(f32, Color)>,
}

impl Ramp {
    pub fn gradient(&self, stops: &[(f32, Color)]) -> Gradient {
        let [a, b, c, d] = self.geom;
        let g = if self.radial {
            Gradient::radial([a, b], c, stops)
        } else {
            Gradient::linear([a, b], [c, d], stops)
        };
        g.transformed(self.affine)
    }
}

pub(crate) enum Draw {
    Fill(Area, Color),
    FillGradient(Area, Ramp),
    /// Width and dash pattern (empty for solid) in skin units.
    Stroke(Path, f32, StrokeStyle, Color, Vec<f32>),
}

pub(crate) struct Item {
    pub pose: Pose,
    pub role: Role,
    pub draw: Draw,
}

/// A run of items with one slot, in paint order.
pub(crate) struct Layer {
    pub slot: Slot,
    pub items: Vec<Item>,
    /// `[x, y, w, h]` in skin units.
    pub bounds: [f32; 4],
}

impl Layer {
    pub fn has_pressed_pose(&self) -> bool {
        self.items.iter().any(|i| i.pose == Pose::Pressed)
    }
}

pub struct Skin {
    pub kind: SkinKind,
    /// The SVG's whole canvas, in skin units.
    pub size: [f32; 2],
    /// What's drawn, `[x, y, w, h]`: the model is cropped to this.
    pub bounds: [f32; 4],
    pub(crate) layers: Vec<Layer>,
}

impl Skin {
    /// The skin for `kind`, parsed on first use; None for controllers without one.
    pub fn get(kind: PadKind) -> Option<&'static Skin> {
        static SKINS: [OnceLock<Option<Skin>>; SkinKind::COUNT] =
            [const { OnceLock::new() }; SkinKind::COUNT];
        let k = SkinKind::of(kind)?;
        SKINS[k as usize]
            .get_or_init(|| Skin::parse(k, k.source()))
            .as_ref()
    }

    pub(crate) fn parse(kind: SkinKind, svg: &str) -> Option<Skin> {
        let tree = usvg::Tree::from_str(
            svg.trim_start_matches('\u{feff}'),
            &usvg::Options::default(),
        )
        .ok()?;
        let mut items = Vec::new();
        let ctx = Ctx {
            slot: Slot::Static,
            pose: Pose::Any,
            opacity: 1.0,
        };
        walk(kind, tree.root(), ctx, &mut items);
        let mut layers: Vec<Layer> = Vec::new();
        let mut all: Option<[f32; 4]> = None;
        for (slot, item, b) in items {
            all = Some(union(all, b));
            match layers.last_mut() {
                Some(l) if l.slot == slot => {
                    l.bounds = union(Some(l.bounds), b);
                    l.items.push(item);
                }
                _ => layers.push(Layer {
                    slot,
                    items: vec![item],
                    bounds: b,
                }),
            }
        }
        let [x0, y0, x1, y1] = all?;
        for l in &mut layers {
            let [a, b, c, d] = l.bounds;
            l.bounds = [a, b, c - a, d - b];
        }
        let size = tree.size();
        Some(Skin {
            kind,
            size: [size.width(), size.height()],
            bounds: [x0, y0, x1 - x0, y1 - y0],
            layers,
        })
    }

    /// The first layer in `slot`, e.g. the touchpad's.
    pub(crate) fn layer(&self, slot: Slot) -> Option<&Layer> {
        self.layers.iter().find(|l| l.slot == slot)
    }
}

#[derive(Clone, Copy)]
struct Ctx {
    slot: Slot,
    pose: Pose,
    opacity: f32,
}

/// `[x0, y0, x1, y1]` of both.
fn union(a: Option<[f32; 4]>, b: [f32; 4]) -> [f32; 4] {
    match a {
        Some(a) => [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ],
        None => b,
    }
}

/// What a group id makes of its subtree; None skips it.
fn enter(kind: SkinKind, id: &str, ctx: Ctx) -> Option<Ctx> {
    if id == "Colors" || id.ends_with("Zones") {
        return None;
    }
    let mut c = ctx;
    if ctx.slot == Slot::Static {
        c.slot = match id {
            "BUTTON_LEFT_TRIGGER" => Slot::Trigger(0),
            "BUTTON_RIGHT_TRIGGER" => Slot::Trigger(1),
            "BUTTON_9" => Slot::Stick(0),
            "BUTTON_10" => Slot::Stick(1),
            "TRACKPAD_LEFT" => Slot::Trackpad(0),
            "TRACKPAD_RIGHT" => Slot::Trackpad(1),
            "LedColor" | "LedGradient" => Slot::Lightbar,
            "BUTTON_DPAD_UP" => Slot::Button(b::DPAD_UP),
            "BUTTON_DPAD_DOWN" => Slot::Button(b::DPAD_DOWN),
            "BUTTON_DPAD_LEFT" => Slot::Button(b::DPAD_LEFT),
            "BUTTON_DPAD_RIGHT" => Slot::Button(b::DPAD_RIGHT),
            _ => id
                .strip_prefix("BUTTON_")
                .and_then(|n| n.parse().ok())
                .and_then(|n| button(kind, n))
                .map_or(Slot::Static, Slot::Button),
        };
    } else if id.ends_with("Pressed") {
        c.pose = Pose::Pressed;
    } else if id.ends_with("Rest") {
        c.pose = Pose::Rest;
    }
    Some(c)
}

/// A skin's `BUTTON_<n>` as an omnipad button.
fn button(kind: SkinKind, n: u32) -> Option<u32> {
    Some(match n {
        1 => b::SOUTH,
        2 => b::EAST,
        3 => b::WEST,
        4 => b::NORTH,
        5 => b::LEFT_SHOULDER,
        6 => b::RIGHT_SHOULDER,
        7 => b::BACK,
        8 => b::START,
        11 => b::GUIDE,
        12 if kind.playstation() => b::TOUCHPAD,
        12 | 13 => b::MISC1,
        14 => b::LEFT_PADDLE2,
        15 => b::RIGHT_PADDLE2,
        16 => b::LEFT_PADDLE1,
        17 => b::RIGHT_PADDLE1,
        _ => return None,
    })
}

fn walk(kind: SkinKind, g: &usvg::Group, ctx: Ctx, out: &mut Vec<(Slot, Item, [f32; 4])>) {
    for node in g.children() {
        match node {
            Node::Group(g) => {
                if let Some(mut c) = enter(kind, g.id(), ctx) {
                    c.opacity *= g.opacity().get();
                    walk(kind, g, c, out);
                }
            }
            Node::Path(p) if p.is_visible() => {
                let id = p.id();
                let mut slot = ctx.slot;
                if let Some(n) = id
                    .strip_prefix("PlayerLed")
                    .and_then(|n| n.parse::<u8>().ok())
                    .filter(|n| (1..=5).contains(n))
                {
                    slot = Slot::PlayerLed(n - 1);
                }
                let role = if id.contains("Background") {
                    Role::Background
                } else if id.contains("Border") {
                    Role::Border
                } else if id.contains("Icon") {
                    Role::Icon
                } else {
                    Role::Other
                };
                let path = convert(p.data(), p.abs_transform());
                let Some(b) = bounds(&path.1) else { continue };
                let item = |draw| {
                    (
                        slot,
                        Item {
                            pose: ctx.pose,
                            role,
                            draw,
                        },
                        b,
                    )
                };
                let fill = p.fill().and_then(|f| {
                    let rule = if f.rule() == usvg::FillRule::EvenOdd {
                        FillRule::EvenOdd
                    } else {
                        FillRule::NonZero
                    };
                    let a = f.opacity().get() * ctx.opacity;
                    match f.paint() {
                        SvgPaint::Color(c) => {
                            Some(Draw::Fill(Area::new(&path.0, rule), color(*c, a)))
                        }
                        paint => ramp(paint, a, p.abs_transform())
                            .map(|g| Draw::FillGradient(Area::new(&path.0, rule), g)),
                    }
                });
                let stroke = p.stroke().and_then(|s| {
                    let SvgPaint::Color(c) = s.paint() else {
                        return None;
                    };
                    let t = p.abs_transform();
                    let scale = (t.sx * t.sy - t.kx * t.ky).abs().sqrt();
                    let cap = match s.linecap() {
                        usvg::LineCap::Butt => LineCap::Butt,
                        usvg::LineCap::Round => LineCap::Round,
                        usvg::LineCap::Square => LineCap::Square,
                    };
                    let join = match s.linejoin() {
                        usvg::LineJoin::Round => LineJoin::Round,
                        usvg::LineJoin::Bevel => LineJoin::Bevel,
                        _ => LineJoin::Miter,
                    };
                    let style = StrokeStyle::new()
                        .with_cap(cap)
                        .with_join(join)
                        .with_miter_limit(s.miterlimit().get());
                    let dash = s
                        .dasharray()
                        .map(|d| d.iter().map(|v| v * scale).collect())
                        .unwrap_or_default();
                    Some(Draw::Stroke(
                        path.0.clone(),
                        s.width().get() * scale,
                        style,
                        color(*c, s.opacity().get() * ctx.opacity),
                        dash,
                    ))
                });
                out.extend(fill.map(item));
                out.extend(stroke.map(item));
            }
            _ => {}
        }
    }
}

fn color(c: usvg::Color, a: f32) -> Color {
    let d = |v: u8| srgb_decode(v as f32 / 255.0);
    Color {
        r: d(c.red),
        g: d(c.green),
        b: d(c.blue),
        a,
    }
}

fn ramp(paint: &SvgPaint, opacity: f32, t: Transform) -> Option<Ramp> {
    let stops = |s: &[usvg::Stop]| {
        s.iter()
            .map(|s| {
                (
                    s.offset().get(),
                    color(s.color(), s.opacity().get() * opacity),
                )
            })
            .collect::<Vec<_>>()
    };
    let (geom, radial, stops, own) = match paint {
        SvgPaint::LinearGradient(g) => (
            [g.x1(), g.y1(), g.x2(), g.y2()],
            false,
            stops(g.stops()),
            g.transform(),
        ),
        SvgPaint::RadialGradient(g) => (
            [g.cx(), g.cy(), g.r().get(), 0.0],
            true,
            stops(g.stops()),
            g.transform(),
        ),
        _ => return None,
    };
    let m = t.pre_concat(own);
    Some(Ramp {
        geom,
        radial,
        affine: [m.sx, m.ky, m.kx, m.sy, m.tx, m.ty],
        stops,
    })
}

/// The path in skin units, and its flattened points for bounds.
fn convert(data: &tiny_skia_path::Path, t: Transform) -> (Path, Vec<[f32; 2]>) {
    let at = |p: tiny_skia_path::Point| {
        [
            t.sx * p.x + t.kx * p.y + t.tx,
            t.ky * p.x + t.sy * p.y + t.ty,
        ]
    };
    let mut path = Path::new();
    let mut pts = Vec::new();
    for seg in data.segments() {
        path = match seg {
            PathSegment::MoveTo(p) => {
                pts.push(at(p));
                path.move_to(at(p))
            }
            PathSegment::LineTo(p) => {
                pts.push(at(p));
                path.line_to(at(p))
            }
            PathSegment::QuadTo(c, p) => {
                pts.push(at(p));
                path.quad_to(at(c), at(p))
            }
            PathSegment::CubicTo(c1, c2, p) => {
                pts.push(at(p));
                path.cubic_to(at(c1), at(c2), at(p))
            }
            PathSegment::Close => path.close(),
        };
    }
    (path, pts)
}

fn bounds(pts: &[[f32; 2]]) -> Option<[f32; 4]> {
    pts.iter()
        .fold(None, |b, p| Some(union(b, [p[0], p[1], p[0], p[1]])))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [PadKind; 7] = [
        PadKind::DualSense,
        PadKind::DualSenseEdge,
        PadKind::DualShock4,
        PadKind::XboxOne,
        PadKind::SteamController,
        PadKind::SteamController2026,
        PadKind::SwitchPro,
    ];

    fn centre(skin: &Skin, slot: Slot) -> [f32; 2] {
        let [x, y, w, h] = skin
            .layer(slot)
            .unwrap_or_else(|| panic!("{:?} has {slot:?}", skin.kind))
            .bounds;
        [x + w / 2.0, y + h / 2.0]
    }

    #[test]
    fn every_skin_parses_with_its_buttons_where_the_controller_has_them() {
        for kind in ALL {
            let skin = Skin::get(kind).expect("skin parses");
            let c = |i| centre(skin, Slot::Button(i));
            let (s, e, w, n) = (c(b::SOUTH), c(b::EAST), c(b::WEST), c(b::NORTH));
            assert!(
                n[1] < s[1] && w[0] < e[0],
                "{kind:?}: north above south, west left of east"
            );
            let l = centre(skin, Slot::Stick(0));
            if kind == PadKind::SteamController {
                // No right stick: the right trackpad stands in for it.
                assert!(skin.layer(Slot::Stick(1)).is_none());
                let (lp, rp) = (
                    centre(skin, Slot::Trackpad(0)),
                    centre(skin, Slot::Trackpad(1)),
                );
                assert!(
                    lp[0] < l[0] && l[0] < rp[0] && lp[1] < l[1],
                    "{kind:?}: stick below and right of the left pad"
                );
            } else {
                assert!(
                    l[0] < centre(skin, Slot::Stick(1))[0],
                    "{kind:?}: sticks in order"
                );
            }
            assert!(centre(skin, Slot::Trigger(0))[0] < centre(skin, Slot::Trigger(1))[0]);
            let d = |i| c(i);
            assert!(
                d(b::DPAD_UP)[1] < d(b::DPAD_DOWN)[1] && d(b::DPAD_LEFT)[0] < d(b::DPAD_RIGHT)[0],
                "{kind:?}: d-pad"
            );
            assert!(
                c(b::LEFT_SHOULDER)[0] < c(b::RIGHT_SHOULDER)[0] && c(b::BACK)[0] < c(b::START)[0]
            );
            c(b::GUIDE);
        }
    }

    #[test]
    fn playstation_skins_have_a_touchpad_and_the_edge_its_paddles() {
        for kind in [
            PadKind::DualSense,
            PadKind::DualSenseEdge,
            PadKind::DualShock4,
        ] {
            assert!(
                Skin::get(kind)
                    .unwrap()
                    .layer(Slot::Button(b::TOUCHPAD))
                    .is_some(),
                "{kind:?}"
            );
        }
        let edge = Skin::get(PadKind::DualSenseEdge).unwrap();
        let c = |i| centre(edge, Slot::Button(i));
        assert!(
            c(b::LEFT_PADDLE1)[0] < c(b::RIGHT_PADDLE1)[0]
                && c(b::LEFT_PADDLE2)[0] < c(b::RIGHT_PADDLE2)[0]
        );
        assert!(
            Skin::get(PadKind::XboxOne)
                .unwrap()
                .layer(Slot::Button(b::TOUCHPAD))
                .is_none()
        );
        assert!(
            Skin::get(PadKind::JoyConPair).is_none(),
            "no skin: the drawn model stands in"
        );
    }

    #[test]
    fn steam_skins_have_trackpads_paddles_and_quick_access() {
        for kind in [PadKind::SteamController, PadKind::SteamController2026] {
            let skin = Skin::get(kind).unwrap();
            let (l, r) = (
                centre(skin, Slot::Trackpad(0)),
                centre(skin, Slot::Trackpad(1)),
            );
            assert!(l[0] < r[0], "{kind:?}: trackpads in order");
            let c = |i| centre(skin, Slot::Button(i));
            assert!(
                c(b::LEFT_PADDLE1)[0] < c(b::RIGHT_PADDLE1)[0],
                "{kind:?}: paddles"
            );
        }
        let triton = Skin::get(PadKind::SteamController2026).unwrap();
        let c = |i| centre(triton, Slot::Button(i));
        assert!(c(b::LEFT_PADDLE2)[0] < c(b::RIGHT_PADDLE2)[0]);
        let pads = centre(triton, Slot::Trackpad(0))[1];
        assert!(
            c(b::DPAD_UP)[1] < pads && c(b::NORTH)[1] < pads,
            "the top row sits above the trackpads"
        );
        assert!(
            c(b::MISC1)[0] > centre(triton, Slot::Trackpad(0))[0]
                && c(b::MISC1)[0] < centre(triton, Slot::Trackpad(1))[0]
        );
    }

    #[test]
    fn the_switch_pro_has_capture_and_four_player_lights() {
        let skin = Skin::get(PadKind::SwitchPro).unwrap();
        assert!(skin.layer(Slot::Button(b::MISC1)).is_some());
        let leds: Vec<_> = (0..4)
            .map(|n| centre(skin, Slot::PlayerLed(n))[0])
            .collect();
        assert!(
            leds.windows(2).all(|w| w[0] < w[1]),
            "player lights left to right"
        );
    }
}
