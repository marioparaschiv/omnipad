//! The service thread's loop. Single-threaded: it owns every pad, the driver and the profiles.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crossbeam_channel::Receiver;
use omnipad_core::{Mapper, physical_output, store};
use omnipad_input::{InputEvent, InputHost};
use omnipad_model::{
    Command, DriverStatus, HiderStatus, PadId, PadInfo, PadKind, PadOutput, PadState, PadView,
    Profile, Rumble, Snapshot, VirtualKind, VirtualStatus, VirtualView,
};
use omnipad_vpad::{Driver, VpadError};

use crate::{Config, Shared};

const DRIVER_RETRY: Duration = Duration::from_secs(2);
const SLOT_RETRY: Duration = Duration::from_millis(500);
/// How often HidHide's state is re-read (a service query and a small file).
const HIDER_EVERY: Duration = Duration::from_secs(2);
const PUBLISH_EVERY: Duration = Duration::from_millis(16);
/// Feedback events drained per pad per frame; the driver coalesces, so a few is plenty.
const FEEDBACK_DRAIN: usize = 8;
/// A pad of the same family appearing this soon after we created a virtual pad is presumed to be
/// that virtual pad read back (the input filter missed it), and gets no virtual pad of its own.
const ECHO_WINDOW: Duration = Duration::from_secs(3);

struct Pad {
    info: PadInfo,
    profile: String,
    mapper: Mapper,
    raw: PadState,
    mapped: PadState,
    game_output: PadOutput,
    /// What we last applied to the physical pad, so unchanged output is not re-sent.
    sent: PadOutput,
    virt: Option<Virt>,
    last_frame: Instant,
    /// Identify rumble ends at this time.
    identify_until: Option<Instant>,
    /// Presumed to be one of our own virtual pads: never virtualized (see `ECHO_WINDOW`).
    echo: bool,
}

struct Virt {
    kind: VirtualKind,
    slot: u32,
    status: VirtualStatus,
    created: bool,
    retry_at: Instant,
}

struct State {
    config: Config,
    driver: Option<Driver>,
    driver_status: DriverStatus,
    driver_retry_at: Instant,
    hider: HiderStatus,
    hider_at: Instant,
    profiles: Vec<Profile>,
    pads: BTreeMap<PadId, Pad>,
    /// When each recent virtual pad was created, for echo detection.
    created: Vec<(Instant, VirtualKind)>,
    frames: u32,
    rate_hz: u32,
    rate_since: Instant,
}

pub(crate) fn run(
    config: &Config,
    commands: &Receiver<Command>,
    shared: &Shared,
    notify: &dyn Fn(),
) {
    let now = Instant::now();
    let (profiles, _errors) = store::load_all(&config.profile_dir);
    let mut st = State {
        config: config.clone(),
        driver: None,
        driver_status: DriverStatus::Unknown,
        driver_retry_at: now,
        hider: HiderStatus::Unknown,
        hider_at: now,
        profiles,
        pads: BTreeMap::new(),
        created: Vec::new(),
        frames: 0,
        rate_hz: 0,
        rate_since: now,
    };
    let (mut input, input_error) = match InputHost::new() {
        Ok(host) => (Some(host), None),
        Err(e) => (None, Some(e.to_string())),
    };
    let mut seq = 0u64;
    let mut published: Option<Snapshot> = None;
    let mut publish_at = now;

    loop {
        // 1. Commands: never blocks.
        while let Ok(cmd) = commands.try_recv() {
            if matches!(cmd, Command::Shutdown) {
                shutdown(&mut st);
                return;
            }
            handle(&mut st, cmd);
        }

        // 2. Input: the only wait in the loop, bounded by its timeout.
        match input.as_mut() {
            Some(host) => {
                let timeout = if st.pads.is_empty() {
                    Duration::from_millis(100)
                } else {
                    Duration::from_millis(2)
                };
                for event in host.wait(timeout) {
                    match event {
                        InputEvent::Added(info) => add_pad(&mut st, info),
                        InputEvent::Removed(id) => remove_pad(&mut st, id),
                    }
                }
            }
            None => std::thread::sleep(Duration::from_millis(100)),
        }

        // 3. Driver: connect lazily, retry on a timer.
        let now = Instant::now();
        if st.driver.is_none() && now >= st.driver_retry_at {
            connect_driver(&mut st, now);
        }
        if now >= st.hider_at {
            st.hider = omnipad_setup::hider_status();
            st.hider_at = now + HIDER_EVERY;
        }

        // 4. Per pad: map, submit, collect feedback, apply output.
        if let Some(host) = input.as_mut() {
            frame(&mut st, host, now);
        }

        // 5. Publish at most every PUBLISH_EVERY, and only when something changed.
        if now >= publish_at {
            publish_at = now + PUBLISH_EVERY;
            let mut snap = snapshot(&st, input_error.clone());
            snap.seq = seq;
            if published
                .as_ref()
                .is_none_or(|p| !same_ignoring_seq(p, &snap))
            {
                seq += 1;
                snap.seq = seq;
                shared.publish(snap.clone());
                published = Some(snap);
                notify();
            }
        }
    }
}

fn same_ignoring_seq(a: &Snapshot, b: &Snapshot) -> bool {
    a.driver == b.driver
        && a.hider == b.hider
        && a.input_error == b.input_error
        && a.pads == b.pads
        && a.profiles == b.profiles
        && a.rate_hz == b.rate_hz
}

fn profile<'a>(profiles: &'a [Profile], name: &str) -> &'a Profile {
    profiles
        .iter()
        .find(|p| p.name == name)
        .or_else(|| profiles.first())
        .expect("store always yields a profile")
}

/// Whether a physical pad of `kind` could be a virtual pad of `virt` read back.
fn same_family(kind: PadKind, virt: VirtualKind) -> bool {
    match virt {
        VirtualKind::XboxSeries | VirtualKind::XboxOne => {
            matches!(kind, PadKind::XboxOne | PadKind::Xbox360 | PadKind::Generic)
        }
        VirtualKind::DualSense => matches!(kind, PadKind::DualSense | PadKind::DualSenseEdge),
        VirtualKind::DualShock4 => kind == PadKind::DualShock4,
        VirtualKind::SwitchPro => kind == PadKind::SwitchPro,
        VirtualKind::SteamController => kind == PadKind::SteamController,
    }
}

fn add_pad(st: &mut State, info: PadInfo) {
    let now = Instant::now();
    st.created
        .retain(|(at, _)| now.duration_since(*at) < ECHO_WINDOW);
    let echo = st
        .created
        .iter()
        .any(|(_, virt)| same_family(info.kind, *virt));
    let profile = st
        .profiles
        .first()
        .map(|p| p.name.clone())
        .unwrap_or_default();
    st.pads.insert(
        info.id,
        Pad {
            info,
            profile,
            mapper: Mapper::new(),
            raw: PadState::default(),
            mapped: PadState::default(),
            game_output: PadOutput::default(),
            sent: PadOutput::default(),
            virt: None,
            last_frame: now,
            identify_until: None,
            echo,
        },
    );
}

fn remove_pad(st: &mut State, id: PadId) {
    if let Some(pad) = st.pads.remove(&id)
        && let (Some(driver), Some(virt)) = (st.driver.as_mut(), pad.virt)
        && virt.created
    {
        let _ = driver.destroy(virt.slot);
    }
}

fn connect_driver(st: &mut State, now: Instant) {
    st.driver_retry_at = now + DRIVER_RETRY;
    match Driver::connect() {
        Ok(driver) => {
            let info = driver.info();
            st.driver_status = DriverStatus::Ready {
                max_slots: info.max_slots,
                kinds: info.kinds,
            };
            st.driver = Some(driver);
        }
        Err(VpadError::NotInstalled) => st.driver_status = DriverStatus::NotInstalled,
        Err(VpadError::Unsupported) => {
            st.driver_status = DriverStatus::Error("virtual pads are Windows-only".into());
            st.driver_retry_at = now + Duration::from_secs(3600);
        }
        Err(e) => st.driver_status = DriverStatus::Error(e.to_string()),
    }
}

fn free_slot(pads: &BTreeMap<PadId, Pad>, max: u32) -> Option<u32> {
    (0..max).find(|s| {
        !pads
            .values()
            .any(|p| p.virt.as_ref().is_some_and(|v| v.slot == *s))
    })
}

fn frame(st: &mut State, host: &mut InputHost, now: Instant) {
    let max_slots = match &st.driver_status {
        DriverStatus::Ready { max_slots, .. } => *max_slots,
        _ => 0,
    };
    let ids: Vec<PadId> = st.pads.keys().copied().collect();
    let mut driver_lost = false;
    for id in ids {
        let Some(raw) = host.state(id).copied() else {
            continue;
        };
        let want_kind = if st.pads[&id].echo {
            None
        } else {
            profile(&st.profiles, &st.pads[&id].profile).virtual_kind
        };

        // Virtual slot lifecycle: match the profile's kind.
        let needs_slot = st.pads[&id].virt.as_ref().map(|v| v.kind) != want_kind;
        if needs_slot {
            let old = st.pads.get_mut(&id).and_then(|p| p.virt.take());
            if let (Some(driver), Some(old)) = (st.driver.as_mut(), old)
                && old.created
            {
                let _ = driver.destroy(old.slot);
            }
            if let Some(kind) = want_kind
                && let Some(slot) = free_slot(&st.pads, max_slots)
            {
                let status = VirtualStatus::Pending("creating".into());
                st.pads.get_mut(&id).expect("pad").virt = Some(Virt {
                    kind,
                    slot,
                    status,
                    created: false,
                    retry_at: now,
                });
            }
        }

        let pad = st.pads.get_mut(&id).expect("pad");
        let dt = now.duration_since(pad.last_frame).as_secs_f32().min(0.1);
        pad.last_frame = now;
        pad.raw = raw;
        let prof = profile(&st.profiles, &pad.profile);
        pad.mapped = pad.mapper.map(prof, &raw, dt);

        if let (Some(driver), Some(virt)) = (st.driver.as_mut(), pad.virt.as_mut()) {
            if !virt.created && now >= virt.retry_at {
                match driver.create(virt.slot, virt.kind) {
                    Ok(()) => {
                        virt.created = true;
                        virt.status = VirtualStatus::Active;
                        st.created.push((now, virt.kind));
                    }
                    Err(VpadError::Busy) => {
                        virt.status = VirtualStatus::Pending("slot busy".into());
                        virt.retry_at = now + SLOT_RETRY;
                    }
                    Err(e) => {
                        virt.status = VirtualStatus::Error(e.to_string());
                        virt.retry_at = now + DRIVER_RETRY;
                    }
                }
            }
            if virt.created {
                let result = driver.submit(virt.slot, &pad.mapped).and_then(|()| {
                    for _ in 0..FEEDBACK_DRAIN {
                        match driver.poll_feedback(virt.slot)? {
                            Some(out) => pad.game_output.merge(&out),
                            None => break,
                        }
                    }
                    Ok(())
                });
                match result {
                    Ok(()) => {}
                    Err(VpadError::DeviceRemoved) => {
                        let _ = driver.destroy(virt.slot);
                        virt.created = false;
                        virt.status = VirtualStatus::Pending("device restarted".into());
                        virt.retry_at = now + SLOT_RETRY;
                    }
                    Err(VpadError::NotInstalled | VpadError::Win32(_)) => driver_lost = true,
                    Err(e) => virt.status = VirtualStatus::Error(e.to_string()),
                }
            }
        }

        let mut out = physical_output(prof, &pad.game_output);
        if let Some(until) = pad.identify_until {
            if now < until {
                out.rumble = Some(Rumble {
                    low: 0x8000,
                    high: 0x8000,
                });
            } else {
                pad.identify_until = None;
                out.rumble = Some(pad.game_output.rumble.unwrap_or_default());
            }
        }
        if out != pad.sent {
            let _ = host.apply(id, &out);
            pad.sent = out;
        }
    }
    if driver_lost {
        st.driver = None;
        st.driver_status = DriverStatus::Error("driver connection lost; reconnecting".into());
        st.driver_retry_at = now + DRIVER_RETRY;
        for pad in st.pads.values_mut() {
            pad.virt = None;
        }
    }

    st.frames += 1;
    let elapsed = now.duration_since(st.rate_since);
    if elapsed >= Duration::from_secs(1) {
        st.rate_hz = (st.frames as f32 / elapsed.as_secs_f32()).round() as u32;
        st.frames = 0;
        st.rate_since = now;
    }
}

fn handle(st: &mut State, cmd: Command) {
    match cmd {
        Command::UseProfile { pad, name } => {
            if st.profiles.iter().any(|p| p.name == name)
                && let Some(p) = st.pads.get_mut(&pad)
            {
                p.profile = name;
            }
        }
        Command::SaveProfile(profile) => {
            let _ = store::save(&st.config.profile_dir, &profile);
            match st.profiles.iter_mut().find(|p| p.name == profile.name) {
                Some(slot) => *slot = profile,
                None => st.profiles.push(profile),
            }
        }
        Command::DeleteProfile(name) => {
            if st.profiles.len() > 1 {
                let _ = store::delete(&st.config.profile_dir, &name);
                st.profiles.retain(|p| p.name != name);
                let fallback = st.profiles[0].name.clone();
                for pad in st.pads.values_mut().filter(|p| p.profile == name) {
                    pad.profile = fallback.clone();
                }
            }
        }
        Command::Identify(pad) => {
            if let Some(p) = st.pads.get_mut(&pad) {
                p.identify_until = Some(Instant::now() + Duration::from_millis(400));
            }
        }
        Command::Rescan => {
            st.driver_retry_at = Instant::now();
            st.hider_at = Instant::now();
            for pad in st.pads.values_mut() {
                pad.echo = false;
            }
        }
        Command::Shutdown => {}
    }
}

fn shutdown(st: &mut State) {
    if let Some(driver) = st.driver.as_mut() {
        for pad in st.pads.values() {
            if let Some(v) = pad.virt.as_ref().filter(|v| v.created) {
                let _ = driver.destroy(v.slot);
            }
        }
    }
}

fn snapshot(st: &State, input_error: Option<String>) -> Snapshot {
    Snapshot {
        seq: 0,
        driver: st.driver_status.clone(),
        hider: st.hider.clone(),
        input_error,
        pads: st
            .pads
            .values()
            .map(|p| PadView {
                info: p.info.clone(),
                raw: p.raw,
                mapped: p.mapped,
                game_output: p.game_output,
                virtual_pad: p.virt.as_ref().map(|v| VirtualView {
                    kind: v.kind,
                    slot: v.slot,
                    status: v.status.clone(),
                }),
                profile: p.profile.clone(),
            })
            .collect(),
        profiles: st.profiles.clone(),
        rate_hz: st.rate_hz,
    }
}
