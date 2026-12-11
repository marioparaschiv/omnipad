//! Profile evaluation. Pure and deterministic: no I/O except [`store`], no clocks (callers pass
//! `dt`), no threads. The service calls [`Mapper::map`] once per input frame per pad.

#![forbid(unsafe_code)]

use omnipad_model::{PadOutput, Profile};

mod mapper;
pub mod store;

pub use mapper::Mapper;

/// What to send the physical pad, given the latest game output and the profile: the game's
/// output when forwarding, with the profile's lightbar and trigger programs filling gaps.
pub fn physical_output(profile: &Profile, game: &PadOutput) -> PadOutput {
    let mut out = if profile.forward_feedback { *game } else { PadOutput::default() };
    out.lightbar = out.lightbar.or(profile.lightbar);
    out.left_trigger = out.left_trigger.or(profile.left_trigger.effect);
    out.right_trigger = out.right_trigger.or(profile.right_trigger.effect);
    out
}
