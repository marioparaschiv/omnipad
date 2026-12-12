//! Games: which game switches to which profile. Each rule is an executable name; when that game
//! has focus, its profile takes over.

use omnipad_ui::ty::{BODY, BODY_STRONG, txt};
use omnipad_ui::{Button, Icon, IconButton, Select, Theme, radius, size, space};
use rune::{El, TextEdit, TextStyle, row, text_input};

use crate::State;
use crate::kit::{CONTROL_W, field, group, page};

pub fn view(s: &State, t: &Theme, layer: &mut Vec<El>) -> El {
    let rules: Vec<(String, String)> = s
        .snap
        .profiles
        .iter()
        .flat_map(|p| p.games.iter().map(|g| (g.clone(), p.name.clone())))
        .collect();
    let mut rows: Vec<El> = rules
        .iter()
        .enumerate()
        .map(|(i, (game, profile))| {
            let (g, pr) = (game.clone(), profile.clone());
            let remove = IconButton::new(Icon::Close, format!("Remove {game}"))
                .small()
                .on_press(move |s: &mut State| remove_game(s, &pr, &g))
                .build(t);
            let line = row()
                .w_full()
                .min_h(size::ROW)
                .gap(space::S3)
                .center_y()
                .child(
                    txt(game, BODY_STRONG, t.c.text)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(txt(profile, BODY, t.c.text_2))
                .child(remove);
            if i > 0 {
                rune::col().w_full().child(omnipad_ui::rule(t)).child(line)
            } else {
                line
            }
        })
        .collect();
    if rows.is_empty() {
        rows.push(row().w_full().min_h(size::ROW).center_y().child(txt(
            "No games yet",
            BODY,
            t.c.text_2,
        )));
    }

    // Add: the executable name, the profile it switches to, Add.
    let target = s.profile().map(|p| p.name.clone()).unwrap_or_default();
    let options: Vec<(String, String)> = s
        .snap
        .profiles
        .iter()
        .map(|p| (p.name.clone(), p.name.clone()))
        .collect();
    let chosen = s
        .add_target
        .clone()
        .filter(|n| s.snap.profiles.iter().any(|p| &p.name == n))
        .unwrap_or(target);
    let picker = Select::new("game-profile", options)
        .label("Profile")
        .width(CONTROL_W)
        .current(Some(chosen.as_str()))
        .open(s.is_open("game-profile"))
        .on_toggle(|s: &mut State| s.toggle("game-profile"))
        .on_close(|s: &mut State| s.open = None)
        .on_choose(|s: &mut State, id: &str| {
            s.open = None;
            s.add_target = Some(id.to_owned());
        })
        .build(t, layer);
    let input = text_input(&s.game_draft, TextStyle::new(14.0, 400.0))
        .key("game-name")
        .single_line()
        .placeholder("game.exe", t.c.text_3)
        .w(CONTROL_W)
        .py(space::S2)
        .px(space::S3)
        .radius(radius::MD)
        .fill(t.c.well)
        .on_edit(|s: &mut State| &mut s.game_draft)
        .on_submit(move |s: &mut State, _| add_game(s));
    let add = Button::new("Add game")
        .icon(Icon::Plus)
        .key("add-game")
        .on_press(|s: &mut State| add_game(s))
        .build(t);
    let adder = vec![
        field(
            t,
            "Game",
            Some("Its .exe name, as in Task Manager"),
            input,
            false,
        ),
        field(t, "Switches to", None, picker, true),
        row().w_full().justify_end().pt(space::S2).child(add),
    ];
    page(
        t,
        "Games",
        None,
        vec![
            group(t, "Rules", Some(format!("{}", rules.len())), rows),
            group(t, "Add a game", None, adder),
        ],
    )
}

fn add_game(s: &mut State) {
    let name = s.game_draft.text.trim().to_owned();
    if name.is_empty() {
        return;
    }
    let target = s
        .add_target
        .clone()
        .or_else(|| s.profile().map(|p| p.name.clone()));
    let Some(target) = target else { return };
    s.game_draft = TextEdit::default();
    save_where(s, &target, |p| {
        if !p.games.iter().any(|g| g.eq_ignore_ascii_case(&name)) {
            p.games.push(name.clone());
        }
    });
}

fn remove_game(s: &mut State, profile: &str, game: &str) {
    save_where(s, profile, |p| p.games.retain(|g| g != game));
}

/// Edit profile `name` (not necessarily the one in use) and save it.
fn save_where(s: &mut State, name: &str, f: impl FnOnce(&mut omnipad_model::Profile)) {
    let Some(p) = s.snap.profiles.iter_mut().find(|p| p.name == name) else {
        return;
    };
    f(p);
    let p = p.clone();
    s.send(omnipad_model::Command::SaveProfile(p));
}
