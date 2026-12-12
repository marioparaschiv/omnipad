//! The omnipad-ui review sheet: tokens, controls, glyphs, instruments and the live accent, each
//! in dark and light.
//!
//! `cargo run -p omnipad-ui --example gallery` opens it; headless:
//! `cargo run -p omnipad-ui --example gallery -- --snap out.png --scene controls --scale 2`.

#[path = "gallery/accent.rs"]
mod accent;
#[path = "gallery/controls.rs"]
mod controls;
#[path = "gallery/glyphs.rs"]
mod glyphs;
#[path = "gallery/instruments.rs"]
mod instruments;
#[path = "gallery/state.rs"]
mod state;
#[path = "gallery/tokens.rs"]
mod tokens;

use omnipad_ui::ty::{CAPTION, TITLE, txt};
use omnipad_ui::{SectionHeader, SegmentedControl, Switch, Theme, space};
use rune::{AppSpec, Cx, El, col, el, row};

pub use state::{Scene, State};

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = Theme::new(s.dark, s.accent).scale(cx.env().scale);
    let mut layer = Vec::new();
    let body = match s.scene {
        Scene::Tokens => tokens::view(s, &t),
        Scene::Controls => controls::view(s, &t, &mut layer),
        Scene::Glyphs => glyphs::view(s, &t),
        Scene::Instruments => instruments::view(s, &t),
        Scene::Accent => accent::view(s, &t),
    };
    let page = col()
        .w_full()
        .h_full()
        .fill(t.c.surface)
        .child(header(s, &t))
        .child(body.w_full().grow(1.0).px(space::S8).pt(space::S6));
    rune_kit::root(page, layer)
}

fn header(s: &State, t: &Theme) -> El {
    let title = col()
        .gap(2.0)
        .child(txt("omnipad kit", TITLE, t.c.text))
        .child(txt(
            format!("{} · {}", s.scene.title(), s.scene.blurb()),
            CAPTION,
            t.c.text_2,
        ));
    let scenes = SegmentedControl::new("scene", Scene::ALL.iter().map(|sc| sc.title()))
        .selected(Scene::ALL.iter().position(|sc| *sc == s.scene).unwrap_or(0))
        .on_select(|s: &mut State, i| s.scene = Scene::ALL[i])
        .build(t);
    let theme = row()
        .gap(space::S2)
        .center_y()
        .child(txt("Dark", CAPTION, t.c.text_2))
        .child(
            Switch::new(s.dark)
                .key("dark")
                .label("Dark appearance")
                .on_toggle(|s: &mut State| s.dark = !s.dark)
                .build(t),
        );
    row()
        .w_full()
        .h(76.0)
        .px(space::S8)
        .center_y()
        .justify_between()
        .fill(t.c.canvas)
        .child(title)
        .child(row().gap(space::S6).center_y().child(scenes).child(theme))
        .child(
            el().absolute(0.0, 76.0 - t.hair)
                .w_full()
                .h(t.hair)
                .fill(t.c.hairline),
        )
}

/// A titled block on the surface: a header and its content, separated by space, not a box.
pub fn section(t: &Theme, title: &str, meta: &str, body: El) -> El {
    let h = SectionHeader::new(title);
    let h = if meta.is_empty() { h } else { h.meta(meta) };
    col().gap(space::S3).child(h.build(t)).child(body)
}

type SceneFn = fn(&mut State);

const SCENES: &[(&str, SceneFn)] = &[
    ("tokens", |s| s.show(Scene::Tokens, true)),
    ("tokens-light", |s| s.show(Scene::Tokens, false)),
    ("controls", |s| s.show(Scene::Controls, true)),
    ("controls-light", |s| s.show(Scene::Controls, false)),
    ("glyphs", |s| s.show(Scene::Glyphs, true)),
    ("glyphs-light", |s| s.show(Scene::Glyphs, false)),
    ("instruments", |s| s.show(Scene::Instruments, true)),
    ("instruments-light", |s| s.show(Scene::Instruments, false)),
    ("accent", |s| s.show(Scene::Accent, true)),
    ("accent-light", |s| s.show(Scene::Accent, false)),
];

pub const SIZE: (f32, f32) = (1280.0, 960.0);

fn main() {
    rune::run(AppSpec::<State> {
        scenes: SCENES,
        ..AppSpec::new("omnipad kit", SIZE, State::new, view)
    });
}
