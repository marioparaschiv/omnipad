//! Run the service without the UI and print what it publishes: the end-to-end check on Windows.
//! `headless [--seconds N]` (default 10).

use std::time::{Duration, Instant};

use omnipad_model::Snapshot;
use omnipad_service::{Config, Service};

fn main() {
    let seconds: u64 = std::env::args()
        .skip_while(|a| a != "--seconds")
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);
    let config = Config {
        profile_dir: std::env::temp_dir().join("omnipad-headless-profiles"),
    };
    let service = Service::spawn(config, || {});
    let end = Instant::now() + Duration::from_secs(seconds);
    let mut last_print = Instant::now() - Duration::from_secs(1);
    let mut latest: Option<Snapshot> = None;
    while Instant::now() < end {
        if let Some(s) = service.take() {
            latest = Some(s);
        }
        if last_print.elapsed() >= Duration::from_millis(500)
            && let Some(s) = &latest
        {
            last_print = Instant::now();
            println!(
                "seq {} driver {:?} rate {} Hz input_error {:?}",
                s.seq, s.driver, s.rate_hz, s.input_error
            );
            for p in &s.pads {
                let m = &p.mapped;
                println!(
                    "  {} {:?} [{}] profile {:?} virtual {:?}\n    buttons {:08x} L [{:+.2} {:+.2}] R [{:+.2} {:+.2}] LT {:.2} RT {:.2}\n    game output {:?}",
                    p.info.id,
                    p.info.kind,
                    p.info.name,
                    p.profile,
                    p.virtual_pad,
                    m.buttons,
                    m.left_stick[0],
                    m.left_stick[1],
                    m.right_stick[0],
                    m.right_stick[1],
                    m.left_trigger,
                    m.right_trigger,
                    p.game_output,
                );
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(service);
    println!("stopped cleanly");
}
