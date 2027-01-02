//! The grouped process table, painted like GAF Gallery's Process Monitor: only
//! rows in view are drawn, with usage shading and column totals.

use super::{
    hint::Hint,
    widgets::{draw, fit, glyph, TABLE_TEXT},
};
use crate::{
    models::{ProcessInfo, ProcessRow},
    ui::{
        fmt,
        view_models::{next_sort, Groups, ProcessesViewModel},
    },
};
use gaf::{
    Color, Control, CornerRadii, EditKey, EventPhase, FluentPalette, GafError, InputEvent, Point,
    Rect, RenderContext, ResizeAxis, ScrollAction, ScrollBar, ScrollDelta, SemanticItem,
    SemanticRole, Size, StableId, Subscription, TextMeasure, TextStyle, ThemeService,
};
use std::{cell::Cell, collections::HashSet, mem};

const SECTIONS: [&str; 3] = ["Apps", "Background processes", "Windows processes"];
const HEADER: f32 = 52.;
const ROW: f32 = 40.;
const SECTION: f32 = 36.;
const CHEVRON_X: f32 = 20.;
/// Label, the ViewModel column holding its width, and whether values align right.
const COLUMNS: [(&str, usize, bool); 9] = [
    ("Name", 1, false),
    ("Type", 2, false),
    ("CPU", 3, true),
    ("GPU", 4, true),
    ("Memory", 5, true),
    ("Disk", 6, true),
    ("Network", 7, true),
    ("PID", 8, true),
    ("User", 9, false),
];

enum Line {
    Section {
        kind: usize,
        count: usize,
    },
    Group {
        group: usize,
        expanded: bool,
    },
    Process {
        group: usize,
        member: usize,
        nested: bool,
    },
}

impl Line {
    fn height(&self) -> f32 {
        match self {
            Line::Section { .. } => SECTION,
            _ => ROW,
        }
    }
}

#[derive(Clone, Copy)]
struct Slot {
    column: usize,
    x: f32,
    width: f32,
}

pub struct ProcessTable {
    theme: ThemeService,
    vm: std::rc::Rc<ProcessesViewModel>,
    _tab: Subscription<StableId>,
    bounds: Rect,
    scroll: Cell<f32>,
    hovered: Option<Point>,
    grab: Option<f32>,
    /// The column being resized and where the drag started.
    resize: Option<(usize, f32)>,
    focused: bool,
}

impl ProcessTable {
    pub fn new(
        theme: ThemeService,
        vm: std::rc::Rc<ProcessesViewModel>,
        tab: Subscription<StableId>,
    ) -> Self {
        Self {
            theme,
            vm,
            _tab: tab,
            bounds: Rect::default(),
            scroll: Cell::new(0.),
            hovered: None,
            grab: None,
            resize: None,
            focused: false,
        }
    }

    /// Adds tooltips to the headers, groups and rows.
    pub fn hinted(self) -> Hint<Self> {
        let theme = self.theme.clone();
        Hint::new(&theme, self, |table, point, _| table.hint_at(point))
    }

    fn hint_at(&self, point: Point) -> Option<(Rect, String)> {
        if !self.bounds.contains(point) {
            return None;
        }
        let top = self.bounds.origin().y();
        if point.y() < top + HEADER {
            if let Some(column) = self.resize_handle(point) {
                let slot = self.columns()[column];
                let edge = rect(slot.x + slot.width - 4., top, 8., HEADER).ok()?;
                return Some((edge, "Drag to resize".into()));
            }
            let slot = self
                .columns()
                .into_iter()
                .find(|slot| point.x() >= slot.x && point.x() < slot.x + slot.width)?;
            let header = rect(slot.x, top, slot.width, HEADER).ok()?;
            return Some((header, format!("Sort by {}", COLUMNS[slot.column].0)));
        }
        let (_, lines) = self.current();
        if self
            .scroll_bar(&lines)
            .ok()?
            .is_some_and(|bar| bar.track().contains(point))
        {
            return None;
        }
        let (line, y) = self
            .visible(&lines)
            .into_iter()
            .find(|(line, y)| point.y() >= *y && point.y() < *y + line.height())?;
        let left = self.bounds.origin().x();
        let row = rect(left, y, self.bounds.size().width(), line.height()).ok()?;
        match *line {
            Line::Section { .. } => None,
            Line::Group { expanded, .. } if point.x() < left + CHEVRON_X + 12. => {
                let chevron = rect(left, y, CHEVRON_X + 12., ROW).ok()?;
                let text = if expanded { "Collapse" } else { "Expand" };
                Some((chevron, text.into()))
            }
            _ => Some((row, "Show details".into())),
        }
    }

    pub fn publisher(info: &ProcessInfo) -> String {
        if !info.publisher.is_empty() {
            info.publisher.clone()
        } else if !info.path.is_empty() {
            info.path.clone()
        } else {
            "Unknown publisher".into()
        }
    }

    pub fn user(info: &ProcessInfo) -> String {
        if info.user.is_empty() {
            "system".into()
        } else {
            info.user.clone()
        }
    }

    fn lines(groups: &Groups, collapsed: &HashSet<String>) -> Vec<Line> {
        let mut lines = vec![];
        for kind in 1..=SECTIONS.len() {
            let members = || {
                groups
                    .iter()
                    .enumerate()
                    .filter(move |(_, group)| group.0 == kind)
            };
            let count = members().map(|(_, group)| group.1.len()).sum();
            if count == 0 {
                continue;
            }
            lines.push(Line::Section { kind, count });
            for (group, (_, processes)) in members() {
                if processes.len() == 1 {
                    lines.push(Line::Process {
                        group,
                        member: 0,
                        nested: false,
                    });
                    continue;
                }
                let key = ProcessesViewModel::group_key(kind, &processes[0].info.name);
                let expanded = !collapsed.contains(&key);
                lines.push(Line::Group { group, expanded });
                if expanded {
                    lines.extend((0..processes.len()).map(|member| Line::Process {
                        group,
                        member,
                        nested: true,
                    }));
                }
            }
        }
        lines
    }

    fn current(&self) -> (std::rc::Rc<Groups>, Vec<Line>) {
        let groups = self.vm.groups.get().0;
        let lines = Self::lines(&groups, &self.vm.collapsed.get());
        (groups, lines)
    }

    fn columns(&self) -> Vec<Slot> {
        let width = (self.bounds.size().width() - ScrollBar::SIZE).max(0.);
        let widths = self.vm.widths.get();
        let total: f32 = COLUMNS.iter().map(|&(_, index, _)| widths[index]).sum();
        let scale = width / total;
        // Columns keep their minimum widths; Name takes what is left.
        let sizes: Vec<f32> = COLUMNS
            .iter()
            .map(|&(_, index, _)| (widths[index] * scale).max(ProcessesViewModel::COLUMNS[index].2))
            .collect();
        let name = (width - sizes[1..].iter().sum::<f32>()).max(ProcessesViewModel::COLUMNS[1].2);
        let mut x = self.bounds.origin().x();
        sizes
            .into_iter()
            .enumerate()
            .map(|(column, size)| {
                let size = if column == 0 { name } else { size };
                let slot = Slot {
                    column,
                    x,
                    width: size,
                };
                x += size;
                slot
            })
            .collect()
    }

    fn body(&self) -> Result<Rect, GafError> {
        rect(
            self.bounds.origin().x(),
            self.bounds.origin().y() + HEADER,
            self.bounds.size().width(),
            self.bounds.size().height() - HEADER,
        )
    }

    fn height(lines: &[Line]) -> f32 {
        lines.iter().map(Line::height).sum()
    }

    fn scroll_bar(&self, lines: &[Line]) -> Result<Option<ScrollBar>, GafError> {
        ScrollBar::new(
            self.body()?,
            Self::height(lines),
            self.scroll.get(),
            false,
            false,
        )
    }

    fn clamp(&self, lines: &[Line]) -> Result<(), GafError> {
        let limit = (Self::height(lines) - self.body()?.size().height()).max(0.);
        self.scroll.set(self.scroll.get().clamp(0., limit));
        Ok(())
    }

    /// The lines at least partly in view, with their top edges.
    fn visible<'a>(&self, lines: &'a [Line]) -> Vec<(&'a Line, f32)> {
        let Ok(body) = self.body() else {
            return Vec::new();
        };
        let top = body.origin().y();
        let bottom = top + body.size().height();
        let mut y = top - self.scroll.get();
        let mut visible = Vec::new();
        for line in lines {
            if y >= bottom {
                break;
            }
            if y + line.height() > top {
                visible.push((line, y));
            }
            y += line.height();
        }
        visible
    }

    fn line_at<'a>(&self, lines: &'a [Line], point: Point) -> Option<&'a Line> {
        if !self.body().ok()?.contains(point) {
            return None;
        }
        self.visible(lines)
            .into_iter()
            .find(|(line, y)| point.y() >= *y && point.y() < *y + line.height())
            .map(|(line, _)| line)
    }

    fn pid_of(groups: &Groups, line: &Line) -> Option<u32> {
        match *line {
            Line::Section { .. } => None,
            Line::Group { group, .. } => Some(groups[group].1[0].info.pid),
            Line::Process { group, member, .. } => Some(groups[group].1[member].info.pid),
        }
    }

    /// The column whose right edge is under `point`, in the header.
    fn resize_handle(&self, point: Point) -> Option<usize> {
        let top = self.bounds.origin().y();
        if point.y() < top || point.y() >= top + HEADER {
            return None;
        }
        self.columns()
            .into_iter()
            .find(|slot| (point.x() - (slot.x + slot.width)).abs() <= 4.)
            .map(|slot| slot.column)
    }

    fn move_selection(&self, delta: isize) -> Result<bool, GafError> {
        let (groups, lines) = self.current();
        let ids: Vec<(u32, usize)> = lines
            .iter()
            .enumerate()
            .filter_map(|(index, line)| Self::pid_of(&groups, line).map(|pid| (pid, index)))
            .collect();
        let Some(last) = ids.len().checked_sub(1) else {
            return Ok(true);
        };
        let current = self
            .vm
            .selected
            .get()
            .and_then(|pid| ids.iter().position(|(other, _)| *other == pid));
        let next = match current {
            Some(index) => index.saturating_add_signed(delta).min(last),
            None if delta < 0 => last,
            None => 0,
        };
        let (pid, line) = ids[next];
        self.vm.select(pid);
        let top: f32 = lines[..line].iter().map(Line::height).sum();
        let body = self.body()?.size().height();
        if top < self.scroll.get() {
            self.scroll.set(top);
        } else if top + ROW > self.scroll.get() + body {
            self.scroll.set(top + ROW - body);
        }
        self.clamp(&lines)?;
        Ok(true)
    }

    fn scroll_by(&self, amount: f32) -> Result<bool, GafError> {
        let before = self.scroll.get();
        self.scroll.set(before + amount);
        self.clamp(&self.current().1)?;
        Ok(before != self.scroll.get())
    }

    fn paint_header(
        &self,
        context: &mut RenderContext,
        palette: &FluentPalette,
        columns: &[Slot],
    ) -> Result<(), GafError> {
        let top = self.bounds.origin().y();
        let percents = self.vm.monitor.metric_percents();
        for slot in columns {
            let (title, index, right) = COLUMNS[slot.column];
            let sorted = self.vm.sort.get().filter(|&(column, _)| column == index);
            context.fill_rect(
                rect(slot.x + slot.width - 1., top, 1., HEADER)?,
                palette.divider,
            );
            let total = match title {
                "CPU" => Some(percents[0]),
                "GPU" => Some(percents[1]),
                "Memory" => Some(percents[2]),
                "Disk" => Some(percents[3]),
                "Network" => Some(percents[4]),
                _ => None,
            };
            if let Some(total) = total {
                text_right(
                    context,
                    slot.x + slot.width - 10.,
                    top + 17.,
                    &format!("{total:.0}%"),
                    18.,
                    TextStyle::STRONG,
                    palette.text,
                )?;
            }
            let label_y = top + 39.;
            let mark = sorted.map_or(0., |_| 16.);
            let end = slot.x + slot.width - 10.;
            if right {
                text_right(
                    context,
                    end - mark,
                    label_y,
                    title,
                    12.,
                    TextStyle::BODY,
                    palette.text_secondary,
                )?;
            } else {
                draw(
                    context,
                    slot.x + 12.,
                    label_y,
                    title,
                    12.,
                    TextStyle::BODY,
                    palette.text_secondary,
                )?;
            }
            if let Some((_, descending)) = sorted {
                let x = if right {
                    end - 5.
                } else {
                    slot.x + 22. + TextMeasure::width(title, 12., TextStyle::BODY)
                };
                let icon = if descending {
                    "chevron-down"
                } else {
                    "chevron-up"
                };
                glyph(context, x, label_y, icon, 10., palette.text)?;
            }
        }
        context.fill_rect(
            rect(
                self.bounds.origin().x(),
                top + HEADER - 1.,
                self.bounds.size().width(),
                1.,
            )?,
            palette.divider,
        );
        Ok(())
    }

    /// Accent shading, stronger for heavier load.
    fn heat(palette: &FluentPalette, load: f32) -> Color {
        let load = load.clamp(0., 1.).sqrt();
        let [red, green, blue, _] = palette.accent.channels();
        Color::rgba(red, green, blue, (10. + 100. * load).round() as u8)
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_cells(
        &self,
        context: &mut RenderContext,
        palette: &FluentPalette,
        columns: &[Slot],
        y: f32,
        members: &[ProcessRow],
        kind: usize,
    ) -> Result<(), GafError> {
        let middle = y + ROW / 2.;
        let cpu: f32 = members.iter().map(|row| row.metrics.cpu_percent).sum();
        let gpu: f32 = members.iter().map(|row| row.metrics.gpu_percent).sum();
        let memory: u64 = members.iter().map(|row| row.metrics.memory_bytes).sum();
        let disk: u64 = members
            .iter()
            .map(|row| row.metrics.disk_read_bytes + row.metrics.disk_written_bytes)
            .sum();
        let first = &members[0].info;
        let single = members.len() == 1;
        for slot in columns.iter().skip(1) {
            let (text, load) = match COLUMNS[slot.column].0 {
                "Type" => (
                    match kind {
                        1 => "App",
                        2 => "Background",
                        _ => "Windows",
                    }
                    .to_owned(),
                    None,
                ),
                "CPU" => (format!("{cpu:.1}%"), Some(cpu / 20.)),
                "GPU" => (format!("{gpu:.1}%"), Some(gpu / 20.)),
                "Memory" => (
                    fmt::bytes_precise(memory),
                    Some(memory as f32 / (2. * 1024. * 1024. * 1024.)),
                ),
                "Disk" => (
                    fmt::bytes_rate(disk),
                    Some(disk as f32 / (10. * 1024. * 1024.)),
                ),
                "Network" => ("0 Mbps".to_owned(), None),
                "PID" if single => (first.pid.to_string(), None),
                "User" if single => (Self::user(first), None),
                _ => (String::new(), None),
            };
            if let Some(load) = load {
                context.fill_rect(
                    rect(slot.x, y, slot.width - 1., ROW - 1.)?,
                    Self::heat(palette, load),
                );
            }
            let shown = fit(&text, TABLE_TEXT, TextStyle::BODY, slot.width - 20.);
            if COLUMNS[slot.column].2 {
                text_right(
                    context,
                    slot.x + slot.width - 10.,
                    middle,
                    &shown,
                    TABLE_TEXT,
                    TextStyle::BODY,
                    palette.text,
                )?;
            } else {
                draw(
                    context,
                    slot.x + 12.,
                    middle,
                    &shown,
                    TABLE_TEXT,
                    TextStyle::BODY,
                    palette.text_secondary,
                )?;
            }
        }
        Ok(())
    }

    /// The icon, name and second line of a row's first column.
    #[allow(clippy::too_many_arguments)]
    fn paint_name(
        &self,
        context: &mut RenderContext,
        palette: &FluentPalette,
        slot: Slot,
        y: f32,
        members: &[ProcessRow],
        indent: f32,
        detail: &str,
    ) -> Result<(), GafError> {
        let middle = y + ROW / 2.;
        let x = slot.x + 36. + indent;
        let icon = members
            .iter()
            .find_map(|row| row.info.icon_data_url.as_ref())
            .and_then(|url| self.vm.monitor.icon(url));
        match icon {
            Some(icon) => context.draw_image(rect(x, middle - 9., 18., 18.)?, icon),
            None => glyph(
                context,
                x + 9.,
                middle,
                "window",
                14.,
                palette.text_tertiary,
            )?,
        }
        let text_x = x + 28.;
        let width = slot.x + slot.width - text_x - 8.;
        if width <= 0. {
            return Ok(());
        }
        let name = fit(&members[0].info.name, TABLE_TEXT, TextStyle::BODY, width);
        draw(
            context,
            text_x,
            middle - 8.,
            &name,
            TABLE_TEXT,
            TextStyle::BODY,
            palette.text,
        )?;
        let detail = fit(detail, 11., TextStyle::BODY, width);
        draw(
            context,
            text_x,
            middle + 9.,
            &detail,
            11.,
            TextStyle::BODY,
            palette.text_secondary,
        )
    }

    fn paint_line(
        &self,
        context: &mut RenderContext,
        palette: &FluentPalette,
        columns: &[Slot],
        groups: &Groups,
        line: &Line,
        y: f32,
    ) -> Result<(), GafError> {
        let width = self.bounds.size().width() - ScrollBar::SIZE;
        let row = rect(self.bounds.origin().x(), y, width, line.height())?;
        let selected_pid = self.vm.selected.get();
        let (members, indent, kind, detail) = match *line {
            Line::Section { kind, count } => {
                return draw(
                    context,
                    row.origin().x() + 12.,
                    y + SECTION / 2. + 2.,
                    &format!("{} ({count})", SECTIONS[kind - 1]),
                    14.,
                    TextStyle::STRONG,
                    palette.accent_text,
                );
            }
            Line::Group { group, .. } => {
                let (kind, members) = &groups[group];
                let detail = format!(
                    "{} · {} processes",
                    Self::publisher(&members[0].info),
                    members.len()
                );
                (&members[..], 0., *kind, detail)
            }
            Line::Process {
                group,
                member,
                nested,
            } => {
                let (_, members) = &groups[group];
                let row = &members[member];
                (
                    &members[member..=member],
                    if nested { 24. } else { 0. },
                    ProcessesViewModel::category(&row.info),
                    Self::publisher(&row.info),
                )
            }
        };
        let selected = match line {
            Line::Group { expanded, .. } => {
                !expanded && members.iter().any(|row| selected_pid == Some(row.info.pid))
            }
            _ => selected_pid == Some(members[0].info.pid),
        };
        if selected {
            let [red, green, blue, _] = palette.accent.channels();
            context.fill_rect(row, Color::rgba(red, green, blue, 0x38));
        } else if self.hovered.is_some_and(|point| row.contains(point)) {
            context.fill_rect(row, palette.subtle_hover);
        }
        self.paint_cells(context, palette, columns, y, members, kind)?;
        if let Line::Group { expanded, .. } = line {
            glyph(
                context,
                row.origin().x() + CHEVRON_X,
                y + ROW / 2.,
                if *expanded {
                    "chevron-down"
                } else {
                    "chevron-right"
                },
                10.,
                palette.text_secondary,
            )?;
        }
        if let Some(name) = columns.first() {
            self.paint_name(context, palette, *name, y, members, indent, &detail)?;
        }
        if selected && self.focused && context.focus_visible() {
            context.draw_surface(
                row,
                CornerRadii::all(4.),
                Color::default(),
                palette.focus,
                1.,
            );
        }
        Ok(())
    }

    fn press(&mut self, point: Point, dragging: bool) -> Result<bool, GafError> {
        let (groups, lines) = self.current();
        if let Some(bar) = self
            .scroll_bar(&lines)?
            .filter(|bar| bar.track().contains(point))
        {
            let grab = bar.grab(point);
            self.scroll.set(bar.seek(point, grab));
            if dragging {
                self.grab = Some(grab);
            }
            return Ok(true);
        }
        if let Some(column) = self.resize_handle(point) {
            if dragging {
                let index = COLUMNS[column].1;
                self.vm.begin_resize(index);
                self.resize = Some((index, point.x()));
            }
            return Ok(true);
        }
        if point.y() < self.bounds.origin().y() + HEADER {
            // A press on a header passes, so that the click arrives to sort.
            if dragging {
                return Ok(false);
            }
            if let Some(slot) = self
                .columns()
                .into_iter()
                .find(|slot| point.x() >= slot.x && point.x() < slot.x + slot.width)
            {
                let index = COLUMNS[slot.column].1;
                self.vm.sort.set(next_sort(self.vm.sort.get(), index));
            }
            return Ok(true);
        }
        let Some(line) = self.line_at(&lines, point) else {
            return Ok(true);
        };
        let chevron = point.x() < self.bounds.origin().x() + CHEVRON_X + 12.;
        if let Line::Group { group, .. } = *line {
            if chevron {
                let (kind, members) = &groups[group];
                self.vm
                    .toggle_group(&ProcessesViewModel::group_key(*kind, &members[0].info.name));
                return Ok(true);
            }
        }
        if let Some(pid) = Self::pid_of(&groups, line) {
            self.vm.select(pid);
        }
        Ok(true)
    }
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Result<Rect, GafError> {
    Rect::new(Point::new(x, y)?, Size::new(width.max(0.), height.max(0.))?)
}

fn text_right(
    context: &mut RenderContext,
    right: f32,
    middle: f32,
    text: &str,
    size: f32,
    style: TextStyle,
    color: Color,
) -> Result<(), GafError> {
    let x = right - TextMeasure::width(text, size, style);
    draw(context, x, middle, text, size, style, color)
}

impl Control for ProcessTable {
    fn measure(&self, available: Size) -> Result<Size, GafError> {
        Ok(available)
    }

    fn arrange(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn paint(&self, context: &mut RenderContext) -> Result<(), GafError> {
        if self.bounds.size().height() <= HEADER {
            return Ok(());
        }
        let palette = FluentPalette::of(&self.theme);
        let (groups, lines) = self.current();
        self.clamp(&lines)?;
        let columns = self.columns();
        if self.resize.is_some()
            || self
                .hovered
                .is_some_and(|point| self.resize_handle(point).is_some())
        {
            context.set_resize_cursor_area(self.bounds, ResizeAxis::Horizontal);
        }
        let mut clip = context.push_clip(self.bounds);
        self.paint_header(&mut clip, &palette, &columns)?;
        let body = self.body()?;
        let mut clip = clip.push_clip(body);
        for (line, y) in self.visible(&lines) {
            self.paint_line(&mut clip, &palette, &columns, &groups, line, y)?;
        }
        if lines.is_empty() {
            draw(
                &mut clip,
                body.origin().x() + 16.,
                body.origin().y() + 28.,
                "No matching processes",
                14.,
                TextStyle::BODY,
                palette.text_secondary,
            )?;
        }
        if let Some(bar) = self.scroll_bar(&lines)? {
            let over = self.grab.is_some()
                || self
                    .hovered
                    .is_some_and(|point| bar.track().contains(point));
            bar.paint(&mut clip, &palette, over)?;
        }
        Ok(())
    }

    fn focusable(&self) -> bool {
        true
    }

    fn focus_changed(&mut self, focused: bool) {
        self.focused = focused;
    }

    fn hover_changed(&mut self, position: Option<Point>) -> bool {
        mem::replace(&mut self.hovered, position) != position
    }

    fn on_event(&mut self, event: &InputEvent, phase: EventPhase) -> Result<bool, GafError> {
        if phase != EventPhase::Target {
            return Ok(false);
        }
        let page = self.body()?.size().height();
        match event {
            InputEvent::PointerPressed(point) if self.bounds.contains(*point) => {
                self.press(*point, true)
            }
            InputEvent::ActivateAt(point) if self.bounds.contains(*point) => {
                self.press(*point, false)
            }
            InputEvent::PointerMoved(point) => {
                if let Some((column, start)) = self.resize {
                    self.vm.resize_column(column, point.x() - start);
                    return Ok(true);
                }
                let lines = self.current().1;
                match (self.grab, self.scroll_bar(&lines)?) {
                    (Some(grab), Some(bar)) => {
                        self.scroll.set(bar.seek(*point, grab));
                        Ok(true)
                    }
                    _ => Ok(false),
                }
            }
            InputEvent::PointerReleased(_) | InputEvent::PointerCancelled => {
                let resized = self.resize.take().is_some();
                Ok(self.grab.take().is_some() || resized)
            }
            InputEvent::ContextRequested(point) => {
                // Select the row, then let the surrounding menu open.
                let (groups, lines) = self.current();
                if let Some(pid) = self
                    .line_at(&lines, *point)
                    .and_then(|line| Self::pid_of(&groups, line))
                {
                    self.vm.select(pid);
                }
                Ok(false)
            }
            InputEvent::ScrollAt { delta, .. } => self.scroll_by(match delta {
                ScrollDelta::Lines(lines) => *lines as f32 * ROW * 3.,
                ScrollDelta::Pixels(pixels) => *pixels as f32,
                ScrollDelta::Pages(pages) => *pages as f32 * page,
            }),
            InputEvent::Scroll(action) => match action {
                ScrollAction::PageUp => self.scroll_by(-page),
                ScrollAction::PageDown => self.scroll_by(page),
                ScrollAction::Start => self.scroll_by(-f32::MAX / 4.),
                ScrollAction::End => self.scroll_by(f32::MAX / 4.),
                ScrollAction::Up => self.scroll_by(-ROW),
                ScrollAction::Down => self.scroll_by(ROW),
                _ => Ok(false),
            },
            InputEvent::EditKey { key, .. } => match key {
                EditKey::Up => self.move_selection(-1),
                EditKey::Down => self.move_selection(1),
                EditKey::Home => self.move_selection(isize::MIN + 1),
                EditKey::End => self.move_selection(isize::MAX),
                _ => Ok(false),
            },
            InputEvent::Accelerator(key) if key == "Delete" && self.focused => {
                if let Some(row) = self.vm.selected_process() {
                    self.vm.request_kill(row.info.pid, &row.info.name);
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn semantics(&self) -> Option<(SemanticRole, &str)> {
        Some((SemanticRole::List, "Processes"))
    }

    fn semantic_items(&self) -> Vec<SemanticItem> {
        let (groups, lines) = self.current();
        let selected = self.vm.selected.get();
        self.visible(&lines)
            .into_iter()
            .filter_map(|(line, y)| {
                let pid = Self::pid_of(&groups, line)?;
                let name = match *line {
                    Line::Group { group, .. } => groups[group].1[0].info.name.clone(),
                    Line::Process { group, member, .. } => {
                        groups[group].1[member].info.name.clone()
                    }
                    Line::Section { .. } => return None,
                };
                let bounds =
                    rect(self.bounds.origin().x(), y, self.bounds.size().width(), ROW).ok()?;
                let key = match line {
                    Line::Group { .. } => u64::from(pid) | 1 << 40,
                    _ => u64::from(pid),
                };
                Some(SemanticItem::new(
                    StableId::new(key),
                    name,
                    bounds,
                    selected == Some(pid),
                ))
            })
            .collect()
    }

    fn activate_semantic_item(&mut self, key: StableId) -> Result<bool, GafError> {
        self.vm.select((key.get() & u64::from(u32::MAX)) as u32);
        Ok(true)
    }
}
