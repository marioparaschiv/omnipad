//! The settings pages behind the sidebar. Each edits the selected pad's profile through
//! [`State::edit`], which the service saves and applies live.

mod buttons;
mod games;
mod lights;
mod motion;
mod profiles;
mod sticks;
mod triggers;

use omnipad_model::{PadState, Profile};
use omnipad_ui::Theme;
use omnipad_ui::ty::{BODY, txt};
use rune::El;

use crate::State;
use crate::kit::page as page_frame;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Overview,
    Sticks,
    Triggers,
    Buttons,
    Motion,
    Lights,
    Games,
    Profiles,
}

impl Page {
    /// The pages that edit the profile, in sidebar order.
    pub const PROFILE: [Page; 5] = [
        Page::Sticks,
        Page::Triggers,
        Page::Buttons,
        Page::Motion,
        Page::Lights,
    ];
    pub const APP: [Page; 2] = [Page::Games, Page::Profiles];

    pub fn title(self) -> &'static str {
        match self {
            Page::Overview => "Overview",
            Page::Sticks => "Sticks",
            Page::Triggers => "Triggers",
            Page::Buttons => "Buttons",
            Page::Motion => "Motion",
            Page::Lights => "Lights",
            Page::Games => "Games",
            Page::Profiles => "Profiles",
        }
    }

    pub fn key(self) -> String {
        format!("nav-{}", self.title().to_lowercase())
    }
}

pub fn view(page: Page, s: &State, t: &Theme, layer: &mut Vec<El>) -> El {
    match page {
        Page::Games => return games::view(s, t, layer),
        Page::Profiles => return profiles::view(s, t),
        _ => {}
    }
    let Some(p) = s.profile() else {
        return page_frame(
            t,
            page.title(),
            None,
            vec![txt("No profiles yet.", BODY, t.c.text_2)],
        );
    };
    let live = Live::of(s);
    match page {
        Page::Sticks => sticks::view(s, p, &live, t),
        Page::Triggers => triggers::view(s, p, &live, t),
        Page::Buttons => buttons::view(s, p, &live, t, layer),
        Page::Motion => motion::view(s, p, &live, t, layer),
        Page::Lights => lights::view(p, &live, t),
        Page::Overview | Page::Games | Page::Profiles => unreachable!("drawn elsewhere"),
    }
}

/// What the selected pad reports and what games get from it now; at rest with no pad.
pub struct Live {
    pub raw: PadState,
    pub mapped: PadState,
    pub kind: omnipad_model::PadKind,
    pub caps: omnipad_model::Caps,
}

impl Live {
    fn of(s: &State) -> Live {
        match s.pad() {
            Some(p) => Live {
                raw: p.raw,
                mapped: p.mapped,
                kind: p.info.kind,
                caps: p.info.caps,
            },
            None => Live {
                raw: PadState::default(),
                mapped: PadState::default(),
                kind: omnipad_model::PadKind::Generic,
                caps: omnipad_model::Caps::default(),
            },
        }
    }
}

/// The edited profile's stick or trigger settings for `side` (0 left, 1 right).
pub fn stick(p: &mut Profile, side: usize) -> &mut omnipad_model::StickSettings {
    if side == 0 {
        &mut p.left_stick
    } else {
        &mut p.right_stick
    }
}

pub fn trigger(p: &mut Profile, side: usize) -> &mut omnipad_model::TriggerSettings {
    if side == 0 {
        &mut p.left_trigger
    } else {
        &mut p.right_trigger
    }
}
