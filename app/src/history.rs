//! Short per-pad histories the snapshot doesn't carry: gyro traces and stick trails.

use std::collections::VecDeque;

use omnipad_model::PadView;
use omnipad_ui::Trace;

/// Gyro samples kept per axis.
pub const GYRO_SAMPLES: usize = 120;
/// Stick positions kept for the trail.
const TRAIL: usize = 14;

#[derive(Clone, Debug)]
pub struct History {
    pub gyro: [Trace; 3],
    pub left: VecDeque<[f32; 2]>,
    pub right: VecDeque<[f32; 2]>,
}

impl Default for History {
    fn default() -> History {
        History {
            gyro: std::array::from_fn(|_| Trace::new(GYRO_SAMPLES)),
            left: VecDeque::new(),
            right: VecDeque::new(),
        }
    }
}

impl History {
    pub fn push(&mut self, pad: &PadView) {
        if pad.info.caps.gyro {
            self.push_gyro(pad.raw.gyro);
        }
        for (trail, p) in [
            (&mut self.left, pad.mapped.left_stick),
            (&mut self.right, pad.mapped.right_stick),
        ] {
            if trail.len() == TRAIL {
                trail.pop_front();
            }
            trail.push_back(p);
        }
    }

    pub fn push_gyro(&mut self, g: [f32; 3]) {
        for (trace, v) in self.gyro.iter_mut().zip(g) {
            trace.push(v);
        }
    }
}
