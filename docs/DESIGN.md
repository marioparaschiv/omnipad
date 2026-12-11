# omnipad design language

omnipad should feel like an instrument panel, not a dashboard. The screen shows one controller's live state at its real scale, on quiet graphite, and the controller's own lightbar colour is the only colour that isn't a warning. The primitives live in `crates/ui` (`omnipad-ui`). To review them, run `cargo run -p omnipad-ui --example gallery`.

## Rules

- **Separate things by tone and space, not borders.** Graphite runs `well → canvas → surface → raised → overlay`, a cool OKLCH neutral (hue 262, chroma 0.006). Regions sit one step above the surface. Instruments sit in recessed wells. Hairlines only divide rows inside a group. Shadows belong to things that float (menus, popovers) and to the 1-point contact shadow under knobs.
- **One accent, and it's live.** `Accent { hue, chroma }` usually comes from the pad's lightbar (`Accent::from_rgb`). The theme picks the lightness: 0.74 on dark, 0.55 on light. That keeps a dim red bar or a blown-out white one legible, and ink on an accent fill is whichever of near-black or white contrasts more. The accent marks what this pad is doing right now: pressed glyphs, the mapped stick dot, slider fills, the selected row tick, the primary button. Status colours (ok, warn, danger) are muted, sit on their own hues, and never stand in for the accent.
- **Hierarchy comes from the type scale, not from capitals.** Inter at Display 28/600, Title 20/600, Heading 15/600, Body 13/400–500, Label 12/500 and Caption 11.5/400. Tracking tightens as size grows (−0.62 at 28, +0.1 at 11.5). Live numbers use tabular figures (`NUM*`) and a true minus sign (`ty::signed`), so columns of readings don't jitter. Raw bytes are set in IBM Plex Mono, with zero bytes dimmed.
- **Draw the controller's own language.** `ButtonGlyph` draws PlayStation shapes, Xbox and Nintendo letters, and bumpers, triggers (filled by travel), sticks, d-pad arms and system buttons, each released or pressed. Printed colours are opt-in. `PadSilhouette` gives each family its own outline, and the PlayStation lightbar takes the accent. Icons are 1.5-point strokes on a 24-point grid.
- **Instruments are drawn to scale.** `StickPad` shows the dead-zone ring, the raw reading as a ghost ring, the mapped value as a dot and a short trail. `TriggerGauge` shows travel with the dead zone hatched and adaptive resistance as a hatched zone plus a bracket. `Meter` carries a ghost bar for the value that was requested. `Sparkline` draws ring-buffered traces with the newest sample at the right edge.
- **Space and shape.** Spacing is on a 4-point grid (`space::S0..S12`). Radii are small: 3, 5, 7, 10 and 14 points. Controls are 26 points tall (small) or 32 (medium), and setting rows are 52. In a `Field`, the label sits on the left and the control sits in a fixed right-hand column, so every control in a group starts on the same line.
- **Motion is feedback, not decoration.** Hover and press washes use `INSTANT`. Knobs and thumbs use `SNAP`, with a `LEAD` spring on the leading edge, and there's no bounce. Under Reduce Motion, Rune holds loops (the pending pulse) and turns travel into a fade, so primitives only choose a spring.

## Using it

```rust
let t = Theme::new(dark, Accent::from_rgb(lightbar)).scale(cx.env().scale);
Field::new("Haptics").control(Switch::new(on).on_toggle(|s: &mut S| s.on ^= true).build(&t)).build(&t)
```

Every primitive is a builder, `X::new(..)…build(&t)`, and reads every colour from `t.c`. No primitive hard-codes a colour. `.state(Interaction::…)` forces hover, pressed, focus or disabled so the gallery can show each state; in the app, leave it at `Rest` and Rune paints hover and press live. A `Select` adds its menu to a layer `Vec<El>`; mount that layer with `rune_kit::root(body, layer)`.

## Not yet decided

- The trigger resistance zone needs a decoded `start, end, strength`. The model's `TriggerEffect { mode, params }` is still raw bytes, so the app has to decode it before it can draw the zone.
- The green accent and the `ok` status are close in hue. When the lightbar is green, connection state should rely on the dot and its text, not on colour alone.
