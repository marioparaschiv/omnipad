//! Interactive primitives driven through a headless Rune runtime: a tap flips a switch, a drag
//! moves a slider, a tap on a segment selects it.

use omnipad_ui::{Accent, SegmentedControl, Slider, Switch, Theme, space};
use rune::{Cx, El, Env, Runtime, col};

#[derive(Default)]
struct State {
    on: bool,
    value: f32,
    segment: usize,
    last_done: Option<bool>,
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = Theme::new(true, Accent::BLUE).scale(cx.env().scale);
    col()
        .padding(space::S6)
        .gap(space::S6)
        .child(
            Switch::new(s.on)
                .key("switch")
                .label("Haptics")
                .on_toggle(|s: &mut State| s.on = !s.on)
                .build(&t),
        )
        .child(
            Slider::new("slider", s.value)
                .width(200.0)
                .label("Sensitivity")
                .on_change(|s: &mut State, v, done| {
                    s.value = v;
                    s.last_done = Some(done);
                })
                .build(&t),
        )
        .child(
            SegmentedControl::new("seg", ["Off", "Aim", "Always"])
                .selected(s.segment)
                .on_select(|s: &mut State, i| s.segment = i)
                .build(&t),
        )
}

fn runtime(state: State) -> Runtime<State> {
    let mut rt = Runtime::new(
        state,
        view,
        (400.0, 300.0),
        Env {
            system_dark: true,
            scale: 2.0,
        },
    );
    rt.frame(0.0);
    rt
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
}

#[test]
fn tapping_the_switch_flips_it_and_back() {
    let mut rt = runtime(State::default());
    let (x, y) = rt.find("switch").expect("switch is mounted");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(rt.state.on, "first tap turns it on");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(!rt.state.on, "second tap turns it off");
}

#[test]
fn dragging_the_slider_knob_moves_the_value_and_commits_on_release() {
    let mut rt = runtime(State {
        value: 0.2,
        ..State::default()
    });
    let ([x0, y0, w, h], _) = rt.presented("slider-knob").expect("knob is drawn");
    let (x, y) = (x0 + w / 2.0, y0 + h / 2.0);
    rt.pointer_down(x, y);
    for i in 1..=10 {
        rt.pointer_move(x + 12.0 * i as f32, y);
        rt.frame(1.0 / 60.0);
    }
    assert!(
        rt.state.value > 0.6,
        "dragging 120 points right moves it well up: {}",
        rt.state.value
    );
    assert_eq!(
        rt.state.last_done,
        Some(false),
        "mid-drag changes are not final"
    );
    rt.pointer_up(x + 120.0, y);
    settle(&mut rt);
    assert_eq!(rt.state.last_done, Some(true), "release commits");
    let ([x1, ..], _) = rt.presented("slider-knob").expect("knob is drawn");
    assert!(x1 > x0 + 60.0, "the knob follows: {x0} → {x1}");
}

#[test]
fn tapping_a_segment_selects_it_and_the_thumb_slides_over() {
    let mut rt = runtime(State::default());
    let ([thumb0, ..], _) = rt.presented("seg-thumb").expect("thumb is drawn");
    let (x, y) = rt.find("seg-2").expect("third segment is mounted");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert_eq!(rt.state.segment, 2);
    let ([thumb1, ..], _) = rt.presented("seg-thumb").expect("thumb is drawn");
    assert!(
        thumb1 > thumb0 + 50.0,
        "the thumb moves to the third segment: {thumb0} → {thumb1}"
    );
}
