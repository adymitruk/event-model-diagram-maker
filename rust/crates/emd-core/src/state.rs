use crate::events::{BoardEvent, Collection, GwtCard, Prop, WireNode};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sym(pub u32);

#[derive(Debug, Default, Clone)]
pub struct Interner {
    strings: Vec<String>,
    by_str: HashMap<String, Sym>,
}

impl Interner {
    pub fn intern(&mut self, s: &str) -> Sym {
        if let Some(&sym) = self.by_str.get(s) {
            return sym;
        }
        let sym = Sym(self.strings.len() as u32);
        let owned = s.to_owned();
        self.strings.push(owned.clone());
        self.by_str.insert(owned, sym);
        sym
    }

    pub fn lookup(&self, s: &str) -> Option<Sym> {
        self.by_str.get(s).copied()
    }

    pub fn resolve(&self, sym: Sym) -> &str {
        self.strings.get(sym.0 as usize).map(String::as_str).unwrap_or("")
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BitSet {
    words: Vec<u64>,
}

impl BitSet {
    pub fn with_capacity(bits: usize) -> Self {
        Self {
            words: vec![0; bits.div_ceil(64)],
        }
    }

    pub fn set(&mut self, idx: usize) {
        let word = idx / 64;
        if word >= self.words.len() {
            self.words.resize(word + 1, 0);
        }
        self.words[word] |= 1u64 << (idx % 64);
    }

    #[inline]
    pub fn contains(&self, idx: usize) -> bool {
        let word = idx / 64;
        word < self.words.len() && (self.words[word] & (1u64 << (idx % 64))) != 0
    }

    pub fn clear(&mut self) {
        self.words.fill(0);
    }

    pub fn union_with(&mut self, other: &BitSet) {
        if other.words.len() > self.words.len() {
            self.words.resize(other.words.len(), 0);
        }
        for (dst, src) in self.words.iter_mut().zip(&other.words) {
            *dst |= *src;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.words.iter().all(|&w| w == 0)
    }

    pub fn count_ones(&self) -> usize {
        self.words.iter().map(|w| w.count_ones() as usize).sum()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lane {
    pub name: String,
    pub lane: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workflow {
    pub n: usize,
    pub goal: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub id: String,
    pub slc: usize,
    pub band: String,
    pub lane: String,
    pub kind: String,
    pub title: String,
    pub props: Vec<Prop>,
    pub collections: Vec<Collection>,
    pub wire: Option<WireNode>,
    pub emd_gwt_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapNote {
    pub slc: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct JoinPair {
    pub from_id: String,
    pub to_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProPair {
    pub left_slc: usize,
    pub right_slc: usize,
    pub lane: String,
    pub left_pro_id: String,
    pub right_pro_id: String,
    pub rmo_id: String,
    pub com_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GwtTimeline {
    pub slc: usize,
    pub id: String,
    pub is_emd: bool,
    pub rmo_id: String,
    pub cards: Vec<GwtCard>,
}

#[derive(Debug, Clone)]
pub struct BoardState {
    pub title: String,
    pub usrs: Vec<Lane>,
    pub svcs: Vec<Lane>,
    pub wfls: Vec<Workflow>,
    pub slices: usize,
    pub slice_types: HashMap<usize, String>,
    pub cards: Vec<Card>,
    pub card_by_id: HashMap<String, usize>,
    pub auto_paired_evts: HashSet<String>,
    pub maps: Vec<MapNote>,
    pub joins: Vec<JoinPair>,
    pub gwts: Vec<GwtTimeline>,
    pub snapshot_html: Option<String>,
}

pub fn kebab(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_dash = false;
    for ch in s.trim().chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "item".to_string()
    } else {
        out
    }
}

pub fn lane_key_of(label: &str) -> String {
    let base = match label.find('(') {
        Some(i) => label[..i].trim(),
        None => label.trim(),
    };
    kebab(if base.is_empty() { label } else { base })
}

impl Default for BoardState {
    fn default() -> Self {
        Self {
            title: "EMD".to_string(),
            usrs: Vec::new(),
            svcs: Vec::new(),
            wfls: Vec::new(),
            slices: 0,
            slice_types: HashMap::new(),
            cards: Vec::new(),
            card_by_id: HashMap::new(),
            auto_paired_evts: HashSet::new(),
            maps: Vec::new(),
            joins: Vec::new(),
            gwts: Vec::new(),
            snapshot_html: None,
        }
    }
}

impl BoardState {
    pub fn card(&self, id: &str) -> Option<&Card> {
        self.card_by_id.get(id).and_then(|&i| self.cards.get(i))
    }

    pub fn card_mut(&mut self, id: &str) -> Option<&mut Card> {
        self.card_by_id
            .get(id)
            .copied()
            .and_then(|i| self.cards.get_mut(i))
    }

    pub fn pro_pairs(&self) -> Vec<ProPair> {
        let mut pairs = Vec::new();
        if self.slices < 2 {
            return pairs;
        }
        for s in 1..self.slices {
            let Some(rmo) = self
                .cards
                .iter()
                .find(|c| c.slc == s && c.band == "mba" && c.kind == "rmo")
            else {
                continue;
            };
            let Some(com) = self
                .cards
                .iter()
                .find(|c| c.slc == s + 1 && c.band == "mba" && c.kind == "com")
            else {
                continue;
            };
            for left_pro in self
                .cards
                .iter()
                .filter(|c| c.slc == s && c.band == "uba" && c.kind == "pro")
            {
                if let Some(right_pro) = self.cards.iter().find(|c| {
                    c.slc == s + 1 && c.band == "uba" && c.kind == "pro" && c.lane == left_pro.lane
                }) {
                    pairs.push(ProPair {
                        left_slc: s,
                        right_slc: s + 1,
                        lane: left_pro.lane.clone(),
                        left_pro_id: left_pro.id.clone(),
                        right_pro_id: right_pro.id.clone(),
                        rmo_id: rmo.id.clone(),
                        com_id: com.id.clone(),
                    });
                }
            }
        }
        pairs
    }

    pub fn pro_pair_for_slice(&self, slc: usize) -> Option<ProPair> {
        self.pro_pairs()
            .into_iter()
            .find(|p| p.left_slc == slc || p.right_slc == slc)
    }

    pub fn pro_pair_for_pro_card(&self, card_id: &str) -> Option<ProPair> {
        self.pro_pairs()
            .into_iter()
            .find(|p| p.left_pro_id == card_id || p.right_pro_id == card_id)
    }

    pub fn is_pro_seam(&self, insert_at: usize) -> bool {
        self.pro_pairs()
            .into_iter()
            .any(|p| p.right_slc == insert_at)
    }

    pub fn ensure_default_pro_lane(&mut self) -> String {
        if let Some(u) = self.usrs.iter().find(|u| {
            let l = u.lane.to_ascii_lowercase();
            let n = u.name.to_ascii_lowercase();
            l == "system" || n.contains("automation") || n.contains("system")
        }) {
            return u.lane.clone();
        }
        let lane = Self::unique_lane_key(&self.usrs, "system");
        self.usrs.push(Lane {
            name: "System (Automation)".to_string(),
            lane: lane.clone(),
        });
        lane
    }

    pub fn svc_name_for_lane(&self, lane: &str) -> String {
        self.svcs
            .iter()
            .find(|s| s.lane == lane)
            .map(|s| s.name.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| lane.to_string())
    }

    /// Formats 1-based global slice index as `"W.S"` when inside a workflow, else `"<slc>"`.
    pub fn slice_label(&self, slc: usize) -> String {
        if slc >= 1 {
            for (i, w) in self.wfls.iter().enumerate() {
                if w.end >= w.start && slc >= w.start && slc <= w.end {
                    let wn = if w.n > 0 { w.n } else { i + 1 };
                    return format!("{wn}.{}", slc - w.start + 1);
                }
            }
        }
        slc.to_string()
    }

    pub fn rmo_locked_svc_lane(&self, rmo_id: &str) -> Option<String> {
        for j in &self.joins {
            if j.to_id != rmo_id {
                continue;
            }
            if let Some(evt) = self.card(&j.from_id)
                && evt.kind == "evt"
                && !evt.lane.is_empty()
            {
                return Some(evt.lane.clone());
            }
        }
        None
    }

    pub fn rmo_svc_violations(&self) -> HashMap<String, Vec<String>> {
        let mut by_rmo: HashMap<String, HashSet<String>> = HashMap::new();
        for j in &self.joins {
            let (Some(src), Some(dst)) = (self.card(&j.from_id), self.card(&j.to_id)) else {
                continue;
            };
            if src.kind == "evt" && dst.kind == "rmo" && !src.lane.is_empty() {
                by_rmo
                    .entry(dst.id.clone())
                    .or_default()
                    .insert(src.lane.clone());
            }
        }
        let mut out = HashMap::new();
        for (rmo_id, lanes) in by_rmo {
            if lanes.len() > 1 {
                let mut names: Vec<String> = lanes
                    .into_iter()
                    .map(|l| self.svc_name_for_lane(&l))
                    .collect();
                names.sort();
                out.insert(rmo_id, names);
            }
        }
        out
    }

    pub fn can_join_evt_to_rmo(&self, evt_id: &str, rmo_id: &str) -> Result<(), String> {
        let Some(evt) = self.card(evt_id) else {
            return Err("Event card not found.".to_string());
        };
        if evt.kind != "evt" {
            return Ok(());
        }
        if let Some(locked_lane) = self.rmo_locked_svc_lane(rmo_id)
            && !evt.lane.is_empty()
            && evt.lane != locked_lane
        {
            return Err(format!(
                "RMO '{}' already reads from SVC '{}'; use a PRO unit to cross services.",
                self.card(rmo_id).map(|c| c.title.as_str()).unwrap_or(rmo_id),
                self.svc_name_for_lane(&locked_lane)
            ));
        }
        Ok(())
    }

    fn unique_card_id(&self, prefix: &str, title: &str) -> String {
        let base = format!("{prefix}-{}", kebab(title));
        if !self.card_by_id.contains_key(&base) {
            return base;
        }
        let mut n = 2usize;
        loop {
            let cand = format!("{base}-{n}");
            if !self.card_by_id.contains_key(&cand) {
                return cand;
            }
            n += 1;
        }
    }

    fn unique_lane_key(list: &[Lane], base: &str) -> String {
        let used: HashSet<&str> = list.iter().map(|l| l.lane.as_str()).collect();
        if !used.contains(base) {
            return base.to_string();
        }
        let mut n = 2usize;
        loop {
            let cand = format!("{base}-{n}");
            if !used.contains(cand.as_str()) {
                return cand;
            }
            n += 1;
        }
    }

    fn insert_card(&mut self, card: Card) {
        if let Some(&existing_idx) = self.card_by_id.get(&card.id) {
            self.cards[existing_idx] = card;
        } else {
            let idx = self.cards.len();
            self.card_by_id.insert(card.id.clone(), idx);
            self.cards.push(card);
        }
    }

    fn remove_card(&mut self, id: &str) {
        let Some(idx) = self.card_by_id.remove(id) else {
            return;
        };
        self.cards.remove(idx);
        for (i, c) in self.cards.iter().enumerate() {
            if i >= idx {
                self.card_by_id.insert(c.id.clone(), i);
            }
        }
        self.joins
            .retain(|j| j.from_id != id && j.to_id != id);
    }

    pub fn apply_event(&mut self, ev: &BoardEvent) {
        if let BoardEvent::BoardSnapshotRecorded { html } = ev {
            self.snapshot_html = if html.is_empty() {
                None
            } else {
                Some(html.clone())
            };
            return;
        }
        self.snapshot_html = None;

        match ev {
            BoardEvent::BoardTitleSet { title } => {
                self.title = if title.is_empty() {
                    "EMD".to_string()
                } else {
                    title.clone()
                };
            }
            BoardEvent::UserAdded { name, lane } => {
                let name = if name.trim().is_empty() {
                    "User (Role)".to_string()
                } else {
                    name.trim().to_string()
                };
                let desired = lane
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| lane_key_of(&name));
                if !self
                    .usrs
                    .iter()
                    .any(|u| u.lane == desired && u.name == name)
                {
                    let final_lane = if self.usrs.iter().any(|u| u.lane == desired) {
                        Self::unique_lane_key(&self.usrs, &desired)
                    } else {
                        desired
                    };
                    self.usrs.push(Lane {
                        name,
                        lane: final_lane,
                    });
                }
            }
            BoardEvent::ServiceAdded { name, lane } => {
                let name = if name.trim().is_empty() {
                    "Service".to_string()
                } else {
                    name.trim().to_string()
                };
                let desired = lane
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| lane_key_of(&name));
                if !self
                    .svcs
                    .iter()
                    .any(|s| s.lane == desired && s.name == name)
                {
                    let final_lane = if self.svcs.iter().any(|s| s.lane == desired) {
                        Self::unique_lane_key(&self.svcs, &desired)
                    } else {
                        desired
                    };
                    self.svcs.push(Lane {
                        name,
                        lane: final_lane,
                    });
                }
            }
            BoardEvent::LaneRenamed { band, lane, name } => {
                let list = if band == "svc" {
                    &mut self.svcs
                } else {
                    &mut self.usrs
                };
                if let Some(item) = list.iter_mut().find(|l| l.lane == *lane)
                    && !name.is_empty()
                {
                    item.name = name.clone();
                }
            }
            BoardEvent::WorkflowAdded { goal } => {
                let start = self.slices + 1;
                self.wfls.push(Workflow {
                    n: self.wfls.len() + 1,
                    goal: if goal.is_empty() {
                        "New workflow".to_string()
                    } else {
                        goal.clone()
                    },
                    start,
                    end: start.saturating_sub(1),
                });
            }
            BoardEvent::WorkflowRenamed { wfl_index, goal } => {
                if let Some(w) = self.wfls.get_mut(*wfl_index)
                    && !goal.is_empty()
                {
                    w.goal = goal.clone();
                }
            }
            BoardEvent::SliceAdded {
                wfl_index,
                slice_type,
                at,
                auto_placeholder,
            } => {
                let count = self.slices;
                let target_wfl_idx = wfl_index
                    .filter(|&i| i < self.wfls.len())
                    .or_else(|| self.wfls.len().checked_sub(1));
                let mut at = at.unwrap_or(count + 1).clamp(1, count + 1);
                if self.is_pro_seam(at) {
                    at = (at + 1).min(count + 1);
                }

                let st = slice_type
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("blank")
                    .to_string();
                let is_pro_unit = st == "pro" && auto_placeholder.unwrap_or(false);
                let insert_count = if is_pro_unit { 2usize } else { 1usize };

                if at <= count {
                    let mut next_types =
                        HashMap::with_capacity(self.slice_types.len() + insert_count);
                    for (&k, v) in &self.slice_types {
                        next_types.insert(if k >= at { k + insert_count } else { k }, v.clone());
                    }
                    self.slice_types = next_types;

                    for c in &mut self.cards {
                        if c.slc >= at {
                            c.slc += insert_count;
                        }
                    }
                    for m in &mut self.maps {
                        if m.slc >= at {
                            m.slc += insert_count;
                        }
                    }
                    for g in &mut self.gwts {
                        if g.slc >= at {
                            g.slc += insert_count;
                        }
                    }
                    for (idx, w) in self.wfls.iter_mut().enumerate() {
                        if Some(idx) == target_wfl_idx {
                            continue;
                        }
                        if w.end < w.start {
                            if w.start >= at {
                                w.start += insert_count;
                                w.end = w.start.saturating_sub(1);
                            }
                            continue;
                        }
                        if w.start >= at {
                            w.start += insert_count;
                        }
                        if w.end >= at {
                            w.end += insert_count;
                        }
                    }
                } else if let Some(t_idx) = target_wfl_idx {
                    for (idx, w) in self.wfls.iter_mut().enumerate() {
                        if idx > t_idx && w.end < w.start && w.start >= at {
                            w.start += insert_count;
                            w.end = w.start.saturating_sub(1);
                        }
                    }
                }

                self.slices = count + insert_count;
                if is_pro_unit {
                    self.slice_types.insert(at, "rmo".to_string());
                    self.slice_types.insert(at + 1, "com".to_string());
                } else {
                    self.slice_types.insert(at, st.clone());
                }

                if let Some(wi) = target_wfl_idx
                    && let Some(wfl) = self.wfls.get_mut(wi)
                {
                    if wfl.end < wfl.start {
                        wfl.start = at;
                        wfl.end = at + insert_count - 1;
                    } else {
                        if at < wfl.start {
                            wfl.start = at;
                        }
                        wfl.end += insert_count;
                    }
                }

                if is_pro_unit {
                    let pro_lane = self.ensure_default_pro_lane();
                    if self.svcs.is_empty() {
                        self.svcs.push(Lane {
                            name: "Service".to_string(),
                            lane: "service".to_string(),
                        });
                    }
                    let svc_lane = self.svcs[0].lane.clone();
                    let left_pro_id = self.unique_card_id("pro", "Processor");
                    self.insert_card(Card {
                        id: left_pro_id,
                        slc: at,
                        band: "uba".to_string(),
                        lane: pro_lane.clone(),
                        kind: "pro".to_string(),
                        title: "Processor".to_string(),
                        props: Vec::new(),
                        collections: Vec::new(),
                        wire: None,
                        emd_gwt_id: String::new(),
                    });
                    let rmo_id = self.unique_card_id("rmo", "Processor TODO");
                    self.insert_card(Card {
                        id: rmo_id,
                        slc: at,
                        band: "mba".to_string(),
                        lane: String::new(),
                        kind: "rmo".to_string(),
                        title: "Processor TODO".to_string(),
                        props: vec![Prop {
                            name: "taskId".to_string(),
                            value: "T-1".to_string(),
                        }],
                        collections: Vec::new(),
                        wire: None,
                        emd_gwt_id: String::new(),
                    });
                    let right_pro_id = self.unique_card_id("pro", "Processor");
                    self.insert_card(Card {
                        id: right_pro_id,
                        slc: at + 1,
                        band: "uba".to_string(),
                        lane: pro_lane,
                        kind: "pro".to_string(),
                        title: "Processor".to_string(),
                        props: Vec::new(),
                        collections: Vec::new(),
                        wire: None,
                        emd_gwt_id: String::new(),
                    });
                    let com_id = self.unique_card_id("com", "Process Task");
                    self.insert_card(Card {
                        id: com_id,
                        slc: at + 1,
                        band: "mba".to_string(),
                        lane: String::new(),
                        kind: "com".to_string(),
                        title: "Process Task".to_string(),
                        props: vec![Prop {
                            name: "taskId".to_string(),
                            value: "T-1".to_string(),
                        }],
                        collections: Vec::new(),
                        wire: None,
                        emd_gwt_id: String::new(),
                    });
                    let evt_id = self.unique_card_id("evt", "Task Processed");
                    self.insert_card(Card {
                        id: evt_id,
                        slc: at + 1,
                        band: "lba".to_string(),
                        lane: svc_lane,
                        kind: "evt".to_string(),
                        title: "Task Processed".to_string(),
                        props: vec![Prop {
                            name: "taskId".to_string(),
                            value: "T-1".to_string(),
                        }],
                        collections: Vec::new(),
                        wire: None,
                        emd_gwt_id: String::new(),
                    });
                } else if auto_placeholder.unwrap_or(false) && st != "blank" {
                    if self.usrs.is_empty() {
                        self.usrs.push(Lane {
                            name: "User (Role)".to_string(),
                            lane: "user".to_string(),
                        });
                    }
                    let usr_lane = self.usrs[0].lane.clone();
                    if st == "com" || st == "err" {
                        if self.svcs.is_empty() {
                            self.svcs.push(Lane {
                                name: "Service".to_string(),
                                lane: "service".to_string(),
                            });
                        }
                        let svc_lane = self.svcs[0].lane.clone();
                        let uba_id = self.unique_card_id("scr", "Screen");
                        self.insert_card(Card {
                            id: uba_id,
                            slc: at,
                            band: "uba".to_string(),
                            lane: usr_lane,
                            kind: "scr".to_string(),
                            title: "Screen".to_string(),
                            props: Vec::new(),
                            collections: Vec::new(),
                            wire: Some(WireNode::Col {
                                children: vec![WireNode::Heading {
                                    text: "Heading".to_string(),
                                }],
                            }),
                            emd_gwt_id: String::new(),
                        });
                        let com_id = self.unique_card_id("com", "Command");
                        self.insert_card(Card {
                            id: com_id,
                            slc: at,
                            band: "mba".to_string(),
                            lane: String::new(),
                            kind: "com".to_string(),
                            title: "Command".to_string(),
                            props: vec![Prop {
                                name: "name".to_string(),
                                value: "value".to_string(),
                            }],
                            collections: Vec::new(),
                            wire: None,
                            emd_gwt_id: String::new(),
                        });
                        let lba_kind = if st == "err" { "err" } else { "evt" };
                        let lba_title = if st == "err" { "Error" } else { "Event" };
                        let lba_id = self.unique_card_id(lba_kind, lba_title);
                        self.insert_card(Card {
                            id: lba_id,
                            slc: at,
                            band: "lba".to_string(),
                            lane: svc_lane,
                            kind: lba_kind.to_string(),
                            title: lba_title.to_string(),
                            props: vec![Prop {
                                name: "name".to_string(),
                                value: "value".to_string(),
                            }],
                            collections: Vec::new(),
                            wire: None,
                            emd_gwt_id: String::new(),
                        });
                    } else if st == "rmo" {
                        let scr_id = self.unique_card_id("scr", "Screen");
                        self.insert_card(Card {
                            id: scr_id,
                            slc: at,
                            band: "uba".to_string(),
                            lane: usr_lane,
                            kind: "scr".to_string(),
                            title: "Screen".to_string(),
                            props: Vec::new(),
                            collections: Vec::new(),
                            wire: Some(WireNode::Col {
                                children: vec![WireNode::Heading {
                                    text: "Heading".to_string(),
                                }],
                            }),
                            emd_gwt_id: String::new(),
                        });
                        let rmo_id = self.unique_card_id("rmo", "Read model");
                        self.insert_card(Card {
                            id: rmo_id,
                            slc: at,
                            band: "mba".to_string(),
                            lane: String::new(),
                            kind: "rmo".to_string(),
                            title: "Read model".to_string(),
                            props: vec![Prop {
                                name: "name".to_string(),
                                value: "value".to_string(),
                            }],
                            collections: Vec::new(),
                            wire: None,
                            emd_gwt_id: String::new(),
                        });
                    } else if st == "nav" {
                        let scr_id = self.unique_card_id("scr", "Screen");
                        self.insert_card(Card {
                            id: scr_id,
                            slc: at,
                            band: "uba".to_string(),
                            lane: usr_lane,
                            kind: "scr".to_string(),
                            title: "Screen".to_string(),
                            props: Vec::new(),
                            collections: Vec::new(),
                            wire: Some(WireNode::Col {
                                children: vec![WireNode::Heading {
                                    text: "Heading".to_string(),
                                }],
                            }),
                            emd_gwt_id: String::new(),
                        });
                    }
                }
            }
            BoardEvent::SliceRemoved { slc } => {
                let slc = *slc;
                if slc < 1 || slc > self.slices {
                    return;
                }
                let removed_ids: HashSet<String> = self
                    .cards
                    .iter()
                    .filter(|c| c.slc == slc)
                    .map(|c| c.id.clone())
                    .collect();
                for id in &removed_ids {
                    self.remove_card(id);
                    self.auto_paired_evts.remove(id);
                }
                for c in &mut self.cards {
                    if c.slc > slc {
                        c.slc -= 1;
                    }
                }

                let mut next_types = HashMap::with_capacity(self.slice_types.len());
                for (&n, v) in &self.slice_types {
                    if n == slc {
                        continue;
                    }
                    next_types.insert(if n > slc { n - 1 } else { n }, v.clone());
                }
                self.slice_types = next_types;

                self.maps.retain(|m| m.slc != slc);
                for m in &mut self.maps {
                    if m.slc > slc {
                        m.slc -= 1;
                    }
                }

                self.gwts.retain(|g| g.slc != slc);
                for g in &mut self.gwts {
                    if g.slc > slc {
                        g.slc -= 1;
                    }
                }

                self.joins.retain(|j| {
                    !removed_ids.contains(&j.from_id) && !removed_ids.contains(&j.to_id)
                });

                for w in &mut self.wfls {
                    if slc < w.start {
                        w.start -= 1;
                        w.end -= 1;
                    } else if slc <= w.end {
                        w.end = w.end.saturating_sub(1);
                    }
                }
                self.wfls.retain(|w| w.end >= w.start);
                self.slices = self.slices.saturating_sub(1);
            }
            BoardEvent::CardAdded {
                id,
                slc,
                band,
                lane,
                kind,
                title,
                props,
                collections,
                wire,
                emd_gwt_id,
            } => {
                let kind_str = kind.as_deref().filter(|s| !s.is_empty()).unwrap_or("com");
                let final_id = id
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| {
                        self.unique_card_id(
                            kind_str,
                            if title.is_empty() { "Card" } else { title },
                        )
                    });
                let band_str = band
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(if kind_str == "scr" || kind_str == "pro" {
                        "uba"
                    } else if kind_str == "evt" || kind_str == "err" {
                        "lba"
                    } else {
                        "mba"
                    })
                    .to_string();
                let slc_num = slc.unwrap_or(1).max(1);
                if band_str == "mba" && (kind_str == "com" || kind_str == "rmo") {
                    let cur = self.slice_types.get(&slc_num).map(String::as_str);
                    if cur.is_none() || cur == Some("blank") {
                        self.slice_types.insert(slc_num, kind_str.to_string());
                    }
                }
                if band_str == "lba" {
                    let replace_ids: Vec<String> = self
                        .cards
                        .iter()
                        .filter(|c| {
                            c.slc == slc_num
                                && c.band == "lba"
                                && self.auto_paired_evts.contains(&c.id)
                        })
                        .map(|c| c.id.clone())
                        .collect();
                    for old_id in replace_ids {
                        self.remove_card(&old_id);
                        self.auto_paired_evts.remove(&old_id);
                    }
                }
                self.auto_paired_evts.remove(&final_id);
                self.insert_card(Card {
                    id: final_id,
                    slc: slc_num,
                    band: band_str.clone(),
                    lane: lane.clone().unwrap_or_default(),
                    kind: kind_str.to_string(),
                    title: title.clone(),
                    props: props.clone(),
                    collections: collections.clone(),
                    wire: wire.clone(),
                    emd_gwt_id: emd_gwt_id.clone().unwrap_or_default(),
                });
                // Event modeling rule: adding a Command automatically adds its paired Event in LBA
                // unless an Event/Error is already present in that slice.
                if band_str == "mba"
                    && kind_str == "com"
                    && !self
                        .cards
                        .iter()
                        .any(|c| c.slc == slc_num && c.band == "lba")
                {
                    if self.svcs.is_empty() {
                        self.svcs.push(Lane {
                            name: "Service".to_string(),
                            lane: "service".to_string(),
                        });
                    }
                    let svc_lane = self.svcs[0].lane.clone();
                    let evt_title = if title.trim().is_empty() || title.eq_ignore_ascii_case("command")
                    {
                        "Event".to_string()
                    } else {
                        format!("{} Event", title.trim())
                    };
                    let evt_id = self.unique_card_id("evt", &evt_title);
                    self.auto_paired_evts.insert(evt_id.clone());
                    self.insert_card(Card {
                        id: evt_id,
                        slc: slc_num,
                        band: "lba".to_string(),
                        lane: svc_lane,
                        kind: "evt".to_string(),
                        title: evt_title,
                        props: Vec::new(),
                        collections: Vec::new(),
                        wire: None,
                        emd_gwt_id: String::new(),
                    });
                }
            }
            BoardEvent::CardRemoved { card_id } => {
                self.auto_paired_evts.remove(card_id);
                self.remove_card(card_id);
            }
            BoardEvent::CardRenamed { card_id, title } => {
                self.auto_paired_evts.remove(card_id);
                let partner_id = self.pro_pair_for_pro_card(card_id).map(|p| {
                    if p.left_pro_id == *card_id {
                        p.right_pro_id
                    } else {
                        p.left_pro_id
                    }
                });
                if let Some(c) = self.card_mut(card_id) {
                    c.title = title.clone();
                }
                if let Some(pid) = partner_id
                    && let Some(c) = self.card_mut(&pid)
                {
                    c.title = title.clone();
                }
            }
            BoardEvent::EventRenamed {
                card_id,
                old_title,
                new_title,
                propagate,
            } => {
                let new_t = new_title.trim().to_string();
                if new_t.is_empty() {
                    return;
                }
                let mut old_t = old_title.trim().to_string();
                if old_t.is_empty()
                    && let Some(cid) = card_id
                    && let Some(c) = self.card(cid)
                {
                    old_t = c.title.trim().to_string();
                }
                if let Some(cid) = card_id {
                    self.auto_paired_evts.remove(cid);
                    if let Some(c) = self.card_mut(cid) {
                        c.title = new_t.clone();
                    }
                }
                if *propagate && !old_t.is_empty() {
                    for c in &mut self.cards {
                        if c.kind == "evt" && c.title.trim() == old_t {
                            c.title = new_t.clone();
                        }
                    }
                    for gwt in &mut self.gwts {
                        for gc in &mut gwt.cards {
                            if gc.kind == "evt" && gc.title.trim() == old_t {
                                gc.title = new_t.clone();
                            }
                        }
                    }
                }
            }
            BoardEvent::PropertyRenamed {
                card_id,
                old_name,
                new_name,
                propagated,
            } => {
                let old_t = old_name.trim().to_string();
                let new_t = new_name.trim().to_string();
                if old_t.is_empty() || new_t.is_empty() || old_t == new_t {
                    return;
                }
                if *propagated {
                    for c in &mut self.cards {
                        for p in &mut c.props {
                            if p.name.trim() == old_t {
                                p.name = new_t.clone();
                            }
                        }
                        crate::refactor::rename_prop_in_collections(
                            &mut c.collections,
                            &old_t,
                            &new_t,
                        );
                        if let Some(w) = &mut c.wire {
                            crate::refactor::rename_prop_in_wire(w, &old_t, &new_t);
                        }
                    }
                    for m in &mut self.maps {
                        if let Some(rewritten) =
                            crate::refactor::rename_prop_in_map_text(&m.text, &old_t, &new_t)
                        {
                            m.text = rewritten;
                        }
                    }
                    for gwt in &mut self.gwts {
                        for gc in &mut gwt.cards {
                            for p in &mut gc.props {
                                if p.name.trim() == old_t {
                                    p.name = new_t.clone();
                                }
                            }
                            crate::refactor::rename_prop_in_collections(
                                &mut gc.collections,
                                &old_t,
                                &new_t,
                            );
                        }
                    }
                } else {
                    self.auto_paired_evts.remove(card_id);
                    let partner_id = self
                        .card(card_id)
                        .filter(|c| c.kind == "pro")
                        .and_then(|_| self.pro_pair_for_pro_card(card_id))
                        .map(|p| {
                            if p.left_pro_id == *card_id {
                                p.right_pro_id
                            } else {
                                p.left_pro_id
                            }
                        });
                    if let Some(c) = self.card_mut(card_id) {
                        for p in &mut c.props {
                            if p.name.trim() == old_t {
                                p.name = new_t.clone();
                            }
                        }
                        crate::refactor::rename_prop_in_collections(
                            &mut c.collections,
                            &old_t,
                            &new_t,
                        );
                    }
                    if let Some(pid) = partner_id
                        && let Some(c) = self.card_mut(&pid)
                    {
                        for p in &mut c.props {
                            if p.name.trim() == old_t {
                                p.name = new_t.clone();
                            }
                        }
                        crate::refactor::rename_prop_in_collections(
                            &mut c.collections,
                            &old_t,
                            &new_t,
                        );
                    }
                }
            }
            BoardEvent::CardMovedLane { card_id, lane } => {
                self.auto_paired_evts.remove(card_id);
                let partner_id = self.pro_pair_for_pro_card(card_id).map(|p| {
                    if p.left_pro_id == *card_id {
                        p.right_pro_id
                    } else {
                        p.left_pro_id
                    }
                });
                if let Some(c) = self.card_mut(card_id) {
                    c.lane = lane.clone();
                }
                if let Some(pid) = partner_id
                    && let Some(c) = self.card_mut(&pid)
                {
                    c.lane = lane.clone();
                }
            }
            BoardEvent::CardPropsSet { card_id, props } => {
                self.auto_paired_evts.remove(card_id);
                let partner_id = self
                    .card(card_id)
                    .filter(|c| c.kind == "pro")
                    .and_then(|_| self.pro_pair_for_pro_card(card_id))
                    .map(|p| {
                        if p.left_pro_id == *card_id {
                            p.right_pro_id
                        } else {
                            p.left_pro_id
                        }
                    });
                if let Some(c) = self.card_mut(card_id) {
                    c.props = props.clone();
                }
                if let Some(pid) = partner_id
                    && let Some(c) = self.card_mut(&pid)
                {
                    c.props = props.clone();
                }
            }
            BoardEvent::CardCollectionsSet {
                card_id,
                collections,
            } => {
                self.auto_paired_evts.remove(card_id);
                if let Some(c) = self.card_mut(card_id) {
                    c.collections = collections.clone();
                }
            }
            BoardEvent::ScreenWireSet { card_id, wire } => {
                if let Some(c) = self.card_mut(card_id) {
                    c.wire = wire.clone();
                }
            }
            BoardEvent::MapAdded { slc, text } => {
                self.maps.push(MapNote {
                    slc: (*slc).max(1),
                    text: text.clone(),
                });
            }
            BoardEvent::JoinAdded { from_id, to_id } => {
                if !from_id.is_empty()
                    && !to_id.is_empty()
                    && !self
                        .joins
                        .iter()
                        .any(|j| j.from_id == *from_id && j.to_id == *to_id)
                {
                    self.joins.push(JoinPair {
                        from_id: from_id.clone(),
                        to_id: to_id.clone(),
                    });
                }
            }
            BoardEvent::JoinsSet {
                target_id,
                source_ids,
            } => {
                self.joins.retain(|j| j.to_id != *target_id);
                for s in source_ids {
                    if !self
                        .joins
                        .iter()
                        .any(|j| j.from_id == *s && j.to_id == *target_id)
                    {
                        self.joins.push(JoinPair {
                            from_id: s.clone(),
                            to_id: target_id.clone(),
                        });
                    }
                }
            }
            BoardEvent::GwtTimelineAdded {
                slc,
                id,
                is_emd,
                rmo_id,
                cards,
            } => {
                let rmo_id_str = rmo_id.clone().unwrap_or_default();
                let tl_id = id
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| {
                        if *is_emd && !rmo_id_str.is_empty() {
                            format!("emd-gwt-{rmo_id_str}")
                        } else {
                            String::new()
                        }
                    });
                self.gwts.push(GwtTimeline {
                    slc: slc.unwrap_or(1).max(1),
                    id: tl_id.clone(),
                    is_emd: *is_emd,
                    rmo_id: rmo_id_str.clone(),
                    cards: cards.clone(),
                });
                if *is_emd && !rmo_id_str.is_empty()
                    && let Some(c) = self.card_mut(&rmo_id_str)
                {
                    c.emd_gwt_id = tl_id;
                }
            }
            BoardEvent::BoardSnapshotRecorded { .. } => {}
        }
    }

    pub fn project_events(events: &[BoardEvent]) -> Self {
        let mut state = Self::default();
        for ev in events {
            state.apply_event(ev);
        }
        state
    }

    pub fn slice_kind(&self, slc: usize) -> &str {
        let has_com = self
            .cards
            .iter()
            .any(|c| c.slc == slc && c.band == "mba" && c.kind == "com");
        if has_com {
            return "com";
        }
        let has_rmo = self
            .cards
            .iter()
            .any(|c| c.slc == slc && c.band == "mba" && c.kind == "rmo");
        if has_rmo {
            return "rmo";
        }
        self.slice_types
            .get(&slc)
            .map(String::as_str)
            .unwrap_or("nav")
    }
}

/// Append-only event log with periodic checkpoint snapshots (every 64 events)
/// for $O(1)$-bounded history scrubbing.
#[derive(Debug, Clone)]
pub struct EventLog {
    events: Vec<BoardEvent>,
    checkpoints: Vec<BoardState>, // index i = state at i * CHECKPOINT_STRIDE
    current: BoardState,
}

impl Default for EventLog {
    fn default() -> Self {
        Self::new()
    }
}

impl EventLog {
    pub const CHECKPOINT_STRIDE: usize = 64;

    pub fn new() -> Self {
        let init = BoardState::default();
        Self {
            events: Vec::new(),
            checkpoints: vec![init.clone()],
            current: init,
        }
    }

    pub fn from_events(events: Vec<BoardEvent>) -> Self {
        let mut log = Self::new();
        for ev in events {
            log.push(ev);
        }
        log
    }

    pub fn push(&mut self, ev: BoardEvent) {
        self.current.apply_event(&ev);
        self.events.push(ev);
        if self.events.len().is_multiple_of(Self::CHECKPOINT_STRIDE) {
            self.checkpoints.push(self.current.clone());
        }
    }

    pub fn events(&self) -> &[BoardEvent] {
        &self.events
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn current_state(&self) -> &BoardState {
        &self.current
    }

    pub fn state_at(&self, cursor: usize) -> BoardState {
        let limit = cursor.min(self.events.len());
        if limit == self.events.len() {
            return self.current.clone();
        }
        let cp_idx = limit / Self::CHECKPOINT_STRIDE;
        let base_count = cp_idx * Self::CHECKPOINT_STRIDE;
        let mut state = self.checkpoints[cp_idx].clone();
        for ev in &self.events[base_count..limit] {
            state.apply_event(ev);
        }
        state
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UbaGapMode {
    None,
    Shaft,
    ArrowUpShaft,
}

/// Precomputed vertical corridor layout across every slice and lane.
#[derive(Debug, Clone)]
pub struct CorridorPlan {
    pub incoming_rmo_to_scr: HashSet<String>,
    pub incoming_err_to_scr: HashSet<String>,
    pub pro_left_slices: HashSet<usize>,
    pub slice_kind: Vec<String>,              // 1-indexed (len = slices + 1)
    pub top_active_uba: Vec<Option<usize>>,   // 1-indexed
    pub bottom_active_lba: Vec<Option<usize>>, // 1-indexed
}

impl CorridorPlan {
    pub fn compute(state: &BoardState) -> Self {
        let mut incoming_rmo_to_scr = HashSet::new();
        let mut incoming_err_to_scr = HashSet::new();
        for j in &state.joins {
            if let (Some(src), Some(dst)) = (state.card(&j.from_id), state.card(&j.to_id))
                && src.slc < dst.slc
            {
                if src.kind == "rmo" {
                    incoming_rmo_to_scr.insert(j.to_id.clone());
                } else if src.kind == "err" {
                    incoming_err_to_scr.insert(j.to_id.clone());
                }
            }
        }
        let pro_left_slices: HashSet<usize> =
            state.pro_pairs().into_iter().map(|p| p.left_slc).collect();

        let slices = state.slices;
        let mut slice_kind = vec![String::new(); slices + 1];
        let mut top_active_uba = vec![None; slices + 1];
        let mut bottom_active_lba = vec![None; slices + 1];

        for s in 1..=slices {
            let has_com = state
                .cards
                .iter()
                .any(|c| c.slc == s && c.band == "mba" && c.kind == "com");
            let has_rmo = state
                .cards
                .iter()
                .any(|c| c.slc == s && c.band == "mba" && c.kind == "rmo");
            let sk = if has_com {
                "com"
            } else if has_rmo {
                "rmo"
            } else {
                "nav"
            };
            slice_kind[s] = sk.to_string();

            for (u_idx, usr) in state.usrs.iter().enumerate() {
                let has_cards = state
                    .cards
                    .iter()
                    .any(|c| c.slc == s && c.band == "uba" && c.lane == usr.lane);
                if has_cards {
                    let mode = Self::uba_gap_mode_inner(
                        &slice_kind[s],
                        pro_left_slices.contains(&s),
                        state
                            .cards
                            .iter()
                            .filter(|c| c.slc == s && c.band == "uba" && c.lane == usr.lane),
                        &incoming_rmo_to_scr,
                        &incoming_err_to_scr,
                    );
                    if mode != UbaGapMode::None {
                        top_active_uba[s] = Some(u_idx);
                        break;
                    }
                }
            }

            if sk == "com" {
                for (svc_idx, svc) in state.svcs.iter().enumerate().rev() {
                    if state
                        .cards
                        .iter()
                        .any(|c| c.slc == s && c.band == "lba" && c.lane == svc.lane)
                    {
                        bottom_active_lba[s] = Some(svc_idx);
                        break;
                    }
                }
            }
        }

        Self {
            incoming_rmo_to_scr,
            incoming_err_to_scr,
            pro_left_slices,
            slice_kind,
            top_active_uba,
            bottom_active_lba,
        }
    }

    fn uba_gap_mode_inner<'a>(
        slice_kind: &str,
        is_pro_left: bool,
        mut cell_cards: impl Iterator<Item = &'a Card>,
        incoming_rmo_to_scr: &HashSet<String>,
        incoming_err_to_scr: &HashSet<String>,
    ) -> UbaGapMode {
        let cards: Vec<&Card> = cell_cards.by_ref().collect();
        if slice_kind == "com" {
            return UbaGapMode::Shaft;
        }
        if slice_kind == "rmo" {
            if is_pro_left && cards.iter().any(|c| c.kind == "pro") {
                return UbaGapMode::Shaft;
            }
            return UbaGapMode::ArrowUpShaft;
        }
        let mut has_err = false;
        for c in cards {
            if incoming_rmo_to_scr.contains(&c.id) {
                return UbaGapMode::ArrowUpShaft;
            }
            if incoming_err_to_scr.contains(&c.id) {
                has_err = true;
            }
        }
        if has_err {
            UbaGapMode::Shaft
        } else {
            UbaGapMode::None
        }
    }

    pub fn uba_gap_mode(&self, state: &BoardState, slc: usize, usr_idx: usize) -> UbaGapMode {
        let Some(usr) = state.usrs.get(usr_idx) else {
            return UbaGapMode::None;
        };
        let mut cards = state
            .cards
            .iter()
            .filter(|c| c.slc == slc && c.band == "uba" && c.lane == usr.lane)
            .peekable();
        if cards.peek().is_some() {
            let sk = self.slice_kind.get(slc).map(String::as_str).unwrap_or("nav");
            return Self::uba_gap_mode_inner(
                sk,
                self.pro_left_slices.contains(&slc),
                cards,
                &self.incoming_rmo_to_scr,
                &self.incoming_err_to_scr,
            );
        }
        if let Some(top) = self.top_active_uba.get(slc).copied().flatten()
            && usr_idx > top
        {
            return UbaGapMode::Shaft;
        }
        UbaGapMode::None
    }

    pub fn lba_needs_passthrough(&self, state: &BoardState, slc: usize, svc_idx: usize) -> bool {
        let Some(svc) = state.svcs.get(svc_idx) else {
            return false;
        };
        let has_cards = state
            .cards
            .iter()
            .any(|c| c.slc == slc && c.band == "lba" && c.lane == svc.lane);
        if has_cards {
            return false;
        }
        matches!(self.bottom_active_lba.get(slc).copied().flatten(), Some(bot) if svc_idx < bot)
    }
}
