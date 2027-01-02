//! Lays out an element tree with taffy, paints it, and records hit boxes.

use super::{
    assets,
    element::{Content, El, Events, Hover, TextProps, Visual},
    painter::{rect, text_style, text_width, Painter},
    style::{rgb, with_alpha, Background, FontWeight},
    text_input::TextInput,
};
use gaf::{Color, Rect, RenderContext, ResizeAxis, TextMeasure};
use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
    time::Duration,
};
use taffy::prelude::*;
use taffy::{compute_leaf_layout, Overflow};

pub const DEFAULT_TEXT_COLOR: u32 = 0xd8e3ef;
const DEFAULT_TEXT_SIZE: f32 = 12.;
const PLACEHOLDER: u32 = 0x8fa2b3;
const TITLE_BAR_HEIGHT: f32 = 48.;

#[derive(Clone, Copy, Debug, Default)]
pub struct Bounds {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Bounds {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    fn intersect(&self, other: Bounds) -> Bounds {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        Bounds {
            x,
            y,
            w: ((self.x + self.w).min(other.x + other.w) - x).max(0.),
            h: ((self.y + self.h).min(other.y + other.h) - y).max(0.),
        }
    }

    fn rect(&self) -> Rect {
        rect(self.x, self.y, self.w, self.h)
    }
}

/// Where a text field's characters were painted, to place the caret.
#[derive(Clone)]
pub struct InputHit {
    pub model: Rc<TextInput>,
    pub text_x: f32,
    pub size: f32,
    pub weight: FontWeight,
    pub family: Option<&'static str>,
}

pub struct Hit {
    pub key: u64,
    pub area: Bounds,
    pub parent: Option<usize>,
    pub events: Events,
    pub occlude: bool,
    pub scroll: bool,
    pub input: Option<InputHit>,
}

/// Scroll positions and other state that survives between frames.
#[derive(Default)]
pub struct Memory {
    pub scroll: HashMap<u64, (f32, f32)>,
    pub scroll_max: HashMap<u64, (f32, f32)>,
    pub ids: HashMap<Rc<str>, u64>,
    pub pending_scroll: Vec<(Rc<str>, f32)>,
}

pub struct Frame<'a> {
    pub opacity: f32,
    pub memory: &'a mut Memory,
    pub hovered: &'a HashSet<u64>,
    pub focused: Option<*const TextInput>,
    pub time: Duration,
    pub hits: Vec<Hit>,
    pub animating: bool,
}

#[derive(Clone, Copy)]
struct Text {
    color: Color,
    size: f32,
    weight: FontWeight,
    family: Option<&'static str>,
    line_height: Option<f32>,
    nowrap: bool,
    ellipsis: bool,
    right: bool,
}

impl Default for Text {
    fn default() -> Self {
        Text {
            color: rgb(DEFAULT_TEXT_COLOR),
            size: DEFAULT_TEXT_SIZE,
            weight: FontWeight::Regular,
            family: None,
            line_height: None,
            nowrap: false,
            ellipsis: false,
            right: false,
        }
    }
}

impl Text {
    fn apply(mut self, props: &TextProps) -> Self {
        self.color = props.color.unwrap_or(self.color);
        self.size = props.size.unwrap_or(self.size);
        self.weight = props.weight.unwrap_or(self.weight);
        self.family = props.family.or(self.family);
        self.line_height = props.line_height.or(self.line_height);
        self.nowrap = props.nowrap.unwrap_or(self.nowrap);
        self.ellipsis = props.ellipsis.unwrap_or(self.ellipsis);
        self.right = props.right.unwrap_or(self.right);
        self
    }

    fn line(&self) -> f32 {
        self.line_height
            .unwrap_or_else(|| (self.size * 1.618).round())
    }

    fn style(&self) -> gaf::TextStyle {
        text_style(self.family, self.weight)
    }

    fn width(&self, content: &str) -> f32 {
        text_width(content, self.size, self.style())
    }

    fn lines(&self, content: &str, width: f32) -> Vec<String> {
        if self.nowrap || self.ellipsis {
            content.split('\n').map(str::to_owned).collect()
        } else {
            TextMeasure::wrap(content, self.size, self.style(), width + 0.5)
        }
    }
}

struct Node {
    layout: NodeId,
    key: u64,
    visual: Visual,
    content: Content,
    events: Events,
    hover: Option<Box<Hover>>,
    text: Text,
    id: Option<Rc<str>>,
    children: Vec<Node>,
}

struct Leaf {
    content: Rc<str>,
    text: Text,
}

struct Tree {
    taffy: TaffyTree<Leaf>,
}

fn child_key(parent: u64, index: usize, id: Option<&str>) -> u64 {
    let mut hasher = DefaultHasher::new();
    parent.hash(&mut hasher);
    match id {
        Some(id) => id.hash(&mut hasher),
        None => index.hash(&mut hasher),
    }
    hasher.finish()
}

impl Tree {
    fn add(&mut self, element: El, key: u64, inherited: Text, block_parent: bool) -> Node {
        let El {
            mut style,
            block,
            mut visual,
            content,
            children,
            id,
            events,
            hover,
        } = element;
        if block_parent {
            style.flex_shrink = 0.;
        }
        if matches!(content, Content::Input(_)) {
            visual.text.size.get_or_insert(14.);
            if style.padding.left == LengthPercentage::length(0.)
                && style.padding.right == LengthPercentage::length(0.)
            {
                style.padding.left = LengthPercentage::length(12.);
                style.padding.right = LengthPercentage::length(12.);
            }
        }
        let text = inherited.apply(&visual.text);
        let children: Vec<Node> = children
            .into_iter()
            .enumerate()
            .map(|(index, child)| {
                let key = child_key(key, index, child.id.as_deref());
                self.add(child, key, text, block)
            })
            .collect();
        let layout = match &content {
            Content::Text(value) => self.taffy.new_leaf_with_context(
                style,
                Leaf {
                    content: value.clone(),
                    text,
                },
            ),
            Content::Input(_) => {
                style.size.height = if style.size.height.is_auto() {
                    Dimension::length(text.line() + 8.)
                } else {
                    style.size.height
                };
                self.taffy.new_leaf(style)
            }
            _ => {
                let ids: Vec<NodeId> = children.iter().map(|child| child.layout).collect();
                self.taffy.new_with_children(style, &ids)
            }
        }
        .expect("taffy node");
        Node {
            layout,
            key,
            visual,
            content,
            events,
            hover,
            text,
            id,
            children,
        }
    }

    fn compute(&mut self, root: NodeId, width: f32, height: f32) {
        let space = Size {
            width: AvailableSpace::Definite(width),
            height: AvailableSpace::Definite(height),
        };
        let _ = self.taffy.compute_layout_with_measure(
            root,
            space,
            |inputs, _, leaf: Option<&mut Leaf>, style| {
                compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.,
                    |known, available| measure_text(leaf.as_deref(), known, available),
                )
            },
        );
    }

    fn layout_of(&self, node: NodeId) -> taffy::Layout {
        self.taffy.layout(node).copied().unwrap_or_default()
    }
}

fn measure_text(
    leaf: Option<&Leaf>,
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
) -> Size<f32> {
    let Some(Leaf { content, text }) = leaf else {
        return Size::ZERO;
    };
    let natural = content
        .split('\n')
        .map(|line| text.width(line))
        .fold(0., f32::max)
        .ceil();
    let width = known.width.unwrap_or(match available.width {
        AvailableSpace::Definite(room) if !text.nowrap && !text.ellipsis => natural.min(room),
        AvailableSpace::MinContent if !text.nowrap && !text.ellipsis => content
            .split_whitespace()
            .map(|word| text.width(word))
            .fold(0., f32::max)
            .ceil(),
        AvailableSpace::MinContent if text.ellipsis => 0.,
        _ => natural,
    });
    let lines = text.lines(content, width).len().max(1);
    Size {
        width,
        height: known.height.unwrap_or(lines as f32 * text.line()),
    }
}

impl Frame<'_> {
    fn painter<'c>(&self, context: &'c mut RenderContext) -> Painter<'c> {
        Painter {
            context,
            opacity: self.opacity,
        }
    }
}

/// Lays out `root` to fill `area` and paints it.
pub fn render(context: &mut RenderContext, frame: &mut Frame<'_>, root: El, area: Bounds) {
    let mut tree = Tree {
        taffy: TaffyTree::new(),
    };
    let node = tree.add(root, 0, Text::default(), false);
    let _ = tree.taffy.set_style(
        node.layout,
        Style {
            size: Size {
                width: Dimension::length(area.w),
                height: Dimension::length(area.h),
            },
            ..tree.taffy.style(node.layout).cloned().unwrap_or_default()
        },
    );
    tree.compute(node.layout, area.w, area.h);
    let mut deferred = Vec::new();
    let origin = (area.x, area.y);
    paint(context, frame, &tree, node, origin, area, None, &mut deferred);
    // Popups may open popups, which paint on top in turn.
    while !deferred.is_empty() {
        let pending = std::mem::take(&mut deferred);
        for (node, origin, parent) in pending {
            paint(context, frame, &tree, node, origin, area, parent, &mut deferred);
        }
    }
    for (id, offset) in std::mem::take(&mut frame.memory.pending_scroll) {
        let Some(key) = frame.memory.ids.get(&id).copied() else {
            continue;
        };
        let max = frame.memory.scroll_max.get(&key).copied().unwrap_or_default();
        let current = frame.memory.scroll.entry(key).or_default();
        current.1 = offset.clamp(0., max.1);
        frame.animating = true;
    }
}

type Deferred = Vec<(Node, (f32, f32), Option<usize>)>;

#[allow(clippy::too_many_arguments)]
fn paint(
    context: &mut RenderContext,
    frame: &mut Frame<'_>,
    tree: &Tree,
    mut node: Node,
    parent_origin: (f32, f32),
    clip: Bounds,
    parent: Option<usize>,
    deferred: &mut Deferred,
) {
    if node.visual.deferred {
        node.visual.deferred = false;
        deferred.push((node, parent_origin, parent));
        return;
    }
    let layout = tree.layout_of(node.layout);
    let bounds = Bounds {
        x: parent_origin.0 + layout.location.x,
        y: parent_origin.1 + layout.location.y,
        w: layout.size.width,
        h: layout.size.height,
    };
    if let Some(id) = &node.id {
        frame.memory.ids.insert(id.clone(), node.key);
    }
    let visible = bounds.intersect(clip);
    let opacity = frame.opacity;
    if let Some(value) = node.visual.opacity {
        frame.opacity *= value;
    }
    let hovered = frame.hovered.contains(&node.key);
    let hover = node.hover.as_deref().filter(|_| hovered);
    let background = hover
        .and_then(|hover| hover.background)
        .or(node.visual.background);
    let border_color = hover
        .and_then(|hover| hover.border_color)
        .or(node.visual.border_color);
    let mut text = node.text;
    if let Some(color) = hover.and_then(|hover| hover.text_color) {
        text.color = color;
    }

    let on_screen = visible.w > 0. && visible.h > 0.;
    if on_screen || node.visual.shadow {
        let mut painter = frame.painter(context);
        decorate(&mut painter, &node.visual, bounds, background, border_color);
    }

    let scrolls = node.visual.scroll_x || node.visual.scroll_y;
    let is_input = matches!(node.content, Content::Input(_));
    let interactive = !node.events.is_empty()
        || node.hover.is_some()
        || node.visual.occlude
        || scrolls
        || is_input;
    let mut hit = parent;
    if interactive {
        frame.hits.push(Hit {
            key: node.key,
            area: visible,
            parent,
            events: node.events.clone(),
            occlude: node.visual.occlude,
            scroll: scrolls,
            input: None,
        });
        hit = Some(frame.hits.len() - 1);
        if on_screen {
            if visible.y < TITLE_BAR_HEIGHT && (!node.events.is_empty() || is_input) {
                context.mark_interactive_area(visible.rect());
            }
            if node.visual.occlude {
                context.set_arrow_cursor_area(visible.rect());
            }
            if node.visual.resize_cursor {
                context.set_resize_cursor_area(visible.rect(), ResizeAxis::Horizontal);
            }
        }
    }

    match std::mem::replace(&mut node.content, Content::None) {
        Content::None => {}
        Content::Text(value) => {
            if on_screen && text.ellipsis {
                // GPUI clips overflowing text without drawing the ellipsis.
                let mut scope = context.push_clip(bounds.rect());
                paint_text(&mut frame.painter(&mut scope), &value, text, bounds);
            } else if on_screen {
                paint_text(&mut frame.painter(context), &value, text, bounds);
            }
        }
        Content::Icon {
            name,
            size,
            color,
            spin,
        } => {
            if on_screen {
                let color = color.unwrap_or(text.color);
                let step = if spin {
                    frame.animating = true;
                    (frame.time.as_secs_f32().fract() * assets::SPIN_STEPS as f32) as u32
                } else {
                    0
                };
                if let Some(image) = assets::icon(&name, size, color, step) {
                    let area = rect(
                        bounds.x + (bounds.w - size) / 2.,
                        bounds.y + (bounds.h - size) / 2.,
                        size,
                        size,
                    );
                    frame.painter(context).image(area, 0., image);
                }
            }
        }
        Content::Image(image) => {
            if on_screen {
                let mut painter = frame.painter(context);
                painter.image(bounds.rect(), node.visual.radius, image);
            }
        }
        Content::Canvas(draw) => {
            if on_screen {
                draw(&mut frame.painter(context), bounds.rect());
            }
        }
        Content::Input(model) => {
            let input_hit = paint_input(context, frame, &model, text, bounds, layout, visible);
            if let Some(index) = hit {
                frame.hits[index].input = Some(input_hit);
            }
        }
        Content::List {
            count,
            row_height,
            rows,
        } => {
            let list = List {
                count,
                row_height,
                rows,
                key: node.key,
                text,
            };
            paint_list(context, frame, list, bounds, visible, hit, deferred);
        }
    }

    let (mut scroll_x, mut scroll_y) = (0., 0.);
    if scrolls && node.children.iter().len() > 0 {
        let mut extent = (0f32, 0f32);
        for child in &node.children {
            let child = tree.layout_of(child.layout);
            extent.0 = extent
                .0
                .max(child.location.x + child.size.width + child.margin.right);
            extent.1 = extent
                .1
                .max(child.location.y + child.size.height + child.margin.bottom);
        }
        let max = (
            (extent.0 + layout.padding.right + layout.border.right - bounds.w).max(0.),
            (extent.1 + layout.padding.bottom + layout.border.bottom - bounds.h).max(0.),
        );
        let offset = frame.memory.scroll.entry(node.key).or_default();
        offset.0 = offset.0.clamp(0., max.0);
        offset.1 = offset.1.clamp(0., max.1);
        (scroll_x, scroll_y) = *offset;
        frame.memory.scroll_max.insert(node.key, max);
    }

    let origin = (bounds.x - scroll_x, bounds.y - scroll_y);
    let children = std::mem::take(&mut node.children);
    if node.visual.clip && !children.is_empty() {
        let mut scope = context.push_clip(visible.rect());
        for child in children {
            paint(&mut scope, frame, tree, child, origin, visible, hit, deferred);
        }
    } else {
        for child in children {
            paint(context, frame, tree, child, origin, clip, hit, deferred);
        }
    }
    frame.opacity = opacity;
}

fn decorate(
    painter: &mut Painter<'_>,
    visual: &Visual,
    bounds: Bounds,
    background: Option<Background>,
    border_color: Option<Color>,
) {
    let area = bounds.rect();
    if visual.shadow {
        painter.shadow(area, visual.radius, 18., 48., with_alpha(rgb(0), 0.42));
    }
    if let Some(background) = background {
        painter.background(area, visual.radius, background);
    }
    let Some(color) = border_color.filter(|_| visual.border.iter().any(|w| *w > 0.)) else {
        return;
    };
    let [top, right, bottom, left] = visual.border;
    if top == right && right == bottom && bottom == left {
        painter.rounded(area, visual.radius, Color::rgba(0, 0, 0, 0), color, top);
        return;
    }
    let Bounds { x, y, w, h } = bounds;
    if top > 0. {
        painter.fill_rect(rect(x, y, w, top), color);
    }
    if bottom > 0. {
        painter.fill_rect(rect(x, y + h - bottom, w, bottom), color);
    }
    if left > 0. {
        painter.fill_rect(rect(x, y, left, h), color);
    }
    if right > 0. {
        painter.fill_rect(rect(x + w - right, y, right, h), color);
    }
}

fn paint_text(painter: &mut Painter<'_>, value: &str, text: Text, bounds: Bounds) {
    let line_height = text.line();
    let style = text.style();
    for (index, line) in text.lines(value, bounds.w).into_iter().enumerate() {
        let x = if text.right {
            (bounds.x + bounds.w - text.width(&line)).max(bounds.x)
        } else {
            bounds.x
        };
        let y = bounds.y + index as f32 * line_height;
        painter.text(x, y, &line, text.size, line_height, style, text.color);
    }
}

fn paint_input(
    context: &mut RenderContext,
    frame: &Frame<'_>,
    model: &Rc<TextInput>,
    text: Text,
    bounds: Bounds,
    layout: taffy::Layout,
    visible: Bounds,
) -> InputHit {
    let inner = Bounds {
        x: bounds.x + layout.padding.left,
        y: bounds.y,
        w: (bounds.w - layout.padding.left - layout.padding.right).max(0.),
        h: bounds.h,
    };
    let focused = frame.focused == Some(Rc::as_ptr(model));
    let value = model.value();
    let shown = if model.is_masked() {
        "•".repeat(value.chars().count())
    } else {
        value.clone()
    };
    let display_offset = |offset: usize| {
        if model.is_masked() {
            value[..offset].chars().count() * '•'.len_utf8()
        } else {
            offset
        }
    };
    let style = text.style();
    let line_height = text.line();
    let (caret, anchor) = model.selection();
    let caret_x = text.width(&shown[..display_offset(caret)]);
    let shift = if focused {
        (caret_x - inner.w + 2.).max(0.)
    } else {
        0.
    };
    let multiline = model.is_multiline();
    let top = if multiline {
        bounds.y + 4.
    } else {
        bounds.y + (bounds.h - line_height) / 2.
    };
    let text_x = inner.x - shift;
    let clip = inner.intersect(visible);
    let mut scope = context.push_clip(clip.rect());
    let mut painter = frame.painter(&mut scope);
    if value.is_empty() {
        painter.text(
            text_x,
            top,
            &model.placeholder(),
            text.size,
            line_height,
            style,
            rgb(PLACEHOLDER),
        );
    }
    if focused && caret != anchor && !multiline {
        let from = text.width(&shown[..display_offset(caret.min(anchor))]);
        let to = text.width(&shown[..display_offset(caret.max(anchor))]);
        painter.fill_rect(
            rect(text_x + from, top + 1., to - from, line_height - 2.),
            with_alpha(rgb(0x1790ff), 0.35),
        );
    }
    for (index, line) in shown.split('\n').enumerate() {
        painter.text(
            text_x,
            top + index as f32 * line_height,
            line,
            text.size,
            line_height,
            style,
            text.color,
        );
    }
    if focused {
        let (line, x) = if multiline {
            let before = &shown[..display_offset(caret)];
            let line = before.matches('\n').count();
            let start = before.rfind('\n').map_or(0, |index| index + 1);
            (line, text.width(&before[start..]))
        } else {
            (0, caret_x)
        };
        painter.fill_rect(
            rect(
                text_x + x,
                top + line as f32 * line_height + 2.,
                1.,
                line_height - 4.,
            ),
            rgb(DEFAULT_TEXT_COLOR),
        );
    }
    drop(scope);
    if clip.w > 0. && clip.h > 0. {
        context.set_text_cursor_area(clip.rect());
    }
    InputHit {
        model: model.clone(),
        text_x,
        size: text.size,
        weight: text.weight,
        family: text.family,
    }
}

struct List {
    count: usize,
    row_height: f32,
    rows: super::element::Rows,
    key: u64,
    text: Text,
}

fn paint_list(
    context: &mut RenderContext,
    frame: &mut Frame<'_>,
    list: List,
    bounds: Bounds,
    visible: Bounds,
    hit: Option<usize>,
    deferred: &mut Deferred,
) {
    let List {
        count,
        row_height,
        rows,
        key,
        text,
    } = list;
    let max = (count as f32 * row_height - bounds.h).max(0.);
    let offset = frame.memory.scroll.entry(key).or_default();
    offset.1 = offset.1.clamp(0., max);
    let scroll = offset.1;
    frame.memory.scroll_max.insert(key, (0., max));
    if visible.w <= 0. || visible.h <= 0. || row_height <= 0. {
        return;
    }
    let first = (scroll / row_height).floor() as usize;
    let last = (((scroll + bounds.h) / row_height).ceil() as usize).min(count);
    if first >= last {
        return;
    }
    let mut tree = Tree {
        taffy: TaffyTree::new(),
    };
    let mut popups = Deferred::new();
    let mut scope = context.push_clip(visible.rect());
    for (index, mut row) in (first..last).zip(rows(first..last)) {
        row.style.size = Size {
            width: Dimension::length(bounds.w),
            height: Dimension::length(row_height),
        };
        row.style.overflow.y = Overflow::Hidden;
        let node = tree.add(row, child_key(key, index, None), text, false);
        tree.compute(node.layout, bounds.w, row_height);
        let y = bounds.y + index as f32 * row_height - scroll;
        paint(
            &mut scope,
            frame,
            &tree,
            node,
            (bounds.x, y),
            visible,
            hit,
            &mut popups,
        );
    }
    drop(scope);
    // Popups opened by rows belong to this tree, so they paint here.
    for (node, origin, parent) in popups {
        paint(context, frame, &tree, node, origin, visible, parent, deferred);
    }
}
