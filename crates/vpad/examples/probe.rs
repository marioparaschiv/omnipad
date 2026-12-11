//! Connect to the libvirtualgamepad driver and print what it offers.
//!
//!   probe                       print DriverInfo, or the connect error
//!   probe --create <kind>       also run slot 0 as <kind> for 10 s: left stick circles, South
//!                               pressed every other second, feedback events printed
//!
//! Kinds: xbox-series, xbox-one, dualshock4, dualsense, switch-pro, steam-controller.

use std::f32::consts::TAU;
use std::process::ExitCode;
use std::thread::sleep;
use std::time::{Duration, Instant};

use omnipad_model::{PadState, VirtualKind, button};
use omnipad_vpad::{Driver, VpadError};

fn parse_kind(name: &str) -> Option<VirtualKind> {
    Some(match name {
        "xbox-series" => VirtualKind::XboxSeries,
        "xbox-one" => VirtualKind::XboxOne,
        "dualshock4" | "ds4" => VirtualKind::DualShock4,
        "dualsense" | "ds5" => VirtualKind::DualSense,
        "switch-pro" => VirtualKind::SwitchPro,
        "steam-controller" => VirtualKind::SteamController,
        _ => return None,
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let kind = match args.as_slice() {
        [] => None,
        [flag, name] if flag == "--create" => match parse_kind(name) {
            Some(kind) => Some(kind),
            None => {
                eprintln!("unknown kind {name:?}");
                return ExitCode::from(2);
            }
        },
        _ => {
            eprintln!("usage: probe [--create xbox-series|xbox-one|dualshock4|dualsense|switch-pro|steam-controller]");
            return ExitCode::from(2);
        }
    };

    let mut driver = match Driver::connect() {
        Ok(driver) => driver,
        Err(e) => {
            println!("connect: {e}");
            return ExitCode::FAILURE;
        }
    };
    let q = driver.query_info();
    println!("connected: {:?}", driver.info());
    println!(
        "protocol {}..={}, profiles {:#x}, features {:#x}",
        q.min_version, q.max_version, q.profiles, q.features
    );

    let Some(kind) = kind else { return ExitCode::SUCCESS };
    match run(&mut driver, kind) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            println!("error: {e}");
            let _ = driver.destroy(0);
            ExitCode::FAILURE
        }
    }
}

fn run(driver: &mut Driver, kind: VirtualKind) -> Result<(), VpadError> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match driver.create(0, kind) {
            Ok(()) => break,
            Err(VpadError::Busy) if Instant::now() < deadline => sleep(Duration::from_millis(100)),
            Err(e) => return Err(e),
        }
    }
    println!("slot 0 created as {}", kind.label());
    if kind == VirtualKind::SteamController {
        // `create` already sent these; resend to show whether the driver takes them.
        let spoofed = omnipad_vpad::protocol::SteamAttributes::spoofed_current(0);
        println!("steam attributes {:?}", driver.set_steam_attributes(&spoofed));
    }

    let start = Instant::now();
    let mut state = PadState::default();
    while start.elapsed() < Duration::from_secs(10) {
        let t = start.elapsed().as_secs_f32();
        let angle = t * TAU / 2.0;
        state.left_stick = [angle.cos(), angle.sin()];
        state.buttons = if (t as u32).is_multiple_of(2) { button::bit(button::SOUTH) } else { 0 };
        driver.submit(0, &state)?;
        while let Some(event) = driver.poll_event(0)? {
            println!("{:>6.2}s feedback {event:?}", t);
        }
        sleep(Duration::from_millis(8));
    }

    driver.destroy(0)?;
    println!("slot 0 destroyed");
    Ok(())
}
