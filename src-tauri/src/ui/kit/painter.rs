//! Drawing helpers over GAF's render context that apply inherited opacity.

use super::{
    assets,
    style::{fade, Background, FontWeight},
};
use gaf::{
    Color, CornerRadii, FontRole, Point, RasterImage, Rect, RenderContext, Size, TextMeasure,
    TextStyle,
};

pub fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(
        point(x, y),
        Size::new(width.max(0.), height.max(0.)).unwrap_or_else(|_| Size::empty()),
    )
    .unwrap_or_else(|_| Rect::new(Point::empty(), Size::empty()).expect("empty rect"))
}

pub fn point(x: f32, y: f32) -> Point {
    Point::new(x, y).unwrap_or_else(|_| Point::empty())
}

pub fn text_style(family: Option<&'static str>, weight: FontWeight) -> TextStyle {
    let role = family.map_or(FontRole::Body, FontRole::Family);
    TextStyle::new(role, weight.gaf())
}

pub fn text_width(content: &str, size: f32, style: TextStyle) -> f32 {
    TextMeasure::width(content, size, style)
}

pub struct Painter<'a> {
    pub context: &'a mut RenderContext,
    pub opacity: f32,
}

impl Painter<'_> {
    fn color(&self, color: Color) -> Option<Color> {
        let color = fade(color, self.opacity);
        (color.channels()[3] > 0).then_some(color)
    }

    pub fn fill_rect(&mut self, bounds: Rect, color: Color) {
        if let Some(color) = self.color(color) {
            self.context.fill_rect(bounds, color);
        }
    }

    pub fn rounded(&mut self, bounds: Rect, radius: f32, fill: Color, border: Color, width: f32) {
        let fill = fade(fill, self.opacity);
        let border = fade(border, self.opacity);
        if fill.channels()[3] == 0 && (border.channels()[3] == 0 || width <= 0.) {
            return;
        }
        let radius = fit_radius(bounds, radius);
        self.context.exact_shape(|context| {
            context.draw_surface(bounds, CornerRadii::all(radius), fill, border, width)
        });
    }

    pub fn background(&mut self, bounds: Rect, radius: f32, background: Background) {
        match background {
            Background::Solid(color) => {
                if radius > 0. {
                    self.rounded(bounds, radius, color, Color::rgba(0, 0, 0, 0), 0.);
                } else {
                    self.fill_rect(bounds, color);
                }
            }
            Background::Gradient { angle, from, to } => {
                let corners = gradient_corners(bounds, angle, from, to);
                let corners = corners.map(|color| fade(color, self.opacity));
                let Some(image) = assets::gradient(corners) else {
                    return;
                };
                let radius = fit_radius(bounds, radius);
                let source = rect(0.25, 0.25, 0.5, 0.5);
                let _ = self.context.exact_shape(|context| {
                    context.draw_rounded_image_region(
                        bounds,
                        CornerRadii::all(radius),
                        image,
                        source,
                    )
                });
            }
        }
    }

    pub fn shadow(&mut self, bounds: Rect, radius: f32, offset_y: f32, blur: f32, color: Color) {
        if let Some(color) = self.color(color) {
            let origin = bounds.origin();
            let shifted = rect(
                origin.x(),
                origin.y() + offset_y,
                bounds.size().width(),
                bounds.size().height(),
            );
            self.context.exact_shape(|context| {
                context.draw_shadow(shifted, CornerRadii::all(radius), blur, color)
            });
        }
    }

    pub fn polygon(&mut self, points: Vec<Point>, color: Color) {
        if let Some(color) = self.color(color) {
            self.context.fill_polygon(points, color);
        }
    }

    pub fn polyline(&mut self, points: Vec<Point>, width: f32, color: Color) {
        if let Some(color) = self.color(color) {
            self.context.stroke_polyline(points, width, color);
        }
    }

    /// Draws one line with its top-left corner at (`x`, `y`) of a `line_height` box.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        x: f32,
        y: f32,
        content: &str,
        size: f32,
        line_height: f32,
        style: TextStyle,
        color: Color,
    ) {
        let Some(color) = self.color(color) else {
            return;
        };
        if content.is_empty() {
            return;
        }
        let top = y + (line_height - TextMeasure::line_height(size, style)) / 2.;
        let mut scope = self.context.push_text_style(style);
        let _ = scope.draw_text(point(x, top), content, size, color);
    }

    pub fn image(&mut self, bounds: Rect, radius: f32, image: RasterImage) {
        if self.opacity < 1. {
            // Images carry their own alpha, so fade them by drawing a faded copy.
            if let Some(copy) = super::assets::faded(&image, self.opacity) {
                self.context.draw_image(bounds, copy);
            }
            return;
        }
        if radius > 0. {
            let source = rect(0., 0., 1., 1.);
            let _ = self.context.draw_rounded_image_region(
                bounds,
                CornerRadii::all(radius),
                image,
                source,
            );
        } else {
            self.context.draw_image(bounds, image);
        }
    }
}

fn fit_radius(bounds: Rect, radius: f32) -> f32 {
    radius
        .min(bounds.size().width() / 2.)
        .min(bounds.size().height() / 2.)
        .max(0.)
}

/// Colors at the top-left, top-right, bottom-left and bottom-right corners.
fn gradient_corners(
    bounds: Rect,
    angle: f32,
    from: (Color, f32),
    to: (Color, f32),
) -> [Color; 4] {
    let (width, height) = (bounds.size().width(), bounds.size().height());
    let radians = angle.to_radians();
    let (dx, dy) = (radians.sin(), -radians.cos());
    let half = (width * dx.abs() + height * dy.abs()) / 2.;
    [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)].map(|(x, y)| {
        let projected = x * width / 2. * dx + y * height / 2. * dy;
        let position = if half > 0. {
            (projected / half + 1.) / 2.
        } else {
            0.
        };
        let span = (to.1 - from.1).max(f32::EPSILON);
        let t = (((position - from.1) / span).clamp(0., 1.) * 64.).round() / 64.;
        mix(from.0, to.0, t)
    })
}

fn mix(from: Color, to: Color, t: f32) -> Color {
    let a = from.channels();
    let b = to.channels();
    let channel = |i: usize| {
        (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round() as u8
    };
    Color::rgba(channel(0), channel(1), channel(2), channel(3))
}
