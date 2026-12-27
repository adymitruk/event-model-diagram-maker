use crate::events::{TableCell, WireNode};
use crate::state::{BitSet, BoardState, Card};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropSite {
    pub card_idx: usize,
    pub prop: String,
    pub value: String,
    pub data_class: String,
    pub row_idx: Option<(usize, usize)>,
}

#[derive(Debug, Clone)]
struct GraphEdge {
    target: (usize, String, String),
    join_idx: Option<usize>,
    map_slc: Option<usize>,
}

#[derive(Debug, Default, Clone)]
pub struct PropTraceResult {
    pub active_cards: BitSet,
    pub active_joins: BitSet,
    pub hot_sites: HashSet<(usize, String, String)>,
    pub hot_maps: HashSet<usize>,
    pub ordered_cards: Vec<usize>,
}

/// Parses semicolon-delimited MAP rules `"a, b -> c; d -> e"` into `(inputs, outputs)` pairs.
pub fn parse_map_rules(text: &str) -> Vec<(Vec<String>, Vec<String>)> {
    let mut rules = Vec::new();
    for chunk in text.split(';').map(str::trim).filter(|c| !c.is_empty()) {
        let raw: String = chunk.split_whitespace().collect::<Vec<_>>().join(" ");
        let (left_raw, right_raw) = if let Some(idx) = raw.find('→') {
            (&raw[..idx], &raw[idx + '→'.len_utf8()..])
        } else if let Some(idx) = raw.find("->") {
            (&raw[..idx], &raw[idx + 2..])
        } else {
            continue;
        };

        let mut left = left_raw.trim();
        if let Some(colon) = left.find(':') {
            left = left[colon + 1..].trim();
        }
        let split_props = |s: &str| -> Vec<String> {
            s.split(',')
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
                .collect()
        };
        let inputs = split_props(left);
        let outputs = split_props(right_raw.trim());
        if !inputs.is_empty() && !outputs.is_empty() {
            rules.push((inputs, outputs));
        }
    }
    rules
}

/// Parses `"Signup Url: signupToken → signupUrl"` or `"a, b -> c"` into `(inputs, outputs)`.
pub fn parse_map_note(text: &str) -> (Vec<String>, Vec<String>) {
    let rules = parse_map_rules(text);
    if rules.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    for (ins, outs) in rules {
        for i in ins {
            if !inputs.contains(&i) {
                inputs.push(i);
            }
        }
        for o in outs {
            if !outputs.contains(&o) {
                outputs.push(o);
            }
        }
    }
    (inputs, outputs)
}

fn table_cell_text(cell: &TableCell) -> String {
    match cell {
        TableCell::Text(s) => s.trim().to_string(),
        TableCell::RichText { text, value, .. } => text
            .as_deref()
            .or(value.as_deref())
            .unwrap_or("")
            .trim()
            .to_string(),
        TableCell::CellWrapper { content, .. } => table_cell_text(content),
        TableCell::Node(n) => wire_node_plain_text(n),
    }
}

fn wire_node_plain_text(node: &WireNode) -> String {
    match node {
        WireNode::Heading { text }
        | WireNode::Span { text, .. }
        | WireNode::Button { text, .. } => text.trim().to_string(),
        WireNode::Label { text, .. } => text.trim().to_string(),
        WireNode::Text { value, .. } | WireNode::Date { value, .. } => value.trim().to_string(),
        WireNode::Dropdown {
            selected, options, ..
        } => {
            if !selected.trim().is_empty() {
                selected.trim().to_string()
            } else {
                options
                    .first()
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default()
            }
        }
        WireNode::Radio { value, label, .. } => {
            if let Some(v) = value.as_deref()
                && !v.trim().is_empty()
            {
                return v.trim().to_string();
            }
            label.as_deref().map(table_cell_text).unwrap_or_default()
        }
        _ => String::new(),
    }
}

fn collect_explicit_table_cell(
    cell: &TableCell,
    card_idx: usize,
    out: &mut Vec<PropSite>,
) {
    match cell {
        TableCell::CellWrapper {
            content,
            data_class,
            data_prop,
            ..
        } => {
            let prop = data_prop.trim();
            if !prop.is_empty() {
                out.push(PropSite {
                    card_idx,
                    prop: prop.to_string(),
                    value: table_cell_text(content),
                    data_class: data_class.clone(),
                    row_idx: None,
                });
            }
            collect_explicit_table_cell(content, card_idx, out);
        }
        TableCell::RichText {
            text,
            value,
            data_class,
            data_prop,
        } => {
            let prop = data_prop.trim();
            if !prop.is_empty() {
                let val = text
                    .as_deref()
                    .or(value.as_deref())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                out.push(PropSite {
                    card_idx,
                    prop: prop.to_string(),
                    value: val,
                    data_class: data_class.clone(),
                    row_idx: None,
                });
            }
        }
        TableCell::Node(n) => collect_explicit_wire_sites(n, card_idx, out),
        TableCell::Text(_) => {}
    }
}

fn collect_explicit_wire_sites(node: &WireNode, card_idx: usize, out: &mut Vec<PropSite>) {
    match node {
        WireNode::Col { children } | WireNode::Area { children, .. } => {
            for ch in children {
                collect_explicit_wire_sites(ch, card_idx, out);
            }
        }
        WireNode::Row { children, .. } => {
            for ch in children {
                collect_explicit_wire_sites(ch, card_idx, out);
            }
        }
        WireNode::Group {
            data_prop,
            data_class,
            children,
            ..
        } => {
            let prop = data_prop.trim();
            if !prop.is_empty() {
                let checked_val = children.iter().find_map(|ch| {
                    if let WireNode::Radio { checked, value, .. } = ch
                        && *checked
                    {
                        return value.clone();
                    }
                    None
                });
                out.push(PropSite {
                    card_idx,
                    prop: prop.to_string(),
                    value: checked_val.unwrap_or_default().trim().to_string(),
                    data_class: data_class.clone(),
                    row_idx: None,
                });
            }
            for ch in children {
                collect_explicit_wire_sites(ch, card_idx, out);
            }
        }
        WireNode::Label {
            text,
            data_prop,
            data_class,
            ..
        } => {
            if !data_prop.trim().is_empty() {
                out.push(PropSite {
                    card_idx,
                    prop: data_prop.trim().to_string(),
                    value: text.trim().to_string(),
                    data_class: data_class.clone(),
                    row_idx: None,
                });
            }
        }
        WireNode::Text {
            value,
            data_prop,
            data_class,
            ..
        }
        | WireNode::Date {
            value,
            data_prop,
            data_class,
            ..
        } => {
            if !data_prop.trim().is_empty() {
                out.push(PropSite {
                    card_idx,
                    prop: data_prop.trim().to_string(),
                    value: value.trim().to_string(),
                    data_class: data_class.clone(),
                    row_idx: None,
                });
            }
        }
        WireNode::Dropdown {
            options,
            selected,
            data_prop,
            data_class,
            ..
        } => {
            if !data_prop.trim().is_empty() {
                let val = if !selected.trim().is_empty() {
                    selected.trim().to_string()
                } else {
                    options
                        .first()
                        .map(|s| s.trim().to_string())
                        .unwrap_or_default()
                };
                out.push(PropSite {
                    card_idx,
                    prop: data_prop.trim().to_string(),
                    value: val,
                    data_class: data_class.clone(),
                    row_idx: None,
                });
            }
        }
        WireNode::Radio {
            value,
            label,
            data_prop,
            data_class,
            ..
        } => {
            if !data_prop.trim().is_empty() {
                let val = value
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.trim().to_string())
                    .or_else(|| label.as_deref().map(table_cell_text))
                    .unwrap_or_default();
                out.push(PropSite {
                    card_idx,
                    prop: data_prop.trim().to_string(),
                    value: val,
                    data_class: data_class.clone(),
                    row_idx: None,
                });
            }
        }
        WireNode::Span {
            text,
            data_prop,
            data_class,
        }
        | WireNode::Button {
            text,
            data_prop,
            data_class,
        } => {
            if !data_prop.trim().is_empty() {
                out.push(PropSite {
                    card_idx,
                    prop: data_prop.trim().to_string(),
                    value: text.trim().to_string(),
                    data_class: data_class.clone(),
                    row_idx: None,
                });
            }
        }
        WireNode::GameScene { elements, .. } => {
            for el in elements {
                if !el.data_prop.trim().is_empty() {
                    out.push(PropSite {
                        card_idx,
                        prop: el.data_prop.trim().to_string(),
                        value: el.label.trim().to_string(),
                        data_class: el.data_class.clone(),
                        row_idx: None,
                    });
                }
            }
        }
        WireNode::Table { headers, rows } => {
            for h in headers {
                collect_explicit_table_cell(h, card_idx, out);
            }
            for row in rows {
                for cell in row {
                    collect_explicit_table_cell(cell, card_idx, out);
                }
            }
        }
        WireNode::Heading { .. } => {}
    }
}

fn collect_inferred_wire_sites(node: &WireNode, card_idx: usize, out: &mut Vec<PropSite>) {
    match node {
        WireNode::Col { children }
        | WireNode::Row { children, .. }
        | WireNode::Area { children, .. }
        | WireNode::Group { children, .. } => {
            for ch in children {
                collect_inferred_wire_sites(ch, card_idx, out);
            }
        }
        WireNode::Text {
            caption,
            value,
            data_class,
            ..
        }
        | WireNode::Date {
            caption,
            value,
            data_class,
            ..
        } => {
            let prop = caption.trim();
            if !prop.is_empty() {
                out.push(PropSite {
                    card_idx,
                    prop: prop.to_string(),
                    value: value.trim().to_string(),
                    data_class: data_class.clone(),
                    row_idx: None,
                });
            }
        }
        WireNode::Dropdown {
            caption,
            options,
            selected,
            data_class,
            ..
        } => {
            let prop = caption.trim();
            if !prop.is_empty() {
                let val = if !selected.trim().is_empty() {
                    selected.trim().to_string()
                } else {
                    options
                        .first()
                        .map(|s| s.trim().to_string())
                        .unwrap_or_default()
                };
                out.push(PropSite {
                    card_idx,
                    prop: prop.to_string(),
                    value: val,
                    data_class: data_class.clone(),
                    row_idx: None,
                });
            }
        }
        WireNode::GameScene { elements, .. } => {
            for el in elements {
                if !el.data_prop.trim().is_empty() {
                    out.push(PropSite {
                        card_idx,
                        prop: el.data_prop.trim().to_string(),
                        value: el.label.trim().to_string(),
                        data_class: el.data_class.clone(),
                        row_idx: None,
                    });
                }
            }
        }
        WireNode::Table { headers, rows } => {
            let h_names: Vec<String> = headers.iter().map(table_cell_text).collect();
            for row in rows {
                for (ci, cell) in row.iter().enumerate() {
                    if let Some(prop) = h_names.get(ci)
                        && !prop.is_empty()
                    {
                        out.push(PropSite {
                            card_idx,
                            prop: prop.clone(),
                            value: table_cell_text(cell),
                            data_class: String::new(),
                            row_idx: None,
                        });
                    }
                }
            }
        }
        _ => {}
    }
}

pub fn extract_card_prop_sites(card_idx: usize, card: &Card) -> Vec<PropSite> {
    let mut sites = Vec::new();
    for p in &card.props {
        let name = p.name.trim();
        if !name.is_empty() {
            sites.push(PropSite {
                card_idx,
                prop: name.to_string(),
                value: p.value.trim().to_string(),
                data_class: String::new(),
                row_idx: None,
            });
        }
    }
    for (col_i, col) in card.collections.iter().enumerate() {
        for (row_i, row) in col.rows.iter().enumerate() {
            for (ci, cell) in row.iter().enumerate() {
                let name = cell
                    .prop_name(col.headers.get(ci).map(String::as_str))
                    .trim();
                if !name.is_empty() {
                    sites.push(PropSite {
                        card_idx,
                        prop: name.to_string(),
                        value: cell.value_str().trim().to_string(),
                        data_class: String::new(),
                        row_idx: Some((col_i, row_i)),
                    });
                }
            }
        }
    }
    if card.kind == "scr"
        && let Some(wire) = &card.wire
    {
        let mut explicit = Vec::new();
        collect_explicit_wire_sites(wire, card_idx, &mut explicit);
        if !explicit.is_empty() {
            sites.extend(explicit);
        } else {
            collect_inferred_wire_sites(wire, card_idx, &mut sites);
        }
    }
    sites
}

#[derive(Debug, Default, Clone)]
pub struct PropGraph {
    adj: HashMap<(usize, String, String), Vec<GraphEdge>>,
    sites_by_card: Vec<Vec<PropSite>>,
    map_seeds: HashMap<usize, Vec<(usize, String, String)>>,
    map_joins: HashMap<usize, Vec<usize>>,
    pro_bridges: Vec<(usize, usize, usize, usize)>,
}

impl PropGraph {
    pub fn build(state: &BoardState) -> Self {
        let n_cards = state.cards.len();
        let sites_by_card: Vec<Vec<PropSite>> = state
            .cards
            .iter()
            .enumerate()
            .map(|(i, c)| extract_card_prop_sites(i, c))
            .collect();

        let mut map_by_slc: HashMap<usize, Vec<&str>> = HashMap::new();
        for m in &state.maps {
            map_by_slc.entry(m.slc).or_default().push(m.text.as_str());
        }

        let mut adj: HashMap<(usize, String, String), Vec<GraphEdge>> = HashMap::new();
        let mut map_seeds: HashMap<usize, Vec<(usize, String, String)>> = HashMap::new();
        let mut map_joins: HashMap<usize, Vec<usize>> = HashMap::new();

        let mut link_sites = |a_card: usize,
                              a_prop: &str,
                              a_val: &str,
                              b_card: usize,
                              b_prop: &str,
                              b_val: &str,
                              join_idx: Option<usize>,
                              map_slc: Option<usize>| {
            if a_prop.is_empty() || b_prop.is_empty() {
                return;
            }
            let ka = (a_card, a_prop.to_string(), a_val.to_string());
            let kb = (b_card, b_prop.to_string(), b_val.to_string());
            adj.entry(ka.clone()).or_default().push(GraphEdge {
                target: kb.clone(),
                join_idx,
                map_slc,
            });
            adj.entry(kb).or_default().push(GraphEdge {
                target: ka,
                join_idx,
                map_slc,
            });
        };

        // 1. Cross-slice / vertical joins (COM->EVT, EVT->RMO, PRO->EVT, ERR->SCR, RMO->SCR)
        for (join_idx, join) in state.joins.iter().enumerate() {
            let Some(&from_idx) = state.card_by_id.get(&join.from_id) else {
                continue;
            };
            let Some(&to_idx) = state.card_by_id.get(&join.to_id) else {
                continue;
            };
            let from_card = &state.cards[from_idx];
            let to_card = &state.cards[to_idx];

            let map_note: Option<(usize, &[&str])> = if from_card.kind == "com" {
                map_by_slc
                    .get(&from_card.slc)
                    .map(|txts| (from_card.slc, txts.as_slice()))
            } else if to_card.kind == "rmo" {
                map_by_slc
                    .get(&to_card.slc)
                    .map(|txts| (to_card.slc, txts.as_slice()))
            } else {
                None
            };

            let from_sites = &sites_by_card[from_idx];
            let to_sites = &sites_by_card[to_idx];

            let mut mapped_in: HashSet<String> = HashSet::new();
            let mut mapped_out: HashSet<String> = HashSet::new();
            if let Some((mslc, txts)) = map_note {
                map_joins.entry(mslc).or_default().push(join_idx);
                for &txt in txts {
                    for (inputs, outputs) in parse_map_rules(txt) {
                        for inp in &inputs {
                            let f_matches: Vec<&PropSite> =
                                from_sites.iter().filter(|s| &s.prop == inp).collect();
                            for out in &outputs {
                                let t_matches: Vec<&PropSite> =
                                    to_sites.iter().filter(|s| &s.prop == out).collect();
                                for fs in &f_matches {
                                    // 1. Prefer exact value match (e.g. confirmationNumber: CONF-9512 -> result: CONF-9512).
                                    let val_matched: Vec<&PropSite> = if !fs.value.is_empty() {
                                        t_matches
                                            .iter()
                                            .copied()
                                            .filter(|ts| ts.value == fs.value)
                                            .collect()
                                    } else {
                                        Vec::new()
                                    };
                                    let chosen: Vec<&PropSite> = if !val_matched.is_empty() {
                                        val_matched
                                    } else {
                                        // 2a. Prefer collection rows containing the MAP input itself (e.g. poNumber == PO-2).
                                        let input_row_matched: Vec<&PropSite> = if !fs.value.is_empty() {
                                            t_matches
                                                .iter()
                                                .copied()
                                                .filter(|ts| {
                                                    let Some(rid) = ts.row_idx else {
                                                        return false;
                                                    };
                                                    to_sites.iter().any(|peer| {
                                                        peer.row_idx == Some(rid)
                                                            && peer.prop == fs.prop
                                                            && peer.value == fs.value
                                                    })
                                                })
                                                .collect()
                                        } else {
                                            Vec::new()
                                        };
                                        if !input_row_matched.is_empty() {
                                            input_row_matched
                                        } else {
                                            // 2b. Otherwise, prefer rows whose first cell (row key) matches a (prop, value) in from_sites.
                                            // Avoid matching on shared non-key columns like amount = "$5".
                                            let key_row_matched: Vec<&PropSite> = t_matches
                                                .iter()
                                                .copied()
                                                .filter(|ts| {
                                                    let Some(rid) = ts.row_idx else {
                                                        return false;
                                                    };
                                                    to_sites
                                                        .iter()
                                                        .find(|peer| peer.row_idx == Some(rid))
                                                        .is_some_and(|first| {
                                                            !first.value.is_empty()
                                                                && from_sites.iter().any(|f| {
                                                                    f.prop == first.prop
                                                                        && f.value == first.value
                                                                })
                                                        })
                                                })
                                                .collect();
                                            if !key_row_matched.is_empty() {
                                                key_row_matched
                                            } else {
                                                // 3. Fallback: link all target matches.
                                                t_matches.clone()
                                            }
                                        }
                                    };
                                    if !chosen.is_empty() {
                                        map_seeds.entry(mslc).or_default().push((
                                            from_idx,
                                            fs.prop.clone(),
                                            fs.value.clone(),
                                        ));
                                    }
                                    for ts in chosen {
                                        map_seeds.entry(mslc).or_default().push((
                                            to_idx,
                                            ts.prop.clone(),
                                            ts.value.clone(),
                                        ));
                                        link_sites(
                                            from_idx,
                                            inp,
                                            &fs.value,
                                            to_idx,
                                            out,
                                            &ts.value,
                                            Some(join_idx),
                                            Some(mslc),
                                        );
                                    }
                                }
                            }
                        }
                        mapped_in.extend(inputs);
                        mapped_out.extend(outputs);
                    }
                }
            }

            let from_names: HashSet<&str> = from_sites.iter().map(|s| s.prop.as_str()).collect();
            let to_names: HashSet<&str> = to_sites.iter().map(|s| s.prop.as_str()).collect();
            for p in from_names {
                if !to_names.contains(p) {
                    continue;
                }
                if mapped_in.contains(p) && !mapped_out.is_empty() && !mapped_out.contains(p) {
                    continue;
                }
                for fs in from_sites.iter().filter(|s| s.prop == p) {
                    for ts in to_sites
                        .iter()
                        .filter(|s| s.prop == p && s.value == fs.value)
                    {
                        link_sites(
                            from_idx,
                            p,
                            &fs.value,
                            to_idx,
                            p,
                            &ts.value,
                            Some(join_idx),
                            None,
                        );
                    }
                }
            }
        }

        // 1b. Same-slice vertical COM -> EVT/ERR links (with optional COM-slice MAP note)
        for com_idx in 0..n_cards {
            let com = &state.cards[com_idx];
            if com.band != "mba" || com.kind != "com" {
                continue;
            }
            let Some(evt_idx) = state
                .cards
                .iter()
                .position(|c| c.slc == com.slc && c.band == "lba" && (c.kind == "evt" || c.kind == "err"))
            else {
                continue;
            };
            let from_sites = &sites_by_card[com_idx];
            let to_sites = &sites_by_card[evt_idx];
            let mut mapped_in: HashSet<String> = HashSet::new();
            let mut mapped_out: HashSet<String> = HashSet::new();
            if let Some(txts) = map_by_slc.get(&com.slc) {
                for &txt in txts {
                    for (inputs, outputs) in parse_map_rules(txt) {
                        for inp in &inputs {
                            let f_matches: Vec<&PropSite> =
                                from_sites.iter().filter(|s| &s.prop == inp).collect();
                            for out in &outputs {
                                let t_matches: Vec<&PropSite> =
                                    to_sites.iter().filter(|s| &s.prop == out).collect();
                                for fs in &f_matches {
                                    map_seeds.entry(com.slc).or_default().push((
                                        com_idx,
                                        fs.prop.clone(),
                                        fs.value.clone(),
                                    ));
                                    for ts in &t_matches {
                                        map_seeds.entry(com.slc).or_default().push((
                                            evt_idx,
                                            ts.prop.clone(),
                                            ts.value.clone(),
                                        ));
                                        link_sites(
                                            com_idx,
                                            inp,
                                            &fs.value,
                                            evt_idx,
                                            out,
                                            &ts.value,
                                            None,
                                            Some(com.slc),
                                        );
                                    }
                                }
                            }
                        }
                        mapped_in.extend(inputs);
                        mapped_out.extend(outputs);
                    }
                }
            }

            let from_names: HashSet<&str> = from_sites.iter().map(|s| s.prop.as_str()).collect();
            let to_names: HashSet<&str> = to_sites.iter().map(|s| s.prop.as_str()).collect();
            for p in from_names {
                if !to_names.contains(p) {
                    continue;
                }
                if mapped_in.contains(p) && !mapped_out.is_empty() && !mapped_out.contains(p) {
                    continue;
                }
                for fs in from_sites.iter().filter(|s| s.prop == p) {
                    for ts in to_sites
                        .iter()
                        .filter(|s| s.prop == p && s.value == fs.value)
                    {
                        link_sites(
                            com_idx,
                            p,
                            &fs.value,
                            evt_idx,
                            p,
                            &ts.value,
                            None,
                            None,
                        );
                    }
                }
            }
        }

        // 2. Same-slice SCR ↔ COM / RMO by property name + matching value
        for host_idx in 0..n_cards {
            let host = &state.cards[host_idx];
            if host.band != "mba" || (host.kind != "com" && host.kind != "rmo") {
                continue;
            }
            let want_class = if host.kind == "com" {
                "com-data"
            } else {
                "rmo-data"
            };
            let host_sites = &sites_by_card[host_idx];
            let host_names: HashSet<&str> = host_sites.iter().map(|s| s.prop.as_str()).collect();

            for scr_idx in 0..n_cards {
                let scr = &state.cards[scr_idx];
                if scr.slc != host.slc || scr.kind != "scr" {
                    continue;
                }
                let scr_sites = &sites_by_card[scr_idx];
                let live_names: HashSet<&str> = scr_sites
                    .iter()
                    .filter(|s| s.data_class.contains(want_class))
                    .map(|s| s.prop.as_str())
                    .collect();

                for ss in scr_sites {
                    if !host_names.contains(ss.prop.as_str()) {
                        continue;
                    }
                    if live_names.contains(ss.prop.as_str())
                        && !ss.data_class.contains(want_class)
                    {
                        continue;
                    }
                    for hs in host_sites
                        .iter()
                        .filter(|hs| hs.prop == ss.prop && hs.value == ss.value)
                    {
                        link_sites(
                            scr_idx,
                            &ss.prop,
                            &ss.value,
                            host_idx,
                            &hs.prop,
                            &hs.value,
                            None,
                            None,
                        );
                    }
                }
                if host.kind == "rmo" {
                    if let Some(txts) = map_by_slc.get(&host.slc) {
                        for &txt in txts {
                            for (inputs, outputs) in parse_map_rules(txt) {
                                for inp in &inputs {
                                    let h_matches: Vec<&PropSite> =
                                        host_sites.iter().filter(|s| &s.prop == inp).collect();
                                    for out in &outputs {
                                        let s_matches: Vec<&PropSite> =
                                            scr_sites.iter().filter(|s| &s.prop == out).collect();
                                        for hs in &h_matches {
                                            map_seeds.entry(host.slc).or_default().push((
                                                host_idx,
                                                hs.prop.clone(),
                                                hs.value.clone(),
                                            ));
                                            for ss in &s_matches {
                                                map_seeds.entry(host.slc).or_default().push((
                                                    scr_idx,
                                                    ss.prop.clone(),
                                                    ss.value.clone(),
                                                ));
                                                link_sites(
                                                    host_idx,
                                                    inp,
                                                    &hs.value,
                                                    scr_idx,
                                                    out,
                                                    &ss.value,
                                                    None,
                                                    Some(host.slc),
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // 2b. Two-slice PRO units (TODO RMO -> PRO -> COM by matching property + value)
        let mut pro_bridges = Vec::new();
        for pair in state.pro_pairs() {
            let (Some(&rmo_idx), Some(&com_idx), Some(&lp_idx), Some(&rp_idx)) = (
                state.card_by_id.get(&pair.rmo_id),
                state.card_by_id.get(&pair.com_id),
                state.card_by_id.get(&pair.left_pro_id),
                state.card_by_id.get(&pair.right_pro_id),
            ) else {
                continue;
            };
            pro_bridges.push((rmo_idx, com_idx, lp_idx, rp_idx));
            let rmo_sites = &sites_by_card[rmo_idx];
            let com_sites = &sites_by_card[com_idx];
            for src_idx in [rmo_idx, lp_idx, rp_idx] {
                let src_sites = &sites_by_card[src_idx];
                for rs in src_sites {
                    for cs in com_sites {
                        if rs.prop == cs.prop && rs.value == cs.value {
                            link_sites(
                                src_idx,
                                &rs.prop,
                                &rs.value,
                                com_idx,
                                &cs.prop,
                                &cs.value,
                                None,
                                None,
                            );
                        }
                    }
                }
            }
            let _ = rmo_sites;
        }

        // 3. SCR → SCR carried query/session state (same non-empty name + value across screens)
        let mut scr_by_prop_val: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
        for (scr_idx, card) in state.cards.iter().enumerate() {
            if card.kind != "scr" {
                continue;
            }
            for s in &sites_by_card[scr_idx] {
                if s.prop.is_empty() || s.value.is_empty() {
                    continue;
                }
                scr_by_prop_val
                    .entry((s.prop.as_str(), s.value.as_str()))
                    .or_default()
                    .push(scr_idx);
            }
        }
        for ((prop, val), mut card_idxs) in scr_by_prop_val {
            card_idxs.sort_unstable();
            card_idxs.dedup();
            for i in 0..card_idxs.len() {
                for j in (i + 1)..card_idxs.len() {
                    link_sites(
                        card_idxs[i],
                        prop,
                        val,
                        card_idxs[j],
                        prop,
                        val,
                        None,
                        None,
                    );
                }
            }
        }

        // 3b. Same-title RMO snapshot continuity (per row key for collections)
        let mut rmo_by_key: HashMap<(&str, Option<(&str, &str)>, &str, &str), Vec<usize>> =
            HashMap::new();
        for (rmo_idx, card) in state.cards.iter().enumerate() {
            if card.kind != "rmo" || card.title.trim().is_empty() {
                continue;
            }
            let r_sites = &sites_by_card[rmo_idx];
            for s in r_sites {
                if s.prop.is_empty() || s.value.is_empty() {
                    continue;
                }
                let row_key = s.row_idx.and_then(|rid| {
                    r_sites
                        .iter()
                        .find(|peer| peer.row_idx == Some(rid) && !peer.value.is_empty())
                        .map(|first| (first.prop.as_str(), first.value.as_str()))
                });
                rmo_by_key
                    .entry((card.title.as_str(), row_key, s.prop.as_str(), s.value.as_str()))
                    .or_default()
                    .push(rmo_idx);
            }
        }
        for ((_, _, prop, val), mut card_idxs) in rmo_by_key {
            card_idxs.sort_unstable();
            card_idxs.dedup();
            for pair in card_idxs.windows(2) {
                link_sites(pair[0], prop, val, pair[1], prop, val, None, None);
            }
        }

        Self {
            adj,
            sites_by_card,
            map_seeds,
            map_joins,
            pro_bridges,
        }
    }

    pub fn card_sites(&self, card_idx: usize) -> &[PropSite] {
        self.sites_by_card
            .get(card_idx)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn trace_site(
        &self,
        state: &BoardState,
        card_idx: usize,
        prop: &str,
        value: &str,
    ) -> PropTraceResult {
        let seed = (
            card_idx,
            prop.trim().to_string(),
            value.trim().to_string(),
        );
        self.run_bfs(state, std::iter::once(seed), None)
    }

    pub fn trace_map(&self, state: &BoardState, slc: usize) -> PropTraceResult {
        let seeds = self
            .map_seeds
            .get(&slc)
            .cloned()
            .unwrap_or_default();
        self.run_bfs(state, seeds.into_iter(), Some(slc))
    }

    fn run_bfs(
        &self,
        state: &BoardState,
        seeds: impl Iterator<Item = (usize, String, String)>,
        seed_map_slc: Option<usize>,
    ) -> PropTraceResult {
        let mut res = PropTraceResult {
            active_cards: BitSet::with_capacity(state.cards.len()),
            active_joins: BitSet::with_capacity(state.joins.len()),
            hot_sites: HashSet::new(),
            hot_maps: HashSet::new(),
            ordered_cards: Vec::new(),
        };

        let mut queue: VecDeque<(usize, String, String)> = VecDeque::new();
        for s in seeds {
            res.active_cards.set(s.0);
            if res.hot_sites.insert(s.clone()) {
                queue.push_back(s);
            }
        }

        if let Some(slc) = seed_map_slc {
            res.hot_maps.insert(slc);
            if let Some(jids) = self.map_joins.get(&slc) {
                for &jid in jids {
                    res.active_joins.set(jid);
                    if let Some(j) = state.joins.get(jid) {
                        if let Some(&f) = state.card_by_id.get(&j.from_id) {
                            res.active_cards.set(f);
                        }
                        if let Some(&t) = state.card_by_id.get(&j.to_id) {
                            res.active_cards.set(t);
                        }
                    }
                }
            }
        }

        while let Some(cur) = queue.pop_front() {
            res.active_cards.set(cur.0);
            if let Some(edges) = self.adj.get(&cur) {
                for edge in edges {
                    if let Some(jid) = edge.join_idx {
                        res.active_joins.set(jid);
                    }
                    if let Some(mslc) = edge.map_slc {
                        res.hot_maps.insert(mslc);
                    }
                    res.active_cards.set(edge.target.0);
                    if res.hot_sites.insert(edge.target.clone()) {
                        queue.push_back(edge.target.clone());
                    }
                }
            }
        }

        for &(rmo_idx, com_idx, lp_idx, rp_idx) in &self.pro_bridges {
            if (res.active_cards.contains(rmo_idx) && res.active_cards.contains(com_idx))
                || res.active_cards.contains(lp_idx)
                || res.active_cards.contains(rp_idx)
            {
                res.active_cards.set(lp_idx);
                res.active_cards.set(rp_idx);
            }
        }

        for idx in 0..state.cards.len() {
            if res.active_cards.contains(idx) {
                res.ordered_cards.push(idx);
            }
        }
        res.ordered_cards
            .sort_by_key(|&idx| (state.cards[idx].slc, idx));
        res
    }
}

/// Returns all card indices sharing the same kind and trimmed title, sorted in story order `(slc, idx)`.
pub fn same_title_instances(state: &BoardState, card_idx: usize) -> Vec<usize> {
    let Some(target) = state.cards.get(card_idx) else {
        return Vec::new();
    };
    let kind = target.kind.as_str();
    let title = target.title.trim();
    let mut out: Vec<usize> = state
        .cards
        .iter()
        .enumerate()
        .filter(|(_, c)| c.kind == kind && c.title.trim() == title)
        .map(|(i, _)| i)
        .collect();
    out.sort_by_key(|&idx| (state.cards[idx].slc, idx));
    if out.is_empty() {
        vec![card_idx]
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{BoardEvent, Collection, CollectionCell, Prop, WireNode};
    use crate::state::EventLog;

    #[test]
    fn parse_map_note_variants() {
        assert_eq!(
            parse_map_note("Signup Url: signupToken → signupUrl"),
            (vec!["signupToken".into()], vec!["signupUrl".into()])
        );
        assert_eq!(
            parse_map_note("a, b -> c, d"),
            (vec!["a".into(), "b".into()], vec!["c".into(), "d".into()])
        );
        assert_eq!(
            parse_map_note("No arrow here"),
            (Vec::<String>::new(), Vec::<String>::new())
        );
    }

    #[test]
    fn trace_prop_and_map_across_scr_com_evt_rmo() {
        let log = EventLog::from_events(vec![
            BoardEvent::UserAdded {
                name: "Organizer".into(),
                lane: None,
            },
            BoardEvent::ServiceAdded {
                name: "Backend".into(),
                lane: None,
            },
            BoardEvent::WorkflowAdded {
                goal: "Register".into(),
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("com".into()),
                at: None,
                auto_placeholder: None,
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("rmo".into()),
                at: None,
                auto_placeholder: None,
            },
            BoardEvent::CardAdded {
                id: Some("scr-1".into()),
                slc: Some(1),
                band: Some("uba".into()),
                lane: Some("organizer".into()),
                kind: Some("scr".into()),
                title: "Form".into(),
                props: Vec::new(),
                collections: Vec::new(),
                wire: Some(WireNode::Col {
                    children: vec![WireNode::Text {
                        caption: "Email".into(),
                        value: "ada@ex.com".into(),
                        data_prop: "email".into(),
                        data_class: "com-data".into(),
                        readonly: None,
                    }],
                }),
                emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("com-1".into()),
                slc: Some(1),
                band: Some("mba".into()),
                lane: Some("mba".into()),
                kind: Some("com".into()),
                title: "Register User".into(),
                props: vec![
                    Prop {
                        name: "email".into(),
                        value: "ada@ex.com".into(),
                    },
                    Prop {
                        name: "signupToken".into(),
                        value: "tok-9".into(),
                    },
                ],
                collections: Vec::new(),
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("evt-1".into()),
                slc: Some(1),
                band: Some("lba".into()),
                lane: Some("backend".into()),
                kind: Some("evt".into()),
                title: "User Registered".into(),
                props: vec![
                    Prop {
                        name: "email".into(),
                        value: "ada@ex.com".into(),
                    },
                    Prop {
                        name: "signupUrl".into(),
                        value: "https://ex/tok-9".into(),
                    },
                ],
                collections: Vec::new(),
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::MapAdded {
                slc: 1,
                text: "Signup Url: signupToken → signupUrl".into(),
            },
            BoardEvent::JoinAdded {
                from_id: "com-1".into(),
                to_id: "evt-1".into(),
            },
            BoardEvent::CardAdded {
                id: Some("rmo-2".into()),
                slc: Some(2),
                band: Some("mba".into()),
                lane: Some("mba".into()),
                kind: Some("rmo".into()),
                title: "Users".into(),
                props: Vec::new(),
                collections: vec![Collection {
                    caption: "roster".into(),
                    show_caption: Some(true),
                    headers: vec!["email".into()],
                    rows: vec![vec![CollectionCell::Text("ada@ex.com".into())]],
                }],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::JoinAdded {
                from_id: "evt-1".into(),
                to_id: "rmo-2".into(),
            },
        ]);

        let state = log.current_state();
        let graph = PropGraph::build(state);

        let scr_idx = state.card_by_id["scr-1"];
        let com_idx = state.card_by_id["com-1"];
        let evt_idx = state.card_by_id["evt-1"];
        let rmo_idx = state.card_by_id["rmo-2"];

        let trace = graph.trace_site(state, scr_idx, "email", "ada@ex.com");
        assert!(trace.active_cards.contains(scr_idx));
        assert!(trace.active_cards.contains(com_idx));
        assert!(trace.active_cards.contains(evt_idx));
        assert!(trace.active_cards.contains(rmo_idx));
        assert_eq!(trace.active_joins.count_ones(), 2);
        assert!(trace.hot_sites.contains(&(rmo_idx, "email".into(), "ada@ex.com".into())));

        let map_trace = graph.trace_map(state, 1);
        assert!(map_trace.hot_maps.contains(&1));
        assert!(map_trace.hot_sites.contains(&(com_idx, "signupToken".into(), "tok-9".into())));
        assert!(map_trace.hot_sites.contains(&(evt_idx, "signupUrl".into(), "https://ex/tok-9".into())));
    }

    #[test]
    fn trace_white_pro_card_and_rmo_map_do_not_bleed_connectors() {
        let log = EventLog::from_events(vec![
            BoardEvent::UserAdded { name: "Attendee".into(), lane: Some("attendee".into()) },
            BoardEvent::ServiceAdded { name: "Payments".into(), lane: Some("payments".into()) },
            BoardEvent::WorkflowAdded { goal: "Pay".into() },
            BoardEvent::SliceAdded { wfl_index: Some(0), slice_type: Some("com".into()), at: Some(1), auto_placeholder: Some(false) },
            BoardEvent::SliceAdded { wfl_index: Some(0), slice_type: Some("rmo".into()), at: Some(2), auto_placeholder: Some(false) },
            BoardEvent::SliceAdded { wfl_index: Some(0), slice_type: Some("com".into()), at: Some(3), auto_placeholder: Some(false) },
            BoardEvent::CardAdded {
                id: Some("com-sub".into()), slc: Some(1), band: Some("mba".into()), lane: Some(String::new()),
                kind: Some("com".into()), title: "Submit Payment".into(),
                props: vec![Prop { name: "poNumber".into(), value: "PO-3".into() }],
                collections: Vec::new(), wire: None, emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("evt-sub".into()), slc: Some(1), band: Some("lba".into()), lane: Some("payments".into()),
                kind: Some("evt".into()), title: "Payment Submitted".into(),
                props: vec![Prop { name: "poNumber".into(), value: "PO-3".into() }],
                collections: Vec::new(), wire: None, emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("rmo-todo".into()), slc: Some(2), band: Some("mba".into()), lane: Some(String::new()),
                kind: Some("rmo".into()), title: "TODO: Payments".into(),
                props: Vec::new(),
                collections: vec![Collection {
                    caption: "pending".into(),
                    show_caption: Some(true),
                    headers: vec!["poNumber".into(), "result".into()],
                    rows: vec![vec![CollectionCell::Text("PO-3".into()), CollectionCell::Text("Pending".into())]],
                }],
                wire: None, emd_gwt_id: None,
            },
            BoardEvent::MapAdded { slc: 2, text: "Pending Queue: poNumber → result".into() },
            BoardEvent::JoinAdded { from_id: "evt-sub".into(), to_id: "rmo-todo".into() },
            BoardEvent::CardAdded {
                id: Some("pro-l".into()), slc: Some(2), band: Some("uba".into()), lane: Some("attendee".into()),
                kind: Some("pro".into()), title: "Process Payment".into(),
                props: vec![Prop { name: "errorCode".into(), value: "card_declined".into() }],
                collections: Vec::new(), wire: None, emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("pro-r".into()), slc: Some(3), band: Some("uba".into()), lane: Some("attendee".into()),
                kind: Some("pro".into()), title: "Process Payment".into(),
                props: Vec::new(), collections: Vec::new(), wire: None, emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("com-fail".into()), slc: Some(3), band: Some("mba".into()), lane: Some(String::new()),
                kind: Some("com".into()), title: "Record Payment Failure".into(),
                props: vec![
                    Prop { name: "poNumber".into(), value: "PO-3".into() },
                    Prop { name: "errorCode".into(), value: "card_declined".into() },
                ],
                collections: Vec::new(), wire: None, emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("evt-fail".into()), slc: Some(3), band: Some("lba".into()), lane: Some("payments".into()),
                kind: Some("evt".into()), title: "Payment Failed".into(),
                props: vec![
                    Prop { name: "poNumber".into(), value: "PO-3".into() },
                    Prop { name: "errorCode".into(), value: "card_declined".into() },
                ],
                collections: Vec::new(), wire: None, emd_gwt_id: None,
            },
        ]);
        let state = log.current_state();
        let graph = PropGraph::build(state);
        let rmo_idx = state.card_by_id["rmo-todo"];
        let lp_idx = state.card_by_id["pro-l"];
        let rp_idx = state.card_by_id["pro-r"];
        let com_idx = state.card_by_id["com-fail"];
        let evt_idx = state.card_by_id["evt-fail"];

        // Tracing white-card PRO errorCode must light PRO -> COM -> EVT, NOT RMO TODO!
        let err_trace = graph.trace_site(state, lp_idx, "errorCode", "card_declined");
        assert!(err_trace.active_cards.contains(lp_idx));
        assert!(err_trace.active_cards.contains(rp_idx));
        assert!(err_trace.active_cards.contains(com_idx));
        assert!(err_trace.active_cards.contains(evt_idx));
        assert!(!err_trace.active_cards.contains(rmo_idx));

        // Tracing MAP Pending Queue must NOT light PRO or COM!
        let map_trace = graph.trace_map(state, 2);
        assert!(map_trace.active_cards.contains(rmo_idx));
        assert!(!map_trace.active_cards.contains(lp_idx));
        assert!(!map_trace.active_cards.contains(rp_idx));
        assert!(!map_trace.active_cards.contains(com_idx));
    }

    #[test]
    fn multi_row_todo_rmo_traces_single_result_code_across_snapshots() {
        let log = EventLog::from_events(vec![
            BoardEvent::UserAdded { name: "Pat".into(), lane: Some("attendee".into()) },
            BoardEvent::ServiceAdded { name: "Payments".into(), lane: Some("payments".into()) },
            BoardEvent::WorkflowAdded { goal: "Pay".into() },
            BoardEvent::SliceAdded { wfl_index: Some(0), slice_type: Some("com".into()), at: Some(1), auto_placeholder: Some(false) },
            BoardEvent::SliceAdded { wfl_index: Some(0), slice_type: Some("rmo".into()), at: Some(2), auto_placeholder: Some(false) },
            BoardEvent::SliceAdded { wfl_index: Some(0), slice_type: Some("com".into()), at: Some(3), auto_placeholder: Some(false) },
            BoardEvent::SliceAdded { wfl_index: Some(0), slice_type: Some("rmo".into()), at: Some(4), auto_placeholder: Some(false) },
            BoardEvent::SliceAdded { wfl_index: Some(0), slice_type: Some("com".into()), at: Some(5), auto_placeholder: Some(false) },
            BoardEvent::SliceAdded { wfl_index: Some(0), slice_type: Some("rmo".into()), at: Some(6), auto_placeholder: Some(false) },
            BoardEvent::CardAdded {
                id: Some("evt-ok-1".into()), slc: Some(1), band: Some("lba".into()), lane: Some("payments".into()),
                kind: Some("evt".into()), title: "Payment Succeeded".into(),
                props: vec![
                    Prop { name: "poNumber".into(), value: "PO-1".into() },
                    Prop { name: "confirmationNumber".into(), value: "CONF-8421".into() },
                ],
                collections: Vec::new(), wire: None, emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("rmo-1".into()), slc: Some(2), band: Some("mba".into()), lane: Some(String::new()),
                kind: Some("rmo".into()), title: "TODO: Payments".into(),
                props: Vec::new(),
                collections: vec![Collection {
                    caption: "TODO: Payments".into(),
                    show_caption: Some(true),
                    headers: vec!["poNumber".into(), "amount".into(), "cardLast4".into(), "result".into()],
                    rows: vec![vec![
                        CollectionCell::Text("PO-1".into()),
                        CollectionCell::Text("$5".into()),
                        CollectionCell::Text("4242".into()),
                        CollectionCell::Text("CONF-8421".into()),
                    ]],
                }],
                wire: None, emd_gwt_id: None,
            },
            BoardEvent::MapAdded { slc: 2, text: "Confirm Payment: confirmationNumber → result".into() },
            BoardEvent::JoinAdded { from_id: "evt-ok-1".into(), to_id: "rmo-1".into() },
            BoardEvent::CardAdded {
                id: Some("evt-sub-2".into()), slc: Some(3), band: Some("lba".into()), lane: Some("payments".into()),
                kind: Some("evt".into()), title: "Payment Submitted".into(),
                props: vec![
                    Prop { name: "poNumber".into(), value: "PO-2".into() },
                    Prop { name: "amount".into(), value: "$5".into() },
                ],
                collections: Vec::new(), wire: None, emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("rmo-2".into()), slc: Some(4), band: Some("mba".into()), lane: Some(String::new()),
                kind: Some("rmo".into()), title: "TODO: Payments".into(),
                props: Vec::new(),
                collections: vec![Collection {
                    caption: "TODO: Payments".into(),
                    show_caption: Some(true),
                    headers: vec!["poNumber".into(), "amount".into(), "cardLast4".into(), "result".into()],
                    rows: vec![
                        vec![CollectionCell::Text("PO-1".into()), CollectionCell::Text("$5".into()), CollectionCell::Text("4242".into()), CollectionCell::Text("CONF-8421".into())],
                        vec![CollectionCell::Text("PO-2".into()), CollectionCell::Text("$5".into()), CollectionCell::Text("1881".into()), CollectionCell::Text("Pending".into())],
                    ],
                }],
                wire: None, emd_gwt_id: None,
            },
            BoardEvent::MapAdded { slc: 4, text: "Pending Queue: poNumber → result".into() },
            BoardEvent::JoinAdded { from_id: "evt-sub-2".into(), to_id: "rmo-2".into() },
            BoardEvent::CardAdded {
                id: Some("evt-ok-4".into()), slc: Some(5), band: Some("lba".into()), lane: Some("payments".into()),
                kind: Some("evt".into()), title: "Payment Succeeded".into(),
                props: vec![
                    Prop { name: "poNumber".into(), value: "PO-4".into() },
                    Prop { name: "confirmationNumber".into(), value: "CONF-9512".into() },
                ],
                collections: Vec::new(), wire: None, emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("rmo-4".into()), slc: Some(6), band: Some("mba".into()), lane: Some(String::new()),
                kind: Some("rmo".into()), title: "TODO: Payments".into(),
                props: Vec::new(),
                collections: vec![Collection {
                    caption: "TODO: Payments".into(),
                    show_caption: Some(true),
                    headers: vec!["poNumber".into(), "amount".into(), "cardLast4".into(), "result".into()],
                    rows: vec![
                        vec![CollectionCell::Text("PO-1".into()), CollectionCell::Text("$5".into()), CollectionCell::Text("4242".into()), CollectionCell::Text("CONF-8421".into())],
                        vec![CollectionCell::Text("PO-2".into()), CollectionCell::Text("$5".into()), CollectionCell::Text("1881".into()), CollectionCell::Text("CONF-9104".into())],
                        vec![CollectionCell::Text("PO-3".into()), CollectionCell::Text("$5".into()), CollectionCell::Text("9012".into()), CollectionCell::Text("Insufficient funds".into())],
                        vec![CollectionCell::Text("PO-4".into()), CollectionCell::Text("$5".into()), CollectionCell::Text("5555".into()), CollectionCell::Text("CONF-9512".into())],
                    ],
                }],
                wire: None, emd_gwt_id: None,
            },
            BoardEvent::MapAdded { slc: 6, text: "Confirm Payment: confirmationNumber → result".into() },
            BoardEvent::JoinAdded { from_id: "evt-ok-4".into(), to_id: "rmo-4".into() },
        ]);
        let state = log.current_state();
        let graph = PropGraph::build(state);
        let rmo_1 = state.card_by_id["rmo-1"];
        let rmo_4 = state.card_by_id["rmo-4"];
        let evt_1 = state.card_by_id["evt-ok-1"];
        let evt_4 = state.card_by_id["evt-ok-4"];

        let trace = graph.trace_site(state, rmo_4, "result", "CONF-8421");
        assert!(trace.hot_sites.contains(&(rmo_4, "result".into(), "CONF-8421".into())));
        assert!(trace.hot_sites.contains(&(rmo_1, "result".into(), "CONF-8421".into())));
        assert!(trace.hot_sites.contains(&(evt_1, "confirmationNumber".into(), "CONF-8421".into())));
        assert!(!trace.active_cards.contains(evt_4), "must not bleed to unrelated EVT CONF-9512");
        assert!(!trace.hot_sites.contains(&(rmo_4, "poNumber".into(), "PO-2".into())), "shared amount must not bleed into PO-2");
        assert!(!trace.hot_sites.contains(&(rmo_4, "result".into(), "CONF-9104".into())));
        assert!(!trace.hot_sites.contains(&(rmo_4, "result".into(), "Insufficient funds".into())));
        assert!(!trace.hot_sites.contains(&(rmo_4, "result".into(), "CONF-9512".into())));
    }
}
