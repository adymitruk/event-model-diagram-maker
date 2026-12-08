use crate::events::BoardEvent;
use crate::state::EventLog;

#[derive(Debug, Clone)]
pub struct HistoryHead {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub fork_step: usize,
    pub log: EventLog,
}

#[derive(Debug, Clone)]
pub struct EventHistory {
    heads: Vec<HistoryHead>,
    active_head_id: String,
}

impl Default for EventHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl EventHistory {
    pub fn new() -> Self {
        Self::from_events(Vec::new())
    }

    pub fn from_events(events: Vec<BoardEvent>) -> Self {
        Self {
            heads: vec![HistoryHead {
                id: "main".to_string(),
                name: "Main".to_string(),
                parent_id: None,
                fork_step: 0,
                log: EventLog::from_events(events),
            }],
            active_head_id: "main".to_string(),
        }
    }

    pub fn from_heads(heads: Vec<HistoryHead>, active_head_id: Option<String>) -> Self {
        if heads.is_empty() {
            return Self::new();
        }
        let chosen = active_head_id
            .filter(|id| heads.iter().any(|h| &h.id == id))
            .unwrap_or_else(|| heads.last().map(|h| h.id.clone()).unwrap_or_default());
        Self {
            heads,
            active_head_id: chosen,
        }
    }

    pub fn heads(&self) -> &[HistoryHead] {
        &self.heads
    }

    pub fn active_head_id(&self) -> &str {
        &self.active_head_id
    }

    pub fn active_head(&self) -> &HistoryHead {
        self.heads
            .iter()
            .find(|h| h.id == self.active_head_id)
            .unwrap_or(&self.heads[0])
    }

    pub fn active_head_mut(&mut self) -> &mut HistoryHead {
        let idx = self
            .heads
            .iter()
            .position(|h| h.id == self.active_head_id)
            .unwrap_or(0);
        &mut self.heads[idx]
    }

    pub fn active_log(&self) -> &EventLog {
        &self.active_head().log
    }

    pub fn head(&self, id: &str) -> Option<&HistoryHead> {
        self.heads.iter().find(|h| h.id == id)
    }

    pub fn switch_head(&mut self, id: &str) -> bool {
        if self.heads.iter().any(|h| h.id == id) {
            self.active_head_id = id.to_string();
            true
        } else {
            false
        }
    }

    pub fn rename_head(&mut self, id: &str, new_name: String) -> bool {
        let trimmed = new_name.trim().to_string();
        if trimmed.is_empty() {
            return false;
        }
        if let Some(h) = self.heads.iter_mut().find(|h| h.id == id) {
            h.name = trimmed;
            true
        } else {
            false
        }
    }

    pub fn fork_from_active(&mut self, cursor: usize, custom_name: Option<String>) -> &HistoryHead {
        let parent_id = self.active_head_id.clone();
        let active_len = self.active_head().log.len();
        let fork_step = cursor.min(active_len);

        let mut n = 1usize;
        let id = loop {
            let cand = format!("fork-{n}");
            if !self.heads.iter().any(|h| h.id == cand) {
                break cand;
            }
            n += 1;
        };

        let name = custom_name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Fork {n} (@ #{fork_step})"));

        let prefix = self.active_head().log.events()[..fork_step].to_vec();
        let new_head = HistoryHead {
            id: id.clone(),
            name,
            parent_id: Some(parent_id),
            fork_step,
            log: EventLog::from_events(prefix),
        };
        self.heads.push(new_head);
        self.active_head_id = id;
        self.active_head()
    }

    /// Appends events at `cursor`, automatically forking a new head if `cursor < active_log.len()`.
    /// Returns `(forked, active_head_id)`.
    pub fn append_at(&mut self, cursor: usize, events: Vec<BoardEvent>) -> (bool, String) {
        if events.is_empty() {
            return (false, self.active_head_id.clone());
        }
        let active_len = self.active_head().log.len();
        let clamped = cursor.min(active_len);
        let forked = if clamped < active_len {
            self.fork_from_active(clamped, None);
            true
        } else {
            false
        };
        let log = &mut self.active_head_mut().log;
        for ev in events {
            log.push(ev);
        }
        (forked, self.active_head_id.clone())
    }
}
