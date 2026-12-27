use crate::events::{GwtCard, WireNode};
use crate::state::{BoardState, Card};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

fn short_usr(usr_name: &str) -> &str {
    usr_name.split('(').next().unwrap_or(usr_name).trim()
}

fn usr_display<'a>(state: &'a BoardState, lane: &'a str) -> &'a str {
    state
        .usrs
        .iter()
        .find(|u| u.lane == lane)
        .map(|u| u.name.as_str())
        .unwrap_or(lane)
}

fn svc_display<'a>(state: &'a BoardState, lane: &'a str) -> &'a str {
    state
        .svcs
        .iter()
        .find(|s| s.lane == lane)
        .map(|s| s.name.as_str())
        .or_else(|| state.svcs.first().map(|s| s.name.as_str()))
        .unwrap_or(lane)
}

fn schema_names(card: &Card) -> String {
    if !card.props.is_empty() {
        return card
            .props
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
    }
    if card.collections.is_empty() {
        return String::new();
    }
    if card.collections.len() == 1 {
        return format!("[{}]", card.collections[0].headers.join(", "));
    }
    card.collections
        .iter()
        .map(|c| {
            let cap = if c.caption.is_empty() {
                "collection"
            } else {
                c.caption.as_str()
            };
            format!("{cap} [{}]", c.headers.join(", "))
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn format_card_prop_line(card: &Card, side_label: &str) -> String {
    let mut s = format!("- {} {}", card.kind.to_uppercase(), card.title);
    if !side_label.is_empty() {
        let _ = write!(s, " ({side_label})");
    }
    if !card.collections.is_empty() {
        let parts: Vec<String> = card
            .collections
            .iter()
            .map(|c| {
                let cap = if c.caption.is_empty() {
                    String::new()
                } else {
                    format!("{} ", c.caption)
                };
                if c.rows.is_empty() {
                    format!("{cap}(empty) [{}]", c.headers.join(", "))
                } else {
                    let rows: Vec<String> = c
                        .rows
                        .iter()
                        .map(|r| {
                            r.iter()
                                .enumerate()
                                .map(|(i, cell)| {
                                    let k = cell.prop_name(c.headers.get(i).map(String::as_str));
                                    format!("{k} = {}", cell.value_str())
                                })
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .collect();
                    format!("{cap}{}", rows.join("; "))
                }
            })
            .collect();
        let _ = write!(s, ": {}", parts.join("; "));
    } else if !card.props.is_empty() {
        let pairs: Vec<String> = card
            .props
            .iter()
            .map(|p| format!("{} = {}", p.name, p.value))
            .collect();
        let _ = write!(s, ": {}", pairs.join(", "));
    }
    s
}

fn format_gwt_card_line(c: &GwtCard) -> String {
    let mut s = format!("  - {} {}", c.kind.to_uppercase(), c.title);
    if !c.collections.is_empty() {
        let parts: Vec<String> = c
            .collections
            .iter()
            .map(|col| {
                let cap = if col.caption.is_empty() {
                    String::new()
                } else {
                    format!("{} ", col.caption)
                };
                if col.rows.is_empty() {
                    format!("{cap}(empty) [{}]", col.headers.join(", "))
                } else {
                    let rows: Vec<String> = col
                        .rows
                        .iter()
                        .map(|r| {
                            r.iter()
                                .enumerate()
                                .map(|(i, cell)| {
                                    let k =
                                        cell.prop_name(col.headers.get(i).map(String::as_str));
                                    format!("{k} = {}", cell.value_str())
                                })
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .collect();
                    format!("{cap}{}", rows.join("; "))
                }
            })
            .collect();
        let _ = write!(s, ": {}", parts.join("; "));
    } else if !c.props.is_empty() {
        let pairs: Vec<String> = c
            .props
            .iter()
            .map(|p| format!("{} = {}", p.name, p.value))
            .collect();
        let _ = write!(s, ": {}", pairs.join(", "));
    }
    s
}

fn collect_wire_bits(node: &WireNode, bits: &mut Vec<String>) {
    match node {
        WireNode::Button { text, .. } => bits.push(format!("button {text}")),
        WireNode::Label {
            caption,
            text,
            data_prop,
            ..
        } => {
            let cap = caption.trim_end_matches(':').trim();
            let base = if !cap.is_empty() && !data_prop.is_empty() && cap != data_prop {
                format!("{cap} ({data_prop})")
            } else if !data_prop.is_empty() {
                data_prop.clone()
            } else {
                cap.to_string()
            };
            if text.is_empty() {
                if !base.is_empty() {
                    bits.push(base);
                }
            } else {
                bits.push(format!("{base} = {text}"));
            }
        }
        WireNode::Span { text, data_prop, .. } => {
            let lbl = if data_prop.is_empty() {
                text.as_str()
            } else {
                data_prop.as_str()
            };
            if text.is_empty() || lbl == text {
                if !lbl.is_empty() {
                    bits.push(lbl.to_string());
                }
            } else {
                bits.push(format!("{lbl} = {text}"));
            }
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
            let lbl = if caption.is_empty() {
                data_prop.as_str()
            } else {
                caption.as_str()
            };
            if value.is_empty() {
                bits.push(lbl.to_string());
            } else {
                bits.push(format!("{lbl} = {value}"));
            }
        }
        WireNode::Dropdown {
            caption,
            selected,
            data_prop,
            ..
        } => {
            let lbl = if caption.is_empty() {
                data_prop.as_str()
            } else {
                caption.as_str()
            };
            bits.push(format!("{lbl} = {selected}"));
        }
        WireNode::Area { legend, children } => {
            let mut area_bits = Vec::new();
            for ch in children {
                collect_wire_bits(ch, &mut area_bits);
            }
            if !legend.is_empty() {
                let inner = if area_bits.is_empty() {
                    "(empty)".to_string()
                } else {
                    area_bits.join("; ")
                };
                bits.push(format!("area {legend}: {inner}"));
            } else {
                bits.extend(area_bits);
            }
        }
        WireNode::GameScene { title, elements } => {
            let mut parts: Vec<String> = elements
                .iter()
                .map(|el| {
                    if !el.data_prop.is_empty() && !el.label.is_empty() {
                        format!("{} {} ({})", el.kind, el.label, el.data_prop)
                    } else if !el.label.is_empty() {
                        format!("{} {}", el.kind, el.label)
                    } else {
                        el.kind.clone()
                    }
                })
                .collect();
            if parts.is_empty() {
                parts.push("default platformer scene".to_string());
            }
            if title.trim().is_empty() {
                bits.push(format!("game scene: {}", parts.join(", ")));
            } else {
                bits.push(format!("game scene {}: {}", title.trim(), parts.join(", ")));
            }
        }
        WireNode::Col { children }
        | WireNode::Row { children, .. }
        | WireNode::Group { children, .. } => {
            for ch in children {
                collect_wire_bits(ch, bits);
            }
        }
        _ => {}
    }
}

fn parse_map_raw(raw: &str) -> (&str, String, String) {
    if let Some((name, rest)) = raw.split_once(':')
        && let Some((inputs, outputs)) = rest.split_once('→')
    {
        return (
            name.trim(),
            inputs.trim().to_string(),
            outputs.trim().to_string(),
        );
    }
    (raw.trim(), String::new(), String::new())
}

struct ComMeta {
    title: String,
    props: String,
    from: String,
    to: String,
    fails: Vec<String>,
}

struct EvtMeta {
    title: String,
    svc: String,
    props: String,
    from: String,
    to: Vec<String>,
}

struct RmoMeta {
    title: String,
    props: String,
    collections: String,
    from: Vec<String>,
    to: String,
    svc: String,
}

struct ErrMeta {
    title: String,
    on: String,
    to: String,
    slc: usize,
}

struct MapEntry {
    raw: String,
    name: String,
    inputs: String,
    outputs: String,
    on: String,
}

/// Renders the projected `BoardState` in canonical `EMD.md` markdown (matching `diagram/ast.js`).
pub fn state_to_emd_markdown(state: &BoardState) -> String {
    let mut lines: Vec<String> = Vec::new();
    let title = if state.title.trim().is_empty() {
        state
            .wfls
            .first()
            .map(|w| w.goal.as_str())
            .filter(|g| !g.is_empty())
            .unwrap_or("EMD")
    } else {
        state.title.as_str()
    };

    lines.push(format!("# EMD: {title}"));
    lines.push(String::new());

    let usrs_str = if state.usrs.is_empty() {
        "(none)".to_string()
    } else {
        state
            .usrs
            .iter()
            .map(|u| u.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let svcs_str = if state.svcs.is_empty() {
        "(none)".to_string()
    } else {
        state
            .svcs
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    lines.push(format!("**USRs:** {usrs_str}"));
    lines.push(format!("**SVCs:** {svcs_str}"));
    lines.push(String::new());

    // Partition cards by slice & band (preserving projection order).
    let mut uba_by_slc: HashMap<usize, Vec<&Card>> = HashMap::new();
    let mut mba_by_slc: HashMap<usize, Vec<&Card>> = HashMap::new();
    let mut lba_by_slc: HashMap<usize, Vec<&Card>> = HashMap::new();
    for c in &state.cards {
        match c.band.as_str() {
            "uba" => uba_by_slc.entry(c.slc).or_default().push(c),
            "lba" => lba_by_slc.entry(c.slc).or_default().push(c),
            _ => mba_by_slc.entry(c.slc).or_default().push(c),
        }
    }

    let mut com_order: Vec<String> = Vec::new();
    let mut com_map: HashMap<String, ComMeta> = HashMap::new();
    let mut evt_order: Vec<String> = Vec::new();
    let mut evt_map: HashMap<String, EvtMeta> = HashMap::new();
    let mut rmo_order: Vec<String> = Vec::new();
    let mut rmo_map: HashMap<String, RmoMeta> = HashMap::new();
    let mut err_order: Vec<String> = Vec::new();
    let mut err_map: HashMap<String, ErrMeta> = HashMap::new();
    let mut map_entries: Vec<MapEntry> = Vec::new();

    for s in 1..=state.slices {
        let uba = uba_by_slc.get(&s).map(Vec::as_slice).unwrap_or(&[]);
        let mba = mba_by_slc.get(&s).map(Vec::as_slice).unwrap_or(&[]);
        let lba = lba_by_slc.get(&s).map(Vec::as_slice).unwrap_or(&[]);
        let slbl = state.slice_label(s);

        for c in mba {
            if c.kind == "com" {
                let to_card = lba
                    .iter()
                    .copied()
                    .find(|l| l.kind == "evt")
                    .or_else(|| lba.iter().copied().find(|l| l.kind == "err"));
                if !com_map.contains_key(&c.title) {
                    let from_card = uba
                        .iter()
                        .copied()
                        .find(|u| u.kind == "scr" || u.kind == "pro");
                    com_order.push(c.title.clone());
                    com_map.insert(
                        c.title.clone(),
                        ComMeta {
                            title: c.title.clone(),
                            props: schema_names(c),
                            from: from_card
                                .map(|f| format!("{} {}", f.kind.to_uppercase(), f.title))
                                .unwrap_or_default(),
                            to: to_card
                                .map(|t| format!("{} {}", t.kind.to_uppercase(), t.title))
                                .unwrap_or_default(),
                            fails: Vec::new(),
                        },
                    );
                }
                for m in state.maps.iter().filter(|m| m.slc == s) {
                    let (name, inputs, outputs) = parse_map_raw(&m.text);
                    let to_lbl = to_card
                        .map(|t| format!("{} {}", t.kind.to_uppercase(), t.title))
                        .unwrap_or_else(|| "?".to_string());
                    map_entries.push(MapEntry {
                        raw: m.text.clone(),
                        name: name.to_string(),
                        inputs,
                        outputs,
                        on: format!("COM {} → {to_lbl} (SLC{slbl})", c.title),
                    });
                }
            } else if c.kind == "rmo" {
                if !rmo_map.contains_key(&c.title) {
                    let schema = schema_names(c);
                    let is_coll = schema.contains('[');
                    rmo_order.push(c.title.clone());
                    rmo_map.insert(
                        c.title.clone(),
                        RmoMeta {
                            title: c.title.clone(),
                            props: if is_coll { String::new() } else { schema.clone() },
                            collections: if is_coll { schema } else { String::new() },
                            from: Vec::new(),
                            to: String::new(),
                            svc: state
                                .svcs
                                .first()
                                .map(|sv| sv.name.clone())
                                .unwrap_or_default(),
                        },
                    );
                }
                for m in state.maps.iter().filter(|m| m.slc == s) {
                    let (name, inputs, outputs) = parse_map_raw(&m.text);
                    map_entries.push(MapEntry {
                        raw: m.text.clone(),
                        name: name.to_string(),
                        inputs,
                        outputs,
                        on: format!("→ RMO {} (SLC{slbl})", c.title),
                    });
                }
            }
        }

        for c in lba {
            let from_com = mba.iter().copied().find(|m| m.kind == "com");
            if c.kind == "evt" && !evt_map.contains_key(&c.title) {
                evt_order.push(c.title.clone());
                evt_map.insert(
                    c.title.clone(),
                    EvtMeta {
                        title: c.title.clone(),
                        svc: svc_display(state, &c.lane).to_string(),
                        props: schema_names(c),
                        from: from_com
                            .map(|cm| format!("COM {}", cm.title))
                            .unwrap_or_default(),
                        to: Vec::new(),
                    },
                );
            } else if c.kind == "err" && !err_map.contains_key(&c.title) {
                err_order.push(c.title.clone());
                err_map.insert(
                    c.title.clone(),
                    ErrMeta {
                        title: c.title.clone(),
                        on: from_com
                            .map(|cm| format!("COM {} (SLC{slbl})", cm.title))
                            .unwrap_or_else(|| format!("SLC{slbl}")),
                        to: String::new(),
                        slc: s,
                    },
                );
            }
        }
    }

    // Joins & arrow lines
    let mut arrows: Vec<String> = Vec::new();
    for j in &state.joins {
        let Some(from_c) = state.card(&j.from_id) else {
            continue;
        };
        let Some(to_c) = state.card(&j.to_id) else {
            continue;
        };
        let fk = from_c.kind.to_uppercase();
        let tk = to_c.kind.to_uppercase();
        let fs = state.slice_label(from_c.slc);
        let ts = state.slice_label(to_c.slc);
        arrows.push(format!(
            "{fk} {} (SLC{fs}) → {tk} {} (SLC{ts})",
            from_c.title, to_c.title
        ));
        if from_c.kind == "evt" && to_c.kind == "rmo" {
            if let Some(ev) = evt_map.get_mut(&from_c.title) {
                let lbl = format!("RMO {}", to_c.title);
                if !ev.to.contains(&lbl) {
                    ev.to.push(lbl);
                }
            }
            if let Some(rm) = rmo_map.get_mut(&to_c.title) {
                let lbl = format!("EVT {}", from_c.title);
                if !rm.from.contains(&lbl) {
                    rm.from.push(lbl);
                }
            }
        } else if from_c.kind == "rmo" && to_c.kind == "scr" {
            if let Some(rm) = rmo_map.get_mut(&from_c.title) {
                rm.to = format!("SCR {}", to_c.title);
            }
        } else if from_c.kind == "err" && to_c.kind == "scr" {
            let err_slc = if let Some(er) = err_map.get_mut(&from_c.title) {
                er.to = format!("SCR {} (SLC{ts})", to_c.title);
                Some(er.slc)
            } else {
                None
            };
            if let Some(es) = err_slc
                && let Some(com_c) = mba_by_slc
                    .get(&es)
                    .and_then(|v| v.iter().copied().find(|m| m.kind == "com"))
                && let Some(cm) = com_map.get_mut(&com_c.title)
            {
                cm.fails
                    .push(format!("ERR {} → SCR {}", from_c.title, to_c.title));
            }
        }
    }

    // RMO → same-slice SCR/PRO fallback when missing
    for name in &rmo_order {
        if let Some(rm) = rmo_map.get_mut(name)
            && rm.to.is_empty()
        {
            for s in 1..=state.slices {
                let has_rmo = mba_by_slc
                    .get(&s)
                    .is_some_and(|v| v.iter().any(|c| c.kind == "rmo" && c.title == *name));
                if !has_rmo {
                    continue;
                }
                if let Some(u) = uba_by_slc
                    .get(&s)
                    .and_then(|v| v.iter().copied().find(|c| c.kind == "scr" || c.kind == "pro"))
                {
                    rm.to = format!("{} {}", u.kind.to_uppercase(), u.title);
                    break;
                }
            }
        }
    }

    lines.push("**COMs:**".to_string());
    if com_order.is_empty() {
        lines.push("(none)".to_string());
    } else {
        for name in &com_order {
            if let Some(c) = com_map.get(name) {
                lines.push(format!("- COM {}", c.title));
                lines.push(format!(
                    "  - properties: {}",
                    if c.props.is_empty() {
                        "(none)"
                    } else {
                        c.props.as_str()
                    }
                ));
                if !c.from.is_empty() {
                    lines.push(format!("  - from: {}", c.from));
                }
                if !c.to.is_empty() {
                    lines.push(format!("  - to: {}", c.to));
                }
                if !c.fails.is_empty() {
                    lines.push(format!("  - fails: {}", c.fails.join("; ")));
                }
            }
        }
    }

    lines.push("**EVTs:**".to_string());
    if evt_order.is_empty() {
        lines.push("(none)".to_string());
    } else {
        for name in &evt_order {
            if let Some(e) = evt_map.get(name) {
                lines.push(format!("- EVT {} ({})", e.title, e.svc));
                lines.push(format!(
                    "  - properties: {}",
                    if e.props.is_empty() {
                        "(none)"
                    } else {
                        e.props.as_str()
                    }
                ));
                if !e.from.is_empty() {
                    lines.push(format!("  - from: {}", e.from));
                }
                let to_s = if e.to.is_empty() {
                    "none".to_string()
                } else {
                    e.to.join(", ")
                };
                lines.push(format!("  - to: {to_s}"));
            }
        }
    }

    lines.push("**RMOs:**".to_string());
    if rmo_order.is_empty() {
        lines.push("(none)".to_string());
    } else {
        for name in &rmo_order {
            if let Some(r) = rmo_map.get(name) {
                let svc_part = if r.svc.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", r.svc)
                };
                lines.push(format!("- RMO {}{svc_part}", r.title));
                if !r.collections.is_empty() {
                    lines.push(format!("  - collections: {}", r.collections));
                } else {
                    lines.push(format!(
                        "  - properties: {}",
                        if r.props.is_empty() {
                            "(none)"
                        } else {
                            r.props.as_str()
                        }
                    ));
                }
                let from_s = if r.from.is_empty() {
                    "none".to_string()
                } else {
                    r.from.join(", ")
                };
                lines.push(format!("  - from: {from_s}"));
                if !r.to.is_empty() {
                    lines.push(format!("  - to: {}", r.to));
                }
            }
        }
    }

    lines.push(String::new());
    lines.push("**WFLs:**".to_string());
    if state.wfls.is_empty() {
        lines.push("(none)".to_string());
    } else {
        for w in &state.wfls {
            if w.end >= w.start && w.start >= 1 {
                lines.push(format!(
                    "- WFL{} {}: SLC{}–SLC{}",
                    w.n,
                    w.goal,
                    state.slice_label(w.start),
                    state.slice_label(w.end)
                ));
            } else {
                lines.push(format!("- WFL{} {}: (empty)", w.n, w.goal));
            }
        }
    }

    lines.push(String::new());
    lines.push("**MAPs:**".to_string());
    if map_entries.is_empty() {
        lines.push("(none)".to_string());
    } else {
        for m in &map_entries {
            if !m.inputs.is_empty() || !m.outputs.is_empty() {
                lines.push(format!(
                    "- MAP {}: {} → {}, on {}",
                    m.name, m.inputs, m.outputs, m.on
                ));
            } else {
                lines.push(format!("- MAP {}, on {}", m.raw, m.on));
            }
        }
    }

    lines.push(String::new());
    lines.push("**ERRs:**".to_string());
    if err_order.is_empty() {
        lines.push("(none)".to_string());
    } else {
        for name in &err_order {
            if let Some(e) = err_map.get(name) {
                let tail = if e.to.is_empty() {
                    String::new()
                } else {
                    format!(" → {}", e.to)
                };
                lines.push(format!("- ERR {}, on {}{tail}", e.title, e.on));
            }
        }
    }

    // Diagram table
    lines.push(String::new());
    lines.push("**Diagram:**".to_string());
    lines.push(String::new());
    let mut header = String::from("| |");
    let mut sep = String::from("|---");
    for s in 1..=state.slices {
        let _ = write!(header, " SLC{} |", state.slice_label(s));
        sep.push_str("|---");
    }
    sep.push('|');
    lines.push(header);
    lines.push(sep);

    let mut wfl_row = String::from("| **WFL** |");
    for s in 1..=state.slices {
        if let Some(w) = state
            .wfls
            .iter()
            .find(|w| w.end >= w.start && s >= w.start && s <= w.end)
        {
            if s == w.start {
                let _ = write!(wfl_row, " WFL{} {} |", w.n, w.goal);
            } else {
                let _ = write!(wfl_row, " WFL{} |", w.n);
            }
        } else {
            wfl_row.push_str(" |");
        }
    }
    lines.push(wfl_row);

    for u in &state.usrs {
        let mut row = format!("| **UBA: {}** |", u.name);
        for s in 1..=state.slices {
            let cards_here: Vec<String> = uba_by_slc
                .get(&s)
                .map(|v| {
                    v.iter()
                        .filter(|c| c.lane == u.lane)
                        .map(|c| format!("{} {}", c.kind.to_uppercase(), c.title))
                        .collect()
                })
                .unwrap_or_default();
            if cards_here.is_empty() {
                row.push_str(" |");
            } else {
                let _ = write!(row, " {} |", cards_here.join(", "));
            }
        }
        lines.push(row);
    }

    let mut mba_row = String::from("| **MBA** |");
    for s in 1..=state.slices {
        let cards_here: Vec<String> = mba_by_slc
            .get(&s)
            .map(|v| {
                v.iter()
                    .map(|c| format!("{} {}", c.kind.to_uppercase(), c.title))
                    .collect()
            })
            .unwrap_or_default();
        if cards_here.is_empty() {
            mba_row.push_str(" |");
        } else {
            let map_names: Vec<String> = state
                .maps
                .iter()
                .filter(|m| m.slc == s)
                .map(|m| format!("MAP {}", parse_map_raw(&m.text).0))
                .collect();
            let map_tail = if map_names.is_empty() {
                String::new()
            } else {
                format!(" ← {}", map_names.join(", "))
            };
            let _ = write!(mba_row, " {}{} |", cards_here.join(", "), map_tail);
        }
    }
    lines.push(mba_row);

    for sv in &state.svcs {
        let mut row = format!("| **LBA: {}** |", sv.name);
        for s in 1..=state.slices {
            let cards_here: Vec<String> = lba_by_slc
                .get(&s)
                .map(|v| {
                    v.iter()
                        .filter(|c| c.lane == sv.lane)
                        .map(|c| format!("{} {}", c.kind.to_uppercase(), c.title))
                        .collect()
                })
                .unwrap_or_default();
            if cards_here.is_empty() {
                row.push_str(" |");
            } else {
                let _ = write!(row, " {} |", cards_here.join(", "));
            }
        }
        lines.push(row);
    }

    let mut gwt_row = String::from("| **GWT** |");
    for s in 1..=state.slices {
        let has = state.gwts.iter().any(|g| g.slc == s && !g.cards.is_empty());
        gwt_row.push_str(if has { " yes |" } else { " |" });
    }
    lines.push(gwt_row);

    // Slice types
    let mut com_slices = Vec::new();
    let mut rmo_slices = Vec::new();
    let mut nav_slices = Vec::new();
    for s in 1..=state.slices {
        let mba = mba_by_slc.get(&s).map(Vec::as_slice).unwrap_or(&[]);
        let lba = lba_by_slc.get(&s).map(Vec::as_slice).unwrap_or(&[]);
        let has_com = mba.iter().any(|c| c.kind == "com");
        let has_rmo = mba.iter().any(|c| c.kind == "rmo");
        let has_err = lba.iter().any(|c| c.kind == "err");
        let slbl = state.slice_label(s);
        if has_com {
            if has_err {
                com_slices.push(format!("SLC{slbl} (ERR)"));
            } else {
                com_slices.push(format!("SLC{slbl}"));
            }
        } else if has_rmo {
            rmo_slices.push(format!("SLC{slbl}"));
        } else {
            nav_slices.push(format!("SLC{slbl}"));
        }
    }
    lines.push(String::new());
    lines.push("**Slice types:**".to_string());
    if !com_slices.is_empty() {
        lines.push(format!("- COM slices: {}", com_slices.join(", ")));
    }
    if !rmo_slices.is_empty() {
        lines.push(format!("- RMO slices: {}", rmo_slices.join(", ")));
    }
    if !nav_slices.is_empty() {
        lines.push(format!("- NAV slices: {}", nav_slices.join(", ")));
    }

    lines.push(String::new());
    lines.push("**Arrows between SLCs:**".to_string());
    if arrows.is_empty() {
        lines.push("(none)".to_string());
    } else {
        for a in &arrows {
            lines.push(format!("- {a}"));
        }
    }

    // Properties
    lines.push(String::new());
    lines.push("**Properties:**".to_string());
    lines.push(String::new());

    let push_slice_details = |lines: &mut Vec<String>, s: usize, heading: String| {
        let uba = uba_by_slc.get(&s).map(Vec::as_slice).unwrap_or(&[]);
        let mba = mba_by_slc.get(&s).map(Vec::as_slice).unwrap_or(&[]);
        let lba = lba_by_slc.get(&s).map(Vec::as_slice).unwrap_or(&[]);
        lines.push(heading);
        for c in uba {
            let who_raw = usr_display(state, &c.lane);
            let who_short = short_usr(who_raw);
            let who = if who_short.is_empty() {
                String::new()
            } else {
                format!(" ({who_short})")
            };
            if c.kind == "scr" {
                lines.push(format!("- SCR {}{who}:", c.title));
                if let Some(w) = &c.wire {
                    let mut bits = Vec::new();
                    collect_wire_bits(w, &mut bits);
                    if !bits.is_empty() {
                        lines.push(format!("  - {}", bits.join("; ")));
                    }
                }
            } else if c.kind == "pro" {
                let tail = if c.props.is_empty() {
                    String::new()
                } else {
                    let p_str: Vec<String> = c
                        .props
                        .iter()
                        .map(|p| {
                            if p.value.is_empty() {
                                p.name.clone()
                            } else {
                                format!("{} = {}", p.name, p.value)
                            }
                        })
                        .collect();
                    format!(": {}", p_str.join(", "))
                };
                lines.push(format!("- PRO {}{who}{tail}", c.title));
            } else {
                lines.push(format_card_prop_line(c, who_short));
            }
        }
        for c in mba {
            let side = if c.kind == "rmo" {
                state
                    .svcs
                    .first()
                    .map(|sv| sv.name.as_str())
                    .unwrap_or("")
            } else {
                ""
            };
            lines.push(format_card_prop_line(c, side));
            for m in state.maps.iter().filter(|m| m.slc == s) {
                let (name, inputs, outputs) = parse_map_raw(&m.text);
                if !inputs.is_empty() || !outputs.is_empty() {
                    lines.push(format!("  - MAP {name}: {inputs} → {outputs}"));
                } else {
                    lines.push(format!("  - MAP {}", m.text));
                }
            }
        }
        for c in lba {
            let side = if c.kind == "evt" || c.kind == "err" {
                svc_display(state, &c.lane)
            } else {
                ""
            };
            lines.push(format_card_prop_line(c, side));
        }
        let tls: Vec<_> = state.gwts.iter().filter(|g| g.slc == s).collect();
        for (i, tl) in tls.iter().enumerate() {
            let label = if tl.is_emd {
                if tl.id.is_empty() {
                    "EMD GWT timeline".to_string()
                } else {
                    format!("EMD GWT timeline ({})", tl.id)
                }
            } else if tls.len() > 1 {
                let letter = char::from(b'A' + (i.min(25) as u8));
                format!("GWT timeline {letter}")
            } else {
                "GWT timeline".to_string()
            };
            lines.push(format!("- {label}:"));
            for gc in &tl.cards {
                lines.push(format_gwt_card_line(gc));
            }
        }
        lines.push(String::new());
    };

    let slice_kind_label = |s: usize| -> &'static str {
        let mba = mba_by_slc.get(&s).map(Vec::as_slice).unwrap_or(&[]);
        let lba = lba_by_slc.get(&s).map(Vec::as_slice).unwrap_or(&[]);
        let has_com = mba.iter().any(|c| c.kind == "com");
        let has_rmo = mba.iter().any(|c| c.kind == "rmo");
        let has_err = lba.iter().any(|c| c.kind == "err");
        if has_com {
            if has_err {
                "COM slice, ERR"
            } else {
                "COM slice"
            }
        } else if has_rmo {
            "RMO slice"
        } else {
            "NAV slice"
        }
    };

    let mut covered: HashSet<usize> = HashSet::new();
    for w in &state.wfls {
        if w.end < w.start || w.start == 0 {
            continue;
        }
        lines.push(format!(
            "**WFL{} {} (SLC{}–SLC{})**",
            w.n,
            w.goal,
            state.slice_label(w.start),
            state.slice_label(w.end)
        ));
        lines.push(String::new());
        for s in w.start..=w.end {
            covered.insert(s);
            let slbl = state.slice_label(s);
            let kind = slice_kind_label(s);
            push_slice_details(&mut lines, s, format!("**SLC{slbl} ({kind})**"));
        }
    }

    let orphans: Vec<usize> = (1..=state.slices)
        .filter(|s| !covered.contains(s))
        .collect();
    if !orphans.is_empty() {
        lines.push("**(unassigned slices)**".to_string());
        lines.push(String::new());
        for s in orphans {
            let slbl = state.slice_label(s);
            push_slice_details(&mut lines, s, format!("**SLC{slbl}**"));
        }
    }

    let mut out = String::with_capacity(state.slices * 320);
    let mut blank_run = 0usize;
    for l in lines {
        if l.is_empty() {
            blank_run += 1;
            if blank_run <= 1 {
                out.push('\n');
            }
        } else {
            blank_run = 0;
            out.push_str(&l);
            out.push('\n');
        }
    }
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}
