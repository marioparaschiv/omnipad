//! The main pane: the selected pad's header, live input and the two output regions, or the
//! empty state when no pad is connected.

use omnipad_model::{Command, DriverStatus, PadView};
use omnipad_ui::ty::{BODY, BODY_STRONG, CAPTION, DISPLAY, TITLE, txt};
use omnipad_ui::{
    Button, Family, Icon, IconButton, PadSilhouette, Status, StatusDot, Theme, icon, radius, size,
    space,
};
use rune::{El, ScrollSpec, col, row};

use crate::labels::{self, display_name};
use crate::{State, live, output, setup};

/// A tinted notice for things that stop omnipad from working.
fn banner(t: &Theme, key: &'static str, status: Status, title: &str, body: String) -> El {
    let tone = t.tone(status);
    row()
        .key(key)
        .role("alert")
        .label(format!("{title}. {body}"))
        .w_full()
        .padding(space::S3)
        .gap(space::S3)
        .items_start()
        .radius(radius::LG)
        .fill(tone.subtle)
        .child(icon(Icon::Warning, size::ICON, tone.fg))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(space::S0)
                .child(txt(title, BODY_STRONG, t.c.text).a11y_hidden())
                .child(txt(body, CAPTION, t.c.text_2).w_full().wrap().a11y_hidden()),
        )
}

fn banners(s: &State, t: &Theme) -> Vec<El> {
    let mut out = Vec::new();
    if let Some(e) = &s.snap.input_error {
        out.push(banner(
            t,
            "input-error-banner",
            Status::Danger,
            "Controllers can't be read",
            e.clone(),
        ));
    }
    // A missing driver or HidHide shows in the setup card instead.
    if let DriverStatus::Error(e) = &s.snap.driver {
        out.push(banner(
            t,
            "driver-banner",
            Status::Danger,
            "Virtual controller driver unavailable",
            e.clone(),
        ));
    }
    out.extend(setup::card(s, t));
    out
}

fn rescan(t: &Theme) -> El {
    IconButton::new(Icon::Refresh, "Scan again")
        .key("rescan")
        .on_press(|s: &mut State| s.send(Command::Rescan))
        .build(t)
}

pub fn empty(s: &State, t: &Theme) -> El {
    let c = &t.c;
    let (title, body) = if s.snap.input_error.is_some() {
        (
            "Controllers unavailable",
            "omnipad can't read controllers right now. It retries on its own; Scan again retries now.",
        )
    } else {
        (
            "Plug in a controller",
            "DualSense, DualShock 4, Xbox, Switch Pro and Steam controllers work over USB or Bluetooth.",
        )
    };
    let hero = col()
        .key("empty-state")
        .grow(1.0)
        .w_full()
        .center()
        .gap(space::S3)
        .child(
            PadSilhouette::new(Family::Generic)
                .width(112.0)
                .color(c.text_3)
                .build(t),
        )
        .child(txt(title, TITLE, c.text).mt(space::S3))
        .child(
            txt(body, BODY, c.text_2)
                .w(360.0)
                .wrap()
                .align(rune::Align::Center),
        )
        .child(
            Button::new("Scan again")
                .icon(Icon::Refresh)
                .key("scan-again")
                .on_press(|s: &mut State| s.send(Command::Rescan))
                .build(t)
                .mt(space::S3),
        );
    // Not a scroll pane: the hero centres in the pane's full height.
    col()
        .key("main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .padding(space::S8)
        .gap(space::S3)
        .children(banners(s, t))
        .child(hero)
}

pub fn view(s: &State, pad: &PadView, t: &Theme, layer: &mut Vec<El>) -> El {
    let cards = row()
        .w_full()
        .gap(space::S4)
        // Equal halves, equal heights.
        .items_stretch()
        .child(output::games_see(s, pad, t, layer).grow(1.0).w(0.0))
        .child(output::game_output(pad, t).grow(1.0).w(0.0));
    let content = col()
        .w_full()
        .px(space::S8)
        .pt(space::S6)
        .pb(space::S8)
        .gap(space::S4)
        .child(header(pad, t))
        .children(banners(s, t))
        .child(live::view(s, pad, t))
        .child(cards);
    col()
        .key("main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .scroll(ScrollSpec::default())
        .child(content)
}

fn header(pad: &PadView, t: &Theme) -> El {
    let c = &t.c;
    let mut meta = vec![labels::connection(pad.info.connection).to_owned()];
    meta.extend(labels::battery(pad.raw.battery));
    meta.push(format!("{:04X}:{:04X}", pad.info.vid, pad.info.pid));
    let mut mark = PadSilhouette::kind(pad.info.kind).width(64.0).color(c.text);
    if pad.game_output.lightbar.is_some() {
        mark = mark.lightbar(c.accent);
    }
    let id = pad.info.id;
    let identify = Button::new("Identify")
        .key("identify")
        .on_press(move |s: &mut State| s.send(Command::Identify(id)))
        .build(t);
    row()
        .key("pad-header")
        .w_full()
        .gap(space::S4)
        .center_y()
        .pb(space::S2)
        .child(mark.build(t))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(space::S0)
                .child(
                    txt(display_name(pad), DISPLAY, c.text)
                        .key("pad-title")
                        .truncate(),
                )
                .child(
                    row()
                        .gap(space::S1)
                        .center_y()
                        .child(StatusDot::new(Status::Ok).size(6.0).build(t))
                        .child(txt(meta.join(" · "), CAPTION, c.text_2)),
                ),
        )
        .child(
            row()
                .gap(space::S2)
                .center_y()
                .child(rescan(t))
                .child(identify),
        )
}
