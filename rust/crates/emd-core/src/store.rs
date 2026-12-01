use crate::events::BoardEvent;
use serde::Deserialize;

#[cfg(not(target_arch = "wasm32"))]
use crate::events::StoredEvent;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(untagged)]
enum EventsEnvelope {
    Array(Vec<BoardEvent>),
    Object {
        events: Vec<BoardEvent>,
    },
    HistoryV2 {
        #[allow(dead_code)]
        version: u32,
        history: HistoryPayload,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HistoryPayload {
    heads: Vec<HistoryHead>,
    #[serde(default)]
    head_id: Option<String>,
}

#[derive(Deserialize)]
struct HistoryHead {
    id: String,
    #[serde(default)]
    events: Vec<BoardEvent>,
}

/// Parses raw `[...]`, `{ "events": [...] }`, or v2 `{ "version": 2, "history": ... }` JSON.
pub fn parse_events_json(raw: &str) -> Result<Vec<BoardEvent>, serde_json::Error> {
    match serde_json::from_str::<EventsEnvelope>(raw)? {
        EventsEnvelope::Array(list) => Ok(list),
        EventsEnvelope::Object { events } => Ok(events),
        EventsEnvelope::HistoryV2 { version: _, history } => {
            if let Some(target_id) = history.head_id.as_deref()
                && let Some(head) = history.heads.iter().find(|h| h.id == target_id)
            {
                return Ok(head.events.clone());
            }
            Ok(history
                .heads
                .into_iter()
                .last()
                .map(|h| h.events)
                .unwrap_or_default())
        }
    }
}

/// Extracts `<script type="application/json" id="emd-events">...</script>` from `.emd.html`.
pub fn extract_embedded_events_from_html(html: &str) -> Option<Vec<BoardEvent>> {
    let id_pos = html.find("id=\"emd-events\"").or_else(|| html.find("id='emd-events'"))?;
    let after_id = &html[id_pos..];
    let gt = after_id.find('>')?;
    let content_start = &after_id[gt + 1..];
    let end = content_start.find("</script>")?;
    let raw = content_start[..end].trim().replace("<\\/script>", "</script>");
    parse_events_json(&raw).ok()
}

pub fn events_to_json(events: &[BoardEvent]) -> String {
    serde_json::to_string(events).unwrap_or_else(|_| "[]".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_seq_prefix(file_name: &str) -> Option<u64> {
    if !file_name.ends_with(".json") || file_name.starts_with('.') {
        return None;
    }
    let prefix = file_name.split('_').next()?.strip_suffix(".json").unwrap_or_else(|| file_name.split('_').next().unwrap_or(""));
    if prefix.is_empty() || !prefix.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    prefix.parse::<u64>().ok()
}

/// Immutable flat-file event store: one JSON file per event (`000001_BoardTitleSet.json`).
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
pub struct FlatFileEventStore {
    dir: PathBuf,
    next_seq: u64,
}

#[cfg(not(target_arch = "wasm32"))]
impl FlatFileEventStore {
    pub fn open(dir: impl AsRef<Path>) -> io::Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir)?;
        let mut max_seq = 0u64;
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            if let Some(name) = entry.file_name().to_str()
                && let Some(seq) = parse_seq_prefix(name)
            {
                max_seq = max_seq.max(seq);
            }
        }
        Ok(Self {
            dir,
            next_seq: max_seq + 1,
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn next_seq(&self) -> u64 {
        self.next_seq
    }

    pub fn len_on_disk(&self) -> io::Result<usize> {
        let mut count = 0usize;
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            if let Some(name) = entry.file_name().to_str()
                && parse_seq_prefix(name).is_some()
            {
                count += 1;
            }
        }
        Ok(count)
    }

    pub fn read_all(&self) -> io::Result<Vec<StoredEvent>> {
        self.read_from(0)
    }

    pub fn read_from(&self, after_seq: u64) -> io::Result<Vec<StoredEvent>> {
        let mut files: Vec<(u64, PathBuf)> = Vec::new();
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            if let Some(name) = entry.file_name().to_str()
                && let Some(seq) = parse_seq_prefix(name)
                && seq > after_seq
            {
                files.push((seq, entry.path()));
            }
        }
        files.sort_unstable_by_key(|(seq, _)| *seq);

        let mut out = Vec::with_capacity(files.len());
        for (_seq, path) in files {
            let raw = fs::read_to_string(&path)?;
            let ev: StoredEvent = serde_json::from_str(&raw).map_err(|e| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Invalid event JSON in {}: {e}", path.display()),
                )
            })?;
            out.push(ev);
        }
        Ok(out)
    }

    pub fn append(&mut self, event: &BoardEvent) -> io::Result<StoredEvent> {
        let seq = self.next_seq;
        let stored = StoredEvent {
            seq,
            event: event.clone(),
        };
        let filename = format!("{seq:06}_{}.json", event.type_name());
        let tmp_path = self.dir.join(format!(".tmp_{seq:06}.json"));
        let final_path = self.dir.join(filename);
        let payload = serde_json::to_string_pretty(&stored)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        fs::write(&tmp_path, payload)?;
        fs::rename(&tmp_path, &final_path)?;
        self.next_seq += 1;
        Ok(stored)
    }

    pub fn append_batch(&mut self, events: &[BoardEvent]) -> io::Result<Vec<StoredEvent>> {
        let mut out = Vec::with_capacity(events.len());
        for ev in events {
            out.push(self.append(ev)?);
        }
        Ok(out)
    }
}
