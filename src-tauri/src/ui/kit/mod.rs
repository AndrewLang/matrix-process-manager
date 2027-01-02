//! A small element toolkit drawn by one GAF control: flexbox layout, styled
//! boxes, text, icons, inputs and virtualized lists.

mod assets;
mod context;
mod element;
mod painter;
mod render;
mod style;
mod surface;
mod text_input;

pub use assets::{decode, embedded};
pub use context::{Cx, Drag, DragPhase, Event, KeyPress};
pub use element::{canvas, div, icon_view, img, input, text, uniform_list, El, IntoEl};
pub use painter::{point, rect, text_style, text_width};
pub use style::{
    alpha, linear_color_stop, linear_gradient, px, relative, rgb, Background, FontWeight,
};
pub use surface::{Screen, Surface};
pub use text_input::TextInput;
