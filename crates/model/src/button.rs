//! Button bit indices. Each equals the `SDL_GamepadButton` value, so the SDL backend maps by
//! shifting. Names are positional (south = Cross/A/B-on-Nintendo), as SDL's are.

pub const SOUTH: u32 = 0;
pub const EAST: u32 = 1;
pub const WEST: u32 = 2;
pub const NORTH: u32 = 3;
/// Create / Share / View / Minus.
pub const BACK: u32 = 4;
/// PS / Xbox / Home.
pub const GUIDE: u32 = 5;
/// Options / Menu / Plus.
pub const START: u32 = 6;
pub const LEFT_STICK: u32 = 7;
pub const RIGHT_STICK: u32 = 8;
pub const LEFT_SHOULDER: u32 = 9;
pub const RIGHT_SHOULDER: u32 = 10;
pub const DPAD_UP: u32 = 11;
pub const DPAD_DOWN: u32 = 12;
pub const DPAD_LEFT: u32 = 13;
pub const DPAD_RIGHT: u32 = 14;
/// DualSense mic, Xbox Share, Switch Capture.
pub const MISC1: u32 = 15;
pub const RIGHT_PADDLE1: u32 = 16;
pub const LEFT_PADDLE1: u32 = 17;
pub const RIGHT_PADDLE2: u32 = 18;
pub const LEFT_PADDLE2: u32 = 19;
pub const TOUCHPAD: u32 = 20;
pub const MISC2: u32 = 21;
pub const MISC3: u32 = 22;
pub const MISC4: u32 = 23;
pub const MISC5: u32 = 24;
pub const MISC6: u32 = 25;
pub const COUNT: u32 = 26;

pub const fn bit(index: u32) -> u32 {
    1 << index
}

/// Short display name for `index`, PlayStation-neutral.
pub fn name(index: u32) -> &'static str {
    match index {
        SOUTH => "South",
        EAST => "East",
        WEST => "West",
        NORTH => "North",
        BACK => "Back",
        GUIDE => "Guide",
        START => "Start",
        LEFT_STICK => "L3",
        RIGHT_STICK => "R3",
        LEFT_SHOULDER => "L1",
        RIGHT_SHOULDER => "R1",
        DPAD_UP => "Up",
        DPAD_DOWN => "Down",
        DPAD_LEFT => "Left",
        DPAD_RIGHT => "Right",
        MISC1 => "Misc",
        RIGHT_PADDLE1 => "R4",
        LEFT_PADDLE1 => "L4",
        RIGHT_PADDLE2 => "R5",
        LEFT_PADDLE2 => "L5",
        TOUCHPAD => "Touchpad",
        _ => "Extra",
    }
}
