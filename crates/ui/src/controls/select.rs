//! A select: a tonal trigger and an anchored menu. Overlay placement, focus return, keyboard
//! and dismissal come from rune-kit's headless `Select`; the look is ours.

use rune::{El, Tx, TxHandler, el, row};
use rune_kit::headless::{self, SelectOption};

use crate::icons::{Icon, icon};
use crate::interaction::{Interaction, fill_states, finish};
use crate::tokens::{Theme, elevate_overlay, radius, size, space};
use crate::typography::{BODY, BODY_STRONG, CAPTION, txt};

type Choose = Box<dyn FnOnce(headless::Select) -> headless::Select>;

pub struct Select {
    key: String,
    options: Vec<(String, String, Option<String>)>,
    current: Option<String>,
    open: bool,
    width: f32,
    placeholder: String,
    label: Option<String>,
    state: Interaction,
    toggle: Option<TxHandler>,
    close: Option<TxHandler>,
    choose: Option<Choose>,
}

impl Select {
    /// `options` are `(id, label)` pairs.
    pub fn new<I: Into<String>, L: Into<String>>(
        key: impl Into<String>,
        options: impl IntoIterator<Item = (I, L)>,
    ) -> Select {
        Select {
            key: key.into(),
            options: options
                .into_iter()
                .map(|(i, l)| (i.into(), l.into(), None))
                .collect(),
            current: None,
            open: false,
            width: 220.0,
            placeholder: "Choose…".into(),
            label: None,
            state: Interaction::Rest,
            toggle: None,
            close: None,
            choose: None,
        }
    }

    /// A second line under option `id` in the menu.
    pub fn detail(mut self, id: &str, detail: impl Into<String>) -> Self {
        if let Some(o) = self.options.iter_mut().find(|o| o.0 == id) {
            o.2 = Some(detail.into());
        }
        self
    }

    pub fn current(mut self, id: Option<&str>) -> Self {
        self.current = id.map(str::to_owned);
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }

    pub fn placeholder(mut self, p: impl Into<String>) -> Self {
        self.placeholder = p.into();
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn state(mut self, state: Interaction) -> Self {
        self.state = state;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        if disabled {
            self.state = Interaction::Disabled;
        }
        self
    }

    /// The trigger was pressed: flip your open flag.
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.toggle = Some(TxHandler::new(move |s: &mut S, _: &mut Tx| f(s)));
        self
    }

    /// Escape or a press outside: clear your open flag.
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.close = Some(TxHandler::new(move |s: &mut S, _: &mut Tx| f(s)));
        self
    }

    /// An option was chosen (close your open flag here too).
    pub fn on_choose<S: 'static>(mut self, f: impl Fn(&mut S, &str) + Clone + 'static) -> Self {
        self.choose = Some(Box::new(move |h: headless::Select| {
            h.on_choose(move |s: &mut S, id: &str, _: &mut Tx| f(s, id))
        }));
        self
    }

    /// The trigger in place; while open, the menu goes into `layer` (mount it with
    /// `rune_kit::root(body, layer)`).
    pub fn build(self, t: &Theme, layer: &mut Vec<El>) -> El {
        let c = &t.c;
        let current_label = self
            .current
            .as_deref()
            .and_then(|id| self.options.iter().find(|o| o.0 == id))
            .map(|o| o.1.clone());
        let shown = current_label
            .clone()
            .unwrap_or_else(|| self.placeholder.clone());
        let ink = if current_label.is_some() {
            c.text
        } else {
            c.text_3
        };
        let open = self.open && !self.state.disabled();
        let trigger_state = if open {
            Interaction::Pressed
        } else {
            self.state
        };
        let trigger = row()
            .w(self.width)
            .h(size::MD)
            .pl(space::S3)
            .pr(space::S2)
            .gap(space::S2)
            .center_y()
            .radius(radius::MD - 1.0)
            .child(
                txt(shown, BODY_STRONG, ink)
                    .grow(1.0)
                    .truncate()
                    .a11y_hidden(),
            )
            .child(icon(Icon::ChevronDown, size::ICON, c.text_2));
        let trigger = fill_states(
            trigger,
            trigger_state,
            c.control,
            c.control_hover,
            c.control_press,
        );
        let trigger = finish(
            t,
            trigger,
            if open { Interaction::Rest } else { self.state },
            2.0,
        );

        let (row_text, row_detail, row_hover, accent) =
            (c.text, c.text_3, c.control, c.accent_text);
        let surface = elevate_overlay(
            t,
            el().w(self.width.max(180.0))
                .padding(space::S1)
                .radius(radius::LG - 1.0)
                .fill(c.overlay)
                .border(t.hair, c.hairline),
        );
        let mut h = headless::Select::new(self.key.clone())
            .options(self.options.iter().map(|(id, l, d)| {
                let o = SelectOption::new(id.clone(), l.clone());
                match d {
                    Some(d) => o.detail(d.clone()),
                    None => o,
                }
            }))
            .current(self.current.as_deref())
            .label(
                self.label
                    .clone()
                    .unwrap_or_else(|| self.placeholder.clone()),
            )
            .open(open)
            .disabled(self.state.disabled())
            .gap(space::S1)
            .trigger(trigger)
            .surface(surface)
            .rows_container(rune::col().w_full().gap(1.0))
            .render_option(move |o| {
                let mut r = row()
                    .w_full()
                    .min_h(30.0)
                    .py(space::S1 + 1.0)
                    .pl(space::S2 + 2.0)
                    .pr(space::S2)
                    .gap(space::S2)
                    .center_y()
                    .radius(radius::SM)
                    .hover(row_hover);
                if o.highlighted {
                    r = r.fill(row_hover);
                }
                let mut text_col = rune::col()
                    .grow(1.0)
                    .child(txt(o.label, BODY, row_text).a11y_hidden());
                if let Some(d) = o.detail {
                    text_col = text_col.child(txt(d, CAPTION, row_detail).a11y_hidden());
                }
                r.child(text_col).child(if o.selected {
                    icon(Icon::Check, size::ICON, accent)
                } else {
                    el().size(size::ICON, size::ICON)
                })
            });
        if let Some(f) = self.toggle {
            h = h.on_toggle_handler(f);
        }
        if let Some(f) = self.close {
            h = h.on_close_handler(f);
        }
        if let Some(f) = self.choose {
            h = f(h);
        }
        h.build(layer)
    }
}
