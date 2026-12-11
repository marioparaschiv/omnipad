//! DualSense effect packets for `SDL_SendGamepadEffect`. The layout is SDL's `DS5EffectsState_t`
//! (src/joystick/hidapi/SDL_hidapi_ps5.c); SDL prepends the report id (and the Bluetooth header
//! and CRC), so the same packet works over USB and Bluetooth.

use omnipad_model::{PadOutput, TriggerEffect};

pub const LEN: usize = 47;

// ucEnableBits1
const RUMBLE_EMULATION: u8 = 0x01;
const DISABLE_AUDIO_HAPTICS: u8 = 0x02;
const RIGHT_TRIGGER: u8 = 0x04;
const LEFT_TRIGGER: u8 = 0x08;
// ucEnableBits2
const MIC_LIGHT: u8 = 0x01;
const PAD_LIGHTS: u8 = 0x10;

const ENABLE1: usize = 0;
const ENABLE2: usize = 1;
const RUMBLE_RIGHT: usize = 2;
const RUMBLE_LEFT: usize = 3;
const MIC_LIGHT_MODE: usize = 8;
const RIGHT_TRIGGER_EFFECT: usize = 10;
const LEFT_TRIGGER_EFFECT: usize = 21;
const PAD_LIGHTS_BITS: usize = 43;

/// The packet carrying `out`'s DualSense-only fields (triggers, player LEDs, mic LED), or `None`
/// when it sets none of them. `rumble` is the pad's current `(low, high)` rumble: the packet
/// repeats it, because a packet without the rumble bits hands the motors back to audio haptics.
pub fn packet(out: &PadOutput, rumble: (u16, u16)) -> Option<[u8; LEN]> {
    if out.left_trigger.is_none() && out.right_trigger.is_none() && out.player_leds.is_none() && out.mic_led.is_none() {
        return None;
    }
    let mut p = [0u8; LEN];
    if let Some(effect) = out.right_trigger {
        p[ENABLE1] |= RIGHT_TRIGGER;
        put_trigger(&mut p[RIGHT_TRIGGER_EFFECT..RIGHT_TRIGGER_EFFECT + 11], effect);
    }
    if let Some(effect) = out.left_trigger {
        p[ENABLE1] |= LEFT_TRIGGER;
        put_trigger(&mut p[LEFT_TRIGGER_EFFECT..LEFT_TRIGGER_EFFECT + 11], effect);
    }
    if let Some(leds) = out.player_leds {
        p[ENABLE2] |= PAD_LIGHTS;
        p[PAD_LIGHTS_BITS] = leds & 0x1f;
    }
    if let Some(mode) = out.mic_led {
        p[ENABLE2] |= MIC_LIGHT;
        p[MIC_LIGHT_MODE] = mode.min(2);
    }
    let (low, high) = rumble;
    if low != 0 || high != 0 {
        // SDL's compatible rumble encoding: 8-bit motors, halved to match Xbox strength.
        p[ENABLE1] |= RUMBLE_EMULATION | DISABLE_AUDIO_HAPTICS;
        p[RUMBLE_LEFT] = (low >> 8) as u8 >> 1;
        p[RUMBLE_RIGHT] = (high >> 8) as u8 >> 1;
    }
    Some(p)
}

fn put_trigger(dst: &mut [u8], effect: TriggerEffect) {
    dst[0] = effect.mode;
    dst[1..11].copy_from_slice(&effect.params);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn effect(mode: u8, first: u8) -> TriggerEffect {
        let mut params = [0; 10];
        params[0] = first;
        params[9] = 0xee;
        TriggerEffect { mode, params }
    }

    #[test]
    fn nothing_to_send_without_ds5_fields() {
        let out = PadOutput { lightbar: Some([1, 2, 3]), ..Default::default() };
        assert_eq!(packet(&out, (0, 0)), None);
    }

    #[test]
    fn triggers_land_at_sdl_offsets() {
        let out = PadOutput { right_trigger: Some(effect(0x01, 0x40)), left_trigger: Some(effect(0x02, 0x20)), ..Default::default() };
        let p = packet(&out, (0, 0)).unwrap();
        assert_eq!(p[0], 0x04 | 0x08);
        assert_eq!(p[1], 0);
        assert_eq!(&p[10..13], &[0x01, 0x40, 0]);
        assert_eq!(p[20], 0xee);
        assert_eq!(&p[21..23], &[0x02, 0x20]);
        assert_eq!(p[31], 0xee);
        assert!(p[32..].iter().all(|&b| b == 0));
    }

    #[test]
    fn only_one_trigger_enables_only_its_bit() {
        let out = PadOutput { left_trigger: Some(TriggerEffect::default()), ..Default::default() };
        let p = packet(&out, (0, 0)).unwrap();
        assert_eq!(p[0], 0x08);
    }

    #[test]
    fn leds_and_mic() {
        let out = PadOutput { player_leds: Some(0xff), mic_led: Some(1), ..Default::default() };
        let p = packet(&out, (0, 0)).unwrap();
        assert_eq!(p[1], 0x10 | 0x01);
        assert_eq!(p[43], 0x1f);
        assert_eq!(p[8], 1);
        assert_eq!(p[0], 0);
    }

    #[test]
    fn active_rumble_is_repeated() {
        let out = PadOutput { mic_led: Some(0), ..Default::default() };
        let p = packet(&out, (0xffff, 0x8000)).unwrap();
        assert_eq!(p[0], 0x03);
        assert_eq!(p[3], 0x7f);
        assert_eq!(p[2], 0x40);
    }
}
