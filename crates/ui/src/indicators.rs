//! Small indicators: status dots, the lightbar swatch, player LEDs and raw byte readouts.

use rune::{Color, El, LoopSpec, el, row};

use crate::tokens::{Status, Theme, motion, space};
use crate::typography::{LABEL, MONO, txt};

/// A status dot, optionally labelled. `Ok` and `Pending` pulse.
pub struct StatusDot {
    status: Status,
    label: Option<String>,
    size: f32,
}

impl StatusDot {
    pub fn new(status: Status) -> StatusDot {
        StatusDot {
            status,
            label: None,
            size: 8.0,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn size(mut self, d: f32) -> Self {
        self.size = d;
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let tone = t.tone(self.status);
        let d = self.size;
        let box_d = d * 2.5;
        let off = (box_d - d) / 2.0;
        let mut spot = el().size(box_d, box_d).child(
            el().absolute(off, off)
                .size(d, d)
                .radius(d / 2.0)
                .fill(tone.fg),
        );
        if matches!(self.status, Status::Ok | Status::Pending) {
            let halo = el()
                .absolute(0.0, 0.0)
                .size(box_d, box_d)
                .radius(box_d / 2.0)
                .fill(tone.fg.alpha(0.32));
            spot = el()
                .size(box_d, box_d)
                .child(
                    halo.looping(LoopSpec::scale(motion::PULSE, 0.0, 0.4, 1.0))
                        .a11y_hidden(),
                )
                .child(
                    el().absolute(off, off)
                        .size(d, d)
                        .radius(d / 2.0)
                        .fill(tone.fg),
                );
        }
        let spot = spot.a11y_hidden();
        match self.label {
            Some(l) => row()
                .gap(space::S1)
                .center_y()
                .role("status")
                .label(l.clone())
                .child(spot)
                .child(txt(l, LABEL, t.c.text_2).a11y_hidden())
                .ml(-off),
            None => spot,
        }
    }
}

/// The lightbar's colour as the pad shows it: a lit strip in a dark slot, then its hex.
pub struct LightbarSwatch {
    rgb: Option<[u8; 3]>,
    hex: bool,
}

impl LightbarSwatch {
    pub fn new(rgb: Option<[u8; 3]>) -> LightbarSwatch {
        LightbarSwatch { rgb, hex: true }
    }

    pub fn hide_hex(mut self) -> Self {
        self.hex = false;
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let slot = el()
            .size(48.0, 14.0)
            .radius(7.0)
            .fill(t.c.well)
            .padding(3.0);
        let (slot, label) = match self.rgb {
            Some([r, g, b]) => {
                let lin = |v: u8| rune::color::srgb_decode(v as f32 / 255.0);
                let c = Color {
                    r: lin(r),
                    g: lin(g),
                    b: lin(b),
                    a: 1.0,
                };
                (
                    slot.child(el().w_full().h_full().radius(4.0).fill(c)),
                    format!("#{r:02X}{g:02X}{b:02X}"),
                )
            }
            None => (slot.border(t.hair, t.c.line), "Off".to_owned()),
        };
        let mut r = row()
            .gap(space::S2 + 2.0)
            .center_y()
            .role("image")
            .label(format!("Lightbar {label}"))
            .child(slot.a11y_hidden());
        if self.hex {
            r = r.child(txt(label, MONO, t.c.text_2).a11y_hidden());
        }
        r
    }
}

/// The player indicator LEDs, lowest bit leftmost.
pub struct PlayerLeds {
    mask: u8,
    count: u8,
}

impl PlayerLeds {
    pub fn new(mask: u8) -> PlayerLeds {
        PlayerLeds { mask, count: 5 }
    }

    pub fn count(mut self, n: u8) -> Self {
        self.count = n.clamp(1, 8);
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let lit = t.c.text;
        let mut r = row().gap(6.0).center_y().h(14.0).role("image");
        let mut on = Vec::new();
        for i in 0..self.count {
            let is_on = self.mask & (1 << i) != 0;
            if is_on {
                on.push((i + 1).to_string());
            }
            let led = el().size(12.0, 4.0).radius(2.0);
            r = r.child(
                if is_on {
                    led.fill(lit)
                } else {
                    led.fill(t.c.track)
                }
                .a11y_hidden(),
            );
        }
        r.label(if on.is_empty() {
            "Player LEDs off".to_owned()
        } else {
            format!("Player LEDs {}", on.join(", "))
        })
    }
}

/// Raw bytes in monospace, grouped; zero bytes recede so the meaningful ones stand out.
pub struct HexBytes {
    bytes: Vec<u8>,
    group: usize,
    prefix: Option<String>,
}

impl HexBytes {
    pub fn new(bytes: &[u8]) -> HexBytes {
        HexBytes {
            bytes: bytes.to_vec(),
            group: 2,
            prefix: None,
        }
    }

    /// Bytes per group (default 2).
    pub fn group(mut self, n: usize) -> Self {
        self.group = n.max(1);
        self
    }

    /// A leading tag such as the effect mode `0x21`, drawn in the accent.
    pub fn prefix(mut self, p: impl Into<String>) -> Self {
        self.prefix = Some(p.into());
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let mut r = row().gap(space::S2 + 2.0).center_y().role("image");
        let label = self
            .bytes
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ");
        if let Some(p) = &self.prefix {
            r = r.child(txt(p.clone(), MONO, t.c.accent_text).a11y_hidden());
        }
        for chunk in self.bytes.chunks(self.group) {
            let mut g = row().gap(4.0);
            for b in chunk {
                g = g.child(
                    txt(
                        format!("{b:02X}"),
                        MONO,
                        if *b == 0 { t.c.text_3 } else { t.c.text },
                    )
                    .a11y_hidden(),
                );
            }
            r = r.child(g);
        }
        r.label(match self.prefix {
            Some(p) => format!("{p} {label}"),
            None => label,
        })
    }
}
