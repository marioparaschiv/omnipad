//! The type scale. Inter for words, Inter's tabular figures for live numbers, IBM Plex Mono for
//! raw bytes. Tracking tightens as size grows and opens slightly below 13 points; hierarchy comes
//! from size, weight and colour together, never from all-caps.

use rune::tok::Family;
use rune::{Color, El, TextStyle, text};

use crate::tokens::Theme;

const TNUM: &str = "'tnum' 1, 'cv11' 1";

/// Screen titles: a pad's name.
pub const DISPLAY: TextStyle = TextStyle::new(28.0, 600.0).tracking(-0.62).lh(34.0);
/// Pane titles.
pub const TITLE: TextStyle = TextStyle::new(20.0, 600.0).tracking(-0.34).lh(26.0);
/// Section headers.
pub const HEADING: TextStyle = TextStyle::new(15.0, 600.0).tracking(-0.12).lh(20.0);
pub const BODY: TextStyle = TextStyle::new(13.0, 400.0).tracking(-0.04).lh(18.0);
/// Body that names something: row titles, button labels.
pub const BODY_STRONG: TextStyle = TextStyle::new(13.0, 500.0).tracking(-0.04).lh(18.0);
/// Small labels beside instruments.
pub const LABEL: TextStyle = TextStyle::new(12.0, 500.0).tracking(0.06).lh(16.0);
/// Metadata and descriptions.
pub const CAPTION: TextStyle = TextStyle::new(11.5, 400.0).tracking(0.1).lh(15.0);

/// A big live readout.
pub const NUM_LG: TextStyle = TextStyle::new(20.0, 500.0)
    .tracking(-0.3)
    .lh(24.0)
    .features(TNUM);
/// A live readout in a row.
pub const NUM: TextStyle = TextStyle::new(13.0, 500.0)
    .tracking(0.0)
    .lh(18.0)
    .features(TNUM);
/// A live readout under an instrument.
pub const NUM_SM: TextStyle = TextStyle::new(11.5, 500.0)
    .tracking(0.1)
    .lh(15.0)
    .features(TNUM);
/// Raw bytes and identifiers.
pub const MONO: TextStyle = TextStyle::new(12.0, 400.0).family(Family::Mono).lh(16.0);

/// The scale in order, named, for the specimen sheet and docs.
pub const SCALE: [(&str, TextStyle); 7] = [
    ("Display", DISPLAY),
    ("Title", TITLE),
    ("Heading", HEADING),
    ("Body strong", BODY_STRONG),
    ("Body", BODY),
    ("Label", LABEL),
    ("Caption", CAPTION),
];

/// Text in `style` and `color`, hidden from nothing.
pub fn txt(s: impl Into<String>, style: TextStyle, color: Color) -> El {
    text(s.into()).font(style).color(color)
}

/// Primary text.
pub fn t1(t: &Theme, s: impl Into<String>, style: TextStyle) -> El {
    txt(s, style, t.c.text)
}

/// Secondary text.
pub fn t2(t: &Theme, s: impl Into<String>, style: TextStyle) -> El {
    txt(s, style, t.c.text_2)
}

/// Tertiary text: units, scale labels.
pub fn t3(t: &Theme, s: impl Into<String>, style: TextStyle) -> El {
    txt(s, style, t.c.text_3)
}

/// `v` with an explicit sign and `places` decimals, the minus a real minus (U+2212) so signed
/// columns line up with tabular figures.
pub fn signed(v: f32, places: usize) -> String {
    let v = if v.abs() < 0.5 * 10f32.powi(-(places as i32)) {
        0.0
    } else {
        v
    };
    let s = format!("{:.*}", places, v.abs());
    if v < 0.0 {
        format!("\u{2212}{s}")
    } else {
        format!("+{s}")
    }
}

/// `v` (0..1) as a whole percentage.
pub fn percent(v: f32) -> String {
    format!("{:.0}%", (v.clamp(0.0, 1.0) * 100.0).round())
}
