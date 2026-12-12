use crate::events::{GwtCard, WireNode};
use crate::state::{BoardState, Card};
use std::fmt::Write;

fn format_card_line(kind: &str, title: &str, props_len_source: &Card) -> String {
    let mut s = format!("- {} {}", kind.to_uppercase(), title);
    if !props_len_source.collections.is_empty() {
        let parts: Vec<String> = props_len_source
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
    } else if !props_len_source.props.is_empty() {
        let pairs: Vec<String> = props_len_source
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

pub fn state_to_emd_markdown(state: &BoardState) -> String {
    let mut out = String::with_capacity(state.slices * 256);
    let _ = writeln!(out, "# EMD: {}", state.title);
    out.push('\n');

    out.push_str("## SWLs\n\n");
    for u in &state.usrs {
        let _ = writeln!(out, "- USR {}", u.name);
    }
    for s in &state.svcs {
        let _ = writeln!(out, "- SVC {}", s.name);
    }
    out.push('\n');

    if !state.wfls.is_empty() {
        out.push_str("## WFLs\n\n");
        for w in &state.wfls {
            if w.end >= w.start {
                let _ = writeln!(
                    out,
                    "- WFL{} {} (SLC{}..SLC{})",
                    w.n,
                    w.goal,
                    state.slice_label(w.start),
                    state.slice_label(w.end)
                );
            } else {
                let _ = writeln!(out, "- WFL{} {} (empty)", w.n, w.goal);
            }
        }
        out.push('\n');
    }

    for slc in 1..=state.slices {
        let sk = state.slice_kind(slc).to_uppercase();
        let _ = writeln!(out, "### SLC{} ({sk})\n", state.slice_label(slc));
        for c in state.cards.iter().filter(|c| c.slc == slc) {
            if c.kind == "scr" {
                let _ = writeln!(out, "- SCR {} ({}):", c.title, c.lane);
                if let Some(w) = &c.wire {
                    let mut bits = Vec::new();
                    collect_wire_bits(w, &mut bits);
                    if !bits.is_empty() {
                        let _ = writeln!(out, "  - {}", bits.join("; "));
                    }
                }
            } else {
                let mut line = format_card_line(&c.kind, &c.title, c);
                if !c.lane.is_empty() {
                    let _ = write!(line, " [{}]", c.lane);
                }
                out.push_str(&line);
                out.push('\n');
            }
        }
        for m in state.maps.iter().filter(|m| m.slc == slc) {
            let _ = writeln!(out, "- MAP {}", m.text);
        }
        for g in state.gwts.iter().filter(|g| g.slc == slc) {
            let label = if g.is_emd { "EMD GWT" } else { "GWT" };
            let _ = writeln!(out, "- {label} timeline:");
            for gc in &g.cards {
                out.push_str(&format_gwt_card_line(gc));
                out.push('\n');
            }
        }
        out.push('\n');
    }

    if !state.joins.is_empty() {
        out.push_str("## Joins\n\n");
        for j in &state.joins {
            let _ = writeln!(out, "- {} → {}", j.from_id, j.to_id);
        }
    }

    out
}
