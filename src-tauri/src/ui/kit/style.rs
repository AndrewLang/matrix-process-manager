//! Colors, lengths and backgrounds, mirroring the styling vocabulary of the views.

use gaf::Color;

pub fn px(value: f32) -> f32 {
    value
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    Px(f32),
    Relative(f32),
}

impl From<f32> for Length {
    fn from(value: f32) -> Self {
        Length::Px(value)
    }
}

pub fn relative(fraction: f32) -> Length {
    Length::Relative(fraction)
}

pub fn rgb(hex: u32) -> Color {
    Color::rgba((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255)
}

pub fn alpha(hex: u32, value: f32) -> Color {
    with_alpha(rgb(hex), value)
}

pub fn with_alpha(color: Color, value: f32) -> Color {
    let [r, g, b, _] = color.channels();
    Color::rgba(r, g, b, (value.clamp(0., 1.) * 255.).round() as u8)
}

pub fn fade(color: Color, opacity: f32) -> Color {
    let [r, g, b, a] = color.channels();
    Color::rgba(r, g, b, (f32::from(a) * opacity).round().clamp(0., 255.) as u8)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Background {
    Solid(Color),
    /// A CSS-style linear gradient: 0° points up and angles turn clockwise.
    Gradient {
        angle: f32,
        from: (Color, f32),
        to: (Color, f32),
    },
}

impl From<Color> for Background {
    fn from(color: Color) -> Self {
        Background::Solid(color)
    }
}

pub fn linear_color_stop(color: Color, position: f32) -> (Color, f32) {
    (color, position)
}

pub fn linear_gradient(angle: f32, from: (Color, f32), to: (Color, f32)) -> Background {
    Background::Gradient { angle, from, to }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontWeight {
    #[default]
    Regular,
    SemiBold,
    Bold,
}

impl FontWeight {
    // Segoe UI has no medium face, so medium renders as regular.
    pub const MEDIUM: FontWeight = FontWeight::Regular;
    pub const SEMIBOLD: FontWeight = FontWeight::SemiBold;
    pub const BOLD: FontWeight = FontWeight::Bold;

    pub fn gaf(self) -> gaf::FontWeight {
        match self {
            FontWeight::Regular => gaf::FontWeight::Regular,
            FontWeight::SemiBold => gaf::FontWeight::SemiBold,
            FontWeight::Bold => gaf::FontWeight::Bold,
        }
    }
}
