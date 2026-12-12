//! The left column: the app name, one row per connected controller, and the system status
//! (driver, HidHide, input errors, the service rate) at the foot.

use omnipad_model::{DriverStatus, HiderStatus, PadView};
use omnipad_ui::ty::{BODY_STRONG, CAPTION, HEADING, LABEL, NUM_SM, txt};
use omnipad_ui::{PadSilhouette, SidebarItem, Status, StatusDot, Theme, space};
use rune::{El, col, row, spacer};

use crate::labels::{self, display_name};
use crate::pages::Page;
use crate::{State, accent_of};

pub const WIDTH: f32 = 252.0;

pub fn view(s: &State, t: &Theme) -> El {
    let c = &t.c;
    let brand = row()
        .h(56.0)
        .px(space::S5)
        .center_y()
        .window_drag()
        .child(txt("omnipad", HEADING, c.text));
    let count = s.snap.pads.len();
    let heading = row()
        .px(space::S5)
        .pt(space::S2)
        .pb(space::S2)
        .justify_between()
        .center_y()
        .child(txt("Controllers", LABEL, c.text_3))
        .children((count > 0).then(|| txt(count.to_string(), NUM_SM, c.text_3)));
    let rows = s
        .snap
        .pads
        .iter()
        .map(|pad| pad_row(t, pad, Some(pad.info.id) == s.selected));
    let list = col()
        .key("pads")
        .role("list")
        .label("Controllers")
        .px(space::S2)
        .gap(space::S1)
        .children(rows);
    let empty = (count == 0).then(|| {
        col()
            .px(space::S5)
            .pt(space::S1)
            .gap(space::S1)
            .child(txt("No controllers", BODY_STRONG, c.text_2))
            .child(
                txt("Connect one over USB or Bluetooth.", CAPTION, c.text_3)
                    .w_full()
                    .wrap(),
            )
    });
    col()
        .key("sidebar")
        .w(WIDTH)
        .h_full()
        .fill(t.c.canvas)
        .child(brand)
        .child(heading)
        .child(list)
        .children(empty)
        .child(nav(s, t))
        .child(spacer())
        .child(system(s, t))
}

/// The pages: Overview, the profile's pages under its name, then the app's.
fn nav(s: &State, t: &Theme) -> El {
    let item = |page: Page| {
        SidebarItem::new(page.key(), page.title())
            .selected(s.page == page)
            .on_press(move |s: &mut State| {
                s.page = page;
                s.open = None;
            })
            .build(t)
            // A page row has one line, so it's shorter than a controller row.
            .h(36.0)
    };
    let run = |name: String| {
        txt(name, LABEL, t.c.text_3)
            .px(space::S3)
            .pt(space::S4)
            .pb(space::S1)
            .truncate()
    };
    let profile = s
        .profile()
        .map_or("Profile".to_owned(), |p| format!("Profile · {}", p.name));
    col()
        .key("nav")
        .role("navigation")
        .label("Pages")
        .w_full()
        .px(space::S2)
        .pt(space::S4)
        .gap(2.0)
        .child(item(Page::Overview))
        .child(run(profile))
        .children(Page::PROFILE.map(item))
        .child(run("App".to_owned()))
        .children(Page::APP.map(item))
}

fn pad_row(t: &Theme, pad: &PadView, selected: bool) -> El {
    let id = pad.info.id;
    let mut meta = vec![labels::connection(pad.info.connection).to_owned()];
    meta.extend(labels::battery(pad.raw.battery));
    let (status, _) = labels::virtual_status(pad.virtual_pad.as_ref());
    // Each pad's silhouette lights in its own lightbar colour, not the selected pad's.
    let mut mark = PadSilhouette::kind(pad.info.kind)
        .width(30.0)
        .color(if selected { t.c.text } else { t.c.text_2 });
    if pad.game_output.lightbar.is_some() {
        mark = mark.lightbar(t.with_accent(accent_of(Some(pad))).c.accent);
    }
    SidebarItem::new(format!("pad-{id}"), display_name(pad))
        .meta(meta.join(" · "))
        .leading(mark.build(t))
        .status(status)
        .selected(selected)
        .on_press(move |s: &mut State| s.select(id))
        .build(t)
}

/// One status line: a dot and a wrapping phrase, read out as a single status.
fn line(t: &Theme, key: &'static str, status: Status, text: String) -> El {
    row()
        .key(key)
        .role("status")
        .label(text.clone())
        .w_full()
        .gap(space::S1)
        .items_start()
        .child(StatusDot::new(status).size(6.0).build(t))
        .child(
            txt(text, CAPTION, t.c.text_2)
                .grow(1.0)
                .min_w(0.0)
                .wrap()
                .a11y_hidden(),
        )
}

fn system(s: &State, t: &Theme) -> El {
    let snap = &s.snap;
    let (ds, driver) = match &snap.driver {
        DriverStatus::Unknown => (Status::Idle, "Driver: checking…".to_owned()),
        DriverStatus::NotInstalled => (Status::Warn, "Driver not installed".to_owned()),
        DriverStatus::Ready { max_slots, .. } => {
            (Status::Ok, format!("Driver ready · {max_slots} slots"))
        }
        DriverStatus::Error(msg) => (Status::Danger, format!("Driver error: {msg}")),
    };
    let (hs, hider) = match &snap.hider {
        HiderStatus::Unknown => (Status::Idle, "HidHide: checking…".to_owned()),
        HiderStatus::NotInstalled => (Status::Idle, "HidHide not installed".to_owned()),
        HiderStatus::Active => (Status::Ok, "HidHide hiding pads".to_owned()),
        HiderStatus::Inactive => (Status::Warn, "HidHide off".to_owned()),
        HiderStatus::Error(msg) => (Status::Danger, format!("HidHide error: {msg}")),
    };
    let rate = if snap.rate_hz > 0 {
        format!("{} Hz", snap.rate_hz)
    } else {
        "Idle".to_owned()
    };
    col()
        .key("system")
        .w_full()
        .px(space::S5)
        .py(space::S4)
        .gap(space::S2)
        .child(line(t, "driver-status", ds, driver))
        .child(line(t, "hider-status", hs, hider))
        .children(
            snap.input_error
                .clone()
                .map(|e| line(t, "input-error", Status::Danger, format!("Input: {e}"))),
        )
        .child(
            txt(rate, NUM_SM, t.c.text_3)
                .key("rate")
                .pl(15.0 + space::S1),
        )
}
