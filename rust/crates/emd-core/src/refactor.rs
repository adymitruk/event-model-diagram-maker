use crate::events::{Collection, CollectionCell, TableCell, WireNode};
use crate::state::{BoardState, Card};
use crate::trace::parse_map_rules;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyRenamePlan {
    pub old_name: String,
    pub new_name: String,
    pub old_name_unique: bool,
    pub new_name_unique: bool,
    pub propagated: bool,
    pub reason: String,
    pub affected_card_ids: Vec<String>,
    pub affected_cards: usize,
    pub affected_wireframes: usize,
    pub affected_maps: usize,
    pub affected_gwts: usize,
}

fn collect_wire_props(node: &WireNode, out: &mut HashSet<String>) {
    match node {
        WireNode::Col { children } | WireNode::Row { children, .. } | WireNode::Area { children, .. } => {
            for c in children {
                collect_wire_props(c, out);
            }
        }
        WireNode::Group {
            data_prop,
            children,
            ..
        } => {
            if !data_prop.trim().is_empty() {
                out.insert(data_prop.trim().to_string());
            }
            for c in children {
                collect_wire_props(c, out);
            }
        }
        WireNode::Label { data_prop, .. }
        | WireNode::Text { data_prop, .. }
        | WireNode::Date { data_prop, .. }
        | WireNode::Dropdown { data_prop, .. }
        | WireNode::Radio { data_prop, .. }
        | WireNode::Span { data_prop, .. }
        | WireNode::Button { data_prop, .. } => {
            if !data_prop.trim().is_empty() {
                out.insert(data_prop.trim().to_string());
            }
        }
        WireNode::Heading { .. } => {}
        WireNode::GameScene { elements, .. } => {
            for el in elements {
                if !el.data_prop.trim().is_empty() {
                    out.insert(el.data_prop.trim().to_string());
                }
            }
        }
        WireNode::Table { headers, rows } => {
            for cell in headers {
                collect_table_cell_props(cell, out);
            }
            for row in rows {
                for cell in row {
                    collect_table_cell_props(cell, out);
                }
            }
        }
    }
}

fn collect_table_cell_props(cell: &TableCell, out: &mut HashSet<String>) {
    match cell {
        TableCell::Node(n) => collect_wire_props(n, out),
        TableCell::CellWrapper {
            data_prop, content, ..
        } => {
            if !data_prop.trim().is_empty() {
                out.insert(data_prop.trim().to_string());
            }
            collect_table_cell_props(content, out);
        }
        TableCell::RichText { data_prop, .. } => {
            if !data_prop.trim().is_empty() {
                out.insert(data_prop.trim().to_string());
            }
        }
        TableCell::Text(_) => {}
    }
}

fn collect_collections_props(cols: &[Collection], out: &mut HashSet<String>) {
    for col in cols {
        for h in &col.headers {
            if !h.trim().is_empty() {
                out.insert(h.trim().to_string());
            }
        }
        for row in &col.rows {
            for cell in row {
                if let CollectionCell::PropVal { name: Some(n), .. } = cell
                    && !n.trim().is_empty()
                {
                    out.insert(n.trim().to_string());
                }
            }
        }
    }
}

fn card_prop_names(card: &Card) -> HashSet<String> {
    let mut out = HashSet::new();
    for p in &card.props {
        if !p.name.trim().is_empty() {
            out.insert(p.name.trim().to_string());
        }
    }
    collect_collections_props(&card.collections, &mut out);
    if let Some(w) = &card.wire {
        collect_wire_props(w, &mut out);
    }
    out
}

fn state_has_prop_anywhere(state: &BoardState, prop_name: &str) -> bool {
    let target = prop_name.trim();
    if target.is_empty() {
        return false;
    }
    for card in &state.cards {
        if card_prop_names(card).contains(target) {
            return true;
        }
    }
    for map in &state.maps {
        for (ins, outs) in parse_map_rules(&map.text) {
            if ins.iter().any(|p| p == target) || outs.iter().any(|p| p == target) {
                return true;
            }
        }
    }
    for gwt in &state.gwts {
        for gc in &gwt.cards {
            if gc.props.iter().any(|p| p.name.trim() == target) {
                return true;
            }
            let mut cprops = HashSet::new();
            collect_collections_props(&gc.collections, &mut cprops);
            if cprops.contains(target) {
                return true;
            }
        }
    }
    false
}

struct DisjointSet {
    parent: Vec<usize>,
}

impl DisjointSet {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, x: usize) -> usize {
        if self.parent[x] != x {
            self.parent[x] = self.find(self.parent[x]);
        }
        self.parent[x]
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            self.parent[rb] = ra;
        }
    }
}

fn is_old_name_unique_in_model(state: &BoardState, target_card_idx: Option<usize>, old_name: &str) -> bool {
    let target = old_name.trim();
    if target.is_empty() {
        return false;
    }
    let mut carriers = Vec::new();
    let mut carrier_pos: HashMap<usize, usize> = HashMap::new();
    for (idx, card) in state.cards.iter().enumerate() {
        if card_prop_names(card).contains(target) {
            carrier_pos.insert(idx, carriers.len());
            carriers.push(idx);
        }
    }
    if carriers.len() <= 1 {
        return true;
    }

    let mut dsu = DisjointSet::new(carriers.len());

    // Union carriers sharing the same slice (e.g. SCR -> COM -> EVT -> RMO -> SCR)
    // or the same (kind, title) (e.g. multiple instances of the same EVT or SCR).
    let mut by_slc: HashMap<usize, usize> = HashMap::new();
    let mut by_title: HashMap<(&str, &str), usize> = HashMap::new();
    for (pos, &card_idx) in carriers.iter().enumerate() {
        let card = &state.cards[card_idx];
        if let Some(&prev) = by_slc.get(&card.slc) {
            dsu.union(pos, prev);
        } else {
            by_slc.insert(card.slc, pos);
        }
        let title_key = (card.kind.as_str(), card.title.trim());
        if !title_key.1.is_empty() {
            if let Some(&prev) = by_title.get(&title_key) {
                dsu.union(pos, prev);
            } else {
                by_title.insert(title_key, pos);
            }
        }
    }

    // Union connected cards along JoinPairs (only if both endpoints carry old_name,
    // OR bridged through a slice neighbor). Also connect PRO pairs across their 2 adjacent slices.
    for j in &state.joins {
        if let (Some(&fi), Some(&ti)) = (state.card_by_id.get(&j.from_id), state.card_by_id.get(&j.to_id))
            && let (Some(&fp), Some(&tp)) = (carrier_pos.get(&fi), carrier_pos.get(&ti))
        {
            dsu.union(fp, tp);
        }
    }
    for pair in state.pro_pairs() {
        if let (Some(&li), Some(&ri)) = (
            state.card_by_id.get(&pair.left_pro_id),
            state.card_by_id.get(&pair.right_pro_id),
        ) && let (Some(&lp), Some(&rp)) = (carrier_pos.get(&li), carrier_pos.get(&ri))
        {
            dsu.union(lp, rp);
        }
    }

    // Also include the target card itself if it participates.
    let _ = target_card_idx;

    let mut evt_roots: HashSet<usize> = HashSet::new();
    let mut all_roots: HashSet<usize> = HashSet::new();
    for (pos, &card_idx) in carriers.iter().enumerate() {
        let root = dsu.find(pos);
        all_roots.insert(root);
        if state.cards[card_idx].kind == "evt" {
            evt_roots.insert(root);
        }
    }

    if evt_roots.is_empty() {
        all_roots.len() <= 1
    } else {
        evt_roots.len() <= 1
    }
}

pub fn rename_prop_in_table_cell(cell: &mut TableCell, old_name: &str, new_name: &str) -> usize {
    let mut count = 0;
    match cell {
        TableCell::Node(n) => count += rename_prop_in_wire(n, old_name, new_name),
        TableCell::CellWrapper {
            data_prop, content, ..
        } => {
            if data_prop.trim() == old_name {
                *data_prop = new_name.to_string();
                count += 1;
            }
            count += rename_prop_in_table_cell(content, old_name, new_name);
        }
        TableCell::RichText { data_prop, .. } => {
            if data_prop.trim() == old_name {
                *data_prop = new_name.to_string();
                count += 1;
            }
        }
        TableCell::Text(_) => {}
    }
    count
}

pub fn rename_prop_in_wire(node: &mut WireNode, old_name: &str, new_name: &str) -> usize {
    let old_t = old_name.trim();
    let new_t = new_name.trim();
    if old_t.is_empty() || new_t.is_empty() {
        return 0;
    }
    let mut count = 0;
    match node {
        WireNode::Col { children } | WireNode::Row { children, .. } | WireNode::Area { children, .. } => {
            for c in children {
                count += rename_prop_in_wire(c, old_t, new_t);
            }
        }
        WireNode::Group {
            data_prop,
            children,
            ..
        } => {
            if data_prop.trim() == old_t {
                *data_prop = new_t.to_string();
                count += 1;
            }
            for c in children {
                count += rename_prop_in_wire(c, old_t, new_t);
            }
        }
        WireNode::Label { data_prop, .. }
        | WireNode::Text { data_prop, .. }
        | WireNode::Date { data_prop, .. }
        | WireNode::Dropdown { data_prop, .. }
        | WireNode::Radio { data_prop, .. }
        | WireNode::Span { data_prop, .. }
        | WireNode::Button { data_prop, .. } => {
            if data_prop.trim() == old_t {
                *data_prop = new_t.to_string();
                count += 1;
            }
        }
        WireNode::Heading { .. } => {}
        WireNode::GameScene { elements, .. } => {
            for el in elements {
                if el.data_prop.trim() == old_t {
                    el.data_prop = new_t.to_string();
                    count += 1;
                }
            }
        }
        WireNode::Table { headers, rows } => {
            for h in headers {
                count += rename_prop_in_table_cell(h, old_t, new_t);
            }
            for row in rows {
                for cell in row {
                    count += rename_prop_in_table_cell(cell, old_t, new_t);
                }
            }
        }
    }
    count
}

pub fn rename_prop_in_collections(cols: &mut [Collection], old_name: &str, new_name: &str) -> usize {
    let old_t = old_name.trim();
    let new_t = new_name.trim();
    if old_t.is_empty() || new_t.is_empty() {
        return 0;
    }
    let mut count = 0;
    for col in cols {
        for h in &mut col.headers {
            if h.trim() == old_t {
                *h = new_t.to_string();
                count += 1;
            }
        }
        for row in &mut col.rows {
            for cell in row {
                if let CollectionCell::PropVal { name: Some(n), .. } = cell
                    && n.trim() == old_t
                {
                    *n = new_t.to_string();
                    count += 1;
                }
            }
        }
    }
    count
}

pub fn rename_prop_in_map_text(text: &str, old_name: &str, new_name: &str) -> Option<String> {
    let old_t = old_name.trim();
    let new_t = new_name.trim();
    if old_t.is_empty() || new_t.is_empty() {
        return None;
    }
    let mut changed = false;
    let mut parts_out = Vec::new();
    for raw_chunk in text.split(';') {
        let trimmed = raw_chunk.trim();
        if trimmed.is_empty() {
            continue;
        }
        let arrow = if trimmed.contains('→') {
            Some("→")
        } else if trimmed.contains("->") {
            Some("->")
        } else {
            None
        };
        let Some(arrow_str) = arrow else {
            parts_out.push(trimmed.to_string());
            continue;
        };
        let Some((lhs_full, rhs_raw)) = trimmed.split_once(arrow_str) else {
            parts_out.push(trimmed.to_string());
            continue;
        };
        let (prefix, lhs_props_raw) = if let Some((pfx, rest)) = lhs_full.split_once(':') {
            (Some(pfx.trim()), rest)
        } else {
            (None, lhs_full)
        };
        let rewrite_list = |s: &str, did_change: &mut bool| -> String {
            s.split(',')
                .map(|tok| {
                    let t = tok.trim();
                    if t == old_t {
                        *did_change = true;
                        new_t.to_string()
                    } else {
                        t.to_string()
                    }
                })
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let lhs_new = rewrite_list(lhs_props_raw, &mut changed);
        let rhs_new = rewrite_list(rhs_raw, &mut changed);
        let rebuilt = if let Some(pfx) = prefix {
            format!("{pfx}: {lhs_new} {arrow_str} {rhs_new}")
        } else {
            format!("{lhs_new} {arrow_str} {rhs_new}")
        };
        parts_out.push(rebuilt);
    }
    changed.then(|| parts_out.join("; "))
}

pub fn analyze_property_rename(
    state: &BoardState,
    card_id: &str,
    old_name: &str,
    new_name: &str,
) -> PropertyRenamePlan {
    let old_t = old_name.trim().to_string();
    let new_t = new_name.trim().to_string();
    let target_idx = state.card_by_id.get(card_id).copied();

    if old_t.is_empty() || new_t.is_empty() || old_t == new_t {
        return PropertyRenamePlan {
            old_name: old_t,
            new_name: new_t,
            old_name_unique: false,
            new_name_unique: false,
            propagated: false,
            reason: "Old and new property names must be non-empty and different.".to_string(),
            affected_card_ids: Vec::new(),
            affected_cards: 0,
            affected_wireframes: 0,
            affected_maps: 0,
            affected_gwts: 0,
        };
    }

    let old_name_unique = is_old_name_unique_in_model(state, target_idx, &old_t);
    let new_name_unique = !state_has_prop_anywhere(state, &new_t);
    let propagated = old_name_unique && new_name_unique;

    let reason = if propagated {
        format!("'{old_t}' and '{new_t}' are both unique in the Event Model — propagating everywhere.")
    } else if !old_name_unique && !new_name_unique {
        format!("Renamed on {card_id} only: '{old_t}' appears in multiple disconnected lineages and '{new_t}' already exists in the EMD.")
    } else if !old_name_unique {
        format!("Renamed on {card_id} only: '{old_t}' is not unique across the Event Model (used in multiple disconnected EVT lineages).")
    } else {
        format!("Renamed on {card_id} only: '{new_t}' already exists elsewhere in the Event Model.")
    };

    let mut affected_card_ids = Vec::new();
    let mut affected_cards = 0usize;
    let mut affected_wireframes = 0usize;
    let mut affected_maps = 0usize;
    let mut affected_gwts = 0usize;

    if propagated {
        for c in &state.cards {
            let has_prop_or_col = c.props.iter().any(|p| p.name.trim() == old_t)
                || {
                    let mut cp = HashSet::new();
                    collect_collections_props(&c.collections, &mut cp);
                    cp.contains(&old_t)
                };
            let has_wire = c.wire.as_ref().is_some_and(|w| {
                let mut wp = HashSet::new();
                collect_wire_props(w, &mut wp);
                wp.contains(&old_t)
            });
            if has_prop_or_col {
                affected_cards += 1;
            }
            if has_wire {
                affected_wireframes += 1;
            }
            if has_prop_or_col || has_wire {
                affected_card_ids.push(c.id.clone());
            }
        }
        for m in &state.maps {
            if rename_prop_in_map_text(&m.text, &old_t, &new_t).is_some() {
                affected_maps += 1;
            }
        }
        for gwt in &state.gwts {
            if gwt.cards.iter().any(|gc| {
                gc.props.iter().any(|p| p.name.trim() == old_t) || {
                    let mut cp = HashSet::new();
                    collect_collections_props(&gc.collections, &mut cp);
                    cp.contains(&old_t)
                }
            }) {
                affected_gwts += 1;
            }
        }
    } else if !card_id.is_empty() && state.card(card_id).is_some() {
        affected_cards = 1;
        affected_card_ids.push(card_id.to_string());
        if let Some(pair) = state.pro_pair_for_pro_card(card_id) {
            let partner = if pair.left_pro_id == card_id {
                pair.right_pro_id
            } else {
                pair.left_pro_id
            };
            if state.card(&partner).is_some() {
                affected_cards += 1;
                affected_card_ids.push(partner);
            }
        }
    }

    PropertyRenamePlan {
        old_name: old_t,
        new_name: new_t,
        old_name_unique,
        new_name_unique,
        propagated,
        reason,
        affected_card_ids,
        affected_cards,
        affected_wireframes,
        affected_maps,
        affected_gwts,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchMatchKind {
    Card,
    Prop,
    Map,
    Workflow,
    Lane,
    Gwt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardSearchMatch {
    pub match_kind: SearchMatchKind,
    pub slc: usize,
    pub card_idx: Option<usize>,
    pub card_id: Option<String>,
    pub card_kind: Option<String>,
    pub card_title: Option<String>,
    pub prop: Option<String>,
    pub value: Option<String>,
    pub wfl_index: Option<usize>,
    pub band: Option<String>,
    pub lane: Option<String>,
    pub label: String,
    pub match_text: String,
}

fn wire_search_entries(node: &WireNode, out: &mut Vec<(String, String, String)>) {
    match node {
        WireNode::Col { children } | WireNode::Row { children, .. } | WireNode::Area { children, .. } => {
            for c in children {
                wire_search_entries(c, out);
            }
        }
        WireNode::Group {
            legend,
            data_prop,
            children,
            ..
        } => {
            if !legend.trim().is_empty() || !data_prop.trim().is_empty() {
                out.push((data_prop.trim().to_string(), String::new(), legend.trim().to_string()));
            }
            for c in children {
                wire_search_entries(c, out);
            }
        }
        WireNode::Heading { text } => {
            if !text.trim().is_empty() {
                out.push((String::new(), String::new(), text.trim().to_string()));
            }
        }
        WireNode::Label {
            caption,
            text,
            data_prop,
            ..
        } => {
            out.push((
                data_prop.trim().to_string(),
                text.trim().to_string(),
                format!("{caption} {text}"),
            ));
        }
        WireNode::Span {
            text,
            data_prop,
            ..
        } => {
            out.push((
                data_prop.trim().to_string(),
                text.trim().to_string(),
                text.trim().to_string(),
            ));
        }
        WireNode::Button {
            text, data_prop, ..
        } => {
            out.push((data_prop.trim().to_string(), text.trim().to_string(), text.trim().to_string()));
        }
        WireNode::Text {
            caption,
            value,
            data_prop,
            ..
        }
        | WireNode::Date {
            caption,
            value,
            data_prop,
            ..
        } => {
            out.push((data_prop.trim().to_string(), value.trim().to_string(), format!("{caption} {value}")));
        }
        WireNode::Dropdown {
            caption,
            selected,
            options,
            data_prop,
            ..
        } => {
            let val = if !selected.trim().is_empty() {
                selected.trim().to_string()
            } else {
                options.first().map(|s| s.trim().to_string()).unwrap_or_default()
            };
            out.push((data_prop.trim().to_string(), val, format!("{caption} {} {}", selected, options.join(" "))));
        }
        WireNode::Radio {
            name,
            value,
            data_prop,
            ..
        } => {
            let val = value.as_deref().unwrap_or("").trim().to_string();
            out.push((data_prop.trim().to_string(), val.clone(), format!("{name} {val}")));
        }
        WireNode::GameScene { title, elements } => {
            if !title.trim().is_empty() {
                out.push((String::new(), title.trim().to_string(), title.trim().to_string()));
            }
            for el in elements {
                let lbl = el.label.trim().to_string();
                let prop = el.data_prop.trim().to_string();
                if !lbl.is_empty() || !prop.is_empty() {
                    out.push((prop, lbl.clone(), format!("{} {} {}", el.kind, el.variant, lbl)));
                }
            }
        }
        WireNode::Table { headers, rows } => {
            for h in headers {
                table_cell_search_entries(h, out);
            }
            for row in rows {
                for cell in row {
                    table_cell_search_entries(cell, out);
                }
            }
        }
    }
}

fn table_cell_search_entries(cell: &TableCell, out: &mut Vec<(String, String, String)>) {
    match cell {
        TableCell::Node(n) => wire_search_entries(n, out),
        TableCell::CellWrapper {
            data_prop, content, ..
        } => {
            let mut inner = Vec::new();
            table_cell_search_entries(content, &mut inner);
            if inner.is_empty() {
                if !data_prop.trim().is_empty() {
                    out.push((data_prop.trim().to_string(), String::new(), data_prop.clone()));
                }
            } else {
                for (p, v, d) in inner {
                    let prop = if !p.is_empty() { p } else { data_prop.trim().to_string() };
                    out.push((prop, v, d));
                }
            }
        }
        TableCell::RichText {
            text,
            value,
            data_prop,
            ..
        } => {
            let val = text.as_deref().or(value.as_deref()).unwrap_or("").trim().to_string();
            out.push((data_prop.trim().to_string(), val.clone(), val));
        }
        TableCell::Text(s) => {
            if !s.trim().is_empty() {
                out.push((String::new(), s.trim().to_string(), s.trim().to_string()));
            }
        }
    }
}

pub fn search_board_state(state: &BoardState, query: &str) -> Vec<BoardSearchMatch> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }

    let mut matches: Vec<BoardSearchMatch> = Vec::new();
    let mut seen: HashSet<(u8, Option<usize>, String, String, usize)> = HashSet::new();

    for (w_idx, w) in state.wfls.iter().enumerate() {
        if w.goal.to_lowercase().contains(&q) {
            let slc = w.start.max(1);
            let key = (3, None, w.goal.clone(), String::new(), slc);
            if seen.insert(key) {
                matches.push(BoardSearchMatch {
                    match_kind: SearchMatchKind::Workflow,
                    slc,
                    card_idx: None,
                    card_id: None,
                    card_kind: None,
                    card_title: None,
                    prop: None,
                    value: None,
                    wfl_index: Some(w_idx),
                    band: None,
                    lane: None,
                    label: format!("WFL{}: {}", w.n, w.goal),
                    match_text: w.goal.clone(),
                });
            }
        }
    }

    for u in &state.usrs {
        if u.name.to_lowercase().contains(&q) {
            let key = (4, None, "usr".to_string(), u.lane.clone(), 0);
            if seen.insert(key) {
                matches.push(BoardSearchMatch {
                    match_kind: SearchMatchKind::Lane,
                    slc: 0,
                    card_idx: None,
                    card_id: None,
                    card_kind: None,
                    card_title: None,
                    prop: None,
                    value: None,
                    wfl_index: None,
                    band: Some("usr".to_string()),
                    lane: Some(u.lane.clone()),
                    label: format!("USR: {}", u.name),
                    match_text: u.name.clone(),
                });
            }
        }
    }
    for s in &state.svcs {
        if s.name.to_lowercase().contains(&q) {
            let key = (4, None, "svc".to_string(), s.lane.clone(), 0);
            if seen.insert(key) {
                matches.push(BoardSearchMatch {
                    match_kind: SearchMatchKind::Lane,
                    slc: 0,
                    card_idx: None,
                    card_id: None,
                    card_kind: None,
                    card_title: None,
                    prop: None,
                    value: None,
                    wfl_index: None,
                    band: Some("svc".to_string()),
                    lane: Some(s.lane.clone()),
                    label: format!("SVC: {}", s.name),
                    match_text: s.name.clone(),
                });
            }
        }
    }

    for (card_idx, card) in state.cards.iter().enumerate() {
        let kind_u = card.kind.to_uppercase();
        if card.title.to_lowercase().contains(&q) {
            let key = (0, Some(card_idx), String::new(), String::new(), card.slc);
            if seen.insert(key) {
                matches.push(BoardSearchMatch {
                    match_kind: SearchMatchKind::Card,
                    slc: card.slc,
                    card_idx: Some(card_idx),
                    card_id: Some(card.id.clone()),
                    card_kind: Some(card.kind.clone()),
                    card_title: Some(card.title.clone()),
                    prop: None,
                    value: None,
                    wfl_index: None,
                    band: Some(card.band.clone()),
                    lane: Some(card.lane.clone()),
                    label: format!("{kind_u} {} (SLC{})", card.title, state.slice_label(card.slc)),
                    match_text: card.title.clone(),
                });
            }
        }

        for p in &card.props {
            if p.name.to_lowercase().contains(&q) || p.value.to_lowercase().contains(&q) {
                let key = (1, Some(card_idx), p.name.clone(), p.value.clone(), card.slc);
                if seen.insert(key) {
                    let lbl = if p.value.trim().is_empty() {
                        format!("{}: {} · {}", card.title, p.name, kind_u)
                    } else {
                        format!("{}: {} = {} · {}", card.title, p.name, p.value, kind_u)
                    };
                    matches.push(BoardSearchMatch {
                        match_kind: SearchMatchKind::Prop,
                        slc: card.slc,
                        card_idx: Some(card_idx),
                        card_id: Some(card.id.clone()),
                        card_kind: Some(card.kind.clone()),
                        card_title: Some(card.title.clone()),
                        prop: Some(p.name.clone()),
                        value: Some(p.value.clone()),
                        wfl_index: None,
                        band: Some(card.band.clone()),
                        lane: Some(card.lane.clone()),
                        label: lbl,
                        match_text: format!("{} {}", p.name, p.value),
                    });
                }
            }
        }

        for col in &card.collections {
            if col.caption.to_lowercase().contains(&q) {
                let key = (0, Some(card_idx), col.caption.clone(), String::new(), card.slc);
                if seen.insert(key) {
                    matches.push(BoardSearchMatch {
                        match_kind: SearchMatchKind::Card,
                        slc: card.slc,
                        card_idx: Some(card_idx),
                        card_id: Some(card.id.clone()),
                        card_kind: Some(card.kind.clone()),
                        card_title: Some(card.title.clone()),
                        prop: None,
                        value: None,
                        wfl_index: None,
                        band: Some(card.band.clone()),
                        lane: Some(card.lane.clone()),
                        label: format!("{kind_u} {}: {}", card.title, col.caption),
                        match_text: col.caption.clone(),
                    });
                }
            }
            for row in &col.rows {
                for (ci, cell) in row.iter().enumerate() {
                    let pname = cell.prop_name(col.headers.get(ci).map(String::as_str)).trim();
                    let val = cell.value_str().trim();
                    if pname.to_lowercase().contains(&q) || val.to_lowercase().contains(&q) {
                        if !pname.is_empty() {
                            let key = (1, Some(card_idx), pname.to_string(), val.to_string(), card.slc);
                            if seen.insert(key) {
                                matches.push(BoardSearchMatch {
                                    match_kind: SearchMatchKind::Prop,
                                    slc: card.slc,
                                    card_idx: Some(card_idx),
                                    card_id: Some(card.id.clone()),
                                    card_kind: Some(card.kind.clone()),
                                    card_title: Some(card.title.clone()),
                                    prop: Some(pname.to_string()),
                                    value: Some(val.to_string()),
                                    wfl_index: None,
                                    band: Some(card.band.clone()),
                                    lane: Some(card.lane.clone()),
                                    label: format!("{}: {pname} = {val} · {kind_u}", card.title),
                                    match_text: format!("{pname} {val}"),
                                });
                            }
                        } else {
                            let key = (0, Some(card_idx), String::new(), String::new(), card.slc);
                            if seen.insert(key) {
                                matches.push(BoardSearchMatch {
                                    match_kind: SearchMatchKind::Card,
                                    slc: card.slc,
                                    card_idx: Some(card_idx),
                                    card_id: Some(card.id.clone()),
                                    card_kind: Some(card.kind.clone()),
                                    card_title: Some(card.title.clone()),
                                    prop: None,
                                    value: None,
                                    wfl_index: None,
                                    band: Some(card.band.clone()),
                                    lane: Some(card.lane.clone()),
                                    label: format!("{kind_u} {} ({val})", card.title),
                                    match_text: val.to_string(),
                                });
                            }
                        }
                    }
                }
            }
        }

        if let Some(wire) = &card.wire {
            let mut entries = Vec::new();
            wire_search_entries(wire, &mut entries);
            for (dprop, dval, text_blob) in entries {
                if dprop.to_lowercase().contains(&q)
                    || dval.to_lowercase().contains(&q)
                    || text_blob.to_lowercase().contains(&q)
                {
                    if !dprop.is_empty() {
                        let key = (1, Some(card_idx), dprop.clone(), dval.clone(), card.slc);
                        if seen.insert(key) {
                            let lbl = if dval.is_empty() {
                                format!("{}: {dprop} · SCR", card.title)
                            } else {
                                format!("{}: {dprop} = {dval} · SCR", card.title)
                            };
                            matches.push(BoardSearchMatch {
                                match_kind: SearchMatchKind::Prop,
                                slc: card.slc,
                                card_idx: Some(card_idx),
                                card_id: Some(card.id.clone()),
                                card_kind: Some(card.kind.clone()),
                                card_title: Some(card.title.clone()),
                                prop: Some(dprop),
                                value: Some(dval),
                                wfl_index: None,
                                band: Some(card.band.clone()),
                                lane: Some(card.lane.clone()),
                                label: lbl,
                                match_text: text_blob,
                            });
                        }
                    } else {
                        let key = (0, Some(card_idx), String::new(), String::new(), card.slc);
                        if seen.insert(key) {
                            matches.push(BoardSearchMatch {
                                match_kind: SearchMatchKind::Card,
                                slc: card.slc,
                                card_idx: Some(card_idx),
                                card_id: Some(card.id.clone()),
                                card_kind: Some(card.kind.clone()),
                                card_title: Some(card.title.clone()),
                                prop: None,
                                value: None,
                                wfl_index: None,
                                band: Some(card.band.clone()),
                                lane: Some(card.lane.clone()),
                                label: format!("SCR {} ({})", card.title, text_blob.trim()),
                                match_text: text_blob,
                            });
                        }
                    }
                }
            }
        }
    }

    for m in &state.maps {
        if m.text.to_lowercase().contains(&q) {
            let key = (2, None, m.text.clone(), String::new(), m.slc);
            if seen.insert(key) {
                matches.push(BoardSearchMatch {
                    match_kind: SearchMatchKind::Map,
                    slc: m.slc,
                    card_idx: None,
                    card_id: None,
                    card_kind: None,
                    card_title: None,
                    prop: None,
                    value: None,
                    wfl_index: None,
                    band: None,
                    lane: None,
                    label: format!("MAP (SLC{}): {}", state.slice_label(m.slc), m.text),
                    match_text: m.text.clone(),
                });
            }
        }
    }

    for gwt in &state.gwts {
        for gc in &gwt.cards {
            let mut hit = gc.title.to_lowercase().contains(&q);
            if !hit {
                hit = gc
                    .props
                    .iter()
                    .any(|p| p.name.to_lowercase().contains(&q) || p.value.to_lowercase().contains(&q));
            }
            if hit {
                let key = (5, None, gc.title.clone(), String::new(), gwt.slc);
                if seen.insert(key) {
                    matches.push(BoardSearchMatch {
                        match_kind: SearchMatchKind::Gwt,
                        slc: gwt.slc,
                        card_idx: None,
                        card_id: None,
                        card_kind: Some(gc.kind.clone()),
                        card_title: Some(gc.title.clone()),
                        prop: None,
                        value: None,
                        wfl_index: None,
                        band: Some("gwt".to_string()),
                        lane: None,
                        label: format!("GWT (SLC{}) {}", state.slice_label(gwt.slc), gc.title),
                        match_text: gc.title.clone(),
                    });
                }
            }
        }
    }

    matches.sort_by_key(|m| (m.slc, m.card_idx.unwrap_or(usize::MAX)));
    matches
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyzer::analyze_board;
    use crate::events::{BoardEvent, GwtCard, Prop, WireNode};

    fn prop(name: &str, value: &str) -> Prop {
        Prop {
            name: name.to_string(),
            value: value.to_string(),
        }
    }

    #[test]
    fn event_rename_propagates_across_instances_and_gwts() {
        let mut evs = vec![
            BoardEvent::UserAdded {
                name: "User".into(),
                lane: Some("usr".into()),
            },
            BoardEvent::ServiceAdded {
                name: "Todos".into(),
                lane: Some("todos".into()),
            },
            BoardEvent::WorkflowAdded { goal: "Add".into() },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("com".into()),
                at: None,
                auto_placeholder: Some(false),
            },
            BoardEvent::CardAdded {
                id: Some("com-1".into()),
                slc: Some(1),
                band: Some("mba".into()),
                lane: None,
                kind: Some("com".into()),
                title: "Add Todo".into(),
                props: vec![prop("todoId", "T-1")],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("evt-1".into()),
                slc: Some(1),
                band: Some("lba".into()),
                lane: Some("todos".into()),
                kind: Some("evt".into()),
                title: "Todo Added".into(),
                props: vec![prop("todoId", "T-1")],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::GwtTimelineAdded {
                slc: Some(1),
                id: None,
                is_emd: false,
                rmo_id: None,
                cards: vec![
                    GwtCard {
                        kind: "com".into(),
                        title: "Add Todo".into(),
                        props: vec![prop("todoId", "T-1")],
                        collections: vec![],
                    },
                    GwtCard {
                        kind: "evt".into(),
                        title: "Todo Added".into(),
                        props: vec![prop("todoId", "T-1")],
                        collections: vec![],
                    },
                ],
            },
        ];
        evs.push(BoardEvent::EventRenamed {
            card_id: Some("evt-1".into()),
            old_title: "Todo Added".into(),
            new_title: "Todo Created".into(),
            propagate: true,
        });
        let st = BoardState::project_events(&evs);
        assert_eq!(st.card("evt-1").unwrap().title, "Todo Created");
        assert_eq!(st.gwts[0].cards[1].title, "Todo Created");
    }

    #[test]
    fn unique_property_rename_propagates_everywhere_with_zero_analyzer_issues() {
        let mut evs = vec![
            BoardEvent::UserAdded {
                name: "User".into(),
                lane: Some("usr".into()),
            },
            BoardEvent::ServiceAdded {
                name: "Todos".into(),
                lane: Some("todos".into()),
            },
            BoardEvent::WorkflowAdded { goal: "Add".into() },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("com".into()),
                at: None,
                auto_placeholder: Some(false),
            },
            BoardEvent::CardAdded {
                id: Some("scr-1".into()),
                slc: Some(1),
                band: Some("uba".into()),
                lane: Some("usr".into()),
                kind: Some("scr".into()),
                title: "Todo Form".into(),
                props: vec![],
                collections: vec![],
                wire: Some(WireNode::Text {
                    caption: "Task ID".into(),
                    value: "T-1".into(),
                    data_prop: "todoId".into(),
                    data_class: "com-data".into(),
                    readonly: None,
                }),
                emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("com-1".into()),
                slc: Some(1),
                band: Some("mba".into()),
                lane: None,
                kind: Some("com".into()),
                title: "Add Todo".into(),
                props: vec![prop("todoId", "T-1")],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("evt-1".into()),
                slc: Some(1),
                band: Some("lba".into()),
                lane: Some("todos".into()),
                kind: Some("evt".into()),
                title: "Todo Added".into(),
                props: vec![prop("todoId", "T-1")],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("rmo".into()),
                at: None,
                auto_placeholder: Some(false),
            },
            BoardEvent::CardAdded {
                id: Some("rmo-2".into()),
                slc: Some(2),
                band: Some("mba".into()),
                lane: None,
                kind: Some("rmo".into()),
                title: "Open Todos".into(),
                props: vec![prop("todoId", "T-1")],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("scr-2".into()),
                slc: Some(2),
                band: Some("uba".into()),
                lane: Some("usr".into()),
                kind: Some("scr".into()),
                title: "Todos Screen".into(),
                props: vec![],
                collections: vec![],
                wire: Some(WireNode::Label {
                    caption: "ID".into(),
                    text: "T-1".into(),
                    data_prop: "todoId".into(),
                    data_class: "rmo-data".into(),
                }),
                emd_gwt_id: None,
            },
            BoardEvent::JoinAdded {
                from_id: "evt-1".into(),
                to_id: "rmo-2".into(),
            },
            BoardEvent::GwtTimelineAdded {
                slc: Some(1),
                id: None,
                is_emd: false,
                rmo_id: None,
                cards: vec![GwtCard {
                    kind: "evt".into(),
                    title: "Todo Added".into(),
                    props: vec![prop("todoId", "T-1")],
                    collections: vec![],
                }],
            },
        ];

        let st_before = BoardState::project_events(&evs);
        let plan = analyze_property_rename(&st_before, "evt-1", "todoId", "taskId");
        assert!(plan.old_name_unique);
        assert!(plan.new_name_unique);
        assert!(plan.propagated);

        evs.push(BoardEvent::PropertyRenamed {
            card_id: "evt-1".into(),
            old_name: "todoId".into(),
            new_name: "taskId".into(),
            propagated: plan.propagated,
        });
        let st_after = BoardState::project_events(&evs);
        assert_eq!(st_after.card("com-1").unwrap().props[0].name, "taskId");
        assert_eq!(st_after.card("evt-1").unwrap().props[0].name, "taskId");
        assert_eq!(st_after.card("rmo-2").unwrap().props[0].name, "taskId");
        assert_eq!(st_after.gwts[0].cards[0].props[0].name, "taskId");
        let rep = analyze_board(&st_after);
        assert_eq!(rep.issues.len(), 0, "expected 0 analyzer issues, got {:?}", rep.issues);
    }

    #[test]
    fn non_unique_old_or_new_name_does_not_propagate() {
        let evs = vec![
            BoardEvent::ServiceAdded {
                name: "Svc".into(),
                lane: Some("svc".into()),
            },
            BoardEvent::WorkflowAdded { goal: "W".into() },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("com".into()),
                at: None,
                auto_placeholder: Some(false),
            },
            BoardEvent::CardAdded {
                id: Some("evt-1".into()),
                slc: Some(1),
                band: Some("lba".into()),
                lane: Some("svc".into()),
                kind: Some("evt".into()),
                title: "Event One".into(),
                props: vec![prop("title", "A"), prop("existingProp", "X")],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("com".into()),
                at: None,
                auto_placeholder: Some(false),
            },
            BoardEvent::CardAdded {
                id: Some("evt-2".into()),
                slc: Some(2),
                band: Some("lba".into()),
                lane: Some("svc".into()),
                kind: Some("evt".into()),
                title: "Event Two".into(),
                props: vec![prop("title", "B")],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
        ];
        let st = BoardState::project_events(&evs);
        let plan_non_unique_old = analyze_property_rename(&st, "evt-1", "title", "heading");
        assert!(!plan_non_unique_old.old_name_unique);
        assert!(plan_non_unique_old.new_name_unique);
        assert!(!plan_non_unique_old.propagated);

        let mut evs_local = evs.clone();
        evs_local.push(BoardEvent::PropertyRenamed {
            card_id: "evt-1".into(),
            old_name: "title".into(),
            new_name: "heading".into(),
            propagated: false,
        });
        let st_local = BoardState::project_events(&evs_local);
        assert_eq!(st_local.card("evt-1").unwrap().props[0].name, "heading");
        assert_eq!(st_local.card("evt-2").unwrap().props[0].name, "title");

        let plan_non_unique_new = analyze_property_rename(&st_local, "evt-1", "heading", "existingProp");
        assert!(plan_non_unique_new.old_name_unique);
        assert!(!plan_non_unique_new.new_name_unique);
        assert!(!plan_non_unique_new.propagated);
    }

    #[test]
    fn search_board_state_matches_left_to_right_and_deduplicates() {
        let evs = vec![
            BoardEvent::WorkflowAdded {
                goal: "Register User".into(),
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("com".into()),
                at: None,
                auto_placeholder: Some(false),
            },
            BoardEvent::CardAdded {
                id: Some("com-1".into()),
                slc: Some(1),
                band: Some("mba".into()),
                lane: None,
                kind: Some("com".into()),
                title: "Register Member".into(),
                props: vec![prop("memberEmail", "ada@example.com")],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::MapAdded {
                slc: 1,
                text: "Email: memberEmail → contactEmail".into(),
            },
        ];
        let st = BoardState::project_events(&evs);
        let hits = search_board_state(&st, "memberemail");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].match_kind, SearchMatchKind::Prop);
        assert_eq!(hits[1].match_kind, SearchMatchKind::Map);
    }
}
