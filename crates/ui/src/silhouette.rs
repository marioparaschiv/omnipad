//! Controller silhouettes per family, drawn as vector outlines on a 64 × 40 grid: the pad's
//! body (mirrored from its left half), then its sticks, pads and buttons where the family puts
//! them. Used as the pad's icon in lists and headers.

use omnipad_model::PadKind;
use rune::{Color, El, Path, Shape, canvas};

use crate::geom::{disc, ring, seg};
use crate::glyphs::Family;
use crate::tokens::Theme;

const W: f32 = 64.0;
const H: f32 = 40.0;

/// Left half of a body outline: a start point at the top centre, then cubic segments
/// `(c1, c2, end)` round the left grip to the bottom centre.
type Half = ([f32; 2], &'static [[[f32; 2]; 3]]);

const XBOX: Half = (
    [32.0, 5.6],
    &[
        [[24.0, 5.6], [17.0, 4.6], [12.4, 6.2]],
        [[8.0, 7.8], [5.6, 11.0], [4.4, 16.0]],
        [[3.0, 22.0], [1.8, 30.0], [3.6, 35.0]],
        [[5.0, 38.6], [10.0, 39.2], [12.6, 36.2]],
        [[15.5, 32.6], [18.5, 29.6], [23.0, 29.4]],
        [[26.0, 29.2], [29.0, 29.2], [32.0, 29.2]],
    ],
);

const PLAYSTATION: Half = (
    [32.0, 4.2],
    &[
        [[26.0, 4.2], [19.0, 4.0], [13.5, 5.0]],
        [[8.5, 6.0], [5.4, 9.6], [4.2, 15.0]],
        [[2.6, 22.0], [1.0, 31.0], [2.6, 36.0]],
        [[4.0, 39.6], [9.6, 40.0], [12.0, 36.8]],
        [[14.5, 33.5], [17.0, 28.8], [21.5, 28.3]],
        [[25.0, 28.0], [29.0, 28.0], [32.0, 28.0]],
    ],
);

const NINTENDO: Half = (
    [32.0, 6.6],
    &[
        [[25.0, 6.6], [18.0, 5.0], [12.0, 6.0]],
        [[6.5, 7.0], [3.5, 11.5], [3.2, 17.0]],
        [[3.0, 24.0], [2.2, 31.0], [4.5, 35.5]],
        [[6.6, 39.5], [12.0, 39.4], [14.2, 35.6]],
        [[16.0, 32.6], [18.6, 30.6], [23.0, 30.6]],
        [[26.0, 30.6], [29.0, 30.4], [32.0, 30.4]],
    ],
);

const STEAM: Half = (
    [32.0, 4.6],
    &[
        [[24.0, 4.6], [15.0, 3.6], [9.5, 6.0]],
        [[4.5, 8.5], [3.0, 13.5], [3.0, 18.0]],
        [[3.0, 25.0], [3.8, 33.0], [6.8, 37.0]],
        [[9.0, 39.5], [13.0, 39.0], [14.5, 35.5]],
        [[16.5, 31.0], [20.0, 26.5], [25.0, 26.0]],
        [[28.0, 25.8], [30.0, 25.8], [32.0, 25.8]],
    ],
);

const GENERIC: Half = (
    [32.0, 8.0],
    &[
        [[24.0, 8.0], [16.0, 7.0], [11.0, 8.5]],
        [[6.0, 10.0], [4.5, 14.0], [4.0, 18.5]],
        [[3.4, 24.0], [3.0, 30.0], [5.0, 33.5]],
        [[7.0, 36.5], [11.5, 36.5], [13.5, 33.4]],
        [[15.5, 30.5], [18.0, 28.5], [22.0, 28.5]],
        [[26.0, 28.5], [29.0, 28.5], [32.0, 28.5]],
    ],
);

/// The family's body outline on the 64 × 40 grid.
pub(crate) fn body_path(family: Family) -> Path {
    body(match family {
        Family::PlayStation => PLAYSTATION,
        Family::Xbox => XBOX,
        Family::Nintendo => NINTENDO,
        Family::Steam => STEAM,
        Family::Generic => GENERIC,
    })
}

fn body((start, segs): Half) -> Path {
    let mirror = |p: [f32; 2]| [W - p[0], p[1]];
    let mut path = Path::new().move_to(start);
    for [c1, c2, p] in segs {
        path = path.cubic_to(*c1, *c2, *p);
    }
    // Back up the right side: each segment reversed and mirrored.
    let ends: Vec<[f32; 2]> = std::iter::once(start)
        .chain(segs.iter().map(|s| s[2]))
        .collect();
    for (i, [c1, c2, _]) in segs.iter().enumerate().rev() {
        path = path.cubic_to(mirror(*c2), mirror(*c1), mirror(ends[i]));
    }
    path.close()
}

/// A pad's silhouette. `width` is in points; height follows the 64:40 grid.
pub struct PadSilhouette {
    family: Family,
    width: f32,
    color: Option<Color>,
    lightbar: Option<Color>,
}

impl PadSilhouette {
    pub fn new(family: impl Into<Family>) -> PadSilhouette {
        PadSilhouette {
            family: family.into(),
            width: 48.0,
            color: None,
            lightbar: None,
        }
    }

    pub fn kind(kind: PadKind) -> PadSilhouette {
        PadSilhouette::new(kind)
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Outline ink (default: secondary text).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Light the lightbar (PlayStation) or the guide button (others) in `color`.
    pub fn lightbar(mut self, color: Color) -> Self {
        self.lightbar = Some(color);
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let ink = self.color.unwrap_or(t.c.text_2);
        let detail = ink.alpha(0.75);
        // Stroke widths are in points (the view box scales positions only).
        let w = (self.width / 48.0).clamp(0.8, 1.6) * 1.25;
        let thin = w * 0.85;
        let path = body_path(self.family);
        let mut s = Shape::new().fill_path(&path, t.c.control).stroke_path(
            &path,
            w,
            rune::LineCap::Round,
            ink,
        );
        let dpad = |s: Shape, c: [f32; 2], r: f32| {
            seg(
                seg(s, [c[0] - r, c[1]], [c[0] + r, c[1]], thin * 1.6, detail),
                [c[0], c[1] - r],
                [c[0], c[1] + r],
                thin * 1.6,
                detail,
            )
        };
        let face = |s: Shape, c: [f32; 2], d: f32, r: f32| {
            [[0.0, -d], [d, 0.0], [0.0, d], [-d, 0.0]]
                .iter()
                .fold(s, |s, o| disc(s, [c[0] + o[0], c[1] + o[1]], r, detail))
        };
        let stick =
            |s: Shape, c: [f32; 2], r: f32| disc(ring(s, c, r, thin, detail), c, r * 0.42, detail);
        let glow = self.lightbar;
        s = match self.family {
            Family::PlayStation => {
                let pad = Path::new()
                    .move_to([22.0, 5.6])
                    .line_to([42.0, 5.6])
                    .line_to([41.0, 14.0])
                    .line_to([23.0, 14.0])
                    .close();
                let mut s = s.stroke_path(&pad, thin, rune::LineCap::Round, detail);
                if let Some(c) = glow {
                    s = seg(
                        seg(s, [21.0, 6.6], [22.2, 14.6], thin * 1.8, c),
                        [43.0, 6.6],
                        [41.8, 14.6],
                        thin * 1.8,
                        c,
                    );
                }
                let s = dpad(s, [13.6, 15.6], 2.6);
                let s = face(s, [50.4, 15.6], 3.2, 1.15);
                stick(stick(s, [24.4, 21.6], 3.6), [39.6, 21.6], 3.6)
            }
            Family::Xbox | Family::Nintendo => {
                let s = stick(s, [16.8, 14.2], 4.0);
                let s = dpad(s, [24.6, 21.8], 2.4);
                let s = face(s, [47.0, 14.2], 3.0, 1.15);
                let s = stick(s, [39.4, 21.8], 4.0);
                if self.family == Family::Xbox {
                    let g = glow.unwrap_or(detail);
                    disc(s, [32.0, 9.6], 1.7, g)
                } else {
                    let s = disc(s, [36.4, 13.2], 1.1, glow.unwrap_or(detail));
                    s.rect([26.6, 12.2, 2.0, 2.0], detail)
                }
            }
            Family::Steam => {
                let s = ring(
                    ring(s, [16.0, 15.0], 6.6, thin, detail),
                    [48.0, 15.0],
                    6.6,
                    thin,
                    detail,
                );
                let s = stick(s, [24.6, 22.0], 2.8);
                let s = face(s, [40.0, 22.2], 2.2, 0.95);
                disc(s, [32.0, 10.0], 1.8, glow.unwrap_or(detail))
            }
            Family::Generic => face(dpad(s, [16.0, 18.0], 2.6), [48.0, 18.0], 3.0, 1.15),
        };
        canvas(s.view_box(W, H))
            .size(self.width, self.width * H / W)
            .role("image")
            .label(format!("{} controller", self.family.name()))
    }
}
