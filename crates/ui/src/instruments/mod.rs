//! Instruments for live controller data.

mod gauge;
mod pad_model;
mod skin_model;
mod sparkline;
mod stick;

pub use gauge::{Meter, Resistance, TriggerGauge};
pub use pad_model::PadModel;
pub use skin_model::SkinModel;
pub use sparkline::{Sparkline, Trace};
pub use stick::StickPad;
