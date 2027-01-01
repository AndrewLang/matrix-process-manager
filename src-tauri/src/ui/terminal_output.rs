#[derive(Clone, Debug)]
pub struct Span {
    pub text: String,
    pub color: u32,
    pub bold: bool,
}

pub type Line = Vec<Span>;

pub struct Screen {
    parser: vt100::Parser,
    cursor: Option<(usize, u16)>,
}

impl Screen {
    pub fn new(cols: u16, rows: u16, history: usize) -> Self {
        Self {
            parser: vt100::Parser::new(rows, cols, history),
            cursor: None,
        }
    }

    pub fn process(&mut self, text: &str) {
        self.parser.process(text.as_bytes());
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.parser.screen_mut().set_size(rows, cols);
    }

    pub fn cursor(&self) -> Option<(usize, u16)> {
        self.cursor
    }

    pub fn lines(&mut self) -> Vec<Line> {
        let screen = self.parser.screen_mut();
        let (rows, cols) = screen.size();
        let (cursor_row, cursor_col) = screen.cursor_position();
        self.cursor = None;
        screen.set_scrollback(usize::MAX);
        let mut offset = screen.scrollback();
        let mut lines = vec![];
        loop {
            let count = if offset == 0 {
                usize::from(rows)
            } else {
                offset.min(usize::from(rows))
            };
            for (index, row) in screen.rows_formatted(0, cols).take(count).enumerate() {
                let text = String::from_utf8_lossy(&row);
                if offset == 0 && index == usize::from(cursor_row) && !screen.hide_cursor() {
                    self.cursor = Some((lines.len(), cursor_col));
                }
                if !strip_ansi_escapes::strip_str(&text).contains("__PRISM_EXIT:") {
                    lines.push(parse(&text).into_iter().next().unwrap_or_default());
                }
            }
            if offset == 0 {
                break;
            }
            offset = offset.saturating_sub(count);
            screen.set_scrollback(offset);
        }
        while lines.last().is_some_and(Vec::is_empty)
            && self.cursor.is_none_or(|(row, _)| lines.len() > row + 1)
        {
            lines.pop();
        }
        lines
    }
}

const COLORS: [u32; 16] = [
    0x18232e, 0xff4b43, 0x22ce74, 0xffc528, 0x1790ff, 0x9b4dff, 0x31c7d9, 0xdce7f0, 0x8fa2b3,
    0xff7770, 0x65e39f, 0xffdc7a, 0x6bbaff, 0xc18aff, 0x79e0eb, 0xffffff,
];

pub fn parse(text: &str) -> Vec<Line> {
    let mut lines = vec![];
    let mut line = vec![];
    let mut pending = String::new();
    let mut color = 0xdce7f0;
    let mut bold = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\x1b' => {
                flush(&mut line, &mut pending, color, bold);
                match chars.next() {
                    Some('[') => {
                        let mut parameters = String::new();
                        for ch in chars.by_ref() {
                            if ('@'..='~').contains(&ch) {
                                if ch == 'm' {
                                    sgr(&parameters, &mut color, &mut bold);
                                }
                                break;
                            }
                            parameters.push(ch);
                        }
                    }
                    Some(']') => {
                        while let Some(ch) = chars.next() {
                            if ch == '\x07' || ch == '\x1b' && chars.peek() == Some(&'\\') {
                                if ch == '\x1b' {
                                    chars.next();
                                }
                                break;
                            }
                        }
                    }
                    _ => {}
                }
            }
            '\n' => {
                flush(&mut line, &mut pending, color, bold);
                push_line(&mut lines, std::mem::take(&mut line));
            }
            '\r' => {}
            '\x08' => {
                pending.pop();
            }
            '\t' => pending.push_str("    "),
            ch if !ch.is_control() => pending.push(ch),
            _ => {}
        }
    }
    flush(&mut line, &mut pending, color, bold);
    if !line.is_empty() {
        push_line(&mut lines, line);
    }
    lines
}

pub fn plain(lines: &[Line]) -> String {
    lines
        .iter()
        .map(|line| {
            line.iter()
                .map(|span| span.text.as_str())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn flush(line: &mut Line, pending: &mut String, color: u32, bold: bool) {
    if !pending.is_empty() {
        line.push(Span {
            text: std::mem::take(pending),
            color,
            bold,
        });
    }
}

fn push_line(lines: &mut Vec<Line>, line: Line) {
    let text: String = line.iter().map(|span| span.text.as_str()).collect();
    if !text.contains("__PRISM_EXIT:") {
        lines.push(line);
    }
}

fn sgr(parameters: &str, color: &mut u32, bold: &mut bool) {
    let codes: Vec<_> = parameters
        .split(';')
        .map(|value| value.parse::<u16>().unwrap_or(0))
        .collect();
    let mut index = 0;
    while index < codes.len() {
        match codes[index] {
            0 => {
                *color = 0xdce7f0;
                *bold = false;
            }
            1 => *bold = true,
            22 => *bold = false,
            30..=37 => *color = COLORS[(codes[index] - 30) as usize],
            90..=97 => *color = COLORS[(codes[index] - 90 + 8) as usize],
            39 => *color = 0xdce7f0,
            38 if codes.get(index + 1) == Some(&2) && index + 4 < codes.len() => {
                *color = (u32::from(codes[index + 2].min(255)) << 16)
                    | (u32::from(codes[index + 3].min(255)) << 8)
                    | u32::from(codes[index + 4].min(255));
                index += 4;
            }
            38 if codes.get(index + 1) == Some(&5) && index + 2 < codes.len() => {
                *color = indexed_color(codes[index + 2].min(255) as u8);
                index += 2;
            }
            _ => {}
        }
        index += 1;
    }
}

fn indexed_color(index: u8) -> u32 {
    match index {
        0..=15 => COLORS[index as usize],
        16..=231 => {
            let value = index - 16;
            let component = |value: u8| {
                if value == 0 {
                    0
                } else {
                    u32::from(value) * 40 + 55
                }
            };
            (component(value / 36) << 16) | (component(value / 6 % 6) << 8) | component(value % 6)
        }
        _ => {
            let value = u32::from(index - 232) * 10 + 8;
            value << 16 | value << 8 | value
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_ansi_colors_bold_and_unicode() {
        let lines = parse("plain \x1b[1;31mred\x1b[0m normal\n\x1b[38;2;1;2;3mRGB");
        assert_eq!(lines[0][1].color, 0xff4b43);
        assert!(lines[0][1].bold);
        assert_eq!(lines[0][2].color, 0xdce7f0);
        assert_eq!(lines[1][0].color, 0x010203);
        assert_eq!(plain(&lines), "plain red normal\nRGB");
    }

    #[test]
    fn strips_control_sequences_markers_and_partial_osc() {
        assert_eq!(
            plain(&parse("\x1b]0;title\x07hello\n__PRISM_EXIT:1:0\nworld")),
            "hello\nworld"
        );
        assert_eq!(plain(&parse("before\x1b]0;incomplete")), "before");
        assert_eq!(plain(&parse("\x1b[38;5;196mred")), "red");
    }

    #[test]
    fn terminal_screen_preserves_cursor_moves_split_sequences_and_scrollback() {
        let mut screen = Screen::new(40, 2, 10);
        screen.process("wrong\r\x1b[2Kright\r\n\x1b[");
        screen.process("31mred\x1b[0m\r\nlast");
        let lines = screen.lines();
        assert_eq!(plain(&lines), "right\nred\nlast");
        assert_eq!(lines[1][0].color, 0xff4b43);
        screen.resize(50, 3);
        screen.process("\r\x1b[2Kdone");
        assert!(plain(&screen.lines()).ends_with("done"));
    }
}
