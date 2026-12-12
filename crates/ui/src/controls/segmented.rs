//! A segmented control: a recessed track with a thumb that glides to the chosen segment.

use rune::{El, el, row};
use rune_kit::headless::{Segmented, SegmentedItem};

use crate::interaction::Interaction;
use crate::tokens::{Theme, motion, radius};
use crate::typography::{LABEL, txt};

pub struct SegmentedControl {
    key: String,
    labels: Vec<String>,
    selected: usize,
    segment_w: Option<f32>,
    small: bool,
    state: Interaction,
    on_select: Option<Box<dyn FnOnce(Segmented) -> Segmented>>,
}

const PAD: f32 = 2.0;

impl SegmentedControl {
    pub fn new<L: Into<String>>(
        key: impl Into<String>,
        labels: impl IntoIterator<Item = L>,
    ) -> SegmentedControl {
        SegmentedControl {
            key: key.into(),
            labels: labels.into_iter().map(Into::into).collect(),
            selected: 0,
            segment_w: None,
            small: false,
            state: Interaction::Rest,
            on_select: None,
        }
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    /// Fixed segment width; by default it fits the longest label.
    pub fn segment_width(mut self, w: f32) -> Self {
        self.segment_w = Some(w);
        self
    }

    pub fn small(mut self) -> Self {
        self.small = true;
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

    /// Called with the chosen index on click or arrow keys.
    pub fn on_select<S: 'static>(mut self, f: impl Fn(&mut S, usize) + 'static) -> Self {
        self.on_select = Some(Box::new(move |seg: Segmented| {
            seg.on_select(move |s: &mut S, i, _: &str| f(s, i))
        }));
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let c = &t.c;
        let h = if self.small { 24.0 } else { 30.0 };
        let longest = self
            .labels
            .iter()
            .map(|l| l.chars().count())
            .max()
            .unwrap_or(1) as f32;
        let seg_w = self.segment_w.unwrap_or((longest * 6.9 + 26.0).round());
        let n = self.labels.len().max(1);
        let w = seg_w * n as f32 + PAD * 2.0;
        let sel = self.selected.min(n - 1);
        let ih = h - PAD * 2.0;
        let thumb = el()
            .key(format!("{}-thumb", self.key))
            .size(seg_w, ih)
            .absolute(PAD + sel as f32 * seg_w, PAD)
            .radius(radius::SM)
            .fill(c.thumb)
            .shadow(
                t.elevation.contact.0,
                t.elevation.contact.1,
                t.elevation.contact.2,
            )
            .lead(motion::LEAD, motion::CONTROL)
            .a11y_hidden();
        let state = self.state;
        let hover = c.hover_wash;
        let (text_on, text_off, focus) = (c.text, c.text_2, c.focus);
        let key = self.key.clone();
        let mut seg = Segmented::new(self.key.clone())
            .selected(sel)
            .disabled(state.disabled())
            .container(row().key(format!("{key}-items")))
            .render_item(move |st| {
                let mut e = el()
                    .key(format!("{key}-{}", st.index))
                    .size(seg_w, ih)
                    .center()
                    .radius(radius::SM)
                    .child(
                        txt(
                            st.label,
                            LABEL,
                            if st.selected { text_on } else { text_off },
                        )
                        .a11y_hidden(),
                    );
                if !st.selected {
                    e = match state {
                        Interaction::Hover if st.index == (sel + 1) % n => e.fill(hover),
                        Interaction::Rest | Interaction::Focus => e.hover(hover),
                        _ => e,
                    };
                }
                e.focus_ring(2.0, 1.0, focus)
            });
        seg = seg.items(
            self.labels
                .iter()
                .enumerate()
                .map(|(i, l)| SegmentedItem::new(format!("{i}"), l.clone())),
        );
        if let Some(f) = self.on_select {
            seg = f(seg);
        }
        let mut track = el()
            .key(format!("{}-track", self.key))
            .size(w, h)
            .padding(PAD)
            .radius(radius::MD)
            .fill(c.well)
            .child(thumb)
            .child(seg.build());
        if state == Interaction::Focus {
            track = track.outline(2.0, 2.0, c.focus);
        }
        if state.disabled() {
            track.layer_opacity(0.4)
        } else {
            track
        }
    }
}
