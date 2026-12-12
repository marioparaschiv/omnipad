//! Profiles: every saved profile, which one the selected pad uses, and new / copy / delete.

use omnipad_model::{Command, Profile};
use omnipad_ui::ty::{BODY_STRONG, CAPTION, txt};
use omnipad_ui::{Button, Icon, Theme, radius, size, space};
use rune::{El, TextEdit, TextStyle, col, row, text_input};

use crate::State;
use crate::kit::{CONTROL_W, field, group, page};

pub fn view(s: &State, t: &Theme) -> El {
    let in_use = s.pad().map(|p| p.profile.clone());
    let pad = s.pad().map(|p| p.info.id);
    let only_one = s.snap.profiles.len() <= 1;
    let rows: Vec<El> = s
        .snap
        .profiles
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let using = in_use.as_deref() == Some(p.name.as_str());
            let name = p.name.clone();
            let mut meta = Vec::new();
            if using {
                meta.push("In use".to_owned());
            }
            if !p.games.is_empty() {
                meta.push(format!(
                    "{} game{}",
                    p.games.len(),
                    if p.games.len() == 1 { "" } else { "s" }
                ));
            }
            let mut actions = row().gap(space::S2).center_y();
            if let (false, Some(pad)) = (using, pad) {
                let n = name.clone();
                actions = actions.child(
                    Button::new("Use")
                        .small()
                        .on_press(move |s: &mut State| s.use_profile(pad, &n))
                        .build(t),
                );
            }
            let n = name.clone();
            actions = actions.child(
                Button::new("Copy")
                    .small()
                    .secondary()
                    .on_press(move |s: &mut State| copy(s, &n))
                    .build(t),
            );
            let n = name.clone();
            actions = actions.child(
                Button::new("Delete")
                    .small()
                    .danger()
                    .disabled(only_one)
                    .on_press(move |s: &mut State| s.send(Command::DeleteProfile(n.clone())))
                    .build(t),
            );
            let line = row()
                .key(format!("profile-{i}"))
                .w_full()
                .min_h(size::ROW)
                .gap(space::S3)
                .center_y()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(txt(&p.name, BODY_STRONG, t.c.text))
                        .children(
                            (!meta.is_empty()).then(|| txt(meta.join(" · "), CAPTION, t.c.text_2)),
                        ),
                )
                .child(actions);
            if i > 0 {
                col().w_full().child(omnipad_ui::rule(t)).child(line)
            } else {
                line
            }
        })
        .collect();

    let input = text_input(&s.profile_draft, TextStyle::new(14.0, 400.0))
        .key("profile-name")
        .single_line()
        .placeholder("Name", t.c.text_3)
        .w(CONTROL_W)
        .py(space::S2)
        .px(space::S3)
        .radius(radius::MD)
        .fill(t.c.well)
        .on_edit(|s: &mut State| &mut s.profile_draft)
        .on_submit(|s: &mut State, _| create(s));
    let create_btn = Button::new("Create")
        .icon(Icon::Plus)
        .key("create-profile")
        .on_press(|s: &mut State| create(s))
        .build(t);
    let new = vec![
        field(t, "Name", None, input, false),
        row().w_full().justify_end().pt(space::S2).child(create_btn),
    ];
    page(
        t,
        "Profiles",
        None,
        vec![
            group(t, "Saved", Some(s.snap.profiles.len().to_string()), rows),
            group(t, "New profile", None, new),
        ],
    )
}

/// A name not taken yet: `base`, then `base 2`, `base 3`, ...
fn free_name(s: &State, base: &str) -> String {
    let taken = |n: &str| {
        s.snap
            .profiles
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(n))
    };
    if !taken(base) {
        return base.to_owned();
    }
    (2..)
        .map(|i| format!("{base} {i}"))
        .find(|n| !taken(n))
        .unwrap_or_default()
}

fn add(s: &mut State, p: Profile) {
    s.snap.profiles.push(p.clone());
    s.send(Command::SaveProfile(p));
}

fn create(s: &mut State) {
    let base = s.profile_draft.text.trim().to_owned();
    if base.is_empty() {
        return;
    }
    let name = free_name(s, &base);
    s.profile_draft = TextEdit::default();
    add(
        s,
        Profile {
            name,
            games: Vec::new(),
            ..Profile::default()
        },
    );
}

fn copy(s: &mut State, from: &str) {
    let Some(p) = s.snap.profiles.iter().find(|p| p.name == from).cloned() else {
        return;
    };
    let name = free_name(s, &format!("{from} copy"));
    add(
        s,
        Profile {
            name,
            games: Vec::new(),
            ..p
        },
    );
}
