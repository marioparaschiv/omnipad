//! The SDL3 backend (Windows). Raw `sdl3::sys` FFI: every SDL call happens on the thread that
//! created the [`Host`], which is `!Send` through its raw pointers.

use std::collections::{BTreeMap, HashSet};
use std::ffi::{CStr, c_char};
use std::ptr;
use std::time::{Duration, Instant};

use omnipad_model::{Caps, PadId, PadInfo, PadOutput, PadState, Rumble};
use sdl3::sys::error::SDL_GetError;
use sdl3::sys::events::*;
use sdl3::sys::gamepad::*;
use sdl3::sys::hints::*;
use sdl3::sys::init::{SDL_INIT_GAMEPAD, SDL_Init, SDL_Quit};
use sdl3::sys::joystick::{SDL_JOYSTICK_CONNECTION_WIRED, SDL_JOYSTICK_CONNECTION_WIRELESS, SDL_JoystickID};
use sdl3::sys::power::*;
use sdl3::sys::properties::SDL_GetBooleanProperty;
use sdl3::sys::sensor::{SDL_SENSOR_ACCEL, SDL_SENSOR_GYRO};
use sdl3::sys::stdinc::SDL_free;

use crate::normalize::{self, SdlConnection, SdlPower, SdlType};
use crate::{InputError, InputEvent, ds5, virtual_filter};

/// SDL caps a rumble at 65 s; a game's rumble lasts until it changes, so keep extending it.
const RUMBLE_MS: u32 = 60_000;
const RUMBLE_REISSUE: Duration = Duration::from_secs(30);
/// Bound one drain so a flood of events can never hold `wait` past its timeout for long.
const MAX_EVENTS_PER_WAIT: usize = 1024;

struct Pad {
    gamepad: *mut SDL_Gamepad,
    info: PadInfo,
    path: Option<String>,
    state: PadState,
    has_touchpad: bool,
    /// What was last applied, field by field (`None` = never set).
    last: PadOutput,
    rumble_at: Instant,
    trigger_rumble_at: Instant,
}

pub struct Host {
    pads: BTreeMap<PadId, Pad>,
    /// Virtual pads seen and skipped, so their removal is not reported either.
    ignored: HashSet<PadId>,
    events: Vec<InputEvent>,
}

impl Host {
    pub fn new() -> Result<Host, InputError> {
        let hints: [(*const c_char, &CStr); 13] = [
            // No window exists: without this SDL drops input while another app has focus.
            (SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1"),
            (SDL_HINT_JOYSTICK_HIDAPI, c"1"),
            (SDL_HINT_JOYSTICK_HIDAPI_PS4, c"1"),
            (SDL_HINT_JOYSTICK_HIDAPI_PS5, c"1"),
            (SDL_HINT_JOYSTICK_HIDAPI_SWITCH, c"1"),
            (SDL_HINT_JOYSTICK_HIDAPI_SWITCH2, c"1"),
            (SDL_HINT_JOYSTICK_HIDAPI_JOY_CONS, c"1"),
            (SDL_HINT_JOYSTICK_HIDAPI_XBOX, c"1"),
            (SDL_HINT_JOYSTICK_HIDAPI_STEAM, c"1"),
            (SDL_HINT_JOYSTICK_HIDAPI_STEAMDECK, c"1"),
            // Gyro, touchpad, LEDs and effects need the pads' full reports (also over Bluetooth).
            (SDL_HINT_JOYSTICK_ENHANCED_REPORTS, c"1"),
            // Show the player number on DualSense / Switch until a profile sets its own LEDs.
            (SDL_HINT_JOYSTICK_HIDAPI_PS5_PLAYER_LED, c"1"),
            (SDL_HINT_JOYSTICK_HIDAPI_SWITCH_PLAYER_LED, c"1"),
        ];
        for (name, value) in hints {
            // SAFETY: both are NUL-terminated strings that outlive the call.
            unsafe { SDL_SetHint(name, value.as_ptr()) };
        }
        // SAFETY: called once on this thread; SDL is torn down in `Drop`.
        if !unsafe { SDL_Init(SDL_INIT_GAMEPAD) } {
            return Err(InputError::Sdl(sdl_error()));
        }
        // State is read by polling; these per-report events would only wake `wait` needlessly.
        for ty in [
            SDL_EVENT_GAMEPAD_SENSOR_UPDATE,
            SDL_EVENT_GAMEPAD_UPDATE_COMPLETE,
            SDL_EVENT_JOYSTICK_UPDATE_COMPLETE,
            SDL_EVENT_JOYSTICK_AXIS_MOTION,
            SDL_EVENT_JOYSTICK_HAT_MOTION,
            SDL_EVENT_JOYSTICK_BUTTON_DOWN,
            SDL_EVENT_JOYSTICK_BUTTON_UP,
        ] {
            // SAFETY: SDL is initialized.
            unsafe { SDL_SetEventEnabled(ty.0, false) };
        }
        let mut host = Host { pads: BTreeMap::new(), ignored: HashSet::new(), events: Vec::new() };
        // SDL also queues ADDED for these; `open` skips the duplicates.
        let mut count = 0;
        // SAFETY: SDL is initialized; the returned array is freed with SDL_free.
        let ids = unsafe { SDL_GetGamepads(&mut count) };
        if !ids.is_null() {
            // SAFETY: SDL returned `count` ids at `ids`.
            let list = unsafe { std::slice::from_raw_parts(ids, count.max(0) as usize) }.to_vec();
            // SAFETY: `ids` came from SDL's allocator.
            unsafe { SDL_free(ids.cast()) };
            for id in list {
                host.open(id);
            }
        }
        Ok(host)
    }

    pub fn wait(&mut self, timeout: Duration) -> Vec<InputEvent> {
        let ms = timeout.as_millis().min(i32::MAX as u128) as i32;
        // SAFETY: SDL_Event is plain old data; SDL fills it.
        let mut event: SDL_Event = unsafe { std::mem::zeroed() };
        // SAFETY: `event` is a valid out pointer.
        if unsafe { SDL_WaitEventTimeout(&mut event, ms) } {
            self.handle(&event);
            for _ in 0..MAX_EVENTS_PER_WAIT {
                // SAFETY: as above.
                if !unsafe { SDL_PollEvent(&mut event) } {
                    break;
                }
                self.handle(&event);
            }
        }
        let now = Instant::now();
        for pad in self.pads.values_mut() {
            pad.state = read_state(pad);
            keep_rumbling(pad, now);
        }
        std::mem::take(&mut self.events)
    }

    pub fn pads(&self) -> Vec<PadId> {
        self.pads.keys().copied().collect()
    }

    pub fn info(&self, pad: PadId) -> Option<&PadInfo> {
        self.pads.get(&pad).map(|p| &p.info)
    }

    pub fn state(&self, pad: PadId) -> Option<&PadState> {
        self.pads.get(&pad).map(|p| &p.state)
    }

    pub fn path(&self, pad: PadId) -> Option<&str> {
        self.pads.get(&pad).and_then(|p| p.path.as_deref())
    }

    pub fn apply(&mut self, pad: PadId, out: &PadOutput) -> Result<(), InputError> {
        let Some(p) = self.pads.get_mut(&pad) else { return Ok(()) };
        let caps = p.info.caps;
        let gp = p.gamepad;
        let now = Instant::now();
        let delta = changed(&p.last, out);
        p.last.merge(&delta);
        let mut result = Ok(());
        let mut check = |ok: bool| {
            if !ok && result.is_ok() {
                result = Err(InputError::Sdl(sdl_error()));
            }
        };

        if let Some(r) = delta.rumble.filter(|_| caps.rumble) {
            // SAFETY: `gp` is open until the pad is removed.
            check(unsafe { SDL_RumbleGamepad(gp, r.low, r.high, RUMBLE_MS) });
            p.rumble_at = now;
        }
        if let Some([l, r]) = delta.trigger_rumble.filter(|_| caps.trigger_rumble) {
            // SAFETY: as above.
            check(unsafe { SDL_RumbleGamepadTriggers(gp, l, r, RUMBLE_MS) });
            p.trigger_rumble_at = now;
        }
        if let Some([r, g, b]) = delta.lightbar.filter(|_| caps.rgb_led) {
            // SAFETY: as above.
            check(unsafe { SDL_SetGamepadLED(gp, r, g, b) });
        }
        if normalize::is_dualsense(p.info.kind) {
            let rumble = p.last.rumble.unwrap_or_default();
            let ds5_out = PadOutput { player_leds: delta.player_leds.filter(|_| caps.player_leds), ..delta };
            if let Some(packet) = ds5::packet(&ds5_out, (rumble.low, rumble.high)) {
                // SAFETY: `packet` is `ds5::LEN` bytes and outlives the call.
                check(unsafe { SDL_SendGamepadEffect(gp, packet.as_ptr().cast(), packet.len() as i32) });
            }
        } else if let Some(leds) = delta.player_leds.filter(|_| caps.player_leds) {
            // SAFETY: as above.
            check(unsafe { SDL_SetGamepadPlayerIndex(gp, normalize::player_index(leds)) });
        }
        result
    }

    fn handle(&mut self, event: &SDL_Event) {
        // SAFETY: `type` is valid for every event; `gdevice` is the active field for these types.
        let ty = unsafe { event.r#type };
        if ty == SDL_EVENT_GAMEPAD_ADDED.0 {
            self.open(unsafe { event.gdevice.which });
        } else if ty == SDL_EVENT_GAMEPAD_REMOVED.0 {
            self.close(unsafe { event.gdevice.which });
        }
    }

    fn open(&mut self, which: SDL_JoystickID) {
        let id = which.0;
        if self.pads.contains_key(&id) || self.ignored.contains(&id) {
            return;
        }
        // SAFETY: `which` came from SDL; a null result means it could not be opened.
        let gp = unsafe { SDL_OpenGamepad(which) };
        if gp.is_null() {
            return;
        }
        // SAFETY: `gp` is open for the rest of this function at least.
        let path = unsafe { owned(SDL_GetGamepadPath(gp)) };
        // SAFETY: as above.
        let (vid, pid) = unsafe { (SDL_GetGamepadVendor(gp), SDL_GetGamepadProduct(gp)) };
        if path.as_deref().is_some_and(|p| virtual_filter::is_virtual_path(p, vid, pid)) {
            // SAFETY: closing the gamepad we just opened.
            unsafe { SDL_CloseGamepad(gp) };
            self.ignored.insert(id);
            return;
        }
        // SAFETY: as above.
        let (info, has_touchpad) = unsafe { describe(gp, id) };
        if info.caps.gyro {
            // SAFETY: as above.
            unsafe { SDL_SetGamepadSensorEnabled(gp, SDL_SENSOR_GYRO, true) };
        }
        if info.caps.accel {
            // SAFETY: as above.
            unsafe { SDL_SetGamepadSensorEnabled(gp, SDL_SENSOR_ACCEL, true) };
        }
        let now = Instant::now();
        let mut pad = Pad {
            gamepad: gp,
            info: info.clone(),
            path,
            state: PadState::default(),
            has_touchpad,
            last: PadOutput::default(),
            rumble_at: now,
            trigger_rumble_at: now,
        };
        pad.state = read_state(&pad);
        self.pads.insert(id, pad);
        self.events.push(InputEvent::Added(info));
    }

    fn close(&mut self, which: SDL_JoystickID) {
        let id = which.0;
        if self.ignored.remove(&id) {
            return;
        }
        if let Some(pad) = self.pads.remove(&id) {
            // SAFETY: closing a gamepad we opened, once.
            unsafe { SDL_CloseGamepad(pad.gamepad) };
            self.events.push(InputEvent::Removed(id));
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        for pad in self.pads.values() {
            // SAFETY: each pad is closed exactly once, before SDL shuts down.
            unsafe { SDL_CloseGamepad(pad.gamepad) };
        }
        // SAFETY: nothing uses SDL after this.
        unsafe { SDL_Quit() };
    }
}

/// The set fields of `out` that differ from `last`.
fn changed(last: &PadOutput, out: &PadOutput) -> PadOutput {
    macro_rules! diff { ($($f:ident),*) => { PadOutput { $($f: out.$f.filter(|v| last.$f != Some(*v)),)* } } }
    diff!(rumble, trigger_rumble, lightbar, player_leds, mic_led, left_trigger, right_trigger)
}

/// Extend a non-zero rumble before SDL's duration runs out (same values only reset the timer).
fn keep_rumbling(pad: &mut Pad, now: Instant) {
    let gp = pad.gamepad;
    if let Some(Rumble { low, high }) = pad.last.rumble
        && (low != 0 || high != 0)
        && now.duration_since(pad.rumble_at) >= RUMBLE_REISSUE
    {
        // SAFETY: `gp` is open.
        unsafe { SDL_RumbleGamepad(gp, low, high, RUMBLE_MS) };
        pad.rumble_at = now;
    }
    if let Some([l, r]) = pad.last.trigger_rumble
        && (l != 0 || r != 0)
        && now.duration_since(pad.trigger_rumble_at) >= RUMBLE_REISSUE
    {
        // SAFETY: `gp` is open.
        unsafe { SDL_RumbleGamepadTriggers(gp, l, r, RUMBLE_MS) };
        pad.trigger_rumble_at = now;
    }
}

/// # Safety
/// `gp` must be an open gamepad.
unsafe fn describe(gp: *mut SDL_Gamepad, id: PadId) -> (PadInfo, bool) {
    // SAFETY: the caller guarantees `gp` is open; every getter below only reads it.
    unsafe {
        let vid = SDL_GetGamepadVendor(gp);
        let pid = SDL_GetGamepadProduct(gp);
        let kind = normalize::kind(sdl_type(SDL_GetRealGamepadType(gp)), vid, pid);
        let props = SDL_GetGamepadProperties(gp);
        let prop = |name| SDL_GetBooleanProperty(props, name, false);
        let has_touchpad = SDL_GetNumGamepadTouchpads(gp) > 0;
        let caps = Caps {
            gyro: SDL_GamepadHasSensor(gp, SDL_SENSOR_GYRO),
            accel: SDL_GamepadHasSensor(gp, SDL_SENSOR_ACCEL),
            touchpad: has_touchpad,
            rumble: prop(SDL_PROP_GAMEPAD_CAP_RUMBLE_BOOLEAN),
            trigger_rumble: prop(SDL_PROP_GAMEPAD_CAP_TRIGGER_RUMBLE_BOOLEAN),
            rgb_led: prop(SDL_PROP_GAMEPAD_CAP_RGB_LED_BOOLEAN),
            player_leds: prop(SDL_PROP_GAMEPAD_CAP_PLAYER_LED_BOOLEAN),
            adaptive_triggers: normalize::is_dualsense(kind),
        };
        let connection = normalize::connection(match SDL_GetGamepadConnectionState(gp) {
            SDL_JOYSTICK_CONNECTION_WIRED => SdlConnection::Wired,
            SDL_JOYSTICK_CONNECTION_WIRELESS => SdlConnection::Wireless,
            _ => SdlConnection::Unknown,
        });
        let info = PadInfo {
            id,
            kind,
            name: owned(SDL_GetGamepadName(gp)).unwrap_or_else(|| "Unknown controller".into()),
            connection,
            vid,
            pid,
            serial: owned(SDL_GetGamepadSerial(gp)).filter(|s| !s.is_empty()),
            caps,
        };
        (info, has_touchpad)
    }
}

fn read_state(pad: &Pad) -> PadState {
    let gp = pad.gamepad;
    // SAFETY: `gp` is open; these getters read SDL's cached state.
    unsafe {
        let axis = |a| SDL_GetGamepadAxis(gp, a);
        let mut state = PadState {
            buttons: normalize::buttons(SDL_GAMEPAD_BUTTON_COUNT.0 as u32, |i| {
                SDL_GetGamepadButton(gp, SDL_GamepadButton(i as i32))
            }),
            left_stick: normalize::stick(axis(SDL_GAMEPAD_AXIS_LEFTX), axis(SDL_GAMEPAD_AXIS_LEFTY)),
            right_stick: normalize::stick(axis(SDL_GAMEPAD_AXIS_RIGHTX), axis(SDL_GAMEPAD_AXIS_RIGHTY)),
            left_trigger: normalize::trigger(axis(SDL_GAMEPAD_AXIS_LEFT_TRIGGER)),
            right_trigger: normalize::trigger(axis(SDL_GAMEPAD_AXIS_RIGHT_TRIGGER)),
            ..PadState::default()
        };
        if pad.info.caps.gyro {
            SDL_GetGamepadSensorData(gp, SDL_SENSOR_GYRO, state.gyro.as_mut_ptr(), 3);
        }
        if pad.info.caps.accel {
            SDL_GetGamepadSensorData(gp, SDL_SENSOR_ACCEL, state.accel.as_mut_ptr(), 3);
        }
        if pad.has_touchpad {
            for (finger, touch) in state.touch.iter_mut().enumerate() {
                let (mut down, mut x, mut y) = (false, 0.0, 0.0);
                if SDL_GetGamepadTouchpadFinger(gp, 0, finger as i32, &mut down, &mut x, &mut y, ptr::null_mut()) {
                    *touch = normalize::touch(down, x, y);
                }
            }
        }
        let mut percent = -1;
        let power = match SDL_GetGamepadPowerInfo(gp, &mut percent) {
            SDL_POWERSTATE_ON_BATTERY => SdlPower::OnBattery,
            SDL_POWERSTATE_NO_BATTERY => SdlPower::NoBattery,
            SDL_POWERSTATE_CHARGING => SdlPower::Charging,
            SDL_POWERSTATE_CHARGED => SdlPower::Charged,
            _ => SdlPower::Unknown,
        };
        state.battery = normalize::battery(power, percent);
        state
    }
}

fn sdl_type(ty: SDL_GamepadType) -> SdlType {
    match ty {
        SDL_GAMEPAD_TYPE_UNKNOWN => SdlType::Unknown,
        SDL_GAMEPAD_TYPE_XBOX360 => SdlType::Xbox360,
        SDL_GAMEPAD_TYPE_XBOXONE => SdlType::XboxOne,
        SDL_GAMEPAD_TYPE_PS4 => SdlType::Ps4,
        SDL_GAMEPAD_TYPE_PS5 => SdlType::Ps5,
        SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_PRO => SdlType::SwitchPro,
        SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_LEFT => SdlType::JoyConLeft,
        SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_RIGHT => SdlType::JoyConRight,
        SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_PAIR => SdlType::JoyConPair,
        SDL_GAMEPAD_TYPE_STEAM => SdlType::Steam,
        _ => SdlType::Other,
    }
}

/// # Safety
/// `s` is null or a NUL-terminated string valid for this call.
unsafe fn owned(s: *const c_char) -> Option<String> {
    // SAFETY: per the contract above.
    (!s.is_null()).then(|| unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned())
}

fn sdl_error() -> String {
    // SAFETY: SDL_GetError always returns a valid (possibly empty) string.
    unsafe { owned(SDL_GetError()) }.unwrap_or_default()
}
