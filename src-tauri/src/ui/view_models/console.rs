//! Command Center: terminal sessions, command suggestions, history and indexing.

use super::AppViewModel;
use crate::{
    command_knowledge::models::*,
    commands,
    models::CommandError,
    terminal::models::*,
    ui::{
        kit::{text_style, text_width, Cx, Drag, DragPhase, FontWeight, KeyPress, TextInput},
        mvvm::{background, spawn, Shared},
        platform,
        terminal_output::{self, Screen},
    },
    AppState,
};
use gaf::{view_model, Delay, Signal, Subscription};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    future,
    path::PathBuf,
    rc::Rc,
    sync::{mpsc, Arc, Mutex},
    task::{Poll, Waker},
    thread,
    time::{Duration, Instant},
};

const DEFAULT_SIZE: (u16, u16) = (120, 30);
/// Pause between output batches, so bursts are drawn together.
const OUTPUT_INTERVAL: Duration = Duration::from_millis(60);
const DRAG_THRESHOLD: f32 = 2.;

struct Session {
    info: TerminalStartResponse,
    title: String,
    output: String,
    running: bool,
    input: mpsc::Sender<String>,
    lines: Rc<Vec<terminal_output::Line>>,
    screen: Screen,
}

impl Session {
    fn reset(&mut self, (cols, rows): (u16, u16), history: usize) {
        self.output.clear();
        self.lines = Rc::default();
        self.screen = Screen::new(cols, rows, history);
    }

    fn refresh_lines(&mut self) {
        self.lines = Rc::new(self.screen.lines());
    }
}

pub struct Tab {
    pub id: String,
    pub title: String,
    pub active: bool,
}

/// What an output panel draws for the active session.
#[derive(Default)]
pub struct Output {
    pub lines: Rc<Vec<terminal_output::Line>>,
    /// Line and column, while the session runs.
    pub cursor: Option<(usize, u16)>,
}

struct TabDrag {
    id: String,
    title: String,
    position: (f32, f32),
    grab: (f32, f32),
    moving: bool,
}

/// Output waiting for the UI thread.
#[derive(Default)]
struct Inbox {
    events: Vec<TerminalOutputEvent>,
    waker: Option<Waker>,
    closed: bool,
}

struct Opened {
    info: TerminalStartResponse,
    inbox: Arc<Mutex<Inbox>>,
    input: mpsc::Sender<String>,
}

#[view_model]
pub struct ConsoleViewModel {
    #[inject]
    pub app: Rc<AppViewModel>,
    #[inject]
    backend: Arc<AppState>,
    #[init(TextInput::new("Enter command"))]
    pub command: Rc<TextInput>,
    pub suggestions: Signal<Shared<Vec<CommandAutocompleteSuggestion>>>,
    pub selected: Signal<usize>,
    pub loading: Signal<bool>,
    pub split: Signal<bool>,
    active: Signal<Option<String>>,
    sessions: RefCell<Vec<Session>>,
    size: Cell<Option<(u16, u16)>>,
    cell_width: Cell<f32>,
    font: Cell<Option<&'static str>>,
    shell: Cell<Option<TerminalShell>>,
    starting: Cell<bool>,
    counter: Cell<usize>,
    last_command: RefCell<String>,
    pending: RefCell<HashMap<i64, Instant>>,
    generation: Cell<u64>,
    last_index: Cell<Option<Instant>>,
    /// Set while the command text is changed by code rather than typed.
    silent: Cell<bool>,
    /// Gives the command input its focus back on the next frame.
    pub refocus: Cell<bool>,
    /// Whether keys go to the shell.
    pub terminal_focused: Cell<bool>,
    /// Per output panel, whether the user scrolled away from the end.
    detached: [Cell<bool>; 2],
    offsets: [Cell<f32>; 2],
    /// New output arrived since the panels were last scrolled.
    pub scroll_pending: Cell<bool>,
    /// Where the screen was last painted.
    pub origin: Cell<(f32, f32)>,
    /// Where each tab was painted, as x, y, width and height.
    pub tab_bounds: RefCell<Vec<(String, [f32; 4])>>,
    drag: RefCell<Option<TabDrag>>,
    subscription: RefCell<Option<Subscription<String>>>,
}

#[view_model]
impl ConsoleViewModel {
    #[initialize]
    fn setup(&self) {
        self.shell.set(Some(self.shell()));
        let weak = Rc::downgrade(&self.this());
        self.command.on_submit(move |_| {
            if let Some(console) = weak.upgrade() {
                console.submit_command();
            }
        });
        let weak = Rc::downgrade(&self.this());
        *self.subscription.borrow_mut() = Some(self.command.text().subscribe(move |query| {
            if let Some(console) = weak.upgrade() {
                console.query_changed(query);
            }
        }));
    }

    #[initialize]
    async fn schedule_indexing(&self) {
        self.last_index.set(Some(Instant::now()));
        if self.app.settings().indexing_schedule != "manual" {
            self.run_indexing();
        }
        loop {
            Delay::new(Duration::from_secs(60)).await;
            if self.indexing_due() {
                self.run_indexing();
            }
        }
    }
}

impl ConsoleViewModel {
    fn this(&self) -> Rc<Self> {
        self.__gaf.this().expect("the console view model is alive")
    }

    /// Runs `work` off the UI thread, then `apply`; failures are reported.
    fn job<T: Send + 'static>(
        &self,
        work: impl FnOnce(&AppState) -> Result<T, CommandError> + Send + 'static,
        apply: impl FnOnce(&Self, T) + 'static,
    ) {
        let this = self.this();
        let state = self.backend.clone();
        spawn(async move {
            match background(move || work(&state)).await {
                Ok(value) => apply(&this, value),
                Err(error) => this.app.fail(error),
            }
        });
    }

    pub fn refresh(&self) {
        self.app.message.set(String::new());
        self.terminal_focused.set(false);
        if self.sessions.borrow().is_empty() {
            self.start_terminal();
        }
    }

    fn shell(&self) -> TerminalShell {
        self.shell
            .get()
            .unwrap_or_else(|| shell_from_setting(&self.app.settings().terminal_shell))
    }

    pub fn selected_shell_label(&self) -> &'static str {
        shell_label(self.shell())
    }

    pub fn shell_labels() -> [&'static str; 2] {
        shell_options().map(shell_label)
    }

    /// Chooses the shell for new sessions; locked while one is running.
    pub fn set_shell(&self, index: usize) {
        if !self.running() {
            if let Some(shell) = shell_options().get(index) {
                self.shell.set(Some(*shell));
            }
        }
    }

    fn size(&self) -> (u16, u16) {
        self.size.get().unwrap_or(DEFAULT_SIZE)
    }

    pub fn cell_width(&self) -> f32 {
        self.cell_width.get()
    }

    /// The terminal font, kept for the life of the program as styles require.
    pub fn font_family(&self) -> &'static str {
        let settings = self.app.settings();
        match self.font.get() {
            Some(font) if font == settings.terminal_font => font,
            _ => {
                let font = intern(&settings.terminal_font);
                self.font.set(Some(font));
                font
            }
        }
    }

    fn with_active<T>(&self, read: impl FnOnce(&Session) -> T) -> Option<T> {
        let active = self.active.get()?;
        self.sessions
            .borrow()
            .iter()
            .find(|session| session.info.session_id == active)
            .map(read)
    }

    pub fn running(&self) -> bool {
        self.with_active(|session| session.running) == Some(true)
    }

    pub fn status(&self) -> String {
        match self.with_active(|session| (session.running, session.info.shell)) {
            Some((true, shell)) => format!("Connected - {}", shell_label(shell)),
            _ => "Disconnected".into(),
        }
    }

    pub fn tabs(&self) -> Vec<Tab> {
        let active = self.active.get();
        self.sessions
            .borrow()
            .iter()
            .map(|session| Tab {
                id: session.info.session_id.clone(),
                title: session.title.clone(),
                active: active.as_ref() == Some(&session.info.session_id),
            })
            .collect()
    }

    pub fn output(&self) -> Output {
        self.with_active(|session| Output {
            lines: session.lines.clone(),
            cursor: session.screen.cursor().filter(|_| session.running),
        })
        .unwrap_or_default()
    }

    pub fn select_session(&self, id: &str) {
        self.active.set(Some(id.to_owned()));
    }

    pub fn toggle_split(&self) {
        self.split.set(!self.split.get());
    }

    /// Whether the panel should stay at the end of new output.
    pub fn follows(&self, panel: usize) -> bool {
        !self.detached[panel].get()
    }

    /// Notes where a panel is scrolled: scrolling up stops it following and
    /// reaching the end resumes it.
    pub fn record_scroll(&self, panel: usize, offset: f32, at_end: bool) {
        let previous = self.offsets[panel].replace(offset);
        if at_end {
            self.detached[panel].set(false);
        } else if offset < previous - 0.5 {
            self.detached[panel].set(true);
        }
    }

    pub fn start_terminal(&self) {
        if self.starting.replace(true) {
            return;
        }
        let shell = self.shell();
        let size = self.size();
        let this = self.this();
        let state = self.backend.clone();
        spawn(async move {
            let result = background(move || open_session(state, shell, size)).await;
            this.starting.set(false);
            match result {
                Ok(opened) => this.add_session(opened, size),
                Err(error) => this.app.fail(error),
            }
        });
    }

    fn add_session(&self, opened: Opened, started_size: (u16, u16)) {
        let Opened { info, inbox, input } = opened;
        let (cols, rows) = self.size();
        let history = self.app.settings().terminal_history_size;
        let id = info.session_id.clone();
        self.counter.set(self.counter.get() + 1);
        self.sessions.borrow_mut().push(Session {
            title: format!("Terminal {}", self.counter.get()),
            info,
            output: String::new(),
            running: true,
            input,
            lines: Rc::default(),
            screen: Screen::new(cols, rows, history),
        });
        self.active.set(Some(id.clone()));
        // The panels may have been measured while the shell was starting.
        if started_size != (cols, rows) {
            self.resize_sessions(vec![id.clone()], (cols, rows));
        }
        let weak = Rc::downgrade(&self.this());
        spawn(async move {
            while let Some(events) = next_batch(&inbox).await {
                let Some(console) = weak.upgrade() else {
                    break;
                };
                console.receive(&id, events);
                Delay::new(OUTPUT_INTERVAL).await;
            }
        });
    }

    fn receive(&self, id: &str, events: Vec<TerminalOutputEvent>) {
        {
            let mut sessions = self.sessions.borrow_mut();
            let Some(session) = sessions.iter_mut().find(|s| s.info.session_id == id) else {
                return;
            };
            for event in events {
                match event.stream {
                    TerminalOutputStream::Exit => session.running = false,
                    TerminalOutputStream::Stdout => {
                        session.output.push_str(&event.data);
                        session.screen.process(&event.data);
                    }
                    TerminalOutputStream::Stderr => {
                        let data = format!("\x1b[31m{}\x1b[0m", event.data);
                        session.output.push_str(&data);
                        session.screen.process(&data);
                        session.running = false;
                    }
                }
            }
        }
        self.finish_completed();
        let history = self.app.settings().terminal_history_size;
        let mut sessions = self.sessions.borrow_mut();
        if let Some(session) = sessions.iter_mut().find(|s| s.info.session_id == id) {
            let lines: Vec<&str> = session.output.split_inclusive('\n').collect();
            if lines.len() > history {
                session.output = lines[lines.len() - history..].concat();
            }
            session.refresh_lines();
        }
        self.scroll_pending.set(true);
    }

    /// Records the exit code of tracked commands whose marker has arrived.
    fn finish_completed(&self) {
        if self.pending.borrow().is_empty() {
            return;
        }
        let completed: Vec<(i64, i64)> = self
            .sessions
            .borrow()
            .iter()
            .flat_map(|s| consume_markers(&strip_ansi_escapes::strip_str(&s.output)).1)
            .collect();
        for (history_id, exit_code) in completed {
            let Some(started) = self.pending.borrow_mut().remove(&history_id) else {
                continue;
            };
            let request = FinishCommandExecutionRequest {
                history_id,
                exit_code: Some(exit_code),
                duration_ms: Some(started.elapsed().as_millis().min(i64::MAX as u128) as i64),
            };
            self.job(
                move |state| commands::finish_command_execution(state, request),
                |_, _| {},
            );
        }
    }

    pub fn stop_active(&self) {
        let Some(id) = self.active.get() else {
            return;
        };
        let stopped = id.clone();
        self.job(
            move |state| {
                commands::stop_terminal_session(state, TerminalStopRequest { session_id: id })
            },
            move |this, _| {
                let mut sessions = this.sessions.borrow_mut();
                if let Some(session) = sessions.iter_mut().find(|s| s.info.session_id == stopped) {
                    session.running = false;
                }
            },
        );
    }

    pub fn close_session(&self, id: String) {
        let closed = id.clone();
        self.job(
            move |state| {
                commands::stop_terminal_session(state, TerminalStopRequest { session_id: id })
            },
            move |this, _| {
                let mut sessions = this.sessions.borrow_mut();
                sessions.retain(|s| s.info.session_id != closed);
                if this.active.get().as_deref() == Some(closed.as_str()) {
                    this.active
                        .set(sessions.last().map(|s| s.info.session_id.clone()));
                }
            },
        );
    }

    fn reject(&self, message: &str) {
        self.app.error.set(Some(message.into()));
    }

    fn write_terminal(&self, input: String) {
        let sender = self
            .with_active(|s| s.running.then(|| s.input.clone()))
            .flatten();
        let Some(sender) = sender else {
            self.reject("Start a terminal session first.");
            return;
        };
        if let Err(error) = sender.send(input) {
            self.app.fail(CommandError::terminal_failed(format!(
                "Terminal input worker disconnected: {error}"
            )));
        }
    }

    fn submit_command(&self) {
        let command_line = self.command.value();
        if command_line.trim().is_empty() {
            return;
        }
        let session = self
            .with_active(|s| {
                s.running.then(|| {
                    (
                        s.info.shell,
                        s.info.working_directory.clone(),
                        s.input.clone(),
                    )
                })
            })
            .flatten();
        let Some((shell, directory, input_sender)) = session else {
            self.reject("Start a terminal session first.");
            return;
        };
        *self.last_command.borrow_mut() = command_line.clone();
        if self.app.settings().command_intelligence {
            let request = StartCommandExecutionRequest {
                command_line: command_line.clone(),
                working_directory: Some(directory),
                shell: Some(format!("{shell:?}")),
            };
            let started = Instant::now();
            self.job(
                move |state| {
                    let execution = commands::start_command_execution(state, request)?;
                    let input = with_marker(&command_line, shell, execution.history_id);
                    if let Err(error) = input_sender.send(input) {
                        commands::finish_command_execution(
                            state,
                            FinishCommandExecutionRequest {
                                history_id: execution.history_id,
                                exit_code: None,
                                duration_ms: None,
                            },
                        )?;
                        return Err(CommandError::terminal_failed(format!(
                            "Terminal input worker disconnected: {error}"
                        )));
                    }
                    Ok(execution.history_id)
                },
                move |this, id| {
                    this.pending.borrow_mut().insert(id, started);
                    // The marker may have been printed already.
                    this.finish_completed();
                },
            );
        } else {
            self.write_terminal(format!("{command_line}\r"));
        }
        self.set_command("");
        self.suggestions.set(Shared::default());
    }

    fn set_command(&self, value: impl Into<String>) {
        self.silent.set(true);
        self.command.set_value(value);
        self.silent.set(false);
    }

    fn query_changed(&self, query: String) {
        let settings = self.app.settings();
        if self.silent.get() || !settings.command_intelligence {
            return;
        }
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        self.loading.set(true);
        let delay = Duration::from_millis(settings.autocomplete_delay_ms);
        let this = self.this();
        spawn(async move {
            Delay::new(delay).await;
            if this.generation.get() != generation {
                return;
            }
            if query.trim().is_empty() {
                this.suggestions.set(Shared::default());
                this.loading.set(false);
                return;
            }
            let state = this.backend.clone();
            let result = background(move || {
                commands::autocomplete_commands(
                    &state,
                    CommandAutocompleteRequest {
                        query,
                        limit: Some(8),
                    },
                )
            })
            .await;
            if this.generation.get() == generation {
                this.loading.set(false);
                this.suggestions
                    .set(Shared::new(result.unwrap_or_default()));
                this.selected.set(0);
            }
        });
    }

    pub fn accept_suggestion(&self, index: usize, cx: &mut Cx) {
        let Some(command) = self
            .suggestions
            .get()
            .get(index)
            .map(|suggestion| suggestion.command_line.clone())
        else {
            return;
        };
        self.set_command(command);
        cx.focus_input(&self.command);
        self.suggestions.set(Shared::default());
    }

    /// Handles a key while the console is shown, returning whether it did.
    pub fn key(&self, key: &KeyPress, cx: &mut Cx) -> bool {
        if cx.is_focused(&self.command) {
            return self.suggestion_key(key, cx);
        }
        if !self.terminal_focused.get() || cx.focused.is_some() || (key.control && key.key == "k") {
            return false;
        }
        let input = if key.control && key.key == "v" {
            platform::read_clipboard()
        } else {
            terminal_keystroke(key)
        };
        match input {
            Some(input) => {
                self.write_terminal(input);
                true
            }
            None => false,
        }
    }

    fn suggestion_key(&self, key: &KeyPress, cx: &mut Cx) -> bool {
        let count = self.suggestions.get().len().min(8);
        if count == 0 || key.text.is_some() {
            return false;
        }
        match key.key.as_str() {
            "down" => {
                self.selected.set((self.selected.get() + 1) % count);
            }
            "up" => {
                self.selected.set((self.selected.get() + count - 1) % count);
            }
            "tab" => self.accept_suggestion(self.selected.get(), cx),
            "escape" => {
                self.suggestions.set(Shared::default());
                // The host blurs the input on Escape.
                self.refocus.set(true);
            }
            _ => return false,
        }
        true
    }

    fn run_indexing(&self) {
        self.last_index.set(Some(Instant::now()));
        self.job(commands::index_commands, |this, data| {
            this.app.notify(format!(
                "Indexed {} commands from {} applications",
                data.commands, data.applications
            ));
        });
    }

    fn indexing_due(&self) -> bool {
        let period = match self.app.settings().indexing_schedule.as_str() {
            "hourly" => 3600,
            "daily" => 86400,
            _ => return false,
        };
        self.last_index
            .get()
            .is_some_and(|last| last.elapsed().as_secs() >= period)
    }

    pub fn copy_command(&self) {
        platform::write_clipboard(&self.last_command.borrow());
        self.app.notify("Command copied");
    }

    pub fn copy_output(&self) {
        let text = self
            .with_active(|s| terminal_output::plain(&s.lines))
            .unwrap_or_default();
        platform::write_clipboard(&text);
        self.app.notify("Output copied");
    }

    pub fn export_session(&self) {
        let payload = self.with_active(|session| {
            serde_json::json!({
                "shell": session.info.shell, "workingDirectory": session.info.working_directory,
                "lines": terminal_output::plain(&session.lines).lines().enumerate().map(|(id, text)| serde_json::json!({
                    "id": id, "segments": [{"text": text, "color": "text-[#dce7f0]", "bold": false}]
                })).collect::<Vec<_>>(),
            })
        });
        let Some(payload) = payload else {
            self.reject("Select a terminal session first.");
            return;
        };
        let Some(directory) = documents_directory() else {
            self.app.fail(CommandError::terminal_failed(
                "Documents directory is unavailable",
            ));
            return;
        };
        self.job(
            move |_| {
                let Some(path) = platform::save_file_dialog(&directory, "prism-terminal.json")
                else {
                    return Ok(());
                };
                serde_json::to_vec_pretty(&payload)
                    .map_err(anyhow::Error::from)
                    .and_then(|bytes| Ok(std::fs::write(path, bytes)?))
                    .map_err(|error| CommandError::terminal_failed(error.to_string()))
            },
            |_, _| {},
        );
    }

    pub fn import_session(&self) {
        let Some(id) = self.active.get() else {
            self.reject("Start a session before importing history.");
            return;
        };
        let directory = documents_directory().unwrap_or_else(|| ".".into());
        self.job(
            move |_| {
                let Some(path) = platform::open_file_dialog(&directory) else {
                    return Ok(None);
                };
                std::fs::read_to_string(path)
                    .map_err(anyhow::Error::from)
                    .and_then(|text| import_terminal_text(&text))
                    .map(Some)
                    .map_err(|error| CommandError::terminal_failed(error.to_string()))
            },
            move |this, text| {
                let Some(text) = text else {
                    return;
                };
                let size = this.size();
                let history = this.app.settings().terminal_history_size;
                let mut sessions = this.sessions.borrow_mut();
                if let Some(session) = sessions.iter_mut().find(|s| s.info.session_id == id) {
                    session.reset(size, history);
                    session.screen.process(&text.replace('\n', "\r\n"));
                    session.refresh_lines();
                    session.output = text;
                }
            },
        );
    }

    pub fn clear_output(&self) {
        let size = self.size();
        let history = self.app.settings().terminal_history_size;
        let active = self.active.get();
        let mut sessions = self.sessions.borrow_mut();
        if let Some(session) = sessions
            .iter_mut()
            .find(|s| Some(&s.info.session_id) == active.as_ref())
        {
            session.reset(size, history);
        }
    }

    /// Fits the terminal to the window, resizing running shells when it changes.
    pub fn update_geometry(&self, width: f32, height: f32) {
        let mut available = width - self.app.settings().sidebar_width - 4. - 20. - 24. - 2.;
        if self.split.get() {
            available = (available - 8.) / 2.;
        }
        self.fit_panel(available, height - 330.);
    }

    /// Fits the terminal to one output panel's text area.
    pub fn fit_panel(&self, width: f32, height: f32) {
        let font_size = self.app.settings().terminal_font_size;
        let cell = text_width(
            "M",
            font_size,
            text_style(Some(self.font_family()), FontWeight::Regular),
        );
        self.cell_width.set(cell);
        let cols = (width / cell).max(20.) as u16;
        let rows = (height / (font_size * 1.625)).max(6.) as u16;
        if self.size() == (cols, rows) {
            return;
        }
        self.size.set(Some((cols, rows)));
        let ids: Vec<String> = {
            let mut sessions = self.sessions.borrow_mut();
            for session in sessions.iter_mut() {
                session.screen.resize(cols, rows);
                session.refresh_lines();
            }
            sessions
                .iter()
                .filter(|s| s.running)
                .map(|s| s.info.session_id.clone())
                .collect()
        };
        if !ids.is_empty() {
            self.resize_sessions(ids, (cols, rows));
        }
    }

    fn resize_sessions(&self, ids: Vec<String>, (cols, rows): (u16, u16)) {
        self.job(
            move |state| {
                for session_id in ids {
                    commands::resize_terminal_session(
                        state,
                        TerminalResizeRequest {
                            session_id,
                            cols,
                            rows,
                        },
                    )?;
                }
                Ok(())
            },
            |_, _| {},
        );
    }

    /// Moves the tab at `source` to `target`.
    pub fn move_tab(&self, source: usize, target: usize) {
        let mut sessions = self.sessions.borrow_mut();
        if source < sessions.len() && target < sessions.len() {
            let session = sessions.remove(source);
            sessions.insert(target, session);
        }
    }

    /// Follows a tab being dragged and moves it onto the tab it is dropped on.
    pub fn drag_tab(&self, id: &str, drag: &Drag) {
        match drag.phase {
            DragPhase::Start => {
                let origin = self
                    .tab_bounds
                    .borrow()
                    .iter()
                    .find(|(tab, _)| tab == id)
                    .map_or((drag.x, drag.y), |(_, [x, y, ..])| (*x, *y));
                let title = self
                    .sessions
                    .borrow()
                    .iter()
                    .find(|s| s.info.session_id == id)
                    .map(|s| s.title.clone())
                    .unwrap_or_default();
                *self.drag.borrow_mut() = Some(TabDrag {
                    id: id.to_owned(),
                    title,
                    position: (drag.x, drag.y),
                    grab: (drag.x - origin.0, drag.y - origin.1),
                    moving: false,
                });
            }
            DragPhase::Move => {
                if let Some(state) = self.drag.borrow_mut().as_mut() {
                    state.position = (drag.x, drag.y);
                    state.moving |=
                        (drag.x - drag.start_x).hypot(drag.y - drag.start_y) > DRAG_THRESHOLD;
                }
            }
            DragPhase::End => {
                let Some(state) = self.drag.borrow_mut().take() else {
                    return;
                };
                if !state.moving {
                    return;
                }
                let target = self
                    .tab_bounds
                    .borrow()
                    .iter()
                    .find(|(_, [x, y, w, h])| {
                        (*x..x + w).contains(&drag.x) && (*y..y + h).contains(&drag.y)
                    })
                    .map(|(tab, _)| tab.clone());
                let Some(target) = target else {
                    return;
                };
                let mut sessions = self.sessions.borrow_mut();
                let position = |id: &str| sessions.iter().position(|s| s.info.session_id == id);
                if let (Some(source), Some(target)) = (position(&state.id), position(&target)) {
                    let session = sessions.remove(source);
                    sessions.insert(target, session);
                }
            }
        }
    }

    /// The title and top-left corner, within the screen, of the dragged tab.
    pub fn drag_preview(&self) -> Option<(String, f32, f32)> {
        let origin = self.origin.get();
        self.drag
            .borrow()
            .as_ref()
            .filter(|drag| drag.moving)
            .map(|drag| {
                (
                    drag.title.clone(),
                    drag.position.0 - drag.grab.0 - origin.0,
                    drag.position.1 - drag.grab.1 - origin.1,
                )
            })
    }
}

fn shell_from_setting(value: &str) -> TerminalShell {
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

fn shell_options() -> [TerminalShell; 2] {
    if cfg!(windows) {
        [TerminalShell::PowerShell, TerminalShell::Cmd]
    } else {
        [TerminalShell::Zsh, TerminalShell::Bash]
    }
}

fn intern(name: &str) -> &'static str {
    thread_local! {
        static NAMES: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }
    NAMES.with(|names| {
        let mut names = names.borrow_mut();
        if let Some(known) = names.iter().find(|known| **known == name) {
            return *known;
        }
        let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
        names.push(leaked);
        leaked
    })
}

fn documents_directory() -> Option<PathBuf> {
    dirs::document_dir().or_else(dirs::home_dir)
}

/// Starts a shell with one thread writing its input and one forwarding output.
fn open_session(
    state: Arc<AppState>,
    shell: TerminalShell,
    (cols, rows): (u16, u16),
) -> Result<Opened, CommandError> {
    let (output, receiver) = mpsc::channel();
    let (input, input_receiver) = mpsc::channel::<String>();
    let info = commands::start_terminal_session(
        &state,
        output.clone(),
        TerminalStartRequest {
            shell,
            working_directory: None,
            cols: Some(cols),
            rows: Some(rows),
        },
    )?;
    let writer_state = state.clone();
    let session_id = info.session_id.clone();
    let writer = thread::Builder::new()
        .name("terminal-input".into())
        .spawn(move || {
            for input in input_receiver {
                if let Err(error) = commands::write_terminal_input(
                    &writer_state,
                    TerminalWriteRequest {
                        session_id: session_id.clone(),
                        input,
                    },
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
    match writer.and_then(|_| forward(receiver)) {
        Ok(inbox) => Ok(Opened { info, inbox, input }),
        Err(error) => {
            commands::stop_terminal_session(
                &state,
                TerminalStopRequest {
                    session_id: info.session_id,
                },
            )?;
            Err(CommandError::terminal_failed(format!(
                "Could not start terminal worker: {error}"
            )))
        }
    }
}

/// Moves output into an inbox that wakes the UI task waiting on it.
fn forward(receiver: mpsc::Receiver<TerminalOutputEvent>) -> std::io::Result<Arc<Mutex<Inbox>>> {
    let inbox = Arc::new(Mutex::new(Inbox::default()));
    let shared = inbox.clone();
    thread::Builder::new()
        .name("terminal-output".into())
        .spawn(move || {
            let deliver = |event: Option<TerminalOutputEvent>| {
                let waker = {
                    let mut inbox = shared.lock().expect("terminal inbox");
                    match event {
                        Some(event) => inbox.events.push(event),
                        None => inbox.closed = true,
                    }
                    inbox.waker.take()
                };
                if let Some(waker) = waker {
                    waker.wake();
                }
            };
            for event in receiver {
                deliver(Some(event));
            }
            deliver(None);
        })?;
    Ok(inbox)
}

/// Everything received since the last call, or `None` once the shell is gone.
async fn next_batch(inbox: &Mutex<Inbox>) -> Option<Vec<TerminalOutputEvent>> {
    future::poll_fn(|context| {
        let mut inbox = inbox.lock().expect("terminal inbox");
        if !inbox.events.is_empty() {
            Poll::Ready(Some(std::mem::take(&mut inbox.events)))
        } else if inbox.closed {
            Poll::Ready(None)
        } else {
            inbox.waker = Some(context.waker().clone());
            Poll::Pending
        }
    })
    .await
}

fn terminal_keystroke(key: &KeyPress) -> Option<String> {
    if key.control {
        if key.key == "space" {
            return Some("\0".into());
        }
        let bytes = key.key.as_bytes();
        if bytes.len() == 1 && bytes[0].is_ascii_alphabetic() {
            return Some(char::from(bytes[0].to_ascii_lowercase() - b'a' + 1).to_string());
        }
    }
    // Typed or pasted text is sent as is, even if it spells a key name.
    if let Some(text) = &key.text {
        return Some(text.clone());
    }
    let input = match key.key.as_str() {
        "enter" => "\r",
        "backspace" => "\x7f",
        "tab" if key.shift => "\x1b[Z",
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
        _ => return None,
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
    let lines = value["lines"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("Terminal export must contain lines"))?;
    let mut output = String::new();
    for line in &lines[lines.len().saturating_sub(5000)..] {
        let segments = line["segments"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("Terminal line must contain segments"))?;
        for segment in segments {
            output.push_str(
                segment["text"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("Terminal segment must contain text"))?,
            );
        }
        output.push('\n');
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::{consume_markers, import_terminal_text, terminal_keystroke, KeyPress};

    fn press(key: &str, control: bool, text: Option<&str>) -> Option<String> {
        terminal_keystroke(&KeyPress {
            key: key.into(),
            control,
            shift: false,
            text: text.map(str::to_owned),
        })
    }

    #[test]
    fn terminal_keys_include_text_controls_and_navigation() {
        assert_eq!(press("c", true, None).as_deref(), Some("\x03"));
        assert_eq!(press("up", false, None).as_deref(), Some("\x1b[A"));
        assert_eq!(press(" ", false, Some(" ")).as_deref(), Some(" "));
        assert_eq!(press("up", false, Some("Up")).as_deref(), Some("Up"));
    }

    #[test]
    fn completion_markers_do_not_consume_echo_or_partial_output() {
        let (output, completed) =
            consume_markers("echo __PRISM_EXIT:2:0\r\n__PRISM_EXIT:2:0\r\nresult\n__PRISM_EXIT:3:");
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
