//! The stroke icon set: drawn on a 24-unit grid with one stroke width
//! ([`size::ICON_STROKE`] points at any size), round caps and joins.

use rune::{Color, El, LineCap, LineJoin, Shape, StrokeStyle, canvas};

use crate::tokens::size;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Usb,
    Bluetooth,
    /// Battery with 0..=4 bars.
    Battery(u8),
    BatteryCharging,
    Charging,
    Gamepad,
    Gyro,
    Warning,
    Check,
    ChevronDown,
    ChevronUp,
    ChevronLeft,
    ChevronRight,
    Plus,
    Minus,
    Close,
    Settings,
    Refresh,
    Eye,
    EyeOff,
}

impl Icon {
    /// Every icon once, for the gallery.
    pub const ALL: [Icon; 20] = [
        Icon::Usb,
        Icon::Bluetooth,
        Icon::Battery(0),
        Icon::Battery(1),
        Icon::Battery(2),
        Icon::Battery(4),
        Icon::BatteryCharging,
        Icon::Charging,
        Icon::Gamepad,
        Icon::Gyro,
        Icon::Warning,
        Icon::Check,
        Icon::ChevronDown,
        Icon::ChevronRight,
        Icon::Plus,
        Icon::Close,
        Icon::Settings,
        Icon::Refresh,
        Icon::Eye,
        Icon::EyeOff,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Icon::Usb => "usb",
            Icon::Bluetooth => "bluetooth",
            Icon::Battery(0) => "battery-empty",
            Icon::Battery(1) => "battery-low",
            Icon::Battery(2) | Icon::Battery(3) => "battery-mid",
            Icon::Battery(_) => "battery-full",
            Icon::BatteryCharging => "battery-charging",
            Icon::Charging => "charging",
            Icon::Gamepad => "gamepad",
            Icon::Gyro => "gyro",
            Icon::Warning => "warning",
            Icon::Check => "check",
            Icon::ChevronDown => "chevron-down",
            Icon::ChevronUp => "chevron-up",
            Icon::ChevronLeft => "chevron-left",
            Icon::ChevronRight => "chevron-right",
            Icon::Plus => "plus",
            Icon::Minus => "minus",
            Icon::Close => "close",
            Icon::Settings => "settings",
            Icon::Refresh => "refresh",
            Icon::Eye => "eye",
            Icon::EyeOff => "eye-off",
        }
    }

    /// The battery icon for `percent` (`None` for unknown).
    pub fn battery(percent: Option<u8>) -> Icon {
        Icon::Battery(match percent {
            None | Some(0..=7) => 0,
            Some(8..=30) => 1,
            Some(31..=60) => 2,
            Some(61..=88) => 3,
            Some(_) => 4,
        })
    }

    /// The icon's shape on the 24-unit grid with stroke width `stroke` points.
    pub fn shape(self, color: Color, stroke: f32) -> Shape {
        let st = StrokeStyle::new()
            .with_cap(LineCap::Round)
            .with_join(LineJoin::Round);
        let s = |sh: Shape, d: &str| sh.stroke_svg_styled(d, stroke, &st, color);
        let f = |sh: Shape, d: &str| sh.fill_svg(d, color);
        let sh = Shape::new();
        let sh = match self {
            Icon::Usb => {
                let sh = s(sh, "M12 5.5V17.2M12 14.6 7.4 12V9.4M12 12.4l4.6-2.4V7.6");
                let sh = f(sh, "M12 2.4l2.6 3.4H9.4z");
                let sh = f(sh, &circle(12.0, 18.8, 2.1));
                let sh = s(sh, &circle(7.4, 8.0, 1.5));
                f(sh, "M15.2 4.6h2.8v2.8h-2.8z")
            }
            Icon::Bluetooth => s(sh, "M6.8 7.6 17 16.4 12 20.8V3.2l5 4.4L6.8 16.4"),
            Icon::Battery(level) => {
                let mut sh = battery_body(sh, stroke, color);
                for i in 0..level.min(4) {
                    let x = 5.2 + i as f32 * 3.5;
                    sh = f(sh, &format!("M{x} 9.7h2.5v4.6h-2.5z"));
                }
                sh
            }
            Icon::BatteryCharging => {
                let sh = battery_body(sh, stroke, color);
                f(sh, "M12.6 8.4 8.6 12.6h3l-0.8 3.2 4-4.4h-3z")
            }
            Icon::Charging => s(sh, "M13.4 2.8 5.6 13.4h5.8l-1 7.8 7.8-10.6h-5.8z"),
            Icon::Gamepad => {
                let sh = s(
                    sh,
                    "M7.6 6.4h8.8a4.6 4.6 0 0 1 4.5 3.7l1 5.3a2.7 2.7 0 0 1-4.8 2.1l-1.6-2.3H8.5l-1.6 2.3a2.7 2.7 0 0 1-4.8-2.1l1-5.3a4.6 4.6 0 0 1 4.5-3.7z",
                );
                let sh = s(sh, "M8.2 9.6v3.6M6.4 11.4H10");
                let sh = f(sh, &circle(15.6, 10.0, 1.05));
                f(sh, &circle(17.6, 12.6, 1.05))
            }
            Icon::Gyro => {
                let sh = s(sh, "M3 12a9 3.6 0 1 0 18 0a9 3.6 0 1 0-18 0");
                let sh = s(sh, "M12 3a3.6 9 0 1 0 0 18a3.6 9 0 1 0 0-18");
                f(sh, &circle(12.0, 12.0, 1.7))
            }
            Icon::Warning => {
                let sh = s(
                    sh,
                    "M10.4 4.4 3 17.3a1.9 1.9 0 0 0 1.6 2.9h14.8a1.9 1.9 0 0 0 1.6-2.9L13.6 4.4a1.9 1.9 0 0 0-3.2 0z",
                );
                let sh = s(sh, "M12 9.4v4.4");
                f(sh, &circle(12.0, 16.9, 1.05))
            }
            Icon::Check => s(sh, "M5.2 12.6l4.4 4.4L18.8 7.6"),
            Icon::ChevronDown => s(sh, "M7 9.8l5 5 5-5"),
            Icon::ChevronUp => s(sh, "M7 14.2l5-5 5 5"),
            Icon::ChevronLeft => s(sh, "M14.2 7l-5 5 5 5"),
            Icon::ChevronRight => s(sh, "M9.8 7l5 5-5 5"),
            Icon::Plus => s(sh, "M12 5.5v13M5.5 12h13"),
            Icon::Minus => s(sh, "M5.5 12h13"),
            Icon::Close => s(sh, "M6.8 6.8l10.4 10.4M17.2 6.8 6.8 17.2"),
            Icon::Settings => {
                let sh = s(sh, &gear());
                s(sh, &circle(12.0, 12.0, 2.9))
            }
            Icon::Refresh => {
                let sh = s(sh, "M19.4 12.4a7.4 7.4 0 1 1-2.3-5.8");
                s(sh, "M19.2 3.8v4.2H15")
            }
            Icon::Eye => {
                let sh = s(
                    sh,
                    "M2.6 12C4.6 8 8 5.8 12 5.8S19.4 8 21.4 12C19.4 16 16 18.2 12 18.2S4.6 16 2.6 12z",
                );
                s(sh, &circle(12.0, 12.0, 3.0))
            }
            Icon::EyeOff => {
                let sh = s(
                    sh,
                    "M9.2 6.3A9 9 0 0 1 12 5.8c4 0 7.4 2.2 9.4 6.2a13 13 0 0 1-2.3 3.2M15.4 17.3A8.6 8.6 0 0 1 12 18.2C8 18.2 4.6 16 2.6 12a13 13 0 0 1 3.5-4.4",
                );
                let sh = s(sh, "M9.9 9.9a3 3 0 0 0 4.2 4.2");
                s(sh, "M4 4l16 16")
            }
        };
        sh.view_box(24.0, 24.0)
    }
}

fn battery_body(sh: Shape, stroke: f32, color: Color) -> Shape {
    let st = StrokeStyle::new()
        .with_cap(LineCap::Round)
        .with_join(LineJoin::Round);
    sh.stroke_svg_styled(
        "M5 7.2h12.6a2 2 0 0 1 2 2v5.6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V9.2a2 2 0 0 1 2-2z",
        stroke,
        &st,
        color,
    )
    .stroke_svg_styled("M22 10.4v3.2", stroke, &st, color)
}

/// An SVG circle path.
pub(crate) fn circle(cx: f32, cy: f32, r: f32) -> String {
    format!(
        "M{} {cy}a{r} {r} 0 1 0 {} 0a{r} {r} 0 1 0 {} 0z",
        cx - r,
        2.0 * r,
        -2.0 * r
    )
}

/// An eight-tooth gear outline around (12, 12).
fn gear() -> String {
    let teeth = 8;
    let (outer, inner) = (9.0f32, 6.9f32);
    let mut d = String::new();
    for i in 0..teeth {
        let a0 = i as f32 / teeth as f32 * std::f32::consts::TAU;
        let step = std::f32::consts::TAU / teeth as f32;
        // Tooth top spans 30% of the step, the root 40%, flanks between.
        for (frac, r) in [(0.0, inner), (0.15, outer), (0.45, outer), (0.6, inner)] {
            let a = a0 + frac * step;
            let (x, y) = (12.0 + r * a.cos(), 12.0 + r * a.sin());
            d.push_str(&format!(
                "{}{x:.2} {y:.2}",
                if d.is_empty() { "M" } else { "L" }
            ));
        }
    }
    d.push('z');
    d
}

/// `icon` at `size` points in `color`.
pub fn icon(icon: Icon, size: f32, color: Color) -> El {
    canvas(icon.shape(color, size::ICON_STROKE))
        .size(size, size)
        .a11y_hidden()
}
