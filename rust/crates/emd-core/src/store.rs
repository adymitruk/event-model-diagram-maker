use crate::events::BoardEvent;
use crate::history::{EventHistory, HistoryHead};
use crate::state::EventLog;
use serde::{Deserialize, Serialize};

#[cfg(not(target_arch = "wasm32"))]
use crate::events::StoredEvent;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::{HashMap, HashSet};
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
    heads: Vec<JsonHistoryHead>,
    #[serde(default)]
    head_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonHistoryHead {
    id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    parent_id: Option<String>,
    #[serde(default)]
    fork_step: Option<usize>,
    #[serde(default)]
    events: Vec<BoardEvent>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HistoryV2Out<'a> {
    version: u32,
    history: HistoryPayloadOut<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HistoryPayloadOut<'a> {
    head_id: &'a str,
    heads: Vec<JsonHistoryHeadOut<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsonHistoryHeadOut<'a> {
    id: &'a str,
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    parent_id: Option<&'a str>,
    fork_step: usize,
    events: &'a [BoardEvent],
}

/// Parses raw `[...]`, `{ "events": [...] }`, or v2 `{ "version": 2, "history": ... }` JSON into an `EventHistory`.
pub fn parse_history_json(raw: &str) -> Result<EventHistory, serde_json::Error> {
    match serde_json::from_str::<EventsEnvelope>(raw)? {
        EventsEnvelope::Array(list) => Ok(EventHistory::from_events(list)),
        EventsEnvelope::Object { events } => Ok(EventHistory::from_events(events)),
        EventsEnvelope::HistoryV2 { version: _, history } => {
            let heads: Vec<HistoryHead> = history
                .heads
                .into_iter()
                .map(|h| {
                    let name = h
                        .name
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| h.id.clone());
                    HistoryHead {
                        id: h.id,
                        name,
                        parent_id: h.parent_id,
                        fork_step: h.fork_step.unwrap_or(0),
                        log: EventLog::from_events(h.events),
                    }
                })
                .collect();
            Ok(EventHistory::from_heads(heads, history.head_id))
        }
    }
}

/// Parses raw `[...]`, `{ "events": [...] }`, or v2 `{ "version": 2, "history": ... }` JSON.
pub fn parse_events_json(raw: &str) -> Result<Vec<BoardEvent>, serde_json::Error> {
    let history = parse_history_json(raw)?;
    Ok(history.active_log().events().to_vec())
}

/// Serializes an entire multi-head `EventHistory` as v2 history JSON.
pub fn history_to_v2_json(history: &EventHistory) -> String {
    let payload = HistoryV2Out {
        version: 2,
        history: HistoryPayloadOut {
            head_id: history.active_head_id(),
            heads: history
                .heads()
                .iter()
                .map(|h| JsonHistoryHeadOut {
                    id: &h.id,
                    name: &h.name,
                    parent_id: h.parent_id.as_deref(),
                    fork_step: h.fork_step,
                    events: h.log.events(),
                })
                .collect(),
        },
    };
    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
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

    pub fn load_history(&self) -> io::Result<EventHistory> {
        let manifest_path = self.dir.join("heads.json");
        if !manifest_path.exists() {
            let root_events: Vec<BoardEvent> = self.read_all()?.into_iter().map(|s| s.event).collect();
            return Ok(EventHistory::from_events(root_events));
        }

        let raw = fs::read_to_string(&manifest_path)?;
        let manifest: HeadsManifest = serde_json::from_str(&raw).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Invalid heads manifest {}: {e}", manifest_path.display()),
            )
        })?;
        if manifest.heads.is_empty() {
            let root_events: Vec<BoardEvent> = self.read_all()?.into_iter().map(|s| s.event).collect();
            return Ok(EventHistory::from_events(root_events));
        }

        let by_id: HashMap<&str, &HeadManifestEntry> =
            manifest.heads.iter().map(|h| (h.id.as_str(), h)).collect();
        let mut cache: HashMap<String, Vec<BoardEvent>> = HashMap::new();
        let mut heads = Vec::with_capacity(manifest.heads.len());

        for entry in &manifest.heads {
            let mut visiting = HashSet::new();
            let events = self.resolve_head_events(&entry.id, &by_id, &mut cache, &mut visiting)?;
            let name = if entry.name.trim().is_empty() {
                entry.id.clone()
            } else {
                entry.name.clone()
            };
            heads.push(HistoryHead {
                id: entry.id.clone(),
                name,
                parent_id: entry.parent_id.clone(),
                fork_step: entry.fork_step,
                log: EventLog::from_events(events),
            });
        }

        Ok(EventHistory::from_heads(
            heads,
            Some(manifest.active_head_id),
        ))
    }

    fn resolve_head_events(
        &self,
        id: &str,
        by_id: &HashMap<&str, &HeadManifestEntry>,
        cache: &mut HashMap<String, Vec<BoardEvent>>,
        visiting: &mut HashSet<String>,
    ) -> io::Result<Vec<BoardEvent>> {
        if let Some(existing) = cache.get(id) {
            return Ok(existing.clone());
        }
        if !visiting.insert(id.to_string()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Cycle detected in history heads at '{id}'"),
            ));
        }

        let mut events = if let Some(entry) = by_id.get(id) {
            let mut out = if let Some(pid) = entry.parent_id.as_deref() {
                if by_id.contains_key(pid) {
                    let parent_events = self.resolve_head_events(pid, by_id, cache, visiting)?;
                    let limit = entry.fork_step.min(parent_events.len());
                    parent_events[..limit].to_vec()
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };

            let tail: Vec<BoardEvent> = if id == "main" && entry.parent_id.is_none() {
                self.read_all()?.into_iter().map(|s| s.event).collect()
            } else {
                let branch_dir = self.dir.join("heads").join(id);
                if branch_dir.exists() {
                    FlatFileEventStore::open(&branch_dir)?
                        .read_all()?
                        .into_iter()
                        .map(|s| s.event)
                        .collect()
                } else {
                    Vec::new()
                }
            };
            out.extend(tail);
            out
        } else {
            Vec::new()
        };

        visiting.remove(id);
        // Ensure capacity stays tight and cache holds the exact resolved stream.
        events.shrink_to_fit();
        cache.insert(id.to_string(), events.clone());
        Ok(events)
    }

    pub fn save_heads_manifest(&self, history: &EventHistory) -> io::Result<()> {
        let manifest = HeadsManifest {
            version: 1,
            active_head_id: history.active_head_id().to_string(),
            heads: history
                .heads()
                .iter()
                .map(|h| HeadManifestEntry {
                    id: h.id.clone(),
                    name: h.name.clone(),
                    parent_id: h.parent_id.clone(),
                    fork_step: h.fork_step,
                })
                .collect(),
        };
        let payload = serde_json::to_string_pretty(&manifest)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let tmp_path = self.dir.join(".tmp_heads.json");
        let final_path = self.dir.join("heads.json");
        fs::write(&tmp_path, payload)?;
        fs::rename(&tmp_path, &final_path)?;
        Ok(())
    }

    pub fn append_to_head(
        &mut self,
        head_id: &str,
        events: &[BoardEvent],
    ) -> io::Result<Vec<StoredEvent>> {
        if events.is_empty() {
            return Ok(Vec::new());
        }
        if head_id == "main" {
            self.append_batch(events)
        } else {
            let branch_dir = self.dir.join("heads").join(head_id);
            let mut branch_store = FlatFileEventStore::open(branch_dir)?;
            branch_store.append_batch(events)
        }
    }

    pub fn persist_history_seed(&mut self, history: &EventHistory) -> io::Result<()> {
        let mut need_manifest = history.heads().len() > 1 || history.active_head_id() != "main";
        for h in history.heads() {
            let events = h.log.events();
            if h.id == "main" && h.parent_id.is_none() {
                if self.len_on_disk()? == 0 && !events.is_empty() {
                    self.append_batch(events)?;
                }
            } else {
                need_manifest = true;
                let tail_start = h.fork_step.min(events.len());
                let tail = &events[tail_start..];
                let branch_dir = self.dir.join("heads").join(&h.id);
                let mut branch_store = FlatFileEventStore::open(branch_dir)?;
                if branch_store.len_on_disk()? == 0 && !tail.is_empty() {
                    branch_store.append_batch(tail)?;
                }
            }
        }
        if need_manifest {
            self.save_heads_manifest(history)?;
        }
        Ok(())
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HeadsManifest {
    version: u32,
    active_head_id: String,
    heads: Vec<HeadManifestEntry>,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HeadManifestEntry {
    id: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent_id: Option<String>,
    #[serde(default)]
    fork_step: usize,
}
