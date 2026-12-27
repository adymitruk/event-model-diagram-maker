use crate::events::{Collection, GwtCard, Prop, TableCell, WireNode};
use crate::state::{BoardState, Card};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

mod pptx;
pub use pptx::export_pptx;

#[derive(Clone, Copy)]
pub struct CardColors {
    pub fill: &'static str,
    pub hdr_fill: &'static str,
    pub stroke: &'static str,
}

fn palette_for(kind: &str) -> CardColors {
    match kind {
        "scr" => CardColors {
            fill: "#ffffff",
            hdr_fill: "#e9edf3",
            stroke: "#475569",
        },
        "pro" => CardColors {
            fill: "#ececec",
            hdr_fill: "#dcdcdc",
            stroke: "#525252",
        },
        "com" => CardColors {
            fill: "#c5e8f8",
            hdr_fill: "#7ebfe0",
            stroke: "#1f76a8",
        },
        "rmo" => CardColors {
            fill: "#d8f3df",
            hdr_fill: "#8dcea4",
            stroke: "#2b7a4b",
        },
        "evt" => CardColors {
            fill: "#ffe0c2",
            hdr_fill: "#f0b07a",
            stroke: "#b85d19",
        },
        "err" => CardColors {
            fill: "#f8d0d0",
            hdr_fill: "#e8a0a0",
            stroke: "#b91c1c",
        },
        _ => CardColors {
            fill: "#ffffff",
            hdr_fill: "#e9edf3",
            stroke: "#475569",
        },
    }
}

fn clean_text(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn table_cell_str(cell: &TableCell) -> String {
    match cell {
        TableCell::Text(s) => clean_text(s),
        TableCell::RichText { text, value, .. } => clean_text(
            value
                .as_deref()
                .filter(|s| !s.is_empty())
                .or(text.as_deref())
                .unwrap_or(""),
        ),
        TableCell::CellWrapper { content, .. } => table_cell_str(content),
        TableCell::Node(n) => {
            let mut tmp = Vec::new();
            wire_node_lines(n, 0, &mut tmp);
            clean_text(&tmp.join(" "))
        }
    }
}

fn wire_node_lines(node: &WireNode, depth: usize, out: &mut Vec<String>) {
    let pad = "  ".repeat(depth);
    match node {
        WireNode::Heading { text } => {
            let t = clean_text(text);
            if !t.is_empty() {
                out.push(t);
            }
        }
        WireNode::Label { caption, text, .. } => {
            let c = clean_text(caption);
            let t = clean_text(text);
            if !c.is_empty() && !t.is_empty() {
                out.push(format!("{pad}{c}: {t}"));
            } else if !t.is_empty() {
                out.push(format!("{pad}{t}"));
            } else if !c.is_empty() {
                out.push(format!("{pad}{c}"));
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
            let lbl = clean_text(if !caption.is_empty() {
                caption
            } else if !data_prop.is_empty() {
                data_prop
            } else {
                "input"
            });
            let val = clean_text(value);
            if val.is_empty() {
                out.push(format!("{pad}[{lbl}]"));
            } else {
                out.push(format!("{pad}{lbl}: {val}"));
            }
        }
        WireNode::Dropdown {
            caption,
            selected,
            data_prop,
            ..
        } => {
            let lbl = clean_text(if !caption.is_empty() {
                caption
            } else if !data_prop.is_empty() {
                data_prop
            } else {
                "select"
            });
            let sel = clean_text(selected);
            if sel.is_empty() {
                out.push(format!("{pad}[{lbl}]"));
            } else {
                out.push(format!("{pad}{lbl}: {sel}"));
            }
        }
        WireNode::Button { text, .. } => {
            let l = clean_text(text);
            if !l.is_empty() {
                out.push(format!("{pad}[{l}]"));
            }
        }
        WireNode::Radio {
            label,
            value,
            checked,
            ..
        } => {
            let mark = if *checked { "[x]" } else { "[ ]" };
            let txt = label
                .as_deref()
                .map(table_cell_str)
                .filter(|s| !s.is_empty())
                .or_else(|| value.as_deref().map(clean_text))
                .unwrap_or_default();
            if !txt.is_empty() {
                out.push(format!("{pad}{mark} {txt}"));
            }
        }
        WireNode::Span { text, .. } => {
            let t = clean_text(text);
            if !t.is_empty() {
                out.push(format!("{pad}{t}"));
            }
        }
        WireNode::Table { headers, rows } => {
            let hdrs: Vec<String> = headers
                .iter()
                .map(table_cell_str)
                .filter(|s| !s.is_empty())
                .collect();
            if !hdrs.is_empty() {
                out.push(format!("{pad}{}", hdrs.join(" | ")));
            }
            for r in rows {
                let vals: Vec<String> = r.iter().map(table_cell_str).collect();
                if vals.iter().any(|v| !v.is_empty()) {
                    out.push(format!("{pad}{}", vals.join(" | ")));
                }
            }
        }
        WireNode::Col { children } | WireNode::Row { children, .. } => {
            for ch in children {
                wire_node_lines(ch, depth, out);
            }
        }
        WireNode::Group {
            legend, children, ..
        } => {
            if !legend.trim().is_empty() {
                out.push(format!("{pad}[{}]", clean_text(legend)));
            }
            for ch in children {
                wire_node_lines(ch, depth + 1, out);
            }
        }
        WireNode::GameScene { title, elements } => {
            let hdr = if title.trim().is_empty() {
                "Game Scene".to_string()
            } else {
                format!("Game Scene: {}", clean_text(title))
            };
            out.push(format!("{pad}[{hdr}]"));
            for el in elements {
                let lbl = clean_text(&el.label);
                if lbl.is_empty() {
                    out.push(format!("{pad}  {} ({})", el.kind, el.variant));
                } else {
                    out.push(format!("{pad}  {}: {}", el.kind, lbl));
                }
            }
        }
        WireNode::Area { legend, children } => {
            if !legend.trim().is_empty() {
                out.push(format!("{pad}[{}]", clean_text(legend)));
            }
            for ch in children {
                wire_node_lines(ch, depth + 1, out);
            }
        }
    }
}

fn card_body_lines(card: &Card) -> Vec<String> {
    let mut lines = Vec::new();
    for p in &card.props {
        let k = clean_text(&p.name);
        let v = clean_text(&p.value);
        if !k.is_empty() || !v.is_empty() {
            if v.is_empty() {
                lines.push(k);
            } else {
                lines.push(format!("{k}: {v}"));
            }
        }
    }
    for col in &card.collections {
        let cap = clean_text(&col.caption);
        let hdrs: Vec<String> = col
            .headers
            .iter()
            .map(|h| clean_text(h))
            .filter(|h| !h.is_empty())
            .collect();
        if cap.is_empty() {
            lines.push(format!("[{}]", hdrs.join(", ")));
        } else {
            lines.push(format!("{cap} [{}]", hdrs.join(", ")));
        }
        for r in &col.rows {
            let vals: Vec<String> = r.iter().map(|c| clean_text(c.value_str())).collect();
            if vals.iter().any(|v| !v.is_empty()) {
                lines.push(format!("  {}", vals.join(" | ")));
            }
        }
    }
    if let Some(w) = &card.wire {
        wire_node_lines(w, 0, &mut lines);
    }
    lines
}

pub struct ExportWfl {
    pub id: String,
    pub goal: String,
    pub start: usize,
    pub end: usize,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub struct ExportLane {
    pub id: String,
    pub band: &'static str,
    pub lane: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub row_x: i32,
    pub row_w: i32,
}

pub struct ExportCard {
    pub id: String,
    pub kind: String,
    pub slc: usize,
    pub band: String,
    pub lane: String,
    pub title: String,
    pub props: Vec<Prop>,
    pub collections: Vec<Collection>,
    pub wire: Option<WireNode>,
    pub body_lines: Vec<String>,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub hdr_h: i32,
    pub has_body: bool,
    pub colors: CardColors,
}

pub struct ExportMap {
    pub id: String,
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub struct ExportGwt {
    pub id: String,
    pub slc: usize,
    pub cards: Vec<GwtCard>,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub struct ExportFlow {
    pub id: String,
    pub from_id: String,
    pub to_id: String,
    pub label: String,
}

pub struct ExportModel {
    pub title: String,
    pub slices: usize,
    pub workflows: Vec<ExportWfl>,
    pub lanes: Vec<ExportLane>,
    pub cards: Vec<ExportCard>,
    pub maps: Vec<ExportMap>,
    pub gwts: Vec<ExportGwt>,
    pub flows: Vec<ExportFlow>,
    pub total_w: i32,
    pub total_h: i32,
}

pub fn build_export_model(state: &BoardState) -> ExportModel {
    let slice_count = state
        .slices
        .max(state.cards.iter().map(|c| c.slc).max().unwrap_or(0))
        .max(1);
    let col_gap = 36i32;
    let row_gap = 56i32;
    let lane_gutter_w = 160i32;
    let pad_x = 24i32;
    let pad_top = 24i32;
    let wfl_row_h = 44i32;
    let hdr_h = 38i32;

    let usrs: Vec<(String, String)> = if state.usrs.is_empty()
        && state.cards.iter().any(|c| c.band == "uba")
    {
        vec![("user".to_string(), "User".to_string())]
    } else {
        state
            .usrs
            .iter()
            .map(|u| (u.lane.clone(), clean_text(&u.name)))
            .collect()
    };
    let svcs: Vec<(String, String)> = if state.svcs.is_empty()
        && state.cards.iter().any(|c| c.band == "lba")
    {
        vec![("system".to_string(), "System".to_string())]
    } else {
        state
            .svcs
            .iter()
            .map(|s| (s.lane.clone(), clean_text(&s.name)))
            .collect()
    };

    struct RawSized {
        id: String,
        kind: String,
        slc: usize,
        band: String,
        lane: String,
        title: String,
        props: Vec<Prop>,
        collections: Vec<Collection>,
        wire: Option<WireNode>,
        body_lines: Vec<String>,
        w: i32,
        h: i32,
        hdr_h: i32,
        has_body: bool,
        colors: CardColors,
        pair_left_slc: Option<usize>,
        pair_right_slc: Option<usize>,
        pair_left_id: Option<String>,
    }

    let pro_pairs = state.pro_pairs();
    let hidden_left_pro_ids: HashSet<String> =
        pro_pairs.iter().map(|p| p.left_pro_id.clone()).collect();
    let right_pro_pair: HashMap<String, &crate::state::ProPair> = pro_pairs
        .iter()
        .map(|p| (p.right_pro_id.clone(), p))
        .collect();

    let mut sized = Vec::with_capacity(state.cards.len());
    let mut col_widths = vec![210i32; slice_count + 1];

    for c in &state.cards {
        if hidden_left_pro_ids.contains(&c.id) {
            continue;
        }
        let lines = card_body_lines(c);
        let max_chars = lines
            .iter()
            .map(|l| l.chars().count())
            .max()
            .unwrap_or(0)
            .max(c.title.chars().count())
            .max(14);
        let pair_opt = right_pro_pair.get(&c.id).copied();
        let has_body = !lines.is_empty()
            || !c.props.is_empty()
            || !c.collections.is_empty()
            || c.wire.is_some();

        let mut struct_w = ((max_chars as f32 * 7.6 + 32.0).round() as i32).clamp(190, 360);
        let mut struct_h = 0i32;
        if let Some(w) = &c.wire {
            let (ww, wh) = pptx::wire_node_box_size(w);
            struct_w = struct_w.max(ww + 20).min(440);
            struct_h += wh + 10;
        }
        if !c.props.is_empty() {
            struct_h += (c.props.len() as i32) * 16 + 6;
        }
        for col in &c.collections {
            let (cw, ch) = pptx::collection_box_size(col);
            struct_w = struct_w.max(cw + 20).min(440);
            struct_h += ch + 6;
        }
        if struct_h == 0 && !lines.is_empty() {
            struct_h = (lines.len() as i32) * 18;
        }

        let (w, h) = if c.kind == "pro" && !has_body {
            if pair_opt.is_some() {
                (136, 78)
            } else {
                (136, 72)
            }
        } else {
            let h = if has_body {
                (hdr_h + 14 + (lines.len() as i32) * 18).max(hdr_h + 12 + struct_h)
            } else {
                54
            };
            (struct_w, h)
        };
        if c.slc >= 1 && c.slc <= slice_count {
            col_widths[c.slc] = col_widths[c.slc].max(w);
        }
        let mut colors = palette_for(&c.kind);
        if c.kind == "pro" && has_body {
            colors = CardColors {
                fill: "#ffffff",
                hdr_fill: "#f8fafc",
                stroke: colors.stroke,
            };
        }
        sized.push(RawSized {
            id: c.id.clone(),
            kind: c.kind.clone(),
            slc: c.slc,
            band: c.band.clone(),
            lane: c.lane.clone(),
            title: clean_text(&c.title),
            props: c.props.clone(),
            collections: c.collections.clone(),
            wire: c.wire.clone(),
            body_lines: lines,
            w,
            h,
            hdr_h: if has_body { hdr_h } else { h },
            has_body,
            colors,
            pair_left_slc: pair_opt.map(|p| p.left_slc),
            pair_right_slc: pair_opt.map(|p| p.right_slc),
            pair_left_id: pair_opt.map(|p| p.left_pro_id.clone()),
        });
    }

    let mut col_x = vec![0i32; slice_count + 2];
    col_x[1] = pad_x + lane_gutter_w + col_gap;
    for s in 1..=slice_count {
        col_x[s + 1] = col_x[s] + col_widths[s] + col_gap;
    }

    struct BandRow {
        key: String,
        band: &'static str,
        lane: String,
        name: String,
        y: i32,
        h: i32,
    }

    let mut bands = Vec::new();
    for (lane, name) in &usrs {
        bands.push(BandRow {
            key: format!("uba:{lane}"),
            band: "uba",
            lane: lane.clone(),
            name: name.clone(),
            y: 0,
            h: 80,
        });
    }
    bands.push(BandRow {
        key: "mba:".to_string(),
        band: "mba",
        lane: String::new(),
        name: "Command / Read Model".to_string(),
        y: 0,
        h: 80,
    });
    for (lane, name) in &svcs {
        bands.push(BandRow {
            key: format!("lba:{lane}"),
            band: "lba",
            lane: lane.clone(),
            name: name.clone(),
            y: 0,
            h: 80,
        });
    }

    let visible_gwts: Vec<&crate::state::GwtTimeline> = state
        .gwts
        .iter()
        .filter(|g| !g.is_emd && !g.cards.is_empty() && g.slc >= 1 && g.slc <= slice_count)
        .collect();
    if !visible_gwts.is_empty() {
        bands.push(BandRow {
            key: "gwt:".to_string(),
            band: "gwt",
            lane: "gwt".to_string(),
            name: "GWT".to_string(),
            y: 0,
            h: 80,
        });
    }

    let fallback_usr = usrs.first().map(|(l, _)| l.as_str()).unwrap_or("user");
    let fallback_svc = svcs.first().map(|(l, _)| l.as_str()).unwrap_or("system");
    let band_key_of = |c: &RawSized| -> String {
        if c.band == "mba" {
            "mba:".to_string()
        } else if c.band == "uba" {
            let l = if c.lane.is_empty() {
                fallback_usr
            } else {
                &c.lane
            };
            format!("uba:{l}")
        } else {
            let l = if c.lane.is_empty() {
                fallback_svc
            } else {
                &c.lane
            };
            format!("lba:{l}")
        }
    };

    let mut row_y: HashMap<String, i32> = HashMap::new();
    let mut cur_y = pad_top + wfl_row_h + 24;
    for b in &mut bands {
        let mut by_slc: HashMap<usize, Vec<i32>> = HashMap::new();
        for c in &sized {
            if band_key_of(c) == b.key {
                let visual_h = if c.kind == "pro" && c.has_body {
                    c.h + 54
                } else {
                    c.h
                };
                by_slc.entry(c.slc).or_default().push(visual_h);
            }
        }
        let mut max_h = 80i32;
        for heights in by_slc.values() {
            let sum: i32 = heights.iter().sum::<i32>() + ((heights.len() as i32 - 1).max(0) * 14);
            max_h = max_h.max(sum);
        }
        if b.band == "mba" && !state.maps.is_empty() {
            max_h = max_h.max(120);
        }
        if b.band == "gwt" {
            let mut gwt_max = 80i32;
            for g in &visible_gwts {
                let mut gh = 8i32;
                for gc in &g.cards {
                    let lines = pptx::gwt_card_lines(gc);
                    let ch = if lines.is_empty() {
                        26
                    } else {
                        22 + (lines.len() as i32) * 14
                    };
                    gh += ch + 4;
                }
                gwt_max = gwt_max.max(gh);
            }
            max_h = max_h.max(gwt_max);
        }
        b.y = cur_y;
        b.h = max_h;
        row_y.insert(b.key.clone(), cur_y);
        cur_y += max_h + row_gap;
    }

    let mut placed_y: HashMap<String, i32> = HashMap::new();
    let mut cards = Vec::with_capacity(sized.len());
    let mut left_pro_aliases: Vec<(String, usize)> = Vec::new();
    for c in sized {
        let b_key = band_key_of(&c);
        let cell_key = format!("{b_key}:{}", c.slc);
        let stack = *placed_y.get(&cell_key).unwrap_or(&0);
        placed_y.insert(cell_key, stack + c.h + 14);
        let slc_idx = c.slc.clamp(1, slice_count);
        let x = if let (Some(ls), Some(rs)) = (c.pair_left_slc, c.pair_right_slc) {
            let seam_x = (col_x[ls] + col_widths[ls] + col_x[rs]) / 2;
            seam_x - c.w / 2
        } else {
            col_x[slc_idx] + (col_widths[slc_idx] - c.w) / 2
        };
        let y = row_y.get(&b_key).copied().unwrap_or(cur_y) + stack;
        let out_idx = cards.len();
        if let Some(lid) = c.pair_left_id {
            left_pro_aliases.push((lid, out_idx));
        }
        cards.push(ExportCard {
            id: c.id,
            kind: c.kind,
            slc: c.slc,
            band: c.band,
            lane: c.lane,
            title: c.title,
            props: c.props,
            collections: c.collections,
            wire: c.wire,
            body_lines: c.body_lines,
            x,
            y,
            w: c.w,
            h: c.h,
            hdr_h: c.hdr_h,
            has_body: c.has_body,
            colors: c.colors,
        });
    }

    let workflows: Vec<ExportWfl> = state
        .wfls
        .iter()
        .enumerate()
        .filter(|(_, w)| w.start >= 1 && w.end >= w.start)
        .map(|(idx, w)| {
            let end = w.end.min(slice_count);
            let x0 = col_x[w.start];
            let x1 = col_x[end + 1] - col_gap;
            ExportWfl {
                id: format!("wfl-{}", idx + 1),
                goal: clean_text(&w.goal),
                start: w.start,
                end,
                x: x0,
                y: pad_top,
                w: (x1 - x0).max(120),
                h: wfl_row_h,
            }
        })
        .collect();

    let lanes: Vec<ExportLane> = bands
        .into_iter()
        .enumerate()
        .map(|(idx, b)| ExportLane {
            id: format!("lane-{}", idx + 1),
            band: b.band,
            lane: b.lane,
            name: b.name,
            x: pad_x,
            y: b.y,
            w: lane_gutter_w,
            h: b.h.max(54),
            row_x: col_x[1] - 12,
            row_w: (col_x[slice_count + 1] - col_x[1]).max(240),
        })
        .collect();

    let mut map_by_slc: HashMap<usize, String> = HashMap::new();
    let maps: Vec<ExportMap> = state
        .maps
        .iter()
        .enumerate()
        .map(|(idx, m)| {
            let slc = m.slc.clamp(1, slice_count);
            let txt = clean_text(&m.text);
            map_by_slc.insert(slc, txt.clone());
            let rmo = cards.iter().find(|c| c.slc == m.slc && c.band == "mba");
            let mw = ((txt.chars().count() as f32 * 7.2 + 24.0).round() as i32).clamp(130, 260);
            let mx = col_x[slc] + (col_widths[slc] - mw) / 2;
            let my = rmo
                .map(|c| c.y + c.h + 12)
                .unwrap_or_else(|| row_y.get("mba:").copied().unwrap_or(cur_y) + 92);
            ExportMap {
                id: format!("map-{}-{idx}", m.slc),
                text: txt,
                x: mx,
                y: my,
                w: mw,
                h: 32,
            }
        })
        .collect();

    let mut card_idx_by_id: HashMap<&str, usize> = cards
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.as_str(), i))
        .collect();
    for (lid, idx) in &left_pro_aliases {
        card_idx_by_id.insert(lid.as_str(), *idx);
    }
    let mut flows = Vec::new();
    let mut seen_edges: HashSet<(String, String)> = HashSet::new();
    let mut push_flow = |from_id: &str, to_id: &str, label: String| {
        if from_id == to_id {
            return;
        }
        let (Some(&fi), Some(&ti)) = (
            card_idx_by_id.get(from_id),
            card_idx_by_id.get(to_id),
        ) else {
            return;
        };
        let norm_from = cards[fi].id.clone();
        let norm_to = cards[ti].id.clone();
        let key = (norm_from.clone(), norm_to.clone());
        if !seen_edges.insert(key) {
            return;
        }
        flows.push(ExportFlow {
            id: format!("edge-{}", flows.len() + 1),
            from_id: norm_from,
            to_id: norm_to,
            label,
        });
    };

    for pair in &pro_pairs {
        push_flow(&pair.rmo_id, &pair.right_pro_id, String::new());
        push_flow(&pair.right_pro_id, &pair.com_id, String::new());
    }

    for s in 1..=slice_count {
        if let Some(com) = cards.iter().find(|c| c.slc == s && c.band == "mba" && c.kind == "com") {
            for u in cards
                .iter()
                .filter(|c| c.slc == s && c.band == "uba" && (c.kind == "scr" || c.kind == "pro"))
            {
                push_flow(&u.id, &com.id, String::new());
            }
            for l in cards
                .iter()
                .filter(|c| c.slc == s && c.band == "lba" && (c.kind == "evt" || c.kind == "err"))
            {
                let lbl = if l.kind == "err" {
                    "error".to_string()
                } else {
                    String::new()
                };
                push_flow(&com.id, &l.id, lbl);
            }
        }
    }
    for j in &state.joins {
        if let (Some(&si), Some(&di)) = (
            card_idx_by_id.get(j.from_id.as_str()),
            card_idx_by_id.get(j.to_id.as_str()),
        ) {
            let src = &cards[si];
            let dst = &cards[di];
            let lbl = if src.kind == "evt" && dst.kind == "rmo" {
                map_by_slc.get(&dst.slc).cloned().unwrap_or_default()
            } else {
                String::new()
            };
            push_flow(&src.id, &dst.id, lbl);
        }
    }

    let gwt_base_y = row_y.get("gwt:").copied().unwrap_or(cur_y);
    let gwts: Vec<ExportGwt> = visible_gwts
        .into_iter()
        .map(|g| {
            let s = g.slc.clamp(1, slice_count);
            let gw = (col_widths[s] - 8).max(170);
            let gx = col_x[s] + (col_widths[s] - gw) / 2;
            let mut gh = 8i32;
            for gc in &g.cards {
                let lines = pptx::gwt_card_lines(gc);
                let ch = if lines.is_empty() {
                    26
                } else {
                    22 + (lines.len() as i32) * 14
                };
                gh += ch + 4;
            }
            ExportGwt {
                id: g.id.clone(),
                slc: s,
                cards: g.cards.clone(),
                x: gx,
                y: gwt_base_y,
                w: gw,
                h: gh.max(40),
            }
        })
        .collect();

    ExportModel {
        title: if state.title.trim().is_empty() {
            "Event Model Diagram".to_string()
        } else {
            clean_text(&state.title)
        },
        slices: slice_count,
        workflows,
        lanes,
        cards,
        maps,
        gwts,
        flows,
        total_w: col_x[slice_count + 1] + pad_x,
        total_h: cur_y + 24,
    }
}

fn esc_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn esc_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

fn hex8(hex: &str) -> String {
    let s = hex.trim();
    if s.len() == 7 && s.starts_with('#') {
        format!("{}ff", s.to_ascii_lowercase())
    } else if s.len() == 9 && s.starts_with('#') {
        s.to_ascii_lowercase()
    } else {
        "#ffffffff".to_string()
    }
}

fn lucid_text(text: &str, bold: bool, size: f64) -> Value {
    let mut marks = Vec::new();
    let len = text.chars().count();
    if bold {
        marks.push(json!({ "s": 0, "n": "b", "v": true, "e": len }));
    }
    marks.push(json!({ "s": 0, "n": "c", "v": "#111111ff", "e": len }));
    marks.push(json!({ "s": 0, "n": "s", "v": size, "e": len }));
    marks.push(json!({ "s": 0, "n": "p", "v": 1.2 }));
    json!({ "t": text, "m": marks })
}

fn lucid_props_map(entries: Vec<(&str, Value)>) -> Value {
    let mut m = Map::new();
    for (k, v) in entries {
        m.insert(k.to_string(), v);
    }
    Value::Object(m)
}

#[allow(clippy::too_many_arguments)]
fn lucid_process_block(
    id: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: &str,
    stroke: &str,
    text: &str,
    z: usize,
    bold: bool,
    align: &str,
    valign: &str,
    rounding: i32,
    font_size: f64,
) -> Value {
    let default_style = if bold {
        json!({ "bold": true })
    } else {
        json!({})
    };
    let props = lucid_props_map(vec![
        ("BG", json!(0)),
        ("DisabledFeatures", json!([])),
        ("Hidden", json!(0)),
        ("Opacity", json!(100)),
        ("Restrictions", json!({})),
        ("RuleList", json!([])),
        ("ZOrder", json!(z)),
        ("BoundingBox", json!({ "x": x, "y": y, "w": w, "h": h })),
        ("DataSyncStateIconPosition", Value::Null),
        ("FillColor", json!(hex8(fill))),
        ("FlipX", json!(false)),
        ("FlipY", json!(false)),
        ("GutterPadding", json!(5)),
        ("IgnoreTheme", json!({})),
        ("ImageFillProps", json!(false)),
        ("InsetMargin", json!(10)),
        ("LineColor", json!(hex8(stroke))),
        ("LineWidth", json!(2)),
        ("NoteHint", json!("")),
        ("Rotation", json!(0)),
        ("Rounding", json!(rounding)),
        ("StrokeStyle", json!("solid")),
        ("TextAlign", json!(align)),
        ("TRotation", json!(0)),
        ("TextVAlign", json!(valign)),
        ("TextWrap", json!("fit")),
        ("TraitsKeySourceCache", json!([])),
        ("TraitsLucidFieldToSourceCache", json!([])),
        ("DefaultTextStyle", default_style),
        ("Text", lucid_text(text, bold, font_size)),
    ]);
    json!({
        "id": id,
        "IsBlock": true,
        "Action": {
            "Action": "CreateBlock",
            "Class": "ProcessBlock",
            "Properties": props
        }
    })
}

pub fn export_lucid_clipboard_html(state: &BoardState) -> String {
    let m = build_export_model(state);
    let mut objects = Vec::new();
    let mut copied_ids = Vec::new();
    let mut z = 1usize;

    struct Anchor {
        top_id: String,
        bot_id: String,
        x: i32,
        w: i32,
        top_y: i32,
        bot_bottom: i32,
    }
    let mut anchors: HashMap<String, Anchor> = HashMap::new();

    for w in &m.workflows {
        let id = format!("emd.{}", w.id);
        objects.push(lucid_process_block(
            &id, w.x, w.y, w.w, w.h, "#eff6ff", "#2563eb", &w.goal, z, true, "left", "middle",
            8, 16.0,
        ));
        copied_ids.push(id);
        z += 1;
    }

    for lane in &m.lanes {
        let id = format!("emd.{}", lane.id);
        objects.push(lucid_process_block(
            &id, lane.x, lane.y, lane.w, 42, "#f8fafc", "#cbd5e1", &lane.name, z, true, "center",
            "middle", 8, 15.0,
        ));
        copied_ids.push(id);
        z += 1;
    }

    for c in &m.cards {
        let safe_id: String = c
            .id
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == '-' {
                    ch
                } else {
                    '_'
                }
            })
            .collect();
        let base_id = format!("emd.card.{safe_id}");
        let body = c.body_lines.join("\n");
        if c.kind == "scr" {
            let tlen = c.title.chars().count();
            let props = lucid_props_map(vec![
                ("BG", json!(0)),
                ("DisabledFeatures", json!([])),
                ("Hidden", json!(0)),
                ("Opacity", json!(100)),
                ("Restrictions", json!({})),
                ("RuleList", json!([])),
                ("ZOrder", json!(z)),
                ("BoundingBox", json!({ "x": c.x, "y": c.y, "w": c.w, "h": c.h })),
                ("DataSyncStateIconPosition", Value::Null),
                ("FillColor", json!("#ffffffff")),
                ("FlipX", json!(false)),
                ("FlipY", json!(false)),
                ("GutterPadding", json!(5)),
                ("IgnoreTheme", json!({})),
                ("ImageFillProps", json!(false)),
                ("InsetMargin", json!(0)),
                ("LineColor", json!("#475569ff")),
                ("LineWidth", json!(2)),
                ("NoteHint", json!("")),
                ("Rotation", json!(0)),
                ("Rounding", json!(10)),
                ("StrokeStyle", json!("solid")),
                ("TextAlign", json!("left")),
                ("TRotation", json!(0)),
                ("TextVAlign", json!("top")),
                ("TextWrap", json!("fit")),
                ("TraitsKeySourceCache", json!([])),
                ("TraitsLucidFieldToSourceCache", json!([])),
                ("DefaultTextStyle", json!({})),
                ("ContainedItemIds", json!([])),
                ("Title", json!({ "t": c.title, "m": [{ "s": 0, "n": "s", "v": 18, "e": tlen }, { "s": 0, "n": "p", "v": 1.2 }] })),
                ("URL", json!({ "t": "", "m": [] })),
                ("Text", lucid_text(&body, false, 15.0)),
            ]);
            objects.push(json!({
                "id": base_id,
                "IsBlock": true,
                "Action": {
                    "Action": "CreateBlock",
                    "Class": "UI2BrowserBlock",
                    "Properties": props
                }
            }));
            copied_ids.push(base_id.clone());
            anchors.insert(
                c.id.clone(),
                Anchor {
                    top_id: base_id.clone(),
                    bot_id: base_id,
                    x: c.x,
                    w: c.w,
                    top_y: c.y,
                    bot_bottom: c.y + c.h,
                },
            );
            z += 1;
        } else if c.kind == "pro" && !c.has_body {
            objects.push(lucid_process_block(
                &base_id,
                c.x,
                c.y,
                c.w,
                c.h,
                c.colors.fill,
                c.colors.stroke,
                &c.title,
                z,
                true,
                "center",
                "middle",
                999,
                16.0,
            ));
            copied_ids.push(base_id.clone());
            anchors.insert(
                c.id.clone(),
                Anchor {
                    top_id: base_id.clone(),
                    bot_id: base_id,
                    x: c.x,
                    w: c.w,
                    top_y: c.y,
                    bot_bottom: c.y + c.h,
                },
            );
            z += 1;
        } else if !c.has_body {
            objects.push(lucid_process_block(
                &base_id,
                c.x,
                c.y,
                c.w,
                c.h,
                c.colors.hdr_fill,
                c.colors.stroke,
                &c.title,
                z,
                true,
                "left",
                "middle",
                8,
                16.0,
            ));
            copied_ids.push(base_id.clone());
            anchors.insert(
                c.id.clone(),
                Anchor {
                    top_id: base_id.clone(),
                    bot_id: base_id,
                    x: c.x,
                    w: c.w,
                    top_y: c.y,
                    bot_bottom: c.y + c.h,
                },
            );
            z += 1;
        } else {
            let hdr_id = format!("{base_id}.hdr");
            let body_id = format!("{base_id}.body");
            let body_h = (c.h - c.hdr_h).max(40);
            objects.push(lucid_process_block(
                &hdr_id,
                c.x,
                c.y,
                c.w,
                c.hdr_h,
                c.colors.hdr_fill,
                c.colors.stroke,
                &c.title,
                z,
                true,
                "left",
                "middle",
                8,
                16.0,
            ));
            z += 1;
            objects.push(lucid_process_block(
                &body_id,
                c.x,
                c.y + c.hdr_h,
                c.w,
                body_h,
                c.colors.fill,
                c.colors.stroke,
                &body,
                z,
                false,
                "left",
                "top",
                8,
                14.0,
            ));
            z += 1;
            copied_ids.push(hdr_id.clone());
            copied_ids.push(body_id.clone());
            anchors.insert(
                c.id.clone(),
                Anchor {
                    top_id: hdr_id,
                    bot_id: body_id,
                    x: c.x,
                    w: c.w,
                    top_y: c.y,
                    bot_bottom: c.y + c.hdr_h + body_h,
                },
            );
        }
    }

    for map in &m.maps {
        let id = format!("emd.{}", map.id);
        objects.push(lucid_process_block(
            &id, map.x, map.y, map.w, map.h, "#fff6b8", "#ca8a04", &map.text, z, false, "left",
            "middle", 6, 14.0,
        ));
        copied_ids.push(id);
        z += 1;
    }

    for f in &m.flows {
        let (Some(src), Some(dst)) = (anchors.get(&f.from_id), anchors.get(&f.to_id)) else {
            continue;
        };
        let up_flow = dst.top_y < src.bot_bottom && dst.top_y < src.top_y;
        let sx = src.x as f64 + src.w as f64 / 2.0;
        let sy = if up_flow {
            src.top_y as f64
        } else {
            src.bot_bottom as f64
        };
        let tx = dst.x as f64 + dst.w as f64 / 2.0;
        let ty = if up_flow {
            dst.bot_bottom as f64
        } else {
            dst.top_y as f64
        };
        let mut text_areas = Map::new();
        text_areas.insert("IsFullPropSettings".to_string(), Value::Bool(true));
        if !f.label.is_empty() {
            text_areas.insert(
                "Areas".to_string(),
                json!([{ "Text": lucid_text(&f.label, false, 13.0) }]),
            );
        }
        let line_id = format!("emd.line.{}", f.id);
        let ep1 = json!({
            "x": sx, "y": sy, "Style": "None",
            "Block": if up_flow { &src.top_id } else { &src.bot_id },
            "Inside": false, "AutoLink": false, "LinkX": 0.5,
            "LinkY": if up_flow { 0.0 } else { 1.0 },
            "Padding": null, "Line": null, "LineP": null, "AutoAdjust": false
        });
        let ep2 = json!({
            "x": tx, "y": ty, "Style": "Arrow",
            "Block": if up_flow { &dst.bot_id } else { &dst.top_id },
            "Inside": false, "AutoLink": false, "LinkX": 0.5,
            "LinkY": if up_flow { 1.0 } else { 0.0 },
            "Padding": null, "Line": null, "LineP": null
        });
        let props = lucid_props_map(vec![
            ("BG", json!(0)),
            ("DisabledFeatures", json!([])),
            ("Hidden", json!(0)),
            ("Opacity", json!(100)),
            ("Restrictions", json!({})),
            ("RuleList", json!([])),
            ("ZOrder", json!(z)),
            ("AutoLink", json!(false)),
            ("AutoRoute", json!(false)),
            ("BezierJoints", json!([])),
            ("BoundingBox", json!({ "x": 0, "y": 0, "w": 1, "h": 1 })),
            ("ControlPoints", json!({})),
            ("DoubleLine", json!(false)),
            ("Endpoint1", ep1),
            ("Endpoint2", ep2),
            ("IgnoreTheme", json!({})),
            ("Inset", json!(0)),
            ("Joints", json!([])),
            ("LineColor", json!("#1f2937ff")),
            ("LineJumps", json!(true)),
            ("LineStylePresetId", json!("ls_presetLineStyle1")),
            ("LineWidth", json!(2)),
            ("LineOffsets", json!([0])),
            ("Shape", json!("elbow")),
            ("Rounding", Value::Null),
            ("StrokeStyle", json!("solid")),
            ("TextAreas", Value::Object(text_areas)),
            ("TraitsKeySourceCache", json!([])),
            ("TraitsLucidFieldToSourceCache", json!([])),
            ("LineTextWrap", json!("wrap")),
            ("TextAlign", json!("center")),
        ]);
        objects.push(json!({
            "id": line_id,
            "IsLine": true,
            "Action": {
                "Action": "CreateLine",
                "Properties": props
            },
            "AdditionalData": {}
        }));
        copied_ids.push(line_id);
        z += 1;
    }

    let payload = json!({
        "Objects": objects,
        "Base": { "x": m.total_w as f64 / 2.0, "y": m.total_h as f64 / 2.0 },
        "Page": "0_0",
        "Elements": {},
        "Pages": {},
        "Size": { "w": m.total_w, "h": m.total_h },
        "Plugins": ["/js/plugins/v2/flowchart.js", "/js/plugins/v2/ui2.js"],
        "Document": "emd-export",
        "Panel": "",
        "PanelOffset": { "x": 0, "y": 0 },
        "BCUVersion": 164,
        "CopiedItemIds": copied_ids
    });

    format!(
        r#"<span data-lucid-type="application/vnd.lucid.chart.objects" data-lucid-content="{}"> </span>"#,
        esc_html(&payload.to_string())
    )
}

pub fn export_lucid_standard_json(state: &BoardState) -> String {
    let m = build_export_model(state);
    let mut shapes = Vec::new();
    for w in &m.workflows {
        shapes.push(json!({
            "id": w.id,
            "type": "rectangle",
            "text": w.goal,
            "boundingBox": { "x": w.x, "y": w.y, "w": w.w, "h": w.h },
            "style": {
                "fill": { "type": "color", "color": "#eff6ff" },
                "stroke": { "color": "#2563eb", "width": 2, "style": "solid" }
            }
        }));
    }
    for lane in &m.lanes {
        shapes.push(json!({
            "id": lane.id,
            "type": "rectangle",
            "text": lane.name,
            "boundingBox": { "x": lane.x, "y": lane.y, "w": lane.w, "h": 42 },
            "style": {
                "fill": { "type": "color", "color": "#f8fafc" },
                "stroke": { "color": "#cbd5e1", "width": 1, "style": "solid" }
            }
        }));
    }
    for c in &m.cards {
        let body = c.body_lines.join("\n");
        let text = if body.is_empty() {
            c.title.clone()
        } else {
            format!("{}\n---\n{}", c.title, body)
        };
        shapes.push(json!({
            "id": c.id,
            "type": if c.kind == "pro" && !c.has_body { "oval" } else { "rectangle" },
            "text": text,
            "boundingBox": { "x": c.x, "y": c.y, "w": c.w, "h": c.h },
            "style": {
                "fill": { "type": "color", "color": c.colors.fill },
                "stroke": { "color": c.colors.stroke, "width": 2, "style": "solid" }
            }
        }));
    }
    for map in &m.maps {
        shapes.push(json!({
            "id": map.id,
            "type": "rectangle",
            "text": map.text,
            "boundingBox": { "x": map.x, "y": map.y, "w": map.w, "h": map.h },
            "style": {
                "fill": { "type": "color", "color": "#fff6b8" },
                "stroke": { "color": "#ca8a04", "width": 1, "style": "solid" }
            }
        }));
    }

    let by_id: HashMap<&str, &ExportCard> = m.cards.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut lines = Vec::new();
    for f in &m.flows {
        let (Some(src), Some(dst)) = (by_id.get(f.from_id.as_str()), by_id.get(f.to_id.as_str()))
        else {
            continue;
        };
        let up_flow = dst.y < src.y;
        let mut line = json!({
            "id": f.id,
            "endpoint1": { "shapeId": src.id, "connection": if up_flow { "top" } else { "bottom" } },
            "endpoint2": { "shapeId": dst.id, "connection": if up_flow { "bottom" } else { "top" } },
            "style": {
                "stroke": { "color": "#1f2937", "width": 2 },
                "lineStyle": "orthogonal",
                "endArrow": "triangle"
            }
        });
        if !f.label.is_empty() {
            line["text"] = json!([{ "text": f.label, "position": 0.5, "side": "middle" }]);
        }
        lines.push(line);
    }

    let doc = json!({
        "title": m.title,
        "version": 1,
        "pages": [{
            "id": "page_1",
            "title": m.title,
            "settings": { "size": { "type": "letter", "format": "landscape" } },
            "shapes": shapes,
            "lines": lines
        }]
    });
    serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".to_string())
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in bytes {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

/// Builds a minimal uncompressed (Method 0 Stored) ZIP archive from `(name, bytes)` entries.
pub(crate) fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let total_payload: usize = entries.iter().map(|(n, d)| 30 + n.len() * 2 + d.len() + 46).sum();
    let mut out = Vec::with_capacity(total_payload + 22);
    let mut central = Vec::with_capacity(entries.len() * 64);

    for (name_str, data) in entries {
        let name = name_str.as_bytes();
        let crc = crc32(data);
        let len = data.len() as u32;
        let nlen = name.len() as u16;
        let offset = out.len() as u32;

        // Local file header
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0x4821u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&nlen.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(data);

        // Central directory header
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x4821u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&nlen.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&central);

    // End of central directory
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Builds a minimal uncompressed ZIP archive (valid for `.lucid` Standard Import).
pub fn export_lucid_zip(state: &BoardState) -> Vec<u8> {
    let doc_json = export_lucid_standard_json(state);
    build_zip(&[("document.json", doc_json.as_bytes())])
}

pub fn export_drawio_xml(state: &BoardState) -> String {
    let m = build_export_model(state);
    let mut cells = Vec::new();
    let mut next_id = 2usize;
    let mut id_of: HashMap<&str, String> = HashMap::new();

    for w in &m.workflows {
        let cid = format!("w{next_id}");
        next_id += 1;
        cells.push(format!(
            "        <mxCell id=\"{cid}\" value=\"{}\" style=\"rounded=1;whiteSpace=wrap;html=1;fillColor=#eff6ff;strokeColor=#2563eb;fontStyle=1;fontColor=#1d4ed8;\" vertex=\"1\" parent=\"1\">\n          <mxGeometry x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" as=\"geometry\"/>\n        </mxCell>",
            esc_xml(&w.goal), w.x, w.y, w.w, w.h
        ));
    }
    for lane in &m.lanes {
        let cid = format!("l{next_id}");
        next_id += 1;
        cells.push(format!(
            "        <mxCell id=\"{cid}\" value=\"{}\" style=\"rounded=1;whiteSpace=wrap;html=1;fillColor=#f8fafc;strokeColor=#cbd5e1;fontStyle=1;fontColor=#1f2937;\" vertex=\"1\" parent=\"1\">\n          <mxGeometry x=\"{}\" y=\"{}\" width=\"{}\" height=\"40\" as=\"geometry\"/>\n        </mxCell>",
            esc_xml(&lane.name), lane.x, lane.y, lane.w
        ));
    }
    for c in &m.cards {
        let cid = format!("c{next_id}");
        next_id += 1;
        id_of.insert(c.id.as_str(), cid.clone());
        let body = c
            .body_lines
            .iter()
            .map(|l| esc_html(l))
            .collect::<Vec<_>>()
            .join("<br/>");
        let label = if body.is_empty() {
            format!("<b>{}</b>", esc_html(&c.title))
        } else {
            format!("<b>{}</b><hr/>{}", esc_html(&c.title), body)
        };
        let shape = if c.kind == "pro" && !c.has_body {
            "ellipse;"
        } else {
            "rounded=1;"
        };
        cells.push(format!(
            "        <mxCell id=\"{cid}\" value=\"{}\" style=\"{shape}whiteSpace=wrap;html=1;align=left;verticalAlign=top;spacing=6;fillColor={};strokeColor={};fontColor=#111827;\" vertex=\"1\" parent=\"1\">\n          <mxGeometry x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" as=\"geometry\"/>\n        </mxCell>",
            esc_xml(&label), c.colors.fill, c.colors.stroke, c.x, c.y, c.w, c.h
        ));
    }
    for map in &m.maps {
        let cid = format!("m{next_id}");
        next_id += 1;
        cells.push(format!(
            "        <mxCell id=\"{cid}\" value=\"{}\" style=\"rounded=1;whiteSpace=wrap;html=1;fillColor=#fff6b8;strokeColor=#ca8a04;fontColor=#111827;\" vertex=\"1\" parent=\"1\">\n          <mxGeometry x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" as=\"geometry\"/>\n        </mxCell>",
            esc_xml(&map.text), map.x, map.y, map.w, map.h
        ));
    }
    for f in &m.flows {
        let (Some(src), Some(dst)) = (id_of.get(f.from_id.as_str()), id_of.get(f.to_id.as_str()))
        else {
            continue;
        };
        let eid = format!("e{next_id}");
        next_id += 1;
        cells.push(format!(
            "        <mxCell id=\"{eid}\" value=\"{}\" style=\"edgeStyle=orthogonalEdgeStyle;rounded=0;orthogonalLoop=1;jettySize=auto;html=1;strokeColor=#1f2937;endArrow=classic;\" edge=\"1\" parent=\"1\" source=\"{src}\" target=\"{dst}\">\n          <mxGeometry relative=\"1\" as=\"geometry\"/>\n        </mxCell>",
            esc_xml(&f.label)
        ));
    }

    format!(
        "<mxfile host=\"app.diagrams.net\" modified=\"2026-12-08T00:00:00.000Z\" agent=\"event-model-diagram-maker\" version=\"24.0.0\">\n  <diagram name=\"{}\" id=\"emd-page-1\">\n    <mxGraphModel dx=\"1400\" dy=\"900\" grid=\"1\" gridSize=\"10\" guides=\"1\" tooltips=\"1\" connect=\"1\" arrows=\"1\" fold=\"1\" page=\"0\" pageScale=\"1\" math=\"0\" shadow=\"0\">\n      <root>\n        <mxCell id=\"0\"/>\n        <mxCell id=\"1\" parent=\"0\"/>\n{}\n      </root>\n    </mxGraphModel>\n  </diagram>\n</mxfile>",
        esc_xml(&m.title),
        cells.join("\n")
    )
}

pub fn export_excalidraw_clipboard_json(state: &BoardState) -> String {
    let m = build_export_model(state);
    let mut elements = Vec::new();
    let mut seed = 100u32;

    #[allow(clippy::too_many_arguments)]
    let mut push_box =
        |id: &str, x: i32, y: i32, w: i32, h: i32, bg: &str, stroke: &str, label: &str, ellipse: bool, valign: &str| {
            let tid = format!("{id}-txt");
            seed += 1;
            let s1 = seed;
            seed += 1;
            let s2 = seed;
            elements.push(json!({
                "id": id,
                "type": if ellipse { "ellipse" } else { "rectangle" },
                "x": x, "y": y, "width": w, "height": h, "angle": 0,
                "strokeColor": stroke, "backgroundColor": bg, "fillStyle": "solid",
                "strokeWidth": 2, "strokeStyle": "solid", "roughness": 0, "opacity": 100,
                "groupIds": [], "roundness": { "type": 3 }, "seed": s1, "version": 1, "isDeleted": false,
                "boundElements": [{ "id": tid, "type": "text" }]
            }));
            elements.push(json!({
                "id": tid,
                "type": "text",
                "x": x + 8, "y": y + 8, "width": (w - 16).max(40), "height": (h - 16).max(20), "angle": 0,
                "strokeColor": "#111827", "backgroundColor": "transparent", "fillStyle": "solid",
                "strokeWidth": 1, "roughness": 0, "opacity": 100, "text": label, "fontSize": 13,
                "fontFamily": 2, "textAlign": "left", "verticalAlign": valign, "containerId": id,
                "originalText": label, "lineHeight": 1.25, "seed": s2, "version": 1, "isDeleted": false
            }));
        };

    for w in &m.workflows {
        push_box(&w.id, w.x, w.y, w.w, w.h, "#eff6ff", "#2563eb", &w.goal, false, "middle");
    }
    for l in &m.lanes {
        push_box(&l.id, l.x, l.y, l.w, 40, "#f8fafc", "#cbd5e1", &l.name, false, "middle");
    }
    for c in &m.cards {
        let label = if c.body_lines.is_empty() {
            c.title.clone()
        } else {
            format!("{}\n{}", c.title, c.body_lines.join("\n"))
        };
        push_box(
            &c.id,
            c.x,
            c.y,
            c.w,
            c.h,
            c.colors.fill,
            c.colors.stroke,
            &label,
            c.kind == "pro" && !c.has_body,
            if c.has_body { "top" } else { "middle" },
        );
    }
    for map in &m.maps {
        push_box(
            &map.id, map.x, map.y, map.w, map.h, "#fff6b8", "#ca8a04", &map.text, false, "middle",
        );
    }

    let by_id: HashMap<&str, &ExportCard> = m.cards.iter().map(|c| (c.id.as_str(), c)).collect();
    for f in &m.flows {
        let (Some(src), Some(dst)) = (by_id.get(f.from_id.as_str()), by_id.get(f.to_id.as_str()))
        else {
            continue;
        };
        let up_flow = dst.y < src.y;
        let sx = src.x + src.w / 2;
        let sy = if up_flow { src.y } else { src.y + src.h };
        let tx = dst.x + dst.w / 2;
        let ty = if up_flow { dst.y + dst.h } else { dst.y };
        let dx = tx - sx;
        let dy = ty - sy;
        seed += 1;
        elements.push(json!({
            "id": f.id,
            "type": "arrow",
            "x": sx, "y": sy,
            "width": dx.abs().max(1), "height": dy.abs().max(1),
            "angle": 0, "strokeColor": "#1f2937", "backgroundColor": "transparent",
            "fillStyle": "solid", "strokeWidth": 2, "strokeStyle": "solid",
            "roughness": 0, "opacity": 100,
            "points": [[0, 0], [0, dy / 2], [dx, dy / 2], [dx, dy]],
            "startArrowhead": null, "endArrowhead": "arrow",
            "startBinding": { "elementId": src.id, "focus": 0, "gap": 4 },
            "endBinding": { "elementId": dst.id, "focus": 0, "gap": 4 },
            "seed": seed, "version": 1, "isDeleted": false
        }));
    }

    json!({ "type": "excalidraw/clipboard", "elements": elements, "files": {} }).to_string()
}

pub fn export_miro_tsv(state: &BoardState) -> String {
    let m = build_export_model(state);
    let mut rows = Vec::new();
    let mut header = vec!["Lane / Slice".to_string()];
    for s in 1..=m.slices {
        header.push(format!("SLC {s}"));
    }
    rows.push(header);

    let mut wfl_row = vec!["WFL".to_string()];
    for s in 1..=m.slices {
        let goal = m
            .workflows
            .iter()
            .find(|w| w.start == s)
            .map(|w| w.goal.clone())
            .unwrap_or_default();
        wfl_row.push(goal);
    }
    rows.push(wfl_row);

    for lane in &m.lanes {
        let mut row = vec![lane.name.clone()];
        for s in 1..=m.slices {
            let cell: String = m
                .cards
                .iter()
                .filter(|c| {
                    c.slc == s
                        && c.band == lane.band
                        && (lane.band == "mba" || c.lane == lane.lane || c.lane.is_empty())
                })
                .map(|c| {
                    let prefix = c.kind.to_ascii_uppercase();
                    if c.body_lines.is_empty() {
                        format!("{prefix}: {}", c.title)
                    } else {
                        format!("{prefix}: {} ({})", c.title, c.body_lines.join("; "))
                    }
                })
                .collect::<Vec<_>>()
                .join(" | ");
            row.push(cell);
        }
        rows.push(row);
    }

    rows.into_iter()
        .map(|r| {
            r.into_iter()
                .map(|c| c.replace(['\t', '\n', '\r'], " "))
                .collect::<Vec<_>>()
                .join("\t")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn export_miro_csv(state: &BoardState) -> String {
    let m = build_export_model(state);
    let esc_csv = |v: &str| -> String {
        if v.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", v.replace('"', "\"\""))
        } else {
            v.to_string()
        }
    };
    let mut out = vec!["Slice,Band,Lane,Type,Title,Fields".to_string()];
    for c in &m.cards {
        out.push(
            [
                c.slc.to_string(),
                c.band.to_ascii_uppercase(),
                c.lane.clone(),
                c.kind.to_ascii_uppercase(),
                c.title.clone(),
                c.body_lines.join(" | "),
            ]
            .iter()
            .map(|s| esc_csv(s))
            .collect::<Vec<_>>()
            .join(","),
        );
    }
    out.join("\n")
}

pub fn export_mermaid(state: &BoardState) -> String {
    let m = build_export_model(state);
    let mut lines = vec![
        "flowchart LR".to_string(),
        "  classDef scr fill:#ffffff,stroke:#475569,color:#111827,stroke-width:2px;".to_string(),
        "  classDef com fill:#c5e8f8,stroke:#1f76a8,color:#0c4a6e,stroke-width:2px;".to_string(),
        "  classDef rmo fill:#d8f3df,stroke:#2b7a4b,color:#14532d,stroke-width:2px;".to_string(),
        "  classDef evt fill:#ffe0c2,stroke:#b85d19,color:#7c2d12,stroke-width:2px;".to_string(),
        "  classDef err fill:#f8d0d0,stroke:#b91c1c,color:#7f1d1d,stroke-width:2px;".to_string(),
        "  classDef pro fill:#ececec,stroke:#525252,color:#111827,stroke-width:2px;".to_string(),
    ];
    let mut mmd_id: HashMap<&str, String> = HashMap::new();
    for (idx, c) in m.cards.iter().enumerate() {
        mmd_id.insert(c.id.as_str(), format!("N{}", idx + 1));
    }
    let mut used = HashSet::new();
    let fmt_node = |c: &ExportCard, nid: &str| -> String {
        let lbl = format!("{}: {}", c.kind.to_ascii_uppercase(), c.title).replace('"', "'");
        if c.kind == "pro" && !c.has_body {
            format!("    {nid}((\"{lbl}\")):::pro")
        } else {
            format!("    {nid}[\"{lbl}\"]:::{}", c.kind)
        }
    };
    for (wi, w) in m.workflows.iter().enumerate() {
        lines.push(format!(
            "  subgraph WFL{}[\"{}\"]",
            wi + 1,
            w.goal.replace('"', "'")
        ));
        lines.push("    direction TB".to_string());
        for c in m.cards.iter().filter(|c| c.slc >= w.start && c.slc <= w.end) {
            used.insert(c.id.as_str());
            lines.push(fmt_node(c, &mmd_id[c.id.as_str()]));
        }
        lines.push("  end".to_string());
    }
    for c in m.cards.iter().filter(|c| !used.contains(c.id.as_str())) {
        lines.push(format!("  {}", fmt_node(c, &mmd_id[c.id.as_str()]).trim()));
    }
    for f in &m.flows {
        let (Some(s), Some(t)) = (mmd_id.get(f.from_id.as_str()), mmd_id.get(f.to_id.as_str()))
        else {
            continue;
        };
        if f.label.is_empty() {
            lines.push(format!("  {s} --> {t}"));
        } else {
            lines.push(format!(
                "  {s} -->|\"{}\"| {t}",
                f.label.replace('"', "'")
            ));
        }
    }
    lines.join("\n")
}

pub fn export_svg(state: &BoardState) -> String {
    let m = build_export_model(state);
    let w = m.total_w.max(640);
    let h = m.total_h.max(360);
    let by_id: HashMap<&str, &ExportCard> = m.cards.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut parts = vec![
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" style=\"font-family:system-ui,-apple-system,sans-serif;background:#ffffff\">"
        ),
        "  <defs>".to_string(),
        "    <marker id=\"emd-arrow\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto-start-reverse\">".to_string(),
        "      <path d=\"M 0 1.5 L 10 5 L 0 8.5 z\" fill=\"#1f2937\"/>".to_string(),
        "    </marker>".to_string(),
        "    <marker id=\"emd-wfl-arrow\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"6\" markerHeight=\"6\" orient=\"auto\">".to_string(),
        "      <path d=\"M 0 1 L 10 5 L 0 9 z\" fill=\"#2563eb\"/>".to_string(),
        "    </marker>".to_string(),
        "  </defs>".to_string(),
        format!("  <rect width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>"),
    ];

    for lane in &m.lanes {
        parts.push(format!(
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"#f8fafc\" stroke=\"#e2e8f0\" stroke-width=\"1\"/>",
            lane.row_x, lane.y, lane.row_w, lane.h
        ));
        parts.push(format!(
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"38\" rx=\"6\" fill=\"#ffffff\" stroke=\"#cbd5e1\" stroke-width=\"1\"/>",
            lane.x, lane.y, lane.w
        ));
        parts.push(format!(
            "  <text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"12\" font-weight=\"600\" fill=\"#1e293b\">{}</text>",
            lane.x + lane.w / 2,
            lane.y + 23,
            esc_xml(&lane.name)
        ));
    }

    for wf in &m.workflows {
        parts.push(format!(
            "  <text x=\"{}\" y=\"{}\" font-size=\"13\" font-weight=\"700\" fill=\"#111827\">{}</text>",
            wf.x + 2,
            wf.y + 16,
            esc_xml(&wf.goal)
        ));
        parts.push(format!(
            "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#2563eb\" stroke-width=\"3\" marker-end=\"url(#emd-wfl-arrow)\"/>",
            wf.x,
            wf.y + 30,
            wf.x + wf.w,
            wf.y + 30
        ));
    }

    for f in &m.flows {
        let (Some(src), Some(dst)) = (by_id.get(f.from_id.as_str()), by_id.get(f.to_id.as_str()))
        else {
            continue;
        };
        let d = if dst.kind == "pro" && dst.has_body {
            let sx = src.x + src.w / 2;
            let sy = src.y;
            let tx = dst.x + dst.w / 2 - 21;
            let ty = dst.y + dst.h + 30;
            format!("M {sx} {sy} L {sx} {ty} L {tx} {ty}")
        } else if src.kind == "pro" && src.has_body {
            let sx = src.x + src.w / 2 + 21;
            let sy = src.y + src.h + 30;
            let tx = dst.x + dst.w / 2;
            let ty = dst.y;
            format!("M {sx} {sy} L {tx} {sy} L {tx} {ty}")
        } else {
            let up_flow = dst.y < src.y;
            let sx = src.x + src.w / 2;
            let sy = if up_flow { src.y } else { src.y + src.h };
            let tx = dst.x + dst.w / 2;
            let ty = if up_flow { dst.y + dst.h } else { dst.y };
            let mid_y = (sy + ty) / 2;
            if sx == tx {
                format!("M {sx} {sy} L {tx} {ty}")
            } else {
                format!("M {sx} {sy} L {sx} {mid_y} L {tx} {mid_y} L {tx} {ty}")
            }
        };
        parts.push(format!(
            "  <path d=\"{d}\" fill=\"none\" stroke=\"#1f2937\" stroke-width=\"1.6\" marker-end=\"url(#emd-arrow)\"/>"
        ));
    }

    for c in &m.cards {
        if c.kind == "pro" && !c.has_body {
            let cx = c.x + c.w / 2;
            let cy = c.y + c.h / 2 + 10;
            let gx = cx - 24;
            let gy = cy - 24;
            parts.push(format!(
                "  <text x=\"{cx}\" y=\"{}\" text-anchor=\"middle\" font-size=\"12.5\" font-weight=\"700\" fill=\"#111827\">{}</text>",
                c.y + 14,
                esc_xml(&c.title)
            ));
            parts.push(format!(
                "  <g transform=\"translate({gx},{gy})\"><path fill=\"#334155\" fill-rule=\"evenodd\" d=\"M39.10 20.51 L44.74 20.71 L44.74 27.29 L39.10 27.49 L37.14 32.21 L40.99 36.34 L36.34 40.99 L32.21 37.14 L27.49 39.10 L27.29 44.74 L20.71 44.74 L20.51 39.10 L15.79 37.14 L11.66 40.99 L7.01 36.34 L10.86 32.21 L8.90 27.49 L3.26 27.29 L3.26 20.71 L8.90 20.51 L10.86 15.79 L7.01 11.66 L11.66 7.01 L15.79 10.86 L20.51 8.90 L20.71 3.26 L27.29 3.26 L27.49 8.90 L32.21 10.86 L36.34 7.01 L40.99 11.66 L37.14 15.79 Z M24 17 A7 7 0 1 0 24 31 A7 7 0 1 0 24 17 Z\"/><line x1=\"24\" y1=\"2\" x2=\"24\" y2=\"46\" stroke=\"#ffffff\" stroke-opacity=\"0.45\" stroke-width=\"1\"/></g>",
            ));
            continue;
        }
        parts.push(format!(
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
            c.x, c.y, c.w, c.h, c.colors.fill, c.colors.stroke
        ));
        if c.has_body {
            parts.push(format!(
                "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
                c.x, c.y, c.w, c.hdr_h, c.colors.hdr_fill, c.colors.stroke
            ));
        }
        parts.push(format!(
            "  <text x=\"{}\" y=\"{}\" font-size=\"12.5\" font-weight=\"700\" fill=\"#111827\">{}</text>",
            c.x + 10,
            c.y + 24,
            esc_xml(&c.title)
        ));
        for (li, line) in c.body_lines.iter().enumerate() {
            let ly = c.y + c.hdr_h + 18 + (li as i32) * 18;
            parts.push(format!(
                "  <text x=\"{}\" y=\"{ly}\" font-size=\"11.5\" fill=\"#1f2937\">{}</text>",
                c.x + 10,
                esc_xml(line)
            ));
        }
        if c.kind == "pro" && c.has_body {
            let cx = c.x + c.w / 2;
            let gx = cx - 24;
            let gy = c.y + c.h + 6;
            parts.push(format!(
                "  <g transform=\"translate({gx},{gy})\"><path fill=\"#334155\" fill-rule=\"evenodd\" d=\"M39.10 20.51 L44.74 20.71 L44.74 27.29 L39.10 27.49 L37.14 32.21 L40.99 36.34 L36.34 40.99 L32.21 37.14 L27.49 39.10 L27.29 44.74 L20.71 44.74 L20.51 39.10 L15.79 37.14 L11.66 40.99 L7.01 36.34 L10.86 32.21 L8.90 27.49 L3.26 27.29 L3.26 20.71 L8.90 20.51 L10.86 15.79 L7.01 11.66 L11.66 7.01 L15.79 10.86 L20.51 8.90 L20.71 3.26 L27.29 3.26 L27.49 8.90 L32.21 10.86 L36.34 7.01 L40.99 11.66 L37.14 15.79 Z M24 17 A7 7 0 1 0 24 31 A7 7 0 1 0 24 17 Z\"/><line x1=\"24\" y1=\"2\" x2=\"24\" y2=\"46\" stroke=\"#ffffff\" stroke-opacity=\"0.45\" stroke-width=\"1\"/></g>",
            ));
        }
    }

    for map in &m.maps {
        parts.push(format!(
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"#fff6b8\" stroke=\"#ca8a04\" stroke-width=\"1.2\"/>",
            map.x, map.y, map.w, map.h
        ));
        parts.push(format!(
            "  <text x=\"{}\" y=\"{}\" font-size=\"11\" fill=\"#713f12\">{}</text>",
            map.x + 8,
            map.y + 20,
            esc_xml(&map.text)
        ));
    }

    parts.push("</svg>".to_string());
    parts.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{CollectionCell, TableCell};
    use crate::{BoardEvent, Collection, EventLog, GwtCard, Prop};

    fn parse_zip_entries(bytes: &[u8]) -> HashMap<String, String> {
        assert!(bytes.len() >= 22);
        let eocd_pos = bytes
            .windows(4)
            .rposition(|w| w == 0x0605_4b50u32.to_le_bytes())
            .expect("EOCD signature");
        let total = u16::from_le_bytes([bytes[eocd_pos + 10], bytes[eocd_pos + 11]]) as usize;
        let cd_size = u32::from_le_bytes(bytes[eocd_pos + 12..eocd_pos + 16].try_into().unwrap()) as usize;
        let cd_off = u32::from_le_bytes(bytes[eocd_pos + 16..eocd_pos + 20].try_into().unwrap()) as usize;
        assert_eq!(cd_off + cd_size, eocd_pos);

        let mut pos = cd_off;
        let mut out = HashMap::new();
        for _ in 0..total {
            assert_eq!(&bytes[pos..pos + 4], &0x0201_4b50u32.to_le_bytes());
            let crc = u32::from_le_bytes(bytes[pos + 16..pos + 20].try_into().unwrap());
            let csize = u32::from_le_bytes(bytes[pos + 20..pos + 24].try_into().unwrap()) as usize;
            let usize_ = u32::from_le_bytes(bytes[pos + 24..pos + 28].try_into().unwrap()) as usize;
            let nlen = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
            let elen = u16::from_le_bytes([bytes[pos + 30], bytes[pos + 31]]) as usize;
            let klen = u16::from_le_bytes([bytes[pos + 32], bytes[pos + 33]]) as usize;
            let lhoff = u32::from_le_bytes(bytes[pos + 42..pos + 46].try_into().unwrap()) as usize;
            let name = std::str::from_utf8(&bytes[pos + 46..pos + 46 + nlen])
                .unwrap()
                .to_string();
            pos += 46 + nlen + elen + klen;

            assert_eq!(&bytes[lhoff..lhoff + 4], &0x0403_4b50u32.to_le_bytes());
            let l_nlen = u16::from_le_bytes([bytes[lhoff + 26], bytes[lhoff + 27]]) as usize;
            let l_elen = u16::from_le_bytes([bytes[lhoff + 28], bytes[lhoff + 29]]) as usize;
            let dstart = lhoff + 30 + l_nlen + l_elen;
            let data = &bytes[dstart..dstart + usize_];
            assert_eq!(csize, usize_);
            assert_eq!(crc32(data), crc);
            out.insert(name, std::str::from_utf8(data).unwrap().to_string());
        }
        assert_eq!(out.len(), total);
        out
    }

    fn assert_xml_well_formed(xml: &str) {
        let mut stack: Vec<String> = Vec::new();
        let bytes = xml.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'<' {
                let end = xml[i + 1..].find('>').expect("unclosed XML tag") + i + 1;
                let inner = xml[i + 1..end].trim();
                if inner.starts_with("?xml") || inner.starts_with('!') {
                    i = end + 1;
                    continue;
                }
                if let Some(rest) = inner.strip_prefix('/') {
                    let tag = rest.split_whitespace().next().unwrap();
                    let top = stack.pop().expect("unexpected closing tag");
                    assert_eq!(top, tag, "mismatched XML tag </{tag}> for <{top}>");
                } else {
                    let self_close = inner.ends_with('/');
                    let tag = inner
                        .trim_end_matches('/')
                        .split_whitespace()
                        .next()
                        .unwrap()
                        .to_string();
                    if !self_close {
                        stack.push(tag);
                    }
                }
                i = end + 1;
            } else {
                i += 1;
            }
        }
        assert!(stack.is_empty(), "unclosed XML tags: {stack:?}");
    }

    fn validate_pptx_package(bytes: &[u8]) -> HashMap<String, String> {
        let parts = parse_zip_entries(bytes);
        let required = [
            "[Content_Types].xml",
            "_rels/.rels",
            "ppt/presentation.xml",
            "ppt/_rels/presentation.xml.rels",
            "ppt/slideMasters/slideMaster1.xml",
            "ppt/slideMasters/_rels/slideMaster1.xml.rels",
            "ppt/slideLayouts/slideLayout1.xml",
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
            "ppt/theme/theme1.xml",
            "ppt/slides/slide1.xml",
            "ppt/slides/_rels/slide1.xml.rels",
        ];
        for req in required {
            assert!(parts.contains_key(req), "missing required OOXML part: {req}");
        }
        for (name, xml) in &parts {
            assert_xml_well_formed(xml);
            assert!(
                !name.ends_with("slide1.xml") || !xml.contains("<a:tbl"),
                "slide1.xml must not use <a:tbl>"
            );
        }
        let slide = &parts["ppt/slides/slide1.xml"];
        assert!(!slide.contains("schemeClr"), "slide1.xml must use explicit srgbClr");

        // Verify unique non-zero cNvPr IDs starting at 1 (root) and >= 2 for all shapes/groups/connectors
        let mut ids = HashSet::new();
        let mut cursor = slide.as_str();
        while let Some(idx) = cursor.find("<p:cNvPr id=\"") {
            let after = &cursor[idx + 13..];
            let q = after.find('"').unwrap();
            let id: u32 = after[..q].parse().expect("numeric shape id");
            assert!(id >= 1);
            assert!(ids.insert(id), "duplicate shape id {id}");
            cursor = &after[q..];
        }
        assert!(ids.contains(&1) && ids.len() > 4);

        // Verify non-negative EMU attributes within max slide bounds
        for attr in [" x=\"", " y=\"", " cx=\"", " cy=\""] {
            let mut s = slide.as_str();
            while let Some(idx) = s.find(attr) {
                let after = &s[idx + attr.len()..];
                let q = after.find('"').unwrap();
                let val: i64 = after[..q].parse().expect("EMU integer");
                assert!((0..=45_720_000).contains(&val), "EMU out of range: {attr}{val}");
                s = &after[q..];
            }
        }
        parts
    }

    #[test]
    fn white_card_pro_exports_with_rect_props_and_gear_below() {
        let mut evs = vec![
            BoardEvent::BoardTitleSet {
                title: "PRO Export".into(),
            },
            BoardEvent::ServiceAdded {
                name: "Payments".into(),
                lane: Some("payments".into()),
            },
            BoardEvent::WorkflowAdded {
                goal: "Pay".into(),
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("pro".into()),
                at: Some(1),
                auto_placeholder: Some(true),
            },
        ];
        let base = EventLog::from_events(evs.clone()).current_state().clone();
        let pair = base.pro_pairs().into_iter().next().expect("pro pair");
        let bare_svg = export_svg(&base);
        assert!(bare_svg.contains("fill-rule=\"evenodd\""));
        assert!(!bare_svg.contains("scale(0.45)"));

        evs.push(BoardEvent::CardPropsSet {
            card_id: pair.left_pro_id,
            props: vec![Prop {
                name: "status".into(),
                value: "Paid".into(),
            }],
        });
        let rich = EventLog::from_events(evs).current_state().clone();
        let rich_svg = export_svg(&rich);
        assert!(rich_svg.contains("fill=\"#ffffff\""));
        assert!(rich_svg.contains("status: Paid"));
        assert!(!rich_svg.contains("scale(0.45)"));
        assert!(rich_svg.contains("fill-rule=\"evenodd\""));
        assert!(rich_svg.contains("line x1=\"24\" y1=\"2\" x2=\"24\" y2=\"46\""));
    }

    #[test]
    fn export_pptx_multi_slice_and_no_gwt_boards_are_valid_ooxml() {
        // 1. Multi-slice board with SCR wireframes, COM, EVT, RMO collections, joins, PRO, MAP, GWT
        let mut evs = vec![
            BoardEvent::BoardTitleSet {
                title: "Orders & Payments <Test>".into(),
            },
            BoardEvent::UserAdded {
                name: "Buyer".into(),
                lane: Some("buyer".into()),
            },
            BoardEvent::ServiceAdded {
                name: "Orders".into(),
                lane: Some("orders".into()),
            },
            BoardEvent::ServiceAdded {
                name: "Payments".into(),
                lane: Some("payments".into()),
            },
            BoardEvent::WorkflowAdded {
                goal: "Place & Pay".into(),
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("com".into()),
                at: Some(1),
                auto_placeholder: Some(true),
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("rmo".into()),
                at: Some(2),
                auto_placeholder: Some(true),
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("pro".into()),
                at: Some(3),
                auto_placeholder: Some(true),
            },
        ];
        let st0 = EventLog::from_events(evs.clone()).current_state().clone();
        let scr_id = st0.cards.iter().find(|c| c.slc == 1 && c.kind == "scr").unwrap().id.clone();
        let evt_id = st0.cards.iter().find(|c| c.slc == 1 && c.kind == "evt").unwrap().id.clone();
        let rmo_id = st0.cards.iter().find(|c| c.slc == 2 && c.kind == "rmo").unwrap().id.clone();
        let pro_pair = st0.pro_pairs().into_iter().next().unwrap();

        evs.push(BoardEvent::ScreenWireSet {
            card_id: scr_id,
            wire: Some(WireNode::Col {
                children: vec![
                    WireNode::Heading { text: "Checkout".into() },
                    WireNode::Text {
                        caption: "Order ID".into(),
                        value: "ORD-1".into(),
                        data_prop: "orderId".into(),
                        data_class: "com-data".into(),
                        readonly: None,
                    },
                    WireNode::Dropdown {
                        caption: "Tier".into(),
                        options: vec!["Pro".into()],
                        selected: "Pro".into(),
                        data_prop: "tier".into(),
                        data_class: "rmo-data".into(),
                    },
                    WireNode::Table {
                        headers: vec![TableCell::Text("Item".into()), TableCell::Text("Qty".into())],
                        rows: vec![vec![TableCell::Text("Ticket".into()), TableCell::Text("1".into())]],
                    },
                    WireNode::Button {
                        text: "Submit".into(),
                        data_prop: String::new(),
                        data_class: "com-data".into(),
                    },
                ],
            }),
        });
        evs.push(BoardEvent::CardCollectionsSet {
            card_id: rmo_id.clone(),
            collections: vec![Collection {
                caption: "Open Orders".into(),
                show_caption: Some(true),
                headers: vec!["orderId".into(), "status".into()],
                rows: vec![
                    vec![CollectionCell::Text("ORD-1".into()), CollectionCell::Text("Pending".into())],
                    vec![CollectionCell::Text("ORD-2".into()), CollectionCell::Text("Paid".into())],
                ],
            }],
        });
        evs.push(BoardEvent::CardPropsSet {
            card_id: pro_pair.left_pro_id,
            props: vec![Prop { name: "confirmationNumber".into(), value: "CONF-7".into() }],
        });
        evs.push(BoardEvent::JoinAdded {
            from_id: evt_id,
            to_id: rmo_id,
        });
        evs.push(BoardEvent::MapAdded {
            slc: 2,
            text: "orderId -> id".into(),
        });
        evs.push(BoardEvent::GwtTimelineAdded {
            slc: Some(1),
            id: Some("gwt-1".into()),
            is_emd: false,
            rmo_id: None,
            cards: vec![GwtCard {
                kind: "evt".into(),
                title: "Order Placed".into(),
                props: vec![Prop { name: "orderId".into(), value: "ORD-1".into() }],
                collections: vec![],
            }],
        });

        let full_state = EventLog::from_events(evs.clone()).current_state().clone();
        let pptx_bytes = export_pptx(&build_export_model(&full_state));
        let parts = validate_pptx_package(&pptx_bytes);
        let slide = &parts["ppt/slides/slide1.xml"];
        assert!(slide.contains("<p:grpSp>"));
        assert!(slide.contains("<p:cxnSp>"));
        assert!(slide.contains("<a:custGeom>"));
        assert!(slide.contains("<a:tailEnd type=\"triangle\""));
        assert!(slide.contains("DCEEFF")); // .com-data
        assert!(slide.contains("DCFCE7")); // .rmo-data
        assert!(slide.contains("PRO Gear"));
        assert!(slide.contains("confirmationNumber: CONF-7"));
        assert!(slide.contains("GWT card 0: Order Placed"));
        // Cross-slice flows go up/right or down/left so flipV/flipH appear on orthogonal segments
        assert!(slide.contains("flipV=\"1\"") || slide.contains("flipH=\"1\""));

        // 2. Separate board with NO GWTs + wide model scale cap check
        let mut no_gwt = st0;
        no_gwt.gwts.clear();
        no_gwt.slices = 1;
        let mut small_model = build_export_model(&no_gwt);
        assert!(small_model.gwts.is_empty());
        let no_gwt_bytes = export_pptx(&small_model);
        let no_gwt_parts = validate_pptx_package(&no_gwt_bytes);
        assert!(!no_gwt_parts["ppt/slides/slide1.xml"].contains("GWT:"));

        small_model.total_w = 10_000;
        let capped_bytes = export_pptx(&small_model);
        let capped_parts = validate_pptx_package(&capped_bytes);
        assert!(capped_parts["ppt/presentation.xml"].contains("cx=\"45720000\""));
    }
}
