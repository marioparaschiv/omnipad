//! The two regions under the live view: what games see (virtual pad and profile) and what games
//! send back (lights, rumble, trigger programs).

use omnipad_model::{PadView, TriggerEffect, VirtualKind, VirtualStatus};
use omnipad_ui::ty::{CAPTION, HEADING, txt};
use omnipad_ui::{
    Field, HexBytes, LightbarSwatch, Meter, PadSilhouette, PlayerLeds, SectionHeader, Select,
    StatusDot, Theme, TriggerGauge, region, space,
};
use rune::{El, col, row};

use crate::State;
use crate::labels::{self, display_name};

const CONTROL_W: f32 = 224.0;

pub fn games_see(s: &State, pad: &PadView, t: &Theme, layer: &mut Vec<El>) -> El {
    let c = &t.c;
    let id = pad.info.id;
    let (status, phrase) = labels::virtual_status(pad.virtual_pad.as_ref());
    let (mark, kind, detail) = match &pad.virtual_pad {
        Some(v) => (
            PadSilhouette::new(labels::virtual_family(v.kind)),
            v.kind.label().to_owned(),
            match &v.status {
                VirtualStatus::Active => "Virtual controller, created by omnipad".to_owned(),
                VirtualStatus::Pending(why) | VirtualStatus::Error(why) => why.clone(),
            },
        ),
        None => (
            PadSilhouette::kind(pad.info.kind),
            display_name(pad),
            "No virtual controller: games read this one directly".to_owned(),
        ),
    };
    let headline = row()
        .key("virtual")
        .w_full()
        .gap(space::S3)
        .center_y()
        .child(mark.width(44.0).color(c.text_2).build(t))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(space::S0)
                .child(txt(kind, HEADING, c.text).key("virtual-kind"))
                .child(txt(detail, CAPTION, c.text_2).w_full().wrap()),
        );
    let options: Vec<(String, String)> = s
        .snap
        .profiles
        .iter()
        .map(|p| (p.name.clone(), p.name.clone()))
        .collect();
    // What the profile tells games this pad is.
    let mut kinds: Vec<(String, String)> = VirtualKind::ALL
        .iter()
        .map(|k| (format!("{k:?}"), k.label().to_owned()))
        .collect();
    kinds.push(("none".into(), "This controller, as is".into()));
    let current_kind = s.profile().map(|p| {
        p.virtual_kind
            .map_or("none".to_owned(), |k| format!("{k:?}"))
    });
    let appears = Select::new("appears-as", kinds)
        .label("Appears as")
        .width(CONTROL_W)
        .current(current_kind.as_deref())
        .open(s.is_open("appears-as"))
        .on_toggle(|s: &mut State| s.toggle("appears-as"))
        .on_close(|s: &mut State| s.open = None)
        .on_choose(|s: &mut State, id: &str| {
            s.open = None;
            let kind = VirtualKind::ALL
                .into_iter()
                .find(|k| format!("{k:?}") == id);
            s.edit(|p| p.virtual_kind = kind);
        })
        .build(t, layer);
    let profile = Select::new("profile", options)
        .label("Profile")
        .width(CONTROL_W)
        .current(Some(pad.profile.as_str()))
        .open(s.profile_open)
        .on_toggle(|s: &mut State| s.profile_open = !s.profile_open)
        .on_close(|s: &mut State| s.profile_open = false)
        .on_choose(move |s: &mut State, name: &str| s.use_profile(id, name))
        .build(t, layer);
    region(t)
        .key("games-see")
        .gap(space::S3)
        .child(
            SectionHeader::new("Games see")
                .trailing(StatusDot::new(status).label(phrase).build(t))
                .build(t),
        )
        .child(headline)
        .child(
            Field::new("Appears as")
                .control(appears)
                .control_width(CONTROL_W)
                .divider(true)
                .build(t),
        )
        .child(
            Field::new("Profile")
                .description("Mapping applied before games read it")
                .control(profile)
                .control_width(CONTROL_W)
                .divider(true)
                .build(t),
        )
}

pub fn game_output(pad: &PadView, t: &Theme) -> El {
    let out = &pad.game_output;
    let r = region(t).key("game-output").gap(space::S3).child(
        SectionHeader::new("Game output")
            .meta("what the game sends back")
            .build(t),
    );
    if out.is_empty() {
        return r.child(
            txt(
                "Nothing yet. Rumble, lights and trigger effects a game sends show up here.",
                CAPTION,
                t.c.text_2,
            )
            .key("output-empty")
            .w_full()
            .wrap(),
        );
    }
    let field = |label: &str, control: El, first: bool| {
        Field::new(label)
            .control(control)
            .control_width(CONTROL_W)
            .divider(!first)
            .build(t)
    };
    let mut rows: Vec<El> = Vec::new();
    if let Some(rgb) = out.lightbar {
        rows.push(field(
            "Lightbar",
            LightbarSwatch::new(Some(rgb)).build(t).key("lightbar"),
            rows.is_empty(),
        ));
    }
    if out.player_leds.is_some() || out.mic_led.is_some() {
        let mic = out.mic_led.map(|m| {
            let label = match m {
                0 => "Mic off",
                1 => "Mic on",
                _ => "Mic pulsing",
            };
            txt(label, CAPTION, t.c.text_3)
        });
        let leds = row()
            .key("player-leds")
            .gap(space::S3)
            .center_y()
            .child(PlayerLeds::new(out.player_leds.unwrap_or(0)).build(t))
            .children(mic);
        rows.push(field("Player LEDs", leds, rows.is_empty()));
    }
    let pct = |v: u16| v as f32 / u16::MAX as f32;
    let pair = |key: &'static str, a: (&str, u16), b: (&str, u16)| {
        let m = |(l, v): (&str, u16)| {
            Meter::new(pct(v))
                .label(l)
                .readout(omnipad_ui::ty::percent(pct(v)))
                .build(t)
        };
        col()
            .key(key)
            .w_full()
            .gap(space::S2)
            .child(m(a))
            .child(m(b))
    };
    if let Some(rm) = out.rumble {
        rows.push(field(
            "Rumble",
            pair("rumble", ("Low", rm.low), ("High", rm.high)),
            rows.is_empty(),
        ));
    }
    if let Some([l, rr]) = out.trigger_rumble {
        rows.push(field(
            "Impulse",
            pair("trigger-rumble", ("Left", l), ("Right", rr)),
            rows.is_empty(),
        ));
    }
    let (l2, r2) = labels::triggers(omnipad_ui::Family::from(pad.info.kind));
    let travel = [pad.mapped.left_trigger, pad.mapped.right_trigger];
    for (i, (key, name, effect)) in [
        ("left-effect", l2, out.left_trigger),
        ("right-effect", r2, out.right_trigger),
    ]
    .into_iter()
    .enumerate()
    {
        if let Some(e) = effect {
            rows.push(trigger_effect(t, key, name, e, travel[i], rows.is_empty()));
        }
    }
    r.children(rows)
}

/// A trigger program: its name, the zone it pushes back over against the trigger's travel now,
/// and the raw bytes.
fn trigger_effect(
    t: &Theme,
    key: &'static str,
    name: &str,
    e: TriggerEffect,
    travel: f32,
    first: bool,
) -> El {
    let mode = labels::trigger_mode(e.mode);
    let mut gauge = TriggerGauge::new(mode, travel)
        .horizontal()
        .length(CONTROL_W);
    if let Some((a, b, k)) = labels::trigger_zone(e) {
        gauge = gauge.resistance(a, b, k);
    }
    let value = col()
        .key(key)
        .w_full()
        .gap(space::S2)
        .child(gauge.build(t))
        .child(
            HexBytes::new(&e.params)
                .prefix(format!("0x{:02X}", e.mode))
                .group(5)
                .build(t),
        );
    Field::new(format!("{name} effect"))
        .control(value)
        .control_width(CONTROL_W)
        .divider(!first)
        .build(t)
}
