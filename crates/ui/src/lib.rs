//! omnipad's design system on Rune: tokens, typography, controller glyphs, controls and
//! instruments. Every primitive is a builder, `X::new(..)..build(&theme)`, and reads its colours
//! from a resolved [`Theme`]. See `docs/DESIGN.md`.

pub mod controls;
mod geom;
pub mod glyphs;
pub mod icons;
pub mod indicators;
pub mod instruments;
pub mod interaction;
pub mod layout;
pub mod silhouette;
pub mod skin;
pub mod tokens;
pub mod typography;

pub use controls::{Button, IconButton, SegmentedControl, Select, Size, Slider, Switch, Variant};
pub use glyphs::{ButtonGlyph, Family, Part, part_name};
pub use icons::{Icon, icon};
pub use indicators::{HexBytes, LightbarSwatch, PlayerLeds, StatusDot};
pub use instruments::{
    Meter, PadModel, Resistance, SkinModel, Sparkline, StickPad, Trace, TriggerGauge,
};
pub use interaction::Interaction;
pub use layout::{Field, SectionHeader, SidebarItem, region, rule};
pub use silhouette::PadSilhouette;
pub use tokens::{
    Accent, Colors, Elevation, Status, Theme, Tone, elevate_overlay, motion, radius, size, space,
};
pub use typography as ty;
