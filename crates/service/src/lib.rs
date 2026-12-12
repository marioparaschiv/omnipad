//! The always-on loop, on a thread of its own: physical pads -> profile -> virtual pads, and
//! game feedback back to the physical pads.
//!
//! Deadlock rules (see docs/ARCHITECTURE.md):
//! 1. The service thread owns SDL and the driver handle outright; nothing else touches them.
//! 2. UI -> service: a bounded channel the UI only `try_send`s into. The service drains it with
//!    `try_recv` each frame, so neither side ever blocks on the other.
//! 3. Service -> UI: one `Mutex<Option<Snapshot>>` slot, held only to swap a value in or out.
//!    No other lock exists, no lock is held across I/O or a callback, so lock order cannot cycle.
//! 4. `notify` runs after the slot is unlocked and must not block (Rune's `AppHandle::wake`).
//! 5. Shutdown waits a bounded 2 s for the thread, then detaches it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, TrySendError, bounded};
use omnipad_model::{Command, Snapshot};

mod run;

#[derive(Clone, Debug)]
pub struct Config {
    /// Where profiles live (one TOML file each).
    pub profile_dir: PathBuf,
}

impl Default for Config {
    fn default() -> Self {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        Config {
            profile_dir: base.join("omnipad").join("profiles"),
        }
    }
}

pub(crate) struct Shared {
    latest: Mutex<Option<Snapshot>>,
}

impl Shared {
    /// Swap in `snap`; the lock is held for the assignment only.
    pub(crate) fn publish(&self, snap: Snapshot) {
        *self.latest.lock().unwrap_or_else(|e| e.into_inner()) = Some(snap);
    }
}

/// Handle to the running service. Dropping it stops the service.
pub struct Service {
    commands: Sender<Command>,
    shared: Arc<Shared>,
    done: Receiver<()>,
    thread: Option<JoinHandle<()>>,
}

impl Service {
    /// Start the service thread. `notify` is called (from the service thread, with no lock held)
    /// whenever a new snapshot is ready; it must return immediately.
    pub fn spawn(config: Config, notify: impl Fn() + Send + 'static) -> Service {
        let (commands, rx) = bounded(256);
        let (done_tx, done) = bounded(1);
        let shared = Arc::new(Shared {
            latest: Mutex::new(None),
        });
        let thread_shared = shared.clone();
        let thread = std::thread::Builder::new()
            .name("omnipad-service".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run::run(&config, &rx, &thread_shared, &notify)
                }));
                if let Err(panic) = result {
                    let msg = panic
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                        .unwrap_or_else(|| "unknown panic".into());
                    thread_shared.publish(Snapshot {
                        input_error: Some(format!("service crashed: {msg}")),
                        ..Snapshot::default()
                    });
                    notify();
                }
                let _ = done_tx.send(());
            })
            .expect("spawn service thread");
        Service {
            commands,
            shared,
            done,
            thread: Some(thread),
        }
    }

    /// Queue `cmd`. Never blocks; false when the queue is full or the service has stopped.
    pub fn send(&self, cmd: Command) -> bool {
        match self.commands.try_send(cmd) {
            Ok(()) => true,
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => false,
        }
    }

    /// The newest snapshot since the last call, if any. Never blocks for longer than a swap.
    pub fn take(&self) -> Option<Snapshot> {
        self.shared
            .latest
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.commands.try_send(Command::Shutdown);
        if self.done.recv_timeout(Duration::from_secs(2)).is_ok()
            && let Some(thread) = self.thread.take()
        {
            let _ = thread.join();
        }
        // Otherwise detach: the process is exiting and the driver releases our slots when the
        // control handle closes.
    }
}
