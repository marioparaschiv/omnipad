//! The setup card: what omnipad still needs (driver, HidHide, hiding the real pads), one button
//! that installs all of it behind a single UAC prompt, and the run's progress and outcome.
//!
//! Each step is a numbered marker that turns into a check, a pulse, a restart or a cross, its
//! name and purpose, and a short status pill. The card's own icon and title follow the run.

use omnipad_setup::{Outcome, Plan, Progress, Step, StepState};
use omnipad_ui::ty::{BODY_STRONG, CAPTION, HEADING, LABEL, txt};
use omnipad_ui::{
    Button, Icon, Meter, Status, StatusDot, Theme, icon, radius, region, rule, space,
};
use rune::{El, col, el, row};

use crate::State;

const MARK: f32 = 28.0;

/// The card, when there is something to set up or a run to report.
pub fn card(s: &State, t: &Theme) -> Option<El> {
    if s.setup_hidden {
        return None;
    }
    let plan = s.setup_plan();
    if s.setup.is_none() && plan.is_empty() {
        return None;
    }
    let progress = s.setup.clone().unwrap_or_else(|| Progress::new(plan));
    let running = s.setup.as_ref().is_some_and(|p| p.done.is_none());
    let (title, body, tone) = headline(&progress, running);
    let badge_icon = match tone {
        Status::Ok => Icon::Check,
        Status::Warn => Icon::Refresh,
        Status::Danger => Icon::Warning,
        _ => Icon::Gamepad,
    };
    let tint = if tone == Status::Idle {
        t.tone(Status::Accent)
    } else {
        t.tone(tone)
    };
    let head = row()
        .w_full()
        .gap(space::S3)
        .center_y()
        .child(
            el().size(40.0, 40.0)
                .radius(radius::LG)
                .fill(tint.subtle)
                .center()
                .child(icon(badge_icon, 20.0, tint.fg)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(space::S0)
                .child(
                    txt(title, HEADING, t.c.text)
                        .role("heading")
                        .key("setup-title"),
                )
                .child(
                    txt(
                        body,
                        CAPTION,
                        if tone == Status::Danger {
                            tint.fg
                        } else {
                            t.c.text_2
                        },
                    )
                    .key("setup-body")
                    .w_full()
                    .wrap(),
                ),
        );
    let planned = Step::ALL
        .iter()
        .filter(|&&s| *progress.step(s) != StepState::NotNeeded)
        .count();
    let finished = Step::ALL
        .iter()
        .filter(|&&s| {
            matches!(
                progress.step(s),
                StepState::Done(_) | StepState::Skipped(_) | StepState::Reboot(_)
            )
        })
        .count();
    let meter = running.then(|| {
        Meter::new(finished as f32 / planned.max(1) as f32)
            .readout(format!("{finished} of {planned}"))
            .build(t)
            .key("setup-meter")
    });
    let rows = Step::ALL.iter().enumerate().flat_map(|(i, &step)| {
        let r = step_row(t, i + 1, step, progress.step(step), progress.done.as_ref());
        if i == 0 { vec![r] } else { vec![rule(t), r] }
    });
    Some(
        region(t)
            .key("setup")
            .role("region")
            .label(title)
            .gap(space::S4)
            .child(head)
            .children(meter)
            .child(
                col()
                    .w_full()
                    .px(space::S4)
                    .radius(radius::MD)
                    .fill(t.c.surface)
                    .children(rows),
            )
            .child(actions(&progress, running, t)),
    )
}

fn headline(p: &Progress, running: bool) -> (&'static str, String, Status) {
    match &p.done {
        _ if running => (
            "Setting up omnipad",
            "Takes a minute or two. You can keep using omnipad.".into(),
            Status::Idle,
        ),
        Some(Outcome::Ok { reboot: true }) => (
            "Restart to finish setting up",
            "Windows loads the new pieces after a restart.".into(),
            Status::Warn,
        ),
        Some(Outcome::Ok { reboot: false }) => (
            "omnipad is ready",
            "Games now see omnipad's controllers, and only those.".into(),
            Status::Ok,
        ),
        Some(Outcome::Failed(why)) => ("Setup didn't finish", why.clone(), Status::Danger),
        Some(Outcome::Cancelled) => (
            title_for(p.plan),
            "Windows didn't get permission, so nothing changed.".into(),
            Status::Idle,
        ),
        None => (
            title_for(p.plan),
            "Games need these to see omnipad's controllers. One install covers all of it.".into(),
            Status::Idle,
        ),
    }
}

fn title_for(plan: Plan) -> &'static str {
    if plan.driver {
        "Set up omnipad"
    } else {
        "Finish setting up omnipad"
    }
}

/// How a step looks: its marker, its pill, and a live detail line.
struct Look {
    status: Status,
    pill: &'static str,
    detail: Option<String>,
}

fn look(step: Step, state: &StepState, failed: bool) -> Look {
    let hide = step == Step::Hide;
    let l = |status, pill| Look {
        status,
        pill,
        detail: None,
    };
    match state {
        StepState::NotNeeded => l(Status::Ok, if hide { "On" } else { "Installed" }),
        StepState::Waiting if failed => l(Status::Idle, "Not started"),
        StepState::Waiting => l(
            Status::Idle,
            if hide { "Will turn on" } else { "Will install" },
        ),
        StepState::Running(text) => Look {
            status: Status::Pending,
            pill: "Working",
            detail: Some(format!("{text}…")),
        },
        StepState::Done(text) if hide => Look {
            status: Status::Ok,
            pill: "On",
            detail: Some(text.clone()),
        },
        StepState::Done(_) | StepState::Skipped(_) => l(Status::Ok, "Installed"),
        StepState::Reboot(text) => Look {
            status: Status::Warn,
            pill: "After restart",
            detail: Some(text.clone()),
        },
        StepState::Failed(_) => l(Status::Danger, "Failed"),
    }
}

fn step_row(t: &Theme, n: usize, step: Step, state: &StepState, done: Option<&Outcome>) -> El {
    let (name, about, key) = match step {
        Step::Driver => (
            "Virtual controller driver",
            "Creates the controllers games see",
            "setup-driver",
        ),
        Step::HidHide => (
            "HidHide",
            "Hides your real controllers so games don't see double",
            "setup-hidhide",
        ),
        Step::Hide => (
            "Hide your controllers",
            "Lets omnipad through and turns hiding on",
            "setup-hide",
        ),
    };
    let lk = look(step, state, matches!(done, Some(Outcome::Failed(_))));
    let tone = t.tone(lk.status);
    let marker = el().size(MARK, MARK).radius(MARK / 2.0).center();
    let marker = match lk.status {
        Status::Ok => marker
            .fill(tone.subtle)
            .child(icon(Icon::Check, 14.0, tone.fg)),
        Status::Warn => marker
            .fill(tone.subtle)
            .child(icon(Icon::Refresh, 14.0, tone.fg)),
        Status::Danger => marker
            .fill(tone.subtle)
            .child(icon(Icon::Close, 14.0, tone.fg)),
        Status::Pending => marker
            .fill(tone.subtle)
            .child(StatusDot::new(Status::Pending).size(8.0).build(t)),
        _ => marker
            .fill(t.c.control)
            .child(txt(n.to_string(), LABEL, t.c.text_2)),
    };
    let pill_ink = if lk.status == Status::Idle {
        t.c.text_2
    } else {
        tone.fg
    };
    let pill = row()
        .h(22.0)
        .px(space::S2 + 2.0)
        .radius(11.0)
        .fill(tone.subtle)
        .center()
        .child(txt(lk.pill, LABEL, pill_ink));
    row()
        .key(key)
        .role("status")
        .label(format!("{name}: {}", lk.pill))
        .w_full()
        .py(space::S3)
        .gap(space::S3)
        .center_y()
        .child(marker.a11y_hidden())
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(txt(name, BODY_STRONG, t.c.text).a11y_hidden())
                .child(
                    txt(about, CAPTION, t.c.text_2)
                        .w_full()
                        .wrap()
                        .a11y_hidden(),
                )
                .children(
                    lk.detail
                        .map(|d| txt(d, CAPTION, tone.fg).w_full().wrap().a11y_hidden()),
                ),
        )
        .child(pill.a11y_hidden())
}

fn actions(p: &Progress, running: bool, t: &Theme) -> El {
    let bar = row()
        .key("setup-actions")
        .w_full()
        .gap(space::S2)
        .center_y();
    let note = |text: &str| txt(text.to_owned(), CAPTION, t.c.text_3).ml(space::S2);
    if running {
        return bar
            .child(
                Button::new("Installing…")
                    .primary()
                    .key("setup-install")
                    .disabled(true)
                    .build(t),
            )
            .child(note("Windows may show its own progress"));
    }
    match &p.done {
        Some(Outcome::Ok { reboot: true }) => bar
            .child(
                Button::new("Restart now")
                    .primary()
                    .icon(Icon::Refresh)
                    .key("setup-restart")
                    .on_press(|_: &mut State| drop(omnipad_setup::restart_windows()))
                    .build(t),
            )
            .child(
                Button::new("Later")
                    .ghost()
                    .key("setup-later")
                    .on_press(|s: &mut State| s.setup_hidden = true)
                    .build(t),
            ),
        Some(Outcome::Ok { reboot: false }) => bar.child(
            Button::new("Done")
                .icon(Icon::Check)
                .key("setup-done")
                .on_press(|s: &mut State| s.setup = None)
                .build(t),
        ),
        Some(Outcome::Failed(_)) => {
            let log = p.log.clone();
            bar.child(
                Button::new("Try again")
                    .primary()
                    .icon(Icon::Refresh)
                    .key("setup-retry")
                    .on_press(|s: &mut State| s.start_setup())
                    .build(t),
            )
            .children(log.map(|log| {
                Button::new("Open log")
                    .ghost()
                    .key("setup-log")
                    .on_press(move |_: &mut State| drop(omnipad_setup::open_log(&log)))
                    .build(t)
            }))
        }
        Some(Outcome::Cancelled) | None => {
            let label = if p.plan.driver || p.plan.hidhide {
                "Install"
            } else {
                "Turn on"
            };
            bar.child(
                Button::new(label)
                    .primary()
                    .key("setup-install")
                    .on_press(|s: &mut State| s.start_setup())
                    .build(t),
            )
            .child(note("Windows asks for permission once"))
        }
    }
}
