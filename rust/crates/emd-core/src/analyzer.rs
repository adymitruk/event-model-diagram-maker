use crate::state::{BitSet, BoardState};
use crate::trace::{PropSite, extract_card_prop_sites, parse_map_rules};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisIssue {
    pub severity: String,
    pub kind: String,
    pub card_idx: Option<usize>,
    pub card_id: String,
    pub slc: usize,
    #[serde(default)]
    pub slc_label: String,
    pub prop: String,
    pub value: String,
    pub join_idxs: Vec<usize>,
    pub local_band: Option<String>,
    pub message: String,
    #[serde(default)]
    pub hint: String,
}

#[derive(Debug, Default, Clone)]
pub struct AnalysisReport {
    pub issues: Vec<AnalysisIssue>,
    pub error_sites: HashSet<(usize, String, String)>,
    pub error_cards: BitSet,
    pub error_joins: BitSet,
    pub error_local_edges: HashSet<(usize, usize)>,
}

impl AnalysisReport {
    pub fn is_local_edge_error(&self, a: usize, b: usize) -> bool {
        self.error_local_edges.contains(&(a, b)) || self.error_local_edges.contains(&(b, a))
    }

    fn mark_local_edge(&mut self, a: usize, b: usize) {
        self.error_local_edges.insert((a, b));
        self.error_local_edges.insert((b, a));
    }
}

fn is_minted_id_prop(prop: &str) -> bool {
    let p = prop.trim();
    p == "id"
        || p.ends_with("Id")
        || p.ends_with("Token")
        || p.ends_with("_id")
        || p.ends_with("_token")
}

fn is_evt_key_prop(prop: &str) -> bool {
    let p = prop.trim();
    if p.is_empty()
        || p.eq_ignore_ascii_case("errorCode")
        || p.eq_ignore_ascii_case("error_code")
    {
        return false;
    }
    is_minted_id_prop(p) || p == "poNumber" || p.ends_with("Number") || p == "sku" || p == "room"
}

fn is_derivable_evt_prop_name(prop: &str) -> bool {
    let norm: String = prop
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| *c != '_' && *c != '-')
        .collect();
    if norm.is_empty() || is_evt_key_prop(prop) {
        return false;
    }
    if matches!(
        norm.as_str(),
        "status"
            | "state"
            | "completed"
            | "iscompleted"
            | "done"
            | "isdone"
            | "paid"
            | "ispaid"
            | "deleted"
            | "isdeleted"
            | "cancelled"
            | "iscancelled"
            | "canceled"
            | "iscanceled"
            | "active"
            | "isactive"
            | "closed"
            | "isclosed"
            | "open"
            | "isopen"
            | "valid"
            | "isvalid"
            | "count"
            | "total"
            | "subtotal"
            | "grandtotal"
            | "runningtotal"
            | "balance"
            | "votecount"
            | "itemcount"
            | "totalamount"
            | "totalprice"
            | "score"
            | "length"
            | "snakelength"
            | "alive"
            | "isalive"
    ) {
        return true;
    }
    (norm.ends_with("count") || norm.ends_with("total") || norm.ends_with("balance"))
        && norm != "discount"
        && norm != "account"
}

fn primary_key_site_of_evt(sites: &[PropSite]) -> Option<&PropSite> {
    sites
        .iter()
        .find(|s| is_evt_key_prop(&s.prop) && !s.value.trim().is_empty())
}

fn norm_svc_lane(lane: &str) -> String {
    lane.trim().to_ascii_lowercase()
}

fn is_err_diagnostic_prop(prop: &str) -> bool {
    matches!(
        prop.trim().to_ascii_lowercase().as_str(),
        "message" | "error" | "reason" | "code" | "detail"
    )
}

fn apply_map_outputs(
    map_texts: Option<&[&str]>,
    source_names: &HashSet<&str>,
) -> HashSet<String> {
    let Some(texts) = map_texts else {
        return HashSet::new();
    };
    let mut out = HashSet::new();
    for txt in texts {
        for (inputs, outputs) in parse_map_rules(txt) {
            if inputs.is_empty() || outputs.is_empty() {
                continue;
            }
            if inputs.iter().any(|inp| source_names.contains(inp.as_str())) {
                out.extend(outputs);
            }
        }
    }
    out
}

fn site_matches(sources: &[&PropSite], map_outputs: &HashSet<String>, prop: &str, value: &str) -> bool {
    if map_outputs.contains(prop) {
        return true;
    }
    let val = value.trim();
    if val.is_empty() {
        return sources.iter().any(|s| s.prop == prop);
    }
    sources
        .iter()
        .any(|s| s.prop == prop && (s.value.is_empty() || s.value == val))
}

pub fn analyze_board(state: &BoardState) -> AnalysisReport {
    let mut report = AnalysisReport::default();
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

    let mut joins_to: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();

    // 1. Structural & causal join checks + collect valid incoming joins per target card.
    for (join_idx, join) in state.joins.iter().enumerate() {
        let Some(&from_idx) = state.card_by_id.get(&join.from_id) else {
            report.error_joins.set(join_idx);
            report.issues.push(AnalysisIssue {
                severity: "error".to_string(),
                kind: "dangling-join".to_string(),
                card_idx: None,
                card_id: join.to_id.clone(),
                slc: 0,
                slc_label: String::new(),
                prop: String::new(),
                value: String::new(),
                join_idxs: vec![join_idx],
                local_band: None,
                message: format!(
                    "Broken connector: missing source '{}' for '{}'",
                    join.from_id, join.to_id
                ),
                hint: format!(
                    "Remove the dangling join '{}:{}' with edit_set_joins or supply a valid source cardId.",
                    join.from_id, join.to_id
                ),
            });
            continue;
        };
        let Some(&to_idx) = state.card_by_id.get(&join.to_id) else {
            report.error_joins.set(join_idx);
            let from_slc = state.cards[from_idx].slc;
            report.issues.push(AnalysisIssue {
                severity: "error".to_string(),
                kind: "dangling-join".to_string(),
                card_idx: Some(from_idx),
                card_id: join.from_id.clone(),
                slc: from_slc,
                slc_label: state.slice_label(from_slc),
                prop: String::new(),
                value: String::new(),
                join_idxs: vec![join_idx],
                local_band: None,
                message: format!(
                    "Broken connector: missing target '{}' from '{}'",
                    join.to_id, join.from_id
                ),
                hint: format!(
                    "Remove the dangling join '{}:{}' or restore target card '{}'.",
                    join.from_id, join.to_id, join.to_id
                ),
            });
            continue;
        };

        let from_card = &state.cards[from_idx];
        let to_card = &state.cards[to_idx];
        if from_card.slc >= to_card.slc {
            report.error_joins.set(join_idx);
            report.error_cards.set(to_idx);
            report.issues.push(AnalysisIssue {
                severity: "error".to_string(),
                kind: "backward-join".to_string(),
                card_idx: Some(to_idx),
                card_id: to_card.id.clone(),
                slc: to_card.slc,
                slc_label: state.slice_label(to_card.slc),
                prop: String::new(),
                value: String::new(),
                join_idxs: vec![join_idx],
                local_band: None,
                message: format!(
                    "Connector from '{}' (SLC{}) to '{}' (SLC{}) must flow strictly left → right",
                    from_card.title,
                    state.slice_label(from_card.slc),
                    to_card.title,
                    state.slice_label(to_card.slc)
                ),
                hint: if from_card.slc == to_card.slc {
                    "Remove this intra-slice join using edit_set_joins (within-slice SCR->COM, COM->EVT, and RMO->SCR edges are implicit).".to_string()
                } else {
                    format!(
                        "Move target slice right of SLC{} or remove the backward join with edit_set_joins.",
                        state.slice_label(from_card.slc)
                    )
                },
            });
        }

        joins_to.entry(to_idx).or_default().push((join_idx, from_idx));
    }

    // Check multi-service RMO violations
    for (to_idx, card) in state.cards.iter().enumerate() {
        if card.band != "mba" || card.kind != "rmo" {
            continue;
        }
        let Some(incoming) = joins_to.get(&to_idx) else {
            continue;
        };
        let mut svc_lanes: HashSet<&str> = HashSet::new();
        let mut evt_join_idxs: Vec<usize> = Vec::new();
        for &(join_idx, from_idx) in incoming {
            let fc = &state.cards[from_idx];
            if fc.kind == "evt" && !fc.lane.trim().is_empty() {
                svc_lanes.insert(fc.lane.trim());
                evt_join_idxs.push(join_idx);
            }
        }
        if svc_lanes.len() > 1 {
            for &jid in &evt_join_idxs {
                report.error_joins.set(jid);
            }
            report.error_cards.set(to_idx);
            report.issues.push(AnalysisIssue {
                severity: "error".to_string(),
                kind: "multi-svc-rmo".to_string(),
                card_idx: Some(to_idx),
                card_id: card.id.clone(),
                slc: card.slc,
                slc_label: state.slice_label(card.slc),
                prop: String::new(),
                value: String::new(),
                join_idxs: evt_join_idxs,
                local_band: None,
                message: format!(
                    "Read model '{}' (SLC{}) projects events from {} services — use a PRO processor to cross service boundaries",
                    card.title,
                    state.slice_label(card.slc),
                    svc_lanes.len()
                ),
                hint: format!(
                    "Keep only EVTs from a single SVC in RMO '{}' (edit_set_joins) and use add_processor_unit to bridge another SVC.",
                    card.title
                ),
            });
        }
    }

    let pro_pairs = state.pro_pairs();

    // 2–5. Value-chain correctness checks per card
    for (card_idx, card) in state.cards.iter().enumerate() {
        let sites = &sites_by_card[card_idx];
        if sites.is_empty() {
            continue;
        }

        if card.band == "mba" && card.kind == "rmo" {
            let incoming = joins_to.get(&card_idx).cloned().unwrap_or_default();
            let mut sources: Vec<&PropSite> = Vec::new();
            let mut evt_join_idxs: Vec<usize> = Vec::new();

            for (join_idx, from_idx) in &incoming {
                if state.cards[*from_idx].slc < card.slc {
                    evt_join_idxs.push(*join_idx);
                    sources.extend(sites_by_card[*from_idx].iter());
                }
            }
            for (prev_idx, prev) in state.cards.iter().enumerate() {
                if prev.band == "mba"
                    && prev.kind == "rmo"
                    && prev.title == card.title
                    && prev.slc < card.slc
                {
                    sources.extend(sites_by_card[prev_idx].iter());
                }
            }

            let src_names: HashSet<&str> = sources.iter().map(|s| s.prop.as_str()).collect();
            let map_outputs = apply_map_outputs(map_by_slc.get(&card.slc).map(Vec::as_slice), &src_names);

            for s in sites {
                if !site_matches(&sources, &map_outputs, &s.prop, &s.value) {
                    report
                        .error_sites
                        .insert((card_idx, s.prop.clone(), s.value.clone()));
                    report.error_cards.set(card_idx);
                    for &jid in &evt_join_idxs {
                        report.error_joins.set(jid);
                    }
                    report.issues.push(AnalysisIssue {
                        severity: "error".to_string(),
                        kind: "unsourced-rmo-value".to_string(),
                        card_idx: Some(card_idx),
                        card_id: card.id.clone(),
                        slc: card.slc,
                        slc_label: state.slice_label(card.slc),
                        prop: s.prop.clone(),
                        value: s.value.clone(),
                        join_idxs: evt_join_idxs.clone(),
                        local_band: None,
                        message: format!(
                            "No source for '{}' ({}) in the EMD (RMO '{}' in SLC{})",
                            s.prop, s.value, card.title, state.slice_label(card.slc)
                        ),
                        hint: format!(
                            "Wire an upstream EVT carrying '{}' into RMO '{}' via edit_set_joins, or add a MAP note in SLC{}.",
                            s.prop,
                            card.title,
                            state.slice_label(card.slc)
                        ),
                    });
                }
            }
        } else if card.band == "lba" && (card.kind == "evt" || card.kind == "err") {
            let com_idx_opt = (0..n_cards).find(|&i| {
                let c = &state.cards[i];
                c.slc == card.slc && c.band == "mba" && c.kind == "com"
            });
            let sources: Vec<&PropSite> = com_idx_opt
                .map(|ci| sites_by_card[ci].iter().collect())
                .unwrap_or_default();
            let src_names: HashSet<&str> = sources.iter().map(|s| s.prop.as_str()).collect();
            let map_outputs = apply_map_outputs(map_by_slc.get(&card.slc).map(Vec::as_slice), &src_names);

            let card_svc = norm_svc_lane(&card.lane);
            let same_svc_prev_idxs: Vec<usize> = if card.kind == "evt" {
                (0..n_cards)
                    .filter(|&pi| {
                        let p = &state.cards[pi];
                        p.slc < card.slc
                            && p.band == "lba"
                            && p.kind == "evt"
                            && norm_svc_lane(&p.lane) == card_svc
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let prev_svc_prop_names: HashSet<&str> = same_svc_prev_idxs
                .iter()
                .flat_map(|&pi| sites_by_card[pi].iter().map(|ps| ps.prop.as_str()))
                .collect();
            let com_pro_pair = com_idx_opt.and_then(|ci| {
                let com_id = &state.cards[ci].id;
                pro_pairs.iter().find(|p| &p.com_id == com_id)
            });
            let is_cross_svc_pro_evt = if let Some(pair) = com_pro_pair {
                if let Some(&rmo_idx) = state.card_by_id.get(&pair.rmo_id) {
                    let incoming_svcs: HashSet<String> = joins_to
                        .get(&rmo_idx)
                        .into_iter()
                        .flatten()
                        .filter_map(|&(_, fi)| {
                            let fc = &state.cards[fi];
                            (fc.kind == "evt").then(|| norm_svc_lane(&fc.lane))
                        })
                        .filter(|l| !l.is_empty())
                        .collect();
                    !incoming_svcs.is_empty()
                        && (!incoming_svcs.contains(&card_svc) || incoming_svcs.len() > 1)
                } else {
                    false
                }
            } else {
                false
            };
            let card_slc_maps: Vec<(Vec<String>, Vec<String>)> = map_by_slc
                .get(&card.slc)
                .map(|v| v.iter().flat_map(|txt| parse_map_rules(txt)).collect())
                .unwrap_or_default();

            for s in sites {
                if card.kind == "err" && is_err_diagnostic_prop(&s.prop) {
                    continue;
                }
                if !site_matches(&sources, &map_outputs, &s.prop, &s.value) {
                    report
                        .error_sites
                        .insert((card_idx, s.prop.clone(), s.value.clone()));
                    report.error_cards.set(card_idx);
                    if let Some(com_idx) = com_idx_opt {
                        report.mark_local_edge(com_idx, card_idx);
                    }
                    report.issues.push(AnalysisIssue {
                        severity: "error".to_string(),
                        kind: "unsourced-evt-value".to_string(),
                        card_idx: Some(card_idx),
                        card_id: card.id.clone(),
                        slc: card.slc,
                        slc_label: state.slice_label(card.slc),
                        prop: s.prop.clone(),
                        value: s.value.clone(),
                        join_idxs: Vec::new(),
                        local_band: Some("lower".to_string()),
                        message: format!(
                            "No source for '{}' ({}) in the EMD ({} '{}' missing from COM in SLC{})",
                            s.prop,
                            s.value,
                            card.kind.to_uppercase(),
                            card.title,
                            state.slice_label(card.slc)
                        ),
                        hint: format!(
                            "Add '{}' to the COM card in SLC{} (edit_update_card) or add a MAP translation note on SLC{}.",
                            s.prop,
                            state.slice_label(card.slc),
                            state.slice_label(card.slc)
                        ),
                    });
                }

                if card.kind != "evt" {
                    continue;
                }
                let val = s.value.trim();

                if !is_evt_key_prop(&s.prop) && !val.is_empty() {
                    let mut dup: Option<(&crate::state::Card, &PropSite)> = None;
                    for &pi in &same_svc_prev_idxs {
                        let prev = &state.cards[pi];
                        let Some(pk) = primary_key_site_of_evt(&sites_by_card[pi]) else {
                            continue;
                        };
                        let pk_val = pk.value.trim();
                        let shares_pk = sites
                            .iter()
                            .any(|cs| cs.prop == pk.prop && cs.value.trim() == pk_val);
                        if !shares_pk {
                            continue;
                        }
                        if sites_by_card[pi]
                            .iter()
                            .any(|ps| ps.prop == s.prop && ps.value.trim() == val)
                        {
                            dup = Some((prev, pk));
                            break;
                        }
                    }
                    if let Some((prev, pk)) = dup {
                        report
                            .error_sites
                            .insert((card_idx, s.prop.clone(), s.value.clone()));
                        report.error_cards.set(card_idx);
                        if let Some(com_idx) = com_idx_opt {
                            report.mark_local_edge(com_idx, card_idx);
                        }
                        report.issues.push(AnalysisIssue {
                            severity: "error".to_string(),
                            kind: "redundant-evt-property".to_string(),
                            card_idx: Some(card_idx),
                            card_id: card.id.clone(),
                            slc: card.slc,
                            slc_label: state.slice_label(card.slc),
                            prop: s.prop.clone(),
                            value: s.value.clone(),
                            join_idxs: Vec::new(),
                            local_band: Some("lower".to_string()),
                            message: format!(
                                "3NF violation: '{}' ({}) on EVT '{}' (SLC{}) was already recorded for {}={} on earlier EVT '{}' (SLC{})",
                                s.prop,
                                s.value,
                                card.title,
                                state.slice_label(card.slc),
                                pk.prop,
                                pk.value,
                                prev.title,
                                state.slice_label(prev.slc)
                            ),
                            hint: format!(
                                "EVTs capture new decisions only (never copy/publish existing state). Strip '{}' from EVT '{}' (keep via comProps if needed) and join '{}' by '{}' in the RMO.",
                                s.prop, card.title, prev.title, pk.prop
                            ),
                        });
                        continue;
                    }
                }

                if is_derivable_evt_prop_name(&s.prop) {
                    report
                        .error_sites
                        .insert((card_idx, s.prop.clone(), s.value.clone()));
                    report.error_cards.set(card_idx);
                    if let Some(com_idx) = com_idx_opt {
                        report.mark_local_edge(com_idx, card_idx);
                    }
                    report.issues.push(AnalysisIssue {
                        severity: "error".to_string(),
                        kind: "derivable-evt-property".to_string(),
                        card_idx: Some(card_idx),
                        card_id: card.id.clone(),
                        slc: card.slc,
                        slc_label: state.slice_label(card.slc),
                        prop: s.prop.clone(),
                        value: s.value.clone(),
                        join_idxs: Vec::new(),
                        local_band: Some("lower".to_string()),
                        message: format!(
                            "Superfluous or derivable property '{}' ({}) on EVT '{}' (SLC{}) — EVTs record minimal decisions only, never implied status flags or calculated totals",
                            s.prop,
                            s.value,
                            card.title,
                            state.slice_label(card.slc)
                        ),
                        hint: format!(
                            "Remove '{}' from EVT '{}'; imply status from the event name or compute totals/counts inside an RMO via EVT->RMO MAP.",
                            s.prop, card.title
                        ),
                    });
                } else if !is_cross_svc_pro_evt && !is_evt_key_prop(&s.prop) {
                    let derivable_via_map = card_slc_maps.iter().any(|(inputs, outputs)| {
                        outputs.iter().any(|o| o == &s.prop)
                            && !inputs.is_empty()
                            && inputs
                                .iter()
                                .all(|inp| prev_svc_prop_names.contains(inp.as_str()))
                    });
                    if derivable_via_map {
                        report
                            .error_sites
                            .insert((card_idx, s.prop.clone(), s.value.clone()));
                        report.error_cards.set(card_idx);
                        if let Some(com_idx) = com_idx_opt {
                            report.mark_local_edge(com_idx, card_idx);
                        }
                        report.issues.push(AnalysisIssue {
                            severity: "error".to_string(),
                            kind: "derivable-evt-property".to_string(),
                            card_idx: Some(card_idx),
                            card_id: card.id.clone(),
                            slc: card.slc,
                            slc_label: state.slice_label(card.slc),
                            prop: s.prop.clone(),
                            value: s.value.clone(),
                            join_idxs: Vec::new(),
                            local_band: Some("lower".to_string()),
                            message: format!(
                                "Derivable COM->EVT property '{}' ({}) on EVT '{}' (SLC{}) computes from inputs already recorded in earlier '{}' EVTs",
                                s.prop,
                                s.value,
                                card.title,
                                state.slice_label(card.slc),
                                card.lane
                            ),
                            hint: format!(
                                "Remove '{}' from EVT '{}' and move the MAP to EVT->RMO so the RMO derives it on read.",
                                s.prop, card.title
                            ),
                        });
                    }
                }
            }
        } else if card.band == "uba" && card.kind == "scr" {
            let same_rmo_opt = (0..n_cards).find(|&i| {
                let c = &state.cards[i];
                c.slc == card.slc && c.band == "mba" && c.kind == "rmo"
            });
            let incoming = joins_to.get(&card_idx).cloned().unwrap_or_default();
            let mut sources: Vec<&PropSite> = Vec::new();
            let mut scr_join_idxs: Vec<usize> = Vec::new();

            if let Some(rmo_idx) = same_rmo_opt {
                sources.extend(sites_by_card[rmo_idx].iter());
            }
            for (join_idx, from_idx) in &incoming {
                if state.cards[*from_idx].slc <= card.slc {
                    scr_join_idxs.push(*join_idx);
                    sources.extend(sites_by_card[*from_idx].iter());
                }
            }
            let src_names: HashSet<&str> = sources.iter().map(|s| s.prop.as_str()).collect();
            let map_outputs = apply_map_outputs(map_by_slc.get(&card.slc).map(Vec::as_slice), &src_names);

            for s in sites {
                if !s.data_class.contains("rmo-data") || s.value.trim().is_empty() {
                    continue;
                }
                if !site_matches(&sources, &map_outputs, &s.prop, &s.value) {
                    report
                        .error_sites
                        .insert((card_idx, s.prop.clone(), s.value.clone()));
                    report.error_cards.set(card_idx);
                    if let Some(rmo_idx) = same_rmo_opt {
                        report.mark_local_edge(rmo_idx, card_idx);
                    }
                    for &jid in &scr_join_idxs {
                        report.error_joins.set(jid);
                    }
                    report.issues.push(AnalysisIssue {
                        severity: "error".to_string(),
                        kind: "unsourced-scr-rmo-value".to_string(),
                        card_idx: Some(card_idx),
                        card_id: card.id.clone(),
                        slc: card.slc,
                        slc_label: state.slice_label(card.slc),
                        prop: s.prop.clone(),
                        value: s.value.clone(),
                        join_idxs: scr_join_idxs.clone(),
                        local_band: same_rmo_opt.map(|_| "upper".to_string()),
                        message: format!(
                            "No source for '{}' ({}) in the EMD (SCR '{}' in SLC{})",
                            s.prop, s.value, card.title, state.slice_label(card.slc)
                        ),
                        hint: format!(
                            "Expose '{}' in the RMO (or joined upstream RMO/ERR) feeding SCR '{}' in SLC{}.",
                            s.prop,
                            card.title,
                            state.slice_label(card.slc)
                        ),
                    });
                }
            }
        } else if card.band == "mba" && card.kind == "com" {
            let pro_pair = pro_pairs.iter().find(|p| p.com_id == card.id);
            if let Some(pair) = pro_pair {
                let rmo_idx_opt = state.card_by_id.get(&pair.rmo_id).copied();
                let mut sources: Vec<&PropSite> = rmo_idx_opt
                    .map(|ri| sites_by_card[ri].iter().collect())
                    .unwrap_or_default();
                if let Some(&lp_idx) = state.card_by_id.get(&pair.left_pro_id) {
                    sources.extend(sites_by_card[lp_idx].iter());
                }
                if let Some(&rp_idx) = state.card_by_id.get(&pair.right_pro_id) {
                    sources.extend(sites_by_card[rp_idx].iter());
                }
                let src_names: HashSet<&str> = sources.iter().map(|s| s.prop.as_str()).collect();
                let map_outputs = apply_map_outputs(map_by_slc.get(&card.slc).map(Vec::as_slice), &src_names);

                for s in sites {
                    if is_minted_id_prop(&s.prop) {
                        continue;
                    }
                    if !site_matches(&sources, &map_outputs, &s.prop, &s.value) {
                        report
                            .error_sites
                            .insert((card_idx, s.prop.clone(), s.value.clone()));
                        report.error_cards.set(card_idx);
                        if let Some(&rp_idx) = state.card_by_id.get(&pair.right_pro_id) {
                            report.mark_local_edge(rp_idx, card_idx);
                        }
                        if let (Some(rmo_idx), Some(&lp_idx)) =
                            (rmo_idx_opt, state.card_by_id.get(&pair.left_pro_id))
                        {
                            report.mark_local_edge(rmo_idx, lp_idx);
                        }
                        report.issues.push(AnalysisIssue {
                            severity: "error".to_string(),
                            kind: "unsourced-pro-com-value".to_string(),
                            card_idx: Some(card_idx),
                            card_id: card.id.clone(),
                            slc: card.slc,
                            slc_label: state.slice_label(card.slc),
                            prop: s.prop.clone(),
                            value: s.value.clone(),
                            join_idxs: Vec::new(),
                            local_band: Some("upper".to_string()),
                            message: format!(
                                "No source for '{}' ({}) in the EMD (PRO COM '{}' missing from TODO RMO in SLC{})",
                                s.prop, s.value, card.title, state.slice_label(card.slc)
                            ),
                            hint: format!(
                                "Carry '{}' in the TODO RMO or introduce it via white-card PRO 'proProps' / edit_update_card on the PRO card.",
                                s.prop
                            ),
                        });
                    }
                }
            } else {
                let scr_idxs: Vec<usize> = (0..n_cards)
                    .filter(|&i| state.cards[i].slc == card.slc && state.cards[i].kind == "scr")
                    .collect();
                let mut sources: Vec<&PropSite> = Vec::new();
                for &si in &scr_idxs {
                    sources.extend(sites_by_card[si].iter());
                }
                for (prev_idx, prev) in state.cards.iter().enumerate() {
                    if prev.slc < card.slc
                        && matches!(prev.kind.as_str(), "evt" | "rmo" | "scr")
                    {
                        sources.extend(sites_by_card[prev_idx].iter());
                    }
                }
                let src_names: HashSet<&str> = sources.iter().map(|s| s.prop.as_str()).collect();
                let map_outputs = apply_map_outputs(map_by_slc.get(&card.slc).map(Vec::as_slice), &src_names);

                for s in sites {
                    if is_minted_id_prop(&s.prop) {
                        continue;
                    }
                    if !site_matches(&sources, &map_outputs, &s.prop, &s.value) {
                        report
                            .error_sites
                            .insert((card_idx, s.prop.clone(), s.value.clone()));
                        report.error_cards.set(card_idx);
                        for &si in &scr_idxs {
                            report.mark_local_edge(si, card_idx);
                        }
                        report.issues.push(AnalysisIssue {
                            severity: "error".to_string(),
                            kind: "unsourced-com-value".to_string(),
                            card_idx: Some(card_idx),
                            card_id: card.id.clone(),
                            slc: card.slc,
                            slc_label: state.slice_label(card.slc),
                            prop: s.prop.clone(),
                            value: s.value.clone(),
                            join_idxs: Vec::new(),
                            local_band: Some("upper".to_string()),
                            message: format!(
                                "No source for '{}' ({}) in the EMD (COM '{}' in SLC{})",
                                s.prop, s.value, card.title, state.slice_label(card.slc)
                            ),
                            hint: format!(
                                "Add a wireframe field with dataProp='{}' and value='{}' to the SCR in SLC{} (via screenFields or edit_update_card wire).",
                                s.prop,
                                s.value,
                                state.slice_label(card.slc)
                            ),
                        });
                    }
                }
            }
        }
    }

    // Check C: Same-SVC bare PRO unit whose resulting EVT records zero new facts not already in earlier EVTs of that SVC.
    for pair in &pro_pairs {
        let Some((evt_idx, pro_evt)) = state
            .cards
            .iter()
            .enumerate()
            .find(|(_, c)| c.slc == pair.right_slc && c.band == "lba" && c.kind == "evt")
        else {
            continue;
        };
        let has_pro_props = state
            .card_by_id
            .get(&pair.left_pro_id)
            .is_some_and(|&i| !sites_by_card[i].is_empty())
            || state
                .card_by_id
                .get(&pair.right_pro_id)
                .is_some_and(|&i| !sites_by_card[i].is_empty());
        if has_pro_props {
            continue;
        }
        let Some(&rmo_idx) = state.card_by_id.get(&pair.rmo_id) else {
            continue;
        };
        let incoming_svcs: HashSet<String> = joins_to
            .get(&rmo_idx)
            .into_iter()
            .flatten()
            .filter_map(|&(_, fi)| {
                let fc = &state.cards[fi];
                (fc.kind == "evt").then(|| norm_svc_lane(&fc.lane))
            })
            .filter(|l| !l.is_empty())
            .collect();
        let target_svc = norm_svc_lane(&pro_evt.lane);
        if target_svc.is_empty() || incoming_svcs.len() != 1 || !incoming_svcs.contains(&target_svc) {
            continue;
        }
        let evt_sites = &sites_by_card[evt_idx];
        if evt_sites.is_empty() {
            continue;
        }
        let prev_evts: Vec<usize> = (0..n_cards)
            .filter(|&pi| {
                let p = &state.cards[pi];
                p.slc < pro_evt.slc
                    && p.band == "lba"
                    && p.kind == "evt"
                    && norm_svc_lane(&p.lane) == target_svc
            })
            .collect();
        let all_already_in_log = evt_sites.iter().all(|es| {
            let val = es.value.trim();
            prev_evts.iter().any(|&pi| {
                sites_by_card[pi]
                    .iter()
                    .any(|ps| ps.prop == es.prop && (val.is_empty() || ps.value.trim() == val))
            })
        });
        if all_already_in_log {
            report.error_cards.set(evt_idx);
            if let Some(&com_idx) = state.card_by_id.get(&pair.com_id) {
                report.mark_local_edge(com_idx, evt_idx);
            }
            let pro_title = state
                .card_by_id
                .get(&pair.left_pro_id)
                .map(|&i| state.cards[i].title.as_str())
                .unwrap_or(pair.left_pro_id.as_str());
            report.issues.push(AnalysisIssue {
                severity: "error".to_string(),
                kind: "redundant-derived-evt".to_string(),
                card_idx: Some(evt_idx),
                card_id: pro_evt.id.clone(),
                slc: pro_evt.slc,
                slc_label: state.slice_label(pro_evt.slc),
                prop: String::new(),
                value: String::new(),
                join_idxs: Vec::new(),
                local_band: Some("lower".to_string()),
                message: format!(
                    "Redundant derivable EVT '{}' (SLC{}) emitted by same-service PRO '{}' with no new external facts",
                    pro_evt.title,
                    state.slice_label(pro_evt.slc),
                    pro_title
                ),
                hint: format!(
                    "Remove this same-service PRO unit and EVT '{}' — its facts already exist in '{}', so removing the EVT loses no state.",
                    pro_evt.title, pro_evt.lane
                ),
            });
        }
    }

    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{BoardEvent, Collection, CollectionCell, Prop, WireNode};
    use crate::state::EventLog;

    fn valid_board_events() -> Vec<BoardEvent> {
        vec![
            BoardEvent::BoardTitleSet { title: "Valid".into() },
            BoardEvent::UserAdded { name: "Alex".into(), lane: None },
            BoardEvent::ServiceAdded { name: "Orders".into(), lane: None },
            BoardEvent::WorkflowAdded { goal: "Order".into() },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("com".into()),
                at: Some(1),
                auto_placeholder: Some(false),
            },
            BoardEvent::CardAdded {
                id: Some("scr-1".into()),
                slc: Some(1),
                band: Some("uba".into()),
                lane: Some("alex".into()),
                kind: Some("scr".into()),
                title: "Order Form".into(),
                props: vec![],
                collections: vec![],
                wire: Some(WireNode::Text {
                    caption: "Item".into(),
                    value: "Widget".into(),
                    data_prop: "item".into(),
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
                title: "Place Order".into(),
                props: vec![
                    Prop { name: "orderId".into(), value: "O-1".into() },
                    Prop { name: "item".into(), value: "Widget".into() },
                ],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("evt-1".into()),
                slc: Some(1),
                band: Some("lba".into()),
                lane: Some("orders".into()),
                kind: Some("evt".into()),
                title: "Order Placed".into(),
                props: vec![
                    Prop { name: "orderId".into(), value: "O-1".into() },
                    Prop { name: "item".into(), value: "Widget".into() },
                ],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("rmo".into()),
                at: Some(2),
                auto_placeholder: Some(false),
            },
            BoardEvent::CardAdded {
                id: Some("rmo-1".into()),
                slc: Some(2),
                band: Some("mba".into()),
                lane: None,
                kind: Some("rmo".into()),
                title: "Order List".into(),
                props: vec![],
                collections: vec![Collection {
                    caption: "orders".into(),
                    show_caption: None,
                    headers: vec!["orderId".into(), "item".into()],
                    rows: vec![vec![
                        CollectionCell::Text("O-1".into()),
                        CollectionCell::Text("Widget".into()),
                    ]],
                }],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("scr-2".into()),
                slc: Some(2),
                band: Some("uba".into()),
                lane: Some("alex".into()),
                kind: Some("scr".into()),
                title: "Orders View".into(),
                props: vec![],
                collections: vec![],
                wire: Some(WireNode::Label {
                    caption: "Ordered".into(),
                    text: "Widget".into(),
                    data_prop: "item".into(),
                    data_class: "rmo-data".into(),
                }),
                emd_gwt_id: None,
            },
            BoardEvent::JoinAdded {
                from_id: "evt-1".into(),
                to_id: "rmo-1".into(),
            },
        ]
    }

    #[test]
    fn valid_value_chain_has_zero_issues() {
        let log = EventLog::from_events(valid_board_events());
        let state = log.current_state().clone();
        let report = analyze_board(&state);
        assert!(report.issues.is_empty(), "expected 0 issues, got: {:?}", report.issues);
    }

    #[test]
    fn detects_unsourced_rmo_evt_scr_com_and_bad_joins() {
        let mut evs = valid_board_events();
        // Break EVT by adding an unsourced property not in COM
        evs.push(BoardEvent::CardPropsSet {
            card_id: "evt-1".into(),
            props: vec![
                Prop { name: "orderId".into(), value: "O-1".into() },
                Prop { name: "item".into(), value: "Widget".into() },
                Prop { name: "secretCode".into(), value: "XYZ".into() },
            ],
        });
        // Break RMO by adding an unsourced column header/cell
        evs.push(BoardEvent::CardPropsSet {
            card_id: "rmo-1".into(),
            props: vec![Prop { name: "ghostCount".into(), value: "99".into() }],
        });
        // Break SCR rmo-data with missing field
        evs.push(BoardEvent::ScreenWireSet {
            card_id: "scr-2".into(),
            wire: Some(WireNode::Label {
                caption: "Phantom".into(),
                text: "42".into(),
                data_prop: "phantom".into(),
                data_class: "rmo-data".into(),
            }),
        });
        // Break COM by adding an unsourced property not on SCR or earlier slices
        evs.push(BoardEvent::CardPropsSet {
            card_id: "com-1".into(),
            props: vec![
                Prop { name: "orderId".into(), value: "O-1".into() },
                Prop { name: "item".into(), value: "Widget".into() },
                Prop { name: "mysteryArg".into(), value: "foo".into() },
            ],
        });
        // Add second service + multi-SVC EVT join to RMO
        evs.push(BoardEvent::ServiceAdded { name: "Billing".into(), lane: None });
        evs.push(BoardEvent::CardAdded {
            id: Some("evt-2".into()),
            slc: Some(1),
            band: Some("lba".into()),
            lane: Some("billing".into()),
            kind: Some("evt".into()),
            title: "Paid".into(),
            props: vec![],
            collections: vec![],
            wire: None,
            emd_gwt_id: None,
        });
        evs.push(BoardEvent::JoinAdded {
            from_id: "evt-2".into(),
            to_id: "rmo-1".into(),
        });
        // Add backward join
        evs.push(BoardEvent::JoinAdded {
            from_id: "rmo-1".into(),
            to_id: "scr-1".into(),
        });

        let log = EventLog::from_events(evs);
        let state = log.current_state().clone();
        let report = analyze_board(&state);

        let kinds: HashSet<&str> = report.issues.iter().map(|i| i.kind.as_str()).collect();
        assert!(kinds.contains("unsourced-evt-value"));
        assert!(kinds.contains("unsourced-rmo-value"));
        assert!(kinds.contains("unsourced-scr-rmo-value"));
        assert!(kinds.contains("unsourced-com-value"));
        assert!(kinds.contains("multi-svc-rmo"));
        assert!(kinds.contains("backward-join"));

        let com_idx = state.card_by_id["com-1"];
        let evt_idx = state.card_by_id["evt-1"];
        let rmo_idx = state.card_by_id["rmo-1"];
        let scr1_idx = state.card_by_id["scr-1"];
        let scr2_idx = state.card_by_id["scr-2"];

        assert!(report.is_local_edge_error(com_idx, evt_idx));
        assert!(report.is_local_edge_error(scr1_idx, com_idx));
        assert!(report.is_local_edge_error(rmo_idx, scr2_idx));
        assert!(!report.error_joins.is_empty());
        assert!(report.error_sites.contains(&(rmo_idx, "ghostCount".into(), "99".into())));
    }

    #[test]
    fn multiple_maps_on_same_slice_and_rmo_to_scr_map_pass() {
        let mut evs = valid_board_events();
        evs.push(BoardEvent::CardPropsSet {
            card_id: "rmo-1".into(),
            props: vec![
                Prop { name: "orderId".into(), value: "O-1".into() },
                Prop { name: "displayItem".into(), value: "Widget".into() },
                Prop { name: "summaryLine".into(), value: "O-1 Widget".into() },
            ],
        });
        evs.push(BoardEvent::ScreenWireSet {
            card_id: "scr-2".into(),
            wire: Some(WireNode::Label {
                caption: "Display".into(),
                text: "Widget #O-1".into(),
                data_prop: "scrSummary".into(),
                data_class: "rmo-data".into(),
            }),
        });
        evs.push(BoardEvent::MapAdded {
            slc: 2,
            text: "Item Rename: item -> displayItem".into(),
        });
        evs.push(BoardEvent::MapAdded {
            slc: 2,
            text: "Summary Combine: orderId, item -> summaryLine".into(),
        });
        evs.push(BoardEvent::MapAdded {
            slc: 2,
            text: "Screen Format: summaryLine -> scrSummary".into(),
        });
        let log = EventLog::from_events(evs);
        let state = log.current_state().clone();
        let report = analyze_board(&state);
        assert!(report.issues.is_empty(), "expected 0 issues, got: {:?}", report.issues);
    }

    #[test]
    fn data_introducing_pro_sources_pro_com_while_bare_pro_flags_missing() {
        let mut evs = valid_board_events();
        evs.push(BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("pro".into()),
            at: Some(3),
            auto_placeholder: Some(true),
        });
        let base_state = EventLog::from_events(evs.clone()).current_state().clone();
        let pair = base_state.pro_pairs().into_iter().next().expect("pro pair");
        let pro_evt_id = base_state
            .cards
            .iter()
            .find(|c| c.slc == pair.right_slc && c.kind == "evt")
            .expect("pro evt")
            .id
            .clone();
        evs.push(BoardEvent::JoinAdded {
            from_id: "evt-1".into(),
            to_id: pair.rmo_id.clone(),
        });
        evs.push(BoardEvent::CardPropsSet {
            card_id: pair.rmo_id.clone(),
            props: vec![Prop { name: "item".into(), value: "Widget".into() }],
        });
        evs.push(BoardEvent::CardPropsSet {
            card_id: pair.com_id.clone(),
            props: vec![
                Prop { name: "item".into(), value: "Widget".into() },
                Prop { name: "confirmationNumber".into(), value: "CONF-100".into() },
            ],
        });
        evs.push(BoardEvent::CardPropsSet {
            card_id: pro_evt_id,
            props: vec![
                Prop { name: "item".into(), value: "Widget".into() },
                Prop { name: "confirmationNumber".into(), value: "CONF-100".into() },
            ],
        });

        let bare_state = EventLog::from_events(evs.clone()).current_state().clone();
        let bare_report = analyze_board(&bare_state);
        assert!(
            bare_report.issues.iter().any(|i| {
                i.kind == "unsourced-pro-com-value" && i.card_id == pair.com_id && i.prop == "confirmationNumber"
            }),
            "expected unsourced-pro-com-value on PRO COM when PRO introduces no props, got {:?}",
            bare_report.issues
        );

        evs.push(BoardEvent::CardPropsSet {
            card_id: pair.left_pro_id,
            props: vec![Prop { name: "confirmationNumber".into(), value: "CONF-100".into() }],
        });
        let rich_state = EventLog::from_events(evs).current_state().clone();
        let rich_report = analyze_board(&rich_state);
        assert!(
            rich_report.issues.is_empty(),
            "expected 0 issues with data-introducing white-card PRO, got: {:?}",
            rich_report.issues
        );
    }

    #[test]
    fn vetts_redundant_derivable_and_same_svc_pro_evts() {
        let mut evs = valid_board_events();
        evs.push(BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("com".into()),
            at: Some(3),
            auto_placeholder: Some(false),
        });
        evs.push(BoardEvent::CardAdded {
            id: Some("scr-3".into()),
            slc: Some(3),
            band: Some("uba".into()),
            lane: Some("alex".into()),
            kind: Some("scr".into()),
            title: "Ship".into(),
            props: vec![],
            collections: vec![],
            wire: Some(WireNode::Col {
                children: vec![
                    WireNode::Text {
                        caption: "Status".into(),
                        value: "Shipped".into(),
                        data_prop: "status".into(),
                        data_class: "com-data".into(),
                        readonly: None,
                    },
                    WireNode::Text {
                        caption: "Total".into(),
                        value: "$10".into(),
                        data_prop: "total".into(),
                        data_class: "com-data".into(),
                        readonly: None,
                    },
                ],
            }),
            emd_gwt_id: None,
        });
        evs.push(BoardEvent::CardAdded {
            id: Some("com-3".into()),
            slc: Some(3),
            band: Some("mba".into()),
            lane: None,
            kind: Some("com".into()),
            title: "Ship Order".into(),
            props: vec![
                Prop { name: "orderId".into(), value: "O-1".into() },
                Prop { name: "item".into(), value: "Widget".into() },
                Prop { name: "status".into(), value: "Shipped".into() },
                Prop { name: "total".into(), value: "$10".into() },
            ],
            collections: vec![],
            wire: None,
            emd_gwt_id: None,
        });
        evs.push(BoardEvent::CardAdded {
            id: Some("evt-3".into()),
            slc: Some(3),
            band: Some("lba".into()),
            lane: Some("orders".into()),
            kind: Some("evt".into()),
            title: "Order Shipped".into(),
            props: vec![
                Prop { name: "orderId".into(), value: "O-1".into() },
                Prop { name: "item".into(), value: "Widget".into() },
                Prop { name: "status".into(), value: "Shipped".into() },
                Prop { name: "total".into(), value: "$10".into() },
            ],
            collections: vec![],
            wire: None,
            emd_gwt_id: None,
        });
        evs.push(BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("pro".into()),
            at: Some(4),
            auto_placeholder: Some(true),
        });
        let mid_state = EventLog::from_events(evs.clone()).current_state().clone();
        let pair = mid_state.pro_pairs().into_iter().next().expect("pro pair");
        let pro_evt_id = mid_state
            .cards
            .iter()
            .find(|c| c.slc == pair.right_slc && c.kind == "evt")
            .expect("pro evt")
            .id
            .clone();
        evs.push(BoardEvent::JoinAdded {
            from_id: "evt-1".into(),
            to_id: pair.rmo_id.clone(),
        });
        evs.push(BoardEvent::CardPropsSet {
            card_id: pair.rmo_id,
            props: vec![Prop { name: "orderId".into(), value: "O-1".into() }],
        });
        evs.push(BoardEvent::CardPropsSet {
            card_id: pair.com_id,
            props: vec![Prop { name: "orderId".into(), value: "O-1".into() }],
        });
        evs.push(BoardEvent::CardPropsSet {
            card_id: pro_evt_id,
            props: vec![Prop { name: "orderId".into(), value: "O-1".into() }],
        });

        let st = EventLog::from_events(evs).current_state().clone();
        let rep = analyze_board(&st);
        let kinds: HashSet<&str> = rep.issues.iter().map(|i| i.kind.as_str()).collect();
        assert!(kinds.contains("redundant-evt-property"), "got {:?}", rep.issues);
        assert!(kinds.contains("derivable-evt-property"), "got {:?}", rep.issues);
        assert!(kinds.contains("redundant-derived-evt"), "got {:?}", rep.issues);
    }
}
