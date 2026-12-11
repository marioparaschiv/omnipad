//! omnipad's window: the controllers sidebar and the selected pad's live view.
//!
//! The service runs on its own thread (see docs/ARCHITECTURE.md). It starts in `on_ready`, wakes
//! the UI when a snapshot is ready, and `poll` takes it. Headless runs (`--snap`, `--tree`, tests)
//! skip `on_ready`, so scenes load fixture snapshots instead.

#![forbid(unsafe_code)]

mod fixtures;
mod history;
mod labels;
mod live;
mod output;
mod pad_view;
mod setup;
mod sidebar;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use history::History;
use omnipad_model::{Command, PadId, PadView, Snapshot};
use omnipad_service::{Config, Service};
use omnipad_setup::{Job, Outcome, Plan, Progress};
use omnipad_ui::{Accent, Theme};
use rune::{App, AppHandle, AppSpec, Cx, El, Tx, row};

#[derive(Default)]
pub struct State {
    pub snap: Snapshot,
    pub selected: Option<PadId>,
    /// `None` follows the system appearance.
    pub dark: Option<bool>,
    pub profile_open: bool,
    pub history: HashMap<PadId, History>,
    /// The setup run the card shows; scenes set it directly. `None` before any run.
    pub setup: Option<Progress>,
    /// "Later": no setup card until the next launch.
    pub setup_hidden: bool,
    setup_job: Option<Job>,
    service: Option<Service>,
    app: Option<AppHandle<State>>,
}

impl State {
    /// Take a new snapshot, keeping the selection on a pad that still exists.
    pub fn apply(&mut self, snap: Snapshot) {
        self.history.retain(|id, _| snap.pads.iter().any(|p| p.info.id == *id));
        for pad in &snap.pads {
            self.history.entry(pad.info.id).or_default().push(pad);
        }
        self.snap = snap;
        if !self.snap.pads.iter().any(|p| Some(p.info.id) == self.selected) {
            self.selected = self.snap.pads.first().map(|p| p.info.id);
            self.profile_open = false;
        }
    }

    pub fn pad(&self) -> Option<&PadView> {
        self.snap.pads.iter().find(|p| Some(p.info.id) == self.selected)
    }

    pub fn select(&mut self, id: PadId) {
        if self.selected != Some(id) {
            self.selected = Some(id);
            self.profile_open = false;
        }
    }

    /// Queue `cmd` for the service; a no-op when none runs (headless).
    pub fn send(&mut self, cmd: Command) {
        if let Some(service) = &self.service {
            service.send(cmd);
        }
    }

    /// What setup would install now.
    pub fn setup_plan(&self) -> Plan {
        match &self.setup {
            Some(p) if p.done.is_none() => p.plan,
            _ => Plan::needed(&self.snap.driver, &self.snap.hider),
        }
    }

    /// Install what's missing. Headless (no app handle) shows the run without starting one.
    pub fn start_setup(&mut self) {
        let plan = self.setup_plan();
        if plan.is_empty() || self.setup_job.is_some() {
            return;
        }
        self.setup = Some(Progress::new(plan));
        if let Some(app) = self.app.clone() {
            self.setup_job = Some(Job::start(plan, move || app.wake()));
        }
    }

    /// Copy the run's progress in; true when it changed.
    fn poll_setup(&mut self) -> bool {
        let Some(p) = self.setup_job.as_ref().map(Job::progress) else { return false };
        if self.setup.as_ref() == Some(&p) {
            return false;
        }
        if p.done.is_some() {
            self.setup_job = None;
            if matches!(p.done, Some(Outcome::Ok { .. })) {
                self.send(Command::Rescan);
            }
        }
        self.setup = Some(p);
        true
    }

    pub fn use_profile(&mut self, pad: PadId, name: &str) {
        self.profile_open = false;
        // Show the choice now; the next snapshot confirms it.
        if let Some(view) = self.snap.pads.iter_mut().find(|p| p.info.id == pad) {
            view.profile = name.to_owned();
        }
        self.send(Command::UseProfile { pad, name: name.to_owned() });
    }
}

/// The accent for a pad: its lightbar when a game set one, else the default blue.
pub fn accent_of(pad: Option<&PadView>) -> Accent {
    pad.and_then(|p| p.game_output.lightbar).map(Accent::from_rgb).unwrap_or(Accent::BLUE)
}

fn poll(s: &mut State, _: f64, _: &mut Tx) -> bool {
    let setup = s.poll_setup();
    match s.service.as_ref().and_then(Service::take) {
        Some(snap) => {
            s.apply(snap);
            true
        }
        None => setup,
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = s.dark.unwrap_or_else(|| cx.system_dark());
    let t = Theme::new(dark, accent_of(s.pad())).scale(cx.env().scale);
    let mut layer = Vec::new();
    let main = match s.pad() {
        Some(pad) => pad_view::view(s, pad, &t, &mut layer),
        None => pad_view::empty(s, &t),
    };
    let window = row().key("window").w_full().h_full().fill(t.c.surface).child(sidebar::view(s, &t)).child(main);
    rune_kit::root(window, layer)
}

type Scene = (&'static str, fn(&mut State));

const SCENES: &[Scene] = &[
    ("dualsense", |s| scene(s, fixtures::dualsense(), true)),
    ("dualsense-light", |s| scene(s, fixtures::dualsense(), false)),
    ("multi", |s| {
        // The Switch Pro: its virtual pad is the pending one.
        scene(s, fixtures::multi(), true);
        s.select(2);
    }),
    ("multi-light", |s| {
        scene(s, fixtures::multi(), false);
        s.select(2);
    }),
    ("xbox", |s| {
        scene(s, fixtures::multi(), true);
        s.select(3);
    }),
    ("steam", |s| scene(s, fixtures::steam(), true)),
    ("steam-light", |s| scene(s, fixtures::steam(), false)),
    ("steam-2026", |s| scene(s, fixtures::steam_2026(), true)),
    ("steam-2026-light", |s| scene(s, fixtures::steam_2026(), false)),
    ("switch-pro", |s| scene(s, fixtures::switch_pro(), true)),
    ("switch-pro-light", |s| scene(s, fixtures::switch_pro(), false)),
    ("profile-open", |s| {
        scene(s, fixtures::dualsense(), true);
        s.profile_open = true;
    }),
    ("empty", |s| scene(s, fixtures::empty(), true)),
    ("empty-light", |s| scene(s, fixtures::empty(), false)),
    ("error", |s| scene(s, fixtures::error(), true)),
    ("setup-needed", |s| scene(s, fixtures::fresh(), true)),
    ("setup-needed-light", |s| scene(s, fixtures::fresh(), false)),
    ("setup-hide", |s| scene(s, fixtures::unhidden(), true)),
    ("setup-running", |s| setup_scene(s, "@@ driver ok Installed\n@@ hidhide start Installing HidHide\n")),
    ("setup-reboot", |s| setup_scene(s, "@@ driver reboot Installed; Windows loads it after a restart\n@@ hidhide ok Installed\n@@ hide reboot Finishes after a restart\n@@ done reboot\n")),
    ("setup-failed", |s| setup_scene(s, "@@ driver ok Installed\n@@ hidhide fail The download of HidHide_1.5.230_x64.exe doesn't match its pinned hash\n")),
    ("setup-done", |s| setup_scene(s, "@@ driver ok Installed\n@@ hidhide skip Already installed\n@@ hide ok 1 controller hidden\n@@ done ok\n")),
];

/// A fresh install part-way through a setup run whose log so far is `log`.
fn setup_scene(s: &mut State, log: &str) {
    scene(s, fixtures::fresh(), true);
    let mut p = Progress::parse(s.setup_plan(), log);
    p.log = Some(r"C:\ProgramData\omnipad\logs\setup.log".into());
    s.setup = Some(p);
}

fn scene(s: &mut State, snap: Snapshot, dark: bool) {
    s.apply(snap);
    fixtures::seed_history(s);
    s.dark = Some(dark);
}

pub fn spec() -> AppSpec<State> {
    AppSpec::<State> {
        scenes: SCENES,
        min_size: Some((860.0, 600.0)),
        poll: Some(poll),
        ..AppSpec::new("omnipad", (1180.0, 800.0), State::default, view)
    }
}

fn main() {
    // The elevated setup relaunches this executable; it never opens a window.
    if let Some(code) = omnipad_setup::child_main() {
        std::process::exit(code);
    }
    let app = App::new(spec());
    let handle = app.handle();
    app.on_ready(move |_| {
        // Runs once per native window creation; the service starts only once.
        let wake = handle.clone();
        handle.update(move |s, _| {
            if s.service.is_none() {
                s.app = Some(wake.clone());
                s.service = Some(Service::spawn(Config::default(), move || wake.wake()));
            }
        });
    })
    .run();
}
