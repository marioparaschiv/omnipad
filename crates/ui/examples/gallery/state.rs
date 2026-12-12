//! Gallery state: the scene, the appearance, the live accent and the demo controls' values.

use omnipad_ui::{Accent, Trace};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Tokens,
    Controls,
    Glyphs,
    Instruments,
    Accent,
}

impl Scene {
    pub const ALL: [Scene; 5] = [
        Scene::Tokens,
        Scene::Controls,
        Scene::Glyphs,
        Scene::Instruments,
        Scene::Accent,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Scene::Tokens => "Tokens",
            Scene::Controls => "Controls",
            Scene::Glyphs => "Glyphs",
            Scene::Instruments => "Instruments",
            Scene::Accent => "Accent",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Scene::Tokens => "graphite surfaces, ink, the live accent, type and space",
            Scene::Controls => "every control in every state",
            Scene::Glyphs => "controller-native buttons, silhouettes and icons",
            Scene::Instruments => "live input, drawn to scale",
            Scene::Accent => "one composition under three lightbar colours",
        }
    }
}

pub struct State {
    pub scene: Scene,
    pub dark: bool,
    pub accent: Accent,
    pub haptics: bool,
    pub gyro_aim: bool,
    pub sensitivity: f32,
    pub deadzone: f32,
    pub mode: usize,
    /// The demo menu in the controls scene, open for the snapshot.
    pub select_open: bool,
    pub profile_open: bool,
    pub profile: String,
    pub gyro: [Trace; 3],
    pub trigger: Trace,
}

impl Default for State {
    fn default() -> State {
        State::new()
    }
}

impl State {
    pub fn new() -> State {
        let mut gyro = [Trace::new(96), Trace::new(96), Trace::new(96)];
        let mut trigger = Trace::new(96);
        for i in 0..96 {
            let x = i as f32 * 0.11;
            gyro[0].push(0.55 * (x * 1.3).sin() + 0.12 * (x * 4.7).sin());
            gyro[1].push(0.35 * (x * 0.7 + 1.2).sin() - 0.08 * (x * 3.1).cos());
            gyro[2].push(0.18 * (x * 2.1 + 0.4).sin());
            trigger.push(((x * 0.9).sin() * 0.5 + 0.5).powf(1.6));
        }
        State {
            scene: Scene::Tokens,
            dark: true,
            accent: Accent::BLUE,
            haptics: true,
            gyro_aim: false,
            sensitivity: 1.25,
            deadzone: 0.08,
            mode: 1,
            select_open: false,
            profile_open: false,
            profile: "fps".into(),
            gyro,
            trigger,
        }
    }

    pub fn show(&mut self, scene: Scene, dark: bool) {
        self.scene = scene;
        self.dark = dark;
        self.select_open = scene == Scene::Controls;
    }
}
