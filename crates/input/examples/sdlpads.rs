//! Lists every joystick SDL sees (unfiltered) with its path, type, VID/PID and GUID, for diagnosing
//! which pads the virtual-pad filter must drop. SDL hints can be overridden with environment
//! variables (e.g. `SDL_JOYSTICK_RAWINPUT=1`).
//!
//!   sdlpads [--seconds N]    pump SDL for N seconds (default 2), then list

#[cfg(not(windows))]
fn main() {
    eprintln!("sdlpads: Windows-only");
}

#[cfg(windows)]
fn main() {
    use std::ffi::CStr;
    use std::time::{Duration, Instant};

    use sdl3::sys::events::{SDL_Event, SDL_WaitEventTimeout};
    use sdl3::sys::gamepad::{SDL_GetGamepadTypeForID, SDL_GetRealGamepadTypeForID};
    use sdl3::sys::guid::SDL_GUIDToString;
    use sdl3::sys::hints::*;
    use sdl3::sys::init::{SDL_INIT_GAMEPAD, SDL_Init, SDL_Quit};
    use sdl3::sys::joystick::*;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds: u64 = args.iter().position(|a| a == "--seconds").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok()).unwrap_or(2);

    let s = |p: *const std::ffi::c_char| if p.is_null() { "-".to_owned() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() };
    unsafe {
        for name in [
            SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS,
            SDL_HINT_JOYSTICK_HIDAPI,
            SDL_HINT_JOYSTICK_HIDAPI_PS4,
            SDL_HINT_JOYSTICK_HIDAPI_PS5,
            SDL_HINT_JOYSTICK_HIDAPI_SWITCH,
            SDL_HINT_JOYSTICK_HIDAPI_XBOX,
            SDL_HINT_JOYSTICK_ENHANCED_REPORTS,
        ] {
            SDL_SetHint(name, c"1".as_ptr());
        }
        if !SDL_Init(SDL_INIT_GAMEPAD) {
            eprintln!("SDL_Init failed");
            return;
        }
        let end = Instant::now() + Duration::from_secs(seconds);
        let mut event: SDL_Event = std::mem::zeroed();
        while Instant::now() < end {
            SDL_WaitEventTimeout(&mut event, 50);
        }
        let mut count = 0;
        let ids = SDL_GetJoysticks(&mut count);
        println!("{count} joystick(s)");
        for &id in std::slice::from_raw_parts(ids, count.max(0) as usize) {
            let guid = SDL_GetJoystickGUIDForID(id);
            let mut buf = [0 as std::ffi::c_char; 33];
            SDL_GUIDToString(guid, buf.as_mut_ptr(), buf.len() as i32);
            let path = s(SDL_GetJoystickPathForID(id));
            println!(
                "{} {:?}\n  path {path}\n  type {} real {} vid {:04x} pid {:04x} guid {} (bus {:#04x}, driver sig {:#04x} '{}')",
                id.0,
                s(SDL_GetJoystickNameForID(id)),
                SDL_GetGamepadTypeForID(id).0,
                SDL_GetRealGamepadTypeForID(id).0,
                SDL_GetJoystickVendorForID(id),
                SDL_GetJoystickProductForID(id),
                s(buf.as_ptr()),
                guid.data[0],
                guid.data[14],
                guid.data[14] as char,
            );
        }
        SDL_Quit();
    }
}
