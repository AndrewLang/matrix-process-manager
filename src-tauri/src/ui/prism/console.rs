use super::common::*;
use super::*;
use crate::command_knowledge::models::*;
use crate::terminal::models::*;
use crate::ui::settings::Settings;
use crate::ui::terminal_output::{self, Screen};
use crate::ui::theme::*;
use gpui_component::input::{Input, InputEvent, InputState};
use std::{sync::mpsc, time::Instant};

pub struct Session {
    info: TerminalStartResponse,
    title: String,
    output: String,
    running: bool,
    receiver: mpsc::Receiver<TerminalOutputEvent>,
    input: mpsc::Sender<String>,
    lines: Vec<terminal_output::Line>,
    screen: Screen,
}

#[derive(Clone)]
struct TabDrag {
    id: String,
    title: String,
}

impl Render for TabDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(10.))
            .py(px(6.))
            .rounded(px(4.))
            .border_1()
            .border_color(alpha(BLUE, 0.35))
            .bg(alpha(0x0a1621, 0.98))
            .text_color(rgb(0xcbd7e2))
            .child(self.title.clone())
    }
}

pub struct State {
    pub sessions: Vec<Session>,
    pub active: Option<String>,
    pub command: Entity<InputState>,
    pub suggestions: Vec<CommandAutocompleteSuggestion>,
    pub selected: usize,
    pub loading: bool,
    pub generation: u64,
    pub pending: HashMap<i64, Instant>,
    pub split: bool,
    pub size: (u16, u16),
    pub cell_width: f32,
    pub focus: FocusHandle,
    pub scroll: ScrollHandle,
    pub shell: TerminalShell,
    pub starting: bool,
    pub counter: usize,
    pub last_command: String,
    pub last_index: Instant,
}

impl State {
    pub fn new(settings: &Settings, window: &mut Window, cx: &mut Context<Prism>) -> Self {
        Self {
            sessions: vec![],
            active: None,
            command: cx.new(|cx| InputState::new(window, cx).placeholder("Enter command")),
            suggestions: vec![],
            selected: 0,
            loading: false,
            generation: 0,
            pending: HashMap::new(),
            split: false,
            size: (120, 30),
            cell_width: 7.2,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            shell: shell_from_setting(&settings.terminal_shell),
            starting: false,
            counter: 0,
            last_command: String::new(),
            last_index: Instant::now(),
        }
    }
}

pub fn shell_from_setting(value: &str) -> TerminalShell {
    match value {
        "powerShell" => TerminalShell::PowerShell,
        "cmd" => TerminalShell::Cmd,
        "zsh" => TerminalShell::Zsh,
        "bash" => TerminalShell::Bash,
        _ if cfg!(windows) => TerminalShell::PowerShell,
        _ => TerminalShell::Zsh,
    }
}

fn shell_label(shell: TerminalShell) -> &'static str {
    match shell {
        TerminalShell::PowerShell => "PowerShell",
        TerminalShell::Cmd => "CMD",
        TerminalShell::Zsh => "zsh",
        TerminalShell::Bash => "bash",
    }
}

fn shell_options() -> Vec<TerminalShell> {
    if cfg!(windows) {
        vec![TerminalShell::PowerShell, TerminalShell::Cmd]
    } else {
        vec![TerminalShell::Zsh, TerminalShell::Bash]
    }
}

pub fn subscribe(input: &Entity<InputState>, window: &mut Window, cx: &mut Context<Prism>) -> Subscription {
    cx.subscribe_in(input, window, |this, input, event: &InputEvent, window, cx| {
        match event {
            InputEvent::PressEnter { .. } => this.submit_command(window, cx),
            InputEvent::Change if this.settings.command_intelligence => {
                let query = input.read(cx).value().to_string();
                this.console.generation += 1;
                let generation = this.console.generation;
                let delay = this.settings.autocomplete_delay_ms;
                this.console.loading = true;
                cx.spawn(async move |view, cx| {
                    cx.background_executor().timer(Duration::from_millis(delay)).await;
                    let _ = view.update(cx, |this, cx| {
                        if this.console.generation != generation {
                            return;
                        }
                        if query.trim().is_empty() {
                            this.console.suggestions.clear();
                            this.console.loading = false;
                            cx.notify();
                            return;
                        }
                        let text = query.clone();
                        this.job_result(
                            cx,
                            move |state| {
                                commands::autocomplete_commands(
                                    &state,
                                    CommandAutocompleteRequest { query: text, limit: Some(8) },
                                )
                            },
                            move |this, result, cx| {
                                if this.console.generation == generation {
                                    this.console.loading = false;
                                    this.console.suggestions = result.unwrap_or_default();
                                    this.console.selected = 0;
                                }
                                cx.notify();
                            },
                        );
                    });
                })
                .detach();
            }
            _ => {}
        }
    })
}

impl Prism {
    pub(super) fn start_terminal(&mut self, cx: &mut Context<Self>) {
        if self.console.starting {
            return;
        }
        self.console.starting = true;
        let shell = self.console.shell;
        let (output, receiver) = mpsc::channel();
        let (input, input_receiver) = mpsc::channel::<String>();
        let (cols, rows) = self.console.size;
        self.job_result(
            cx,
            move |state| {
                let info = commands::start_terminal_session(
                    &state,
                    output.clone(),
                    TerminalStartRequest { shell, working_directory: None, cols: Some(cols), rows: Some(rows) },
                )?;
                let writer_state = state.clone();
                let session_id = info.session_id.clone();
                let spawned = std::thread::Builder::new().name("terminal-input".into()).spawn(move || {
                    for input in input_receiver {
                        if let Err(error) = commands::write_terminal_input(
                            &writer_state,
                            TerminalWriteRequest { session_id: session_id.clone(), input },
                        ) {
                            eprintln!("{}: {}", error.code, error.message);
                            if let Err(report) = output.send(TerminalOutputEvent {
                                session_id,
                                stream: TerminalOutputStream::Stderr,
                                data: error.message,
                            }) {
                                eprintln!("Could not report terminal input failure: {report}");
                            }
                            break;
                        }
                    }
                });
                if let Err(error) = spawned {
                    commands::stop_terminal_session(&state, TerminalStopRequest { session_id: info.session_id.clone() })?;
                    return Err(CommandError::terminal_failed(format!("Could not start terminal input worker: {error}")));
                }
                Ok((info, receiver, input))
            },
            |this, result, _| {
                this.console.starting = false;
                match result {
                    Ok((info, receiver, input)) => {
                        this.console.counter += 1;
                        let (cols, rows) = this.console.size;
                        this.console.active = Some(info.session_id.clone());
                        this.console.sessions.push(Session {
                            title: format!("Terminal {}", this.console.counter),
                            info,
                            output: String::new(),
                            running: true,
                            receiver,
                            input,
                            lines: vec![],
                            screen: Screen::new(cols, rows, this.settings.terminal_history_size),
                        });
                    }
                    Err(error) => this.fail(error),
                }
            },
        );
    }

    fn active_session(&self) -> Option<&Session> {
        self.console.sessions.iter().find(|s| Some(&s.info.session_id) == self.console.active.as_ref())
    }

    fn stop_active(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.console.active.clone() {
            let stopped = id.clone();
            self.job(cx, move |state| commands::stop_terminal_session(&state, TerminalStopRequest { session_id: id }), move |this, _, _| {
                if let Some(session) = this.console.sessions.iter_mut().find(|s| s.info.session_id == stopped) {
                    session.running = false;
                }
            });
        }
    }

    fn close_session(&mut self, id: String, cx: &mut Context<Self>) {
        let closed = id.clone();
        self.job(cx, move |state| commands::stop_terminal_session(&state, TerminalStopRequest { session_id: id }), move |this, _, _| {
            this.console.sessions.retain(|s| s.info.session_id != closed);
            if this.console.active.as_deref() == Some(closed.as_str()) {
                this.console.active = this.console.sessions.last().map(|s| s.info.session_id.clone());
            }
        });
    }

    fn write_terminal(&mut self, input: String, cx: &mut Context<Self>) {
        match self.console.sessions.iter().find(|s| Some(&s.info.session_id) == self.console.active.as_ref() && s.running) {
            Some(session) => {
                if let Err(error) = session.input.send(input) {
                    self.fail(CommandError::terminal_failed(format!("Terminal input worker disconnected: {error}")));
                }
            }
            None => self.error = Some("Start a terminal session first.".into()),
        }
        cx.notify();
    }

    fn submit_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let command_line = self.console.command.read(cx).value().to_string();
        if command_line.trim().is_empty() {
            return;
        }
        let Some(session) = self.console.sessions.iter().find(|s| Some(&s.info.session_id) == self.console.active.as_ref() && s.running) else {
            self.error = Some("Start a terminal session first.".into());
            return;
        };
        self.console.last_command = command_line.clone();
        let shell = session.info.shell;
        let input_sender = session.input.clone();
        let request = StartCommandExecutionRequest {
            command_line: command_line.clone(),
            working_directory: Some(session.info.working_directory.clone()),
            shell: Some(format!("{shell:?}")),
        };
        let started = Instant::now();
        if self.settings.command_intelligence {
            self.job(
                cx,
                move |state| {
                    let execution = commands::start_command_execution(&state, request)?;
                    let input = with_marker(&command_line, shell, execution.history_id);
                    if let Err(error) = input_sender.send(input) {
                        commands::finish_command_execution(
                            &state,
                            FinishCommandExecutionRequest { history_id: execution.history_id, exit_code: None, duration_ms: None },
                        )?;
                        return Err(CommandError::terminal_failed(format!("Terminal input worker disconnected: {error}")));
                    }
                    Ok(execution.history_id)
                },
                move |this, id, _| {
                    this.console.pending.insert(id, started);
                },
            );
        } else {
            self.write_terminal(format!("{command_line}\r"), cx);
        }
        self.console.command.update(cx, |input, cx| input.set_value("", window, cx));
        self.console.suggestions.clear();
    }

    fn accept_suggestion(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(suggestion) = self.console.suggestions.get(index) {
            let command = suggestion.command_line.clone();
            self.console.command.update(cx, |input, cx| {
                input.set_value(command, window, cx);
                input.focus(window, cx);
            });
            self.console.suggestions.clear();
            cx.notify();
        }
    }

    pub(super) fn receive_output(&mut self, cx: &mut Context<Self>) {
        let follow = -self.console.scroll.offset().y >= self.console.scroll.max_offset().height - px(2.);
        let mut changed = false;
        for session in &mut self.console.sessions {
            while let Ok(event) = session.receiver.try_recv() {
                match event.stream {
                    TerminalOutputStream::Exit => session.running = false,
                    TerminalOutputStream::Stdout => {
                        session.output.push_str(&event.data);
                        session.screen.process(&event.data);
                    }
                    TerminalOutputStream::Stderr => {
                        session.output.push_str(&format!("\x1b[31m{}\x1b[0m", event.data));
                        session.screen.process(&format!("\x1b[31m{}\x1b[0m", event.data));
                        session.running = false;
                    }
                }
                changed = true;
            }
        }
        if !changed && self.console.pending.is_empty() {
            return;
        }
        let mut completed = vec![];
        for session in &mut self.console.sessions {
            let plain = strip_ansi_escapes::strip_str(&session.output);
            let (_, markers) = consume_markers(&plain);
            completed.extend(markers);
            let lines: Vec<&str> = session.output.split_inclusive('\n').collect();
            session.output = lines[lines.len().saturating_sub(self.settings.terminal_history_size)..].concat();
            session.lines = session.screen.lines();
        }
        for (history_id, exit_code) in completed {
            if let Some(started) = self.console.pending.remove(&history_id) {
                let request = FinishCommandExecutionRequest {
                    history_id,
                    exit_code: Some(exit_code),
                    duration_ms: Some(started.elapsed().as_millis().min(i64::MAX as u128) as i64),
                };
                self.job(cx, move |state| commands::finish_command_execution(&state, request), |_, _, _| {});
            }
        }
        if follow {
            self.console.scroll.scroll_to_bottom();
        }
        cx.notify();
    }

    pub(super) fn run_indexing(&mut self, cx: &mut Context<Self>) {
        self.console.last_index = Instant::now();
        self.job(cx, |state| commands::index_commands(&state), |this, data, _| {
            this.notice = Some(format!("Indexed {} commands from {} applications", data.commands, data.applications));
        });
    }

    pub(super) fn indexing_due(&self) -> bool {
        let period = match self.settings.indexing_schedule.as_str() {
            "hourly" => 3600,
            "daily" => 86400,
            _ => return false,
        };
        self.console.last_index.elapsed().as_secs() >= period
    }

    fn export_session(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.active_session() else {
            self.error = Some("Select a terminal session first.".into());
            return;
        };
        let payload = serde_json::json!({
            "shell": session.info.shell, "workingDirectory": session.info.working_directory,
            "lines": terminal_output::plain(&session.lines).lines().enumerate().map(|(id, text)| serde_json::json!({
                "id": id, "segments": [{"text": text, "color": "text-[#dce7f0]", "bold": false}]
            })).collect::<Vec<_>>(),
        });
        let Some(directory) = dirs::document_dir().or_else(dirs::home_dir) else {
            self.fail(CommandError::terminal_failed("Documents directory is unavailable"));
            return;
        };
        let prompt = cx.prompt_for_new_path(&directory, Some("prism-terminal.json"));
        cx.spawn(async move |view, cx| {
            let result = async {
                if let Some(path) = prompt.await?? {
                    let bytes = serde_json::to_vec_pretty(&payload)?;
                    cx.background_executor().spawn(async move { std::fs::write(path, bytes) }).await?;
                }
                Ok::<_, anyhow::Error>(())
            }
            .await;
            if let Err(error) = result {
                let _ = view.update(cx, |this, cx| {
                    this.fail(CommandError::terminal_failed(error.to_string()));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn import_session(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.console.active.clone() else {
            self.error = Some("Start a session before importing history.".into());
            return;
        };
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import terminal history".into()),
        });
        cx.spawn(async move |view, cx| {
            let result = async {
                let Some(path) = prompt.await??.and_then(|mut paths| paths.pop()) else {
                    return Ok(None);
                };
                let text = cx.background_executor().spawn(async move { std::fs::read_to_string(path) }).await?;
                Ok::<_, anyhow::Error>(Some(import_terminal_text(&text)?))
            }
            .await;
            let _ = view.update(cx, |this, cx| {
                match result {
                    Ok(Some(text)) => {
                        let (cols, rows) = this.console.size;
                        let history = this.settings.terminal_history_size;
                        if let Some(session) = this.console.sessions.iter_mut().find(|s| s.info.session_id == id) {
                            session.screen = Screen::new(cols, rows, history);
                            session.screen.process(&text.replace('\n', "\r\n"));
                            session.lines = session.screen.lines();
                            session.output = text;
                        }
                    }
                    Ok(None) => {}
                    Err(error) => this.fail(CommandError::terminal_failed(error.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn clear_output(&mut self) {
        let (cols, rows) = self.console.size;
        let history = self.settings.terminal_history_size;
        let active = self.console.active.clone();
        if let Some(session) = self.console.sessions.iter_mut().find(|s| Some(&s.info.session_id) == active.as_ref()) {
            session.output.clear();
            session.lines.clear();
            session.screen = Screen::new(cols, rows, history);
        }
    }

    fn update_terminal_geometry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let bounds = window.bounds();
        let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let size = self.settings.terminal_font_size;
        self.console.cell_width = window
            .text_system()
            .shape_line(
                "M".into(),
                px(size),
                &[TextRun {
                    len: 1,
                    font: font(self.settings.terminal_font.clone()),
                    color: rgb(0xdce7f0).into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                }],
                None,
            )
            .width
            .into();
        let mut available = width - self.settings.sidebar_width - 4. - 20. - 24. - 2.;
        if self.console.split {
            available = (available - 8.) / 2.;
        }
        let cols = (available / self.console.cell_width).max(20.) as u16;
        let rows = ((height - 330.) / (size * 1.625)).max(6.) as u16;
        if self.console.size != (cols, rows) {
            self.console.size = (cols, rows);
            for session in &mut self.console.sessions {
                session.screen.resize(cols, rows);
                session.lines = session.screen.lines();
            }
            let ids: Vec<String> = self.console.sessions.iter().filter(|s| s.running).map(|s| s.info.session_id.clone()).collect();
            if !ids.is_empty() {
                self.job(
                    cx,
                    move |state| {
                        for session_id in ids {
                            commands::resize_terminal_session(&state, TerminalResizeRequest { session_id, cols, rows })?;
                        }
                        Ok(())
                    },
                    |_, _, _| {},
                );
            }
        }
    }

    fn output_panel(&self, id: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        let session = self.active_session();
        let mut background = rgb(match self.settings.terminal_theme.as_str() {
            "midnight" => 0x0b1021,
            "slate" => 0x202c38,
            _ => 0x050b12,
        });
        background.a = self.settings.terminal_opacity as f32 / 100.;
        let size = self.settings.terminal_font_size;
        let line_height = size * 1.625;
        let cursor = session.filter(|s| s.running).and_then(|s| s.screen.cursor());
        let style = self.settings.terminal_cursor_style.clone();
        let cell = self.console.cell_width;
        div()
            .id(id)
            .relative()
            .h_full()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(6.))
            .border_1()
            .border_color(border())
            .bg(background)
            .child(
                div()
                    .id((id, 1usize))
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.console.scroll)
                    .p(px(12.))
                    .font_family(self.settings.terminal_font.clone())
                    .text_size(px(size))
                    .line_height(px(line_height))
                    .track_focus(&self.console.focus)
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, _| window.focus(&this.console.focus)))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        let stroke = &event.keystroke;
                        if stroke.key == "f6" || (stroke.key == "k" && (stroke.modifiers.control || stroke.modifiers.platform)) {
                            return;
                        }
                        let input = if stroke.key == "v" && (stroke.modifiers.control || stroke.modifiers.platform) {
                            cx.read_from_clipboard().and_then(|item| item.text())
                        } else {
                            terminal_keystroke(stroke)
                        };
                        if let Some(input) = input {
                            this.write_terminal(input, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .child(match session {
                        Some(session) if !session.lines.is_empty() => div()
                            .flex()
                            .flex_col()
                            .children(session.lines.iter().map(|line| {
                                div().flex().flex_shrink_0().min_h(px(line_height)).children(line.iter().map(|span| {
                                    div()
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .text_color(rgb(span.color))
                                        .font_weight(if span.bold { FontWeight::BOLD } else { FontWeight::NORMAL })
                                        .child(span.text.clone())
                                }))
                            }))
                            .into_any_element(),
                        _ => div()
                            .size_full()
                            .min_h(px(240.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(MUTED))
                            .child("Start a shell to begin.")
                            .into_any_element(),
                    }),
            )
            .when_some(cursor, |panel, (row, col)| {
                panel.child(
                    div()
                        .absolute()
                        .left(px(12. + f32::from(col) * cell))
                        .top(px(12. + row as f32 * line_height + if style == "underline" { line_height - 2. } else { 0. }) + self.console.scroll.offset().y)
                        .w(px(if style == "bar" { 2. } else { cell }))
                        .h(px(if style == "underline" { 2. } else { line_height }))
                        .bg(alpha(CYAN, 0.5)),
                )
            })
    }

    fn console_button(id: &'static str, icon_name: &'static str, label: &'static str) -> Stateful<Div> {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(32.))
            .px(px(8.))
            .rounded(px(4.))
            .border_1()
            .border_color(border())
            .bg(alpha(0xffffff, 0.05))
            .text_color(rgb(0xdfe8f1))
            .cursor_pointer()
            .whitespace_nowrap()
            .hover(|style| style.bg(alpha(0xffffff, 0.09)))
            .child(icon_view(icon_name, 12., rgb(0xdfe8f1)))
            .child(label)
    }

    pub(super) fn render_console(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.update_terminal_geometry(window, cx);
        let running = self.active_session().is_some_and(|s| s.running);
        let status = match self.active_session() {
            Some(session) if session.running => format!("Connected - {}", shell_label(session.info.shell)),
            Some(_) => "Disconnected".to_string(),
            None => "Disconnected".to_string(),
        };
        let shells = shell_options();
        let labels: Vec<&'static str> = shells.iter().map(|s| shell_label(*s)).collect();
        let shell_select = self
            .select("console-shell", shell_label(self.console.shell), &labels, 32., cx, |this, index, cx| {
                if !this.active_session().is_some_and(|s| s.running) {
                    this.console.shell = shell_options()[index];
                }
                this.menu = None;
                cx.notify();
            })
            .when(running, |select| select.opacity(0.56));
        let header = card()
            .flex_none()
            .p(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(page_title("Command Center", "Cross-platform terminal session with streamed output."))
                    .child(
                        div()
                            .ml_auto()
                            .px(px(8.))
                            .py(px(4.))
                            .rounded(px(4.))
                            .bg(alpha(0xffffff, 0.06))
                            .text_size(px(11.))
                            .text_color(rgb(MUTED))
                            .child(status),
                    )
                    .child(shell_select)
                    .child(if running {
                        button("console-stop", None, "Stop")
                            .h(px(32.))
                            .rounded(px(6.))
                            .border_color(alpha(RED, 0.38))
                            .bg(alpha(RED, 0.08))
                            .text_color(rgb(RED))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.stop_active(cx);
                                cx.notify();
                            }))
                            .into_any_element()
                    } else {
                        button("console-start", None, "Start")
                            .h(px(32.))
                            .rounded(px(6.))
                            .border_color(alpha(BLUE, 0.4))
                            .bg(alpha(BLUE, 0.12))
                            .text_color(rgb(0x1d9bff))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.start_terminal(cx);
                                cx.notify();
                            }))
                            .into_any_element()
                    }),
            );
        let many = self.console.sessions.len() > 1;
        let tabs = div().id("console-tabs").flex().flex_1().min_w_0().gap(px(4.)).overflow_x_scroll().children(
            self.console.sessions.iter().enumerate().map(|(index, session)| {
                let id = session.info.session_id.clone();
                let drag = TabDrag { id: id.clone(), title: session.title.clone() };
                let drop_target = id.clone();
                let close_id = id.clone();
                let active = Some(&session.info.session_id) == self.console.active.as_ref();
                div()
                    .id(("console-tab", index))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .h(px(32.))
                    .max_w(px(192.))
                    .px(px(8.))
                    .rounded(px(4.))
                    .border_1()
                    .cursor_pointer()
                    .border_color(if active { alpha(BLUE, 0.35) } else { alpha(0, 0.) })
                    .bg(if active { alpha(BLUE, 0.12) } else { alpha(0, 0.) })
                    .text_color(rgb(0xcbd7e2))
                    .hover(|style| style.bg(alpha(0xffffff, 0.06)))
                    .on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
                    .on_drop(cx.listener(move |this, dragged: &TabDrag, _, cx| {
                        let source = this.console.sessions.iter().position(|s| s.info.session_id == dragged.id);
                        let target = this.console.sessions.iter().position(|s| s.info.session_id == drop_target);
                        if let (Some(source), Some(target)) = (source, target) {
                            let session = this.console.sessions.remove(source);
                            this.console.sessions.insert(target, session);
                            cx.notify();
                        }
                    }))
                    .child(icon_view("terminal", 13., rgb(0xcbd7e2)))
                    .child(div().overflow_hidden().text_ellipsis().whitespace_nowrap().child(session.title.clone()))
                    .child(div().px(px(4.)).rounded(px(4.)).bg(alpha(0xffffff, 0.06)).text_size(px(10.)).text_color(rgb(MUTED)).child("drag"))
                    .when(many, |tab| {
                        tab.child(
                            div()
                                .id(("console-tab-close", index))
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(16.))
                                .rounded(px(4.))
                                .hover(|style| style.bg(alpha(0xffffff, 0.1)))
                                .child("×")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.close_session(close_id.clone(), cx);
                                    cx.stop_propagation();
                                })),
                        )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.console.active = Some(id.clone());
                        cx.notify();
                    }))
            }),
        );
        let toolbar = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(6.))
            .border_1()
            .border_color(border())
            .bg(alpha(0x050b12, 0.7))
            .child(tabs)
            .child(Self::console_button("console-duplicate", "copy", "Duplicate").on_click(cx.listener(|this, _, _, cx| {
                this.start_terminal(cx);
                cx.notify();
            })))
            .child(Self::console_button("console-split", "layout-split", "Split").on_click(cx.listener(|this, _, _, cx| {
                this.console.split = !this.console.split;
                cx.notify();
            })))
            .child(Self::console_button("console-command", "clipboard", "Command").on_click(cx.listener(|this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(this.console.last_command.clone()));
                this.notice = Some("Command copied".into());
                cx.notify();
            })))
            .child(Self::console_button("console-output", "clipboard-data", "Output").on_click(cx.listener(|this, _, _, cx| {
                let text = this.active_session().map(|s| terminal_output::plain(&s.lines)).unwrap_or_default();
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                this.notice = Some("Output copied".into());
                cx.notify();
            })))
            .child(Self::console_button("console-export", "download", "Export").on_click(cx.listener(|this, _, _, cx| {
                this.export_session(cx);
                cx.notify();
            })))
            .child(
                Self::console_button("console-import", "", "Import")
                    .gap(px(0.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.import_session(cx);
                        cx.notify();
                    })),
            )
            .child(Self::console_button("console-clear", "eraser", "Clear").on_click(cx.listener(|this, _, _, cx| {
                this.clear_output();
                cx.notify();
            })));
        let outputs = div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(px(8.))
            .child(self.output_panel("console-output-a", cx))
            .when(self.console.split, |row| row.child(self.output_panel("console-output-b", cx)));
        let suggestions = self.console.suggestions.clone();
        let selected = self.console.selected.min(suggestions.len().saturating_sub(1));
        let popup_panel = (!suggestions.is_empty()).then(|| {
            let active = suggestions[selected].clone();
            let stat = |label: &'static str, value: String| {
                div()
                    .flex_1()
                    .min_w_0()
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(alpha(0xffffff, 0.08))
                    .bg(alpha(0xffffff, 0.05))
                    .child(div().text_size(px(10.)).text_color(rgb(MUTED)).child(label.to_uppercase()))
                    .child(div().mt(px(2.)).overflow_hidden().text_ellipsis().whitespace_nowrap().text_color(rgb(0xe2edf6)).child(value))
            };
            let section = |title: &'static str, rows: Vec<(String, String, u32)>| {
                div()
                    .mt(px(12.))
                    .child(div().mb(px(6.)).text_size(px(10.)).text_color(rgb(MUTED)).child(title.to_uppercase()))
                    .child(div().flex().flex_col().gap(px(6.)).children(rows.into_iter().map(|(name, description, color)| {
                        div()
                            .flex()
                            .gap(px(8.))
                            .px(px(8.))
                            .py(px(6.))
                            .rounded(px(4.))
                            .bg(alpha(0xffffff, 0.05))
                            .child(div().min_w(px(80.)).text_color(rgb(color)).child(name))
                            .child(div().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(description))
                    })))
            };
            let options: Vec<(String, String, u32)> = active
                .options
                .iter()
                .map(|o| {
                    let mut name = o.name.clone();
                    if let Some(short) = &o.short_name {
                        name = format!("{short}, {name}");
                    }
                    if o.takes_value {
                        name.push_str(" <value>");
                    }
                    (name, o.description.clone().unwrap_or_else(|| "No description".into()), 0x8cc8ff)
                })
                .collect();
            let arguments: Vec<(String, String, u32)> = active
                .arguments
                .iter()
                .map(|a| (format!("{}{}", a.name, if a.required { " *" } else { "" }), a.description.clone().unwrap_or_else(|| "No description".into()), 0xffd166))
                .collect();
            div()
                .absolute()
                .bottom(px(48.))
                .left_0()
                .right_0()
                .child(
                    div()
                        .flex()
                        .max_h(px(400.))
                        .overflow_hidden()
                        .rounded(px(6.))
                        .border_1()
                        .border_color(border())
                        .bg(alpha(0x060e16, 0.98))
                        .font_family(mono_family())
                        .occlude()
                        .child(
                            div()
                                .id("suggestion-list")
                                .flex()
                                .flex_col()
                                .w(relative(0.48))
                                .overflow_y_scroll()
                                .border_r_1()
                                .border_color(border())
                                .py(px(4.))
                                .children(suggestions.iter().enumerate().map(|(index, suggestion)| {
                                    let icon_name = suggestion.icon.trim_start_matches("bi ").trim_start_matches("bi-").to_string();
                                    div()
                                        .id(("suggestion", index))
                                        .flex()
                                        .gap(px(8.))
                                        .px(px(10.))
                                        .py(px(8.))
                                        .cursor_pointer()
                                        .when(index == selected, |row| row.bg(alpha(0xffffff, 0.1)))
                                        .hover(|style| style.bg(alpha(0xffffff, 0.08)))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_none()
                                                .items_center()
                                                .justify_center()
                                                .size(px(20.))
                                                .rounded(px(4.))
                                                .border_1()
                                                .border_color(alpha(0xffffff, 0.1))
                                                .bg(alpha(0xffffff, 0.06))
                                                .child(icon_view(&icon_name, 11., rgb(0x8cc8ff))),
                                        )
                                        .child(
                                            div()
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(6.))
                                                        .child(div().overflow_hidden().text_ellipsis().whitespace_nowrap().text_color(rgb(0xe2edf6)).child(suggestion.label.clone()))
                                                        .when(suggestion.frequently_used, |row| row.child(badge("frequent", 0x67df9b)))
                                                        .when(suggestion.recently_used, |row| row.child(badge("recent", 0x8cc8ff))),
                                                )
                                                .child(
                                                    div()
                                                        .mt(px(2.))
                                                        .overflow_hidden()
                                                        .text_ellipsis()
                                                        .whitespace_nowrap()
                                                        .text_size(px(11.))
                                                        .text_color(rgb(MUTED))
                                                        .child(suggestion.description.clone().unwrap_or_else(|| suggestion.command_line.clone())),
                                                ),
                                        )
                                        .on_click(cx.listener(move |this, _, window, cx| this.accept_suggestion(index, window, cx)))
                                })),
                        )
                        .child(
                            div()
                                .id("suggestion-detail")
                                .flex_1()
                                .min_w_0()
                                .overflow_y_scroll()
                                .p(px(12.))
                                .text_size(px(11.))
                                .text_color(rgb(MUTED))
                                .child(div().overflow_hidden().text_ellipsis().whitespace_nowrap().text_size(px(12.)).text_color(rgb(0xe2edf6)).child(active.command_line.clone()))
                                .child(div().mt(px(4.)).child(active.description.clone().unwrap_or_else(|| "No description indexed".into())))
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(8.))
                                        .mt(px(12.))
                                        .child(stat("Usage", active.usage_count.to_string()))
                                        .child(stat("Option", active.options.first().map(|o| o.name.clone()).unwrap_or_else(|| "-".into())))
                                        .child(stat("Argument", active.arguments.first().map(|a| a.name.clone()).unwrap_or_else(|| "-".into()))),
                                )
                                .when(!options.is_empty(), |panel| panel.child(section("Options", options)))
                                .when(!arguments.is_empty(), |panel| panel.child(section("Arguments", arguments)))
                                .child(section(
                                    "Example",
                                    vec![(
                                        active.examples.first().map(|e| e.command_line.clone()).unwrap_or_else(|| active.command_line.clone()),
                                        String::new(),
                                        0xe2edf6,
                                    )],
                                )),
                        ),
                )
        });
        let input_row = div()
            .relative()
            .flex_none()
            .children(popup_panel)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_h(px(40.))
                    .px(px(12.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(border())
                    .bg(alpha(0x050b12, 0.96))
                    .font_family(mono_family())
                    .when(!running, |row| row.opacity(0.6))
                    .child(div().text_color(rgb(GREEN)).child("$"))
                    .child(
                        div().flex_1().min_w_0().h(px(32.)).child(
                            Input::new(&self.console.command)
                                .appearance(false)
                                .bordered(false)
                                .focus_bordered(false)
                                .disabled(!running)
                                .h_full(),
                        ),
                    )
                    .when(self.console.loading, |row| row.child(div().text_size(px(11.)).text_color(rgb(MUTED)).child("searching"))),
            );
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap(px(10.))
            .px(px(10.))
            .py(px(12.))
            .child(header)
            .child(toolbar)
            .child(outputs)
            .child(input_row)
            .into_any_element()
    }

    pub(super) fn console_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.settings.active_view != "console"
            || self.console.suggestions.is_empty()
            || !self.console.command.read(cx).focus_handle(cx).is_focused(window)
        {
            return false;
        }
        let count = self.console.suggestions.len().min(8);
        match event.keystroke.key.as_str() {
            "down" => self.console.selected = (self.console.selected + 1) % count,
            "up" => self.console.selected = (self.console.selected + count - 1) % count,
            "tab" => self.accept_suggestion(self.console.selected, window, cx),
            "escape" => self.console.suggestions.clear(),
            _ => return false,
        }
        cx.notify();
        true
    }
}

fn terminal_keystroke(stroke: &Keystroke) -> Option<String> {
    if stroke.modifiers.control {
        if stroke.key == "space" {
            return Some("\0".into());
        }
        let bytes = stroke.key.as_bytes();
        if bytes.len() == 1 && bytes[0].is_ascii_alphabetic() {
            return Some(char::from(bytes[0].to_ascii_lowercase() - b'a' + 1).to_string());
        }
    }
    if stroke.modifiers.platform {
        return None;
    }
    let input = match stroke.key.as_str() {
        "space" => " ",
        "enter" => "\r",
        "backspace" => "\x7f",
        "tab" if stroke.modifiers.shift => "\x1b[Z",
        "tab" => "\t",
        "escape" => "\x1b",
        "up" => "\x1b[A",
        "down" => "\x1b[B",
        "right" => "\x1b[C",
        "left" => "\x1b[D",
        "home" => "\x1b[H",
        "end" => "\x1b[F",
        "delete" => "\x1b[3~",
        "pageup" => "\x1b[5~",
        "pagedown" => "\x1b[6~",
        _ => {
            return stroke.key_char.as_ref().map(|text| {
                if stroke.modifiers.alt { format!("\x1b{text}") } else { text.clone() }
            })
        }
    };
    Some(input.into())
}

fn with_marker(command: &str, shell: TerminalShell, id: i64) -> String {
    match shell {
        TerminalShell::PowerShell => format!("{command}; $prismOk = $?; $prismCode = if ($prismOk) {{ 0 }} else {{ 1 }}; Write-Output \"__PRISM_EXIT:{id}:$prismCode\"\r"),
        TerminalShell::Cmd => format!("{command}\r\necho __PRISM_EXIT:{id}:%ERRORLEVEL%\r\n"),
        TerminalShell::Zsh | TerminalShell::Bash => format!("{command}; printf '\\n__PRISM_EXIT:{id}:%s\\n' \"$?\"\r"),
    }
}

fn consume_markers(text: &str) -> (String, Vec<(i64, i64)>) {
    let mut output = String::new();
    let mut completed = vec![];
    for line in text.split_inclusive('\n') {
        if let Some(marker) = line.trim().strip_prefix("__PRISM_EXIT:") {
            if let Some((id, exit)) = marker.split_once(':') {
                if let (Ok(id), Ok(exit)) = (id.parse(), exit.parse()) {
                    completed.push((id, exit));
                    continue;
                }
            }
        }
        output.push_str(line);
    }
    (output, completed)
}

fn import_terminal_text(text: &str) -> anyhow::Result<String> {
    if !text.trim_start().starts_with('{') {
        return Ok(text.to_string());
    }
    let value: serde_json::Value = serde_json::from_str(text)?;
    let lines = value["lines"].as_array().ok_or_else(|| anyhow::anyhow!("Terminal export must contain lines"))?;
    let mut output = String::new();
    for line in lines.iter().rev().take(5000).collect::<Vec<_>>().into_iter().rev() {
        let segments = line["segments"].as_array().ok_or_else(|| anyhow::anyhow!("Terminal line must contain segments"))?;
        for segment in segments {
            output.push_str(segment["text"].as_str().ok_or_else(|| anyhow::anyhow!("Terminal segment must contain text"))?);
        }
        output.push('\n');
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::{consume_markers, import_terminal_text, terminal_keystroke};

    #[test]
    fn terminal_keys_include_text_controls_and_navigation() {
        assert_eq!(terminal_keystroke(&gpui::Keystroke::parse("ctrl-c").unwrap()).as_deref(), Some("\x03"));
        assert_eq!(terminal_keystroke(&gpui::Keystroke::parse("up").unwrap()).as_deref(), Some("\x1b[A"));
        assert_eq!(terminal_keystroke(&gpui::Keystroke::parse("space").unwrap()).as_deref(), Some(" "));
    }

    #[test]
    fn completion_markers_do_not_consume_echo_or_partial_output() {
        let (output, completed) = consume_markers("echo __PRISM_EXIT:2:0\r\n__PRISM_EXIT:2:0\r\nresult\n__PRISM_EXIT:3:");
        assert_eq!(completed, vec![(2, 0)]);
        assert!(output.contains("echo __PRISM_EXIT"));
        assert!(output.ends_with("__PRISM_EXIT:3:"));
    }

    #[test]
    fn imports_existing_terminal_exports_and_plain_text() {
        let export = r#"{"lines":[{"id":1,"segments":[{"text":"hello ","color":"a","bold":false},{"text":"world","color":"b","bold":true}]}]}"#;
        assert_eq!(import_terminal_text(export).unwrap(), "hello world\n");
        assert_eq!(import_terminal_text("plain").unwrap(), "plain");
        assert!(import_terminal_text(r#"{"lines":[{"id":1}]}"#).is_err());
    }
}
