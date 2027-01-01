use crate::models::CommandError;
use crate::terminal::session::TerminalSession;
use std::collections::HashMap;

pub struct TerminalManager {
    sessions: HashMap<String, TerminalSession>,
}

impl TerminalManager {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
        }
    }

    pub fn create_session(&mut self, session: TerminalSession) -> String {
        let session_id = session.session_id().to_string();
        self.sessions.insert(session_id.clone(), session);
        session_id
    }

    pub fn remove_session(&mut self, session_id: &str) -> Option<TerminalSession> {
        self.sessions.remove(session_id)
    }

    pub fn get_session(&self, session_id: &str) -> Result<&TerminalSession, CommandError> {
        self.sessions
            .get(session_id)
            .ok_or_else(|| CommandError::terminal_failed("terminal session was not found"))
    }
}

impl Default for TerminalManager {
    fn default() -> Self {
        Self::new()
    }
}