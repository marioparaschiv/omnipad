# omnipad architecture

Goal: the last controller app someone installs. Any physical controller in, any virtual
controller out, per-game profiles, gyro, trigger effects. Windows only for now.

## Crates

| Crate | Owns | Platform code |
|---|---|---|
| `crates/model` | Shared plain data: `PadState`, `PadOutput`, `Profile`, `Snapshot`, `Command` | none |
| `crates/core` | Profile evaluation (`Mapper`), feedback routing, profile store | none |
| `crates/input` | Physical pads via SDL3 (HIDAPI drivers for PlayStation, Switch, Xbox, Steam, ...) | SDL3, cfgmgr32 |
| `crates/vpad` | Virtual pads via libvirtualgamepad's UMDF/VHF driver (protocol 2) | DeviceIoControl |
| `crates/service` | The loop wiring input -> core -> vpad and feedback back | none |
| `crates/setup` | One-click setup (driver, HidHide, hiding pads) run elevated; HidHide's state | ShellExecuteEx, SCM, PowerShell |
| `app` | Rune UI: controllers, live view, profiles, tray | Rune |

Non-Windows builds compile everything; `input` and `vpad` return `Unsupported`, so the UI and the
pure crates develop and test on Linux.

## Data flow (one service frame)

```
SDL3 pump (<= 2 ms wait) -> PadState (raw) -> Mapper::map(profile) -> PadState (mapped)
  -> Driver::submit(slot)  -> Driver::poll_feedback(slot) -> PadOutput (game) merged
  -> core::physical_output(profile, game) -> InputHost::apply(pad)  (only when changed)
  -> Snapshot published (<= 60 Hz, only when changed)
```

## Threads and the no-deadlock rules

Two threads: the UI thread (Rune) and the service thread, plus a setup worker while a one-click
setup runs.

1. **Single owner.** The service thread creates, uses and drops SDL (`InputHost` is `!Send`) and
   the driver handle. No other thread touches them, so they need no locks.
2. **UI -> service:** bounded `crossbeam` channel. The UI only `try_send`s; the service only
   `try_recv`s once per frame. Neither side can block on the other.
3. **Service -> UI:** a single `Mutex<Option<Snapshot>>`, locked only to assign or `take()`.
   The setup worker (`omnipad_setup::Job`, a third thread while a setup runs) shares one
   `Mutex<Progress>` the same way. Neither lock is held across I/O, a callback, or another
   lock, so no lock-order cycle can exist.
4. **Notify after unlock.** The service calls `notify` (Rune's non-blocking `AppHandle::wake`)
   after releasing the slot.
5. **Every wait is bounded.** The loop's only wait is SDL's with a 2 ms (pads present) or
   100 ms (no pads) timeout. Driver IOCTLs are synchronous `METHOD_BUFFERED` calls that the
   driver completes immediately; `poll_feedback` returns `NO_MORE_ITEMS` instead of waiting.
6. **Bounded shutdown.** `Service::drop` sends `Shutdown` and waits at most 2 s, then detaches.
   The driver frees our slots when the control handle closes, even on a crash.
7. **Panics are contained.** The service loop runs under `catch_unwind` and publishes the panic
   as `input_error`, so the UI shows it instead of freezing.

## Hiding physical pads (double input)

Games must not see the physical pad and our virtual one. HidHide cloaks physical pads; omnipad's
executables must be on its allow-list or SDL cannot see them either. `crates/setup` installs and
configures HidHide from the app's setup card (see docs/driver.md), and the service reports its
state every 2 s (`omnipad_setup::hider_status`). Dev builds: `scripts/desk <slot> allow <exe>`.
Pads plugged in after setup aren't hidden yet: changing HidHide's list needs admin rights.

Our own virtual pads must never be picked up as physical input (that would loop). `input`
filters any device whose parent chain reaches `ROOT\VIBESHINEVIRTUALGAMEPAD` (or ViGEmBus).

## Dev loop (VPS -> Windows desktop)

`scripts/desk <slot> cargo <args>` syncs the working tree to `C:\Users\eternal\dev\omnipad-<slot>`
and runs cargo there. Each slot has its own checkout and target dir; one command per slot at a
time (flock, 20 min bound); every SSH call has a timeout. See the script header for `run`,
`allow`, `ps` and `fetch`.
