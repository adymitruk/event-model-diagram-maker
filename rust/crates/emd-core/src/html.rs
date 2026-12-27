use crate::events::{BoardEvent, Collection, Prop, TableCell, WireNode};
use crate::state::{BoardState, Card, CorridorPlan, UbaGapMode};
use std::fmt::Write;

const PRO_GEAR_PATH: &str = "M39.10 20.51 L44.74 20.71 L44.74 27.29 L39.10 27.49 L37.14 32.21 L40.99 36.34 L36.34 40.99 L32.21 37.14 L27.49 39.10 L27.29 44.74 L20.71 44.74 L20.51 39.10 L15.79 37.14 L11.66 40.99 L7.01 36.34 L10.86 32.21 L8.90 27.49 L3.26 27.29 L3.26 20.71 L8.90 20.51 L10.86 15.79 L7.01 11.66 L11.66 7.01 L15.79 10.86 L20.51 8.90 L20.71 3.26 L27.29 3.26 L27.49 8.90 L32.21 10.86 L36.34 7.01 L40.99 11.66 L37.14 15.79 Z M24 17 A7 7 0 1 0 24 31 A7 7 0 1 0 24 17 Z";

const PRO_GEAR_SVG: &str = concat!(
    r#"<svg class="gear" viewBox="0 0 24 24" aria-hidden="true">"#,
    r#"<path fill="currentColor" d="M19.14 12.94c.04-.31.06-.63.06-.94s-.02-.63-.06-.94l2.03-1.58a.5.5 0 0 0 .12-.64l-1.92-3.32a.5.5 0 0 0-.6-.22l-2.39.96a7.03 7.03 0 0 0-1.63-.94l-.36-2.54A.5.5 0 0 0 13.9 2h-3.8a.5.5 0 0 0-.49.42l-.36 2.54c-.59.24-1.13.55-1.63.94l-2.39-.96a.5.5 0 0 0-.6.22L2.71 8.48a.5.5 0 0 0 .12.64l2.03 1.58c-.04.31-.06.63-.06.94s.02.63.06.94l-2.03 1.58a.5.5 0 0 0-.12.64l1.92 3.32c.13.22.39.31.6.22l2.39-.96c.5.39 1.04.7 1.63.94l.36 2.54c.05.24.26.42.49.42h3.8c.23 0 .44-.18.49-.42l.36-2.54c.59-.24 1.13-.55 1.63-.94l2.39.96c.22.09.47 0 .6-.22l1.92-3.32a.5.5 0 0 0-.12-.64l-2.03-1.58zM12 15.5A3.5 3.5 0 1 1 12 8.5a3.5 3.5 0 0 1 0 7z"/>"#,
    "</svg>"
);

fn write_pro_half_svg(out: &mut String, right: bool) {
    if right {
        out.push_str(r#"<svg class="gear gear-half gear-half-right" viewBox="24 0 24 48" aria-hidden="true"><path fill="currentColor" fill-rule="evenodd" d=""#);
    } else {
        out.push_str(r#"<svg class="gear gear-half gear-half-left" viewBox="0 0 24 48" aria-hidden="true"><path fill="currentColor" fill-rule="evenodd" d=""#);
    }
    out.push_str(PRO_GEAR_PATH);
    out.push_str(r#""/></svg>"#);
}

const GAP_SHAFT: &str = r#"<div class="gap"><div class="arr v"><div class="shaft"></div></div></div>"#;
const GAP_UP: &str = r#"<div class="gap"><div class="arr v"><div class="tile arrow-up"></div><div class="shaft"></div></div></div>"#;
const GAP_DOWN: &str = r#"<div class="gap"><div class="arr v"><div class="shaft"></div><div class="tile arrow-down"></div></div></div>"#;

fn push_esc(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
}

fn write_props_html(out: &mut String, props: &[Prop]) {
    if props.is_empty() {
        return;
    }
    out.push_str(r#"<dl class="props">"#);
    for p in props {
        out.push_str("<div><dt>");
        push_esc(out, &p.name);
        out.push_str("</dt><dd>");
        push_esc(out, &p.value);
        out.push_str("</dd></div>");
    }
    out.push_str("</dl>");
}

fn write_collections_html(out: &mut String, collections: &[Collection]) {
    if collections.is_empty() {
        return;
    }
    let multi = collections.len() > 1;
    out.push_str(r#"<div class="props">"#);
    for col in collections {
        out.push_str(r#"<table class="collection">"#);
        if !col.caption.is_empty() && (multi || col.show_caption != Some(false)) {
            out.push_str("<caption>");
            push_esc(out, &col.caption);
            out.push_str("</caption>");
        }
        out.push_str("<thead><tr>");
        for h in &col.headers {
            out.push_str("<th>");
            push_esc(out, h);
            out.push_str("</th>");
        }
        out.push_str("</tr></thead><tbody>");
        for row in &col.rows {
            out.push_str("<tr>");
            for (i, cell) in row.iter().enumerate() {
                let fallback = col.headers.get(i).map(String::as_str);
                let prop = cell.prop_name(fallback);
                out.push_str("<td");
                if !prop.is_empty() {
                    out.push_str(r#" data-prop=""#);
                    push_esc(out, prop);
                    out.push('"');
                }
                out.push('>');
                push_esc(out, cell.value_str());
                out.push_str("</td>");
            }
            out.push_str("</tr>");
        }
        out.push_str("</tbody></table>");
    }
    out.push_str("</div>");
}

fn write_attrs(out: &mut String, data_class: &str, data_prop: &str) {
    if !data_class.is_empty() {
        out.push_str(r#" class=""#);
        push_esc(out, data_class);
        out.push('"');
    }
    if !data_prop.is_empty() {
        out.push_str(r#" data-prop=""#);
        push_esc(out, data_prop);
        out.push('"');
    }
}

fn write_table_cell_inner(out: &mut String, cell: &TableCell) {
    match cell {
        TableCell::Text(s) => push_esc(out, s),
        TableCell::Node(n) => write_wire_node(out, n),
        TableCell::CellWrapper { content, .. } => write_table_cell_inner(out, content),
        TableCell::RichText { text, value, .. } => {
            push_esc(out, text.as_deref().or(value.as_deref()).unwrap_or(""));
        }
    }
}

fn write_wire_node(out: &mut String, node: &WireNode) {
    match node {
        WireNode::Col { children } => {
            out.push_str(r#"<div class="col">"#);
            for ch in children {
                write_wire_node(out, ch);
            }
            out.push_str("</div>");
        }
        WireNode::Row { align, children } => {
            out.push_str(r#"<div class="row"#);
            if align == "end" {
                out.push_str(" end");
            }
            out.push_str(r#"">"#);
            for ch in children {
                write_wire_node(out, ch);
            }
            out.push_str("</div>");
        }
        WireNode::Area { legend, children } => {
            out.push_str(r#"<fieldset class="area"><legend>"#);
            push_esc(out, legend);
            out.push_str("</legend>");
            for ch in children {
                write_wire_node(out, ch);
            }
            out.push_str("</fieldset>");
        }
        WireNode::Group {
            legend,
            data_prop,
            data_class,
            children,
        } => {
            out.push_str(r#"<fieldset class="group"><legend>"#);
            if !data_prop.is_empty() || !data_class.is_empty() {
                out.push_str("<span");
                write_attrs(out, data_class, data_prop);
                out.push('>');
                push_esc(out, legend);
                out.push_str("</span>");
            } else {
                push_esc(out, legend);
            }
            out.push_str("</legend>");
            for ch in children {
                write_wire_node(out, ch);
            }
            out.push_str("</fieldset>");
        }
        WireNode::Heading { text } => {
            out.push_str(r#"<p class="heading">"#);
            push_esc(out, text);
            out.push_str("</p>");
        }
        WireNode::Label {
            caption,
            text,
            data_prop,
            data_class,
        } => {
            out.push_str(r#"<p class="label">"#);
            if !caption.is_empty() {
                push_esc(out, caption);
                out.push(' ');
            }
            if !data_prop.is_empty() || !data_class.is_empty() {
                out.push_str("<span");
                write_attrs(out, data_class, data_prop);
                out.push('>');
                push_esc(out, text);
                out.push_str("</span>");
            } else {
                push_esc(out, text);
            }
            out.push_str("</p>");
        }
        WireNode::Text {
            caption,
            value,
            data_prop,
            data_class,
            readonly,
        }
        | WireNode::Date {
            caption,
            value,
            data_prop,
            data_class,
            readonly,
        } => {
            let cls = if matches!(node, WireNode::Date { .. }) {
                "date"
            } else {
                "text"
            };
            out.push_str(r#"<label class=""#);
            out.push_str(cls);
            out.push_str(r#"">"#);
            if !caption.is_empty() {
                push_esc(out, caption);
                out.push(' ');
            }
            out.push_str("<input");
            write_attrs(out, data_class, data_prop);
            out.push_str(r#" value=""#);
            push_esc(out, value);
            out.push('"');
            if *readonly != Some(false) {
                out.push_str(" readonly");
            }
            out.push_str("></label>");
        }
        WireNode::Dropdown {
            caption,
            options,
            selected,
            data_prop,
            data_class,
        } => {
            out.push_str(r#"<label class="dropdown">"#);
            if !caption.is_empty() {
                push_esc(out, caption);
                out.push(' ');
            }
            out.push_str("<select");
            write_attrs(out, data_class, data_prop);
            out.push_str(" disabled>");
            if options.is_empty() {
                let sel = if selected.is_empty() { " selected" } else { " selected" };
                let _ = write!(out, "<option{sel}>");
                push_esc(out, selected);
                out.push_str("</option>");
            } else {
                for opt in options {
                    out.push_str("<option");
                    if opt == selected {
                        out.push_str(" selected");
                    }
                    out.push('>');
                    push_esc(out, opt);
                    out.push_str("</option>");
                }
            }
            out.push_str("</select></label>");
        }
        WireNode::Radio {
            label,
            name,
            value,
            checked,
            data_prop,
            data_class,
        } => {
            out.push_str(r#"<label class="radio">"#);
            if let Some(lbl) = label {
                write_table_cell_inner(out, lbl);
                out.push(' ');
            }
            out.push_str(r#"<input type="radio""#);
            write_attrs(out, data_class, data_prop);
            if !name.is_empty() {
                out.push_str(r#" name=""#);
                push_esc(out, name);
                out.push('"');
            }
            if let Some(val) = value {
                out.push_str(r#" value=""#);
                push_esc(out, val);
                out.push('"');
            }
            if *checked {
                out.push_str(" checked");
            }
            out.push_str(" disabled></label>");
        }
        WireNode::Span {
            text,
            data_prop,
            data_class,
        } => {
            out.push_str("<span");
            write_attrs(out, data_class, data_prop);
            out.push('>');
            push_esc(out, text);
            out.push_str("</span>");
        }
        WireNode::Button {
            text,
            data_prop,
            data_class,
        } => {
            out.push_str(r#"<button type="button""#);
            write_attrs(out, data_class, data_prop);
            out.push('>');
            push_esc(out, if text.is_empty() { "Action" } else { text });
            out.push_str("</button>");
        }
        WireNode::GameScene { title, elements } => {
            out.push_str(r#"<div class="game-scene" data-game-scene="1""#);
            if !title.trim().is_empty() {
                out.push_str(r#" data-title=""#);
                push_esc(out, title);
                out.push('"');
            }
            out.push_str(r#" style="position:relative;width:100%;min-height:140px;background:#111827;border:1px solid #334155;border-radius:4px;overflow:hidden;">"#);
            for el in elements {
                let cls = match el.kind.as_str() {
                    "floor" | "ceiling" | "wall" => "#475569",
                    "stairs" => "#64748b",
                    "hitbox" => "#ef4444",
                    "map" => "#0f172a",
                    "character" => "#38bdf8",
                    _ => "#f59e0b",
                };
                out.push_str(r#"<div data-kind=""#);
                push_esc(out, &el.kind);
                out.push('"');
                write_attrs(out, &el.data_class, &el.data_prop);
                out.push_str(&format!(
                    r#" style="position:absolute;left:{:.1}%;top:{:.1}%;width:{:.1}%;height:{:.1}%;border:1px solid {cls};background:{cls}44;color:#f8fafc;font-size:9px;display:flex;align-items:center;justify-content:center;">"#,
                    (el.x.clamp(0, 1000) as f32) / 10.0,
                    (el.y.clamp(0, 1000) as f32) / 10.0,
                    (el.w.clamp(10, 1000) as f32) / 10.0,
                    (el.h.clamp(10, 1000) as f32) / 10.0,
                ));
                push_esc(out, &el.label);
                out.push_str("</div>");
            }
            out.push_str("</div>");
        }
        WireNode::Table { headers, rows } => {
            out.push_str("<table><thead><tr>");
            for h in headers {
                out.push_str("<th>");
                write_table_cell_inner(out, h);
                out.push_str("</th>");
            }
            out.push_str("</tr></thead><tbody>");
            for row in rows {
                out.push_str("<tr>");
                for cell in row {
                    match cell {
                        TableCell::CellWrapper {
                            data_class,
                            data_prop,
                            content,
                            ..
                        } => {
                            out.push_str("<td");
                            write_attrs(out, data_class, data_prop);
                            out.push('>');
                            write_table_cell_inner(out, content);
                            out.push_str("</td>");
                        }
                        TableCell::Node(n) => {
                            out.push_str("<td>");
                            write_wire_node(out, n);
                            out.push_str("</td>");
                        }
                        TableCell::RichText {
                            text,
                            value,
                            data_class,
                            data_prop,
                        } => {
                            out.push_str("<td");
                            write_attrs(out, data_class, data_prop);
                            out.push('>');
                            push_esc(
                                out,
                                text.as_deref().or(value.as_deref()).unwrap_or(""),
                            );
                            out.push_str("</td>");
                        }
                        TableCell::Text(s) => {
                            out.push_str("<td>");
                            push_esc(out, s);
                            out.push_str("</td>");
                        }
                    }
                }
                out.push_str("</tr>");
            }
            out.push_str("</tbody></table>");
        }
    }
}

fn write_card_article(out: &mut String, card: &Card) {
    if card.kind == "pro" {
        out.push_str(r#"<article class="pro" id=""#);
        push_esc(out, &card.id);
        out.push_str(r#""><h2>"#);
        push_esc(out, &card.title);
        out.push_str("</h2>");
        out.push_str(PRO_GEAR_SVG);
        out.push_str("</article>");
        return;
    }
    if card.kind == "scr" {
        out.push_str(r#"<article class="scr" id=""#);
        push_esc(out, &card.id);
        out.push_str(r#""><h2>"#);
        push_esc(out, &card.title);
        out.push_str(r#"</h2><div class="wire">"#);
        if let Some(w) = &card.wire {
            write_wire_node(out, w);
        } else {
            out.push_str(r#"<div class="col"><p class="heading">"#);
            push_esc(out, &card.title);
            out.push_str("</p></div>");
        }
        out.push_str("</div></article>");
        return;
    }
    out.push_str(r#"<article class=""#);
    push_esc(out, &card.kind);
    out.push('"');
    if !card.emd_gwt_id.is_empty() {
        out.push_str(r#" data-emd-gwt=""#);
        push_esc(out, &card.emd_gwt_id);
        out.push('"');
    }
    out.push_str(r#" id=""#);
    push_esc(out, &card.id);
    out.push_str(r#""><h2>"#);
    push_esc(out, &card.title);
    out.push_str("</h2>");
    write_props_html(out, &card.props);
    write_collections_html(out, &card.collections);
    out.push_str("</article>");
}

fn strip_map_prefix(text: &str) -> &str {
    let t = text.trim_start();
    if t.len() >= 4 && t[..3].eq_ignore_ascii_case("MAP") && t.as_bytes()[3].is_ascii_whitespace() {
        t[4..].trim_start()
    } else {
        text
    }
}

pub fn render_state_to_board_html(state: &BoardState) -> String {
    if let Some(snap) = &state.snapshot_html {
        return snap.clone();
    }

    let slices = state.slices;
    if slices == 0 {
        return concat!(
            "<main class=\"emd\" style=\"--slices: 0\" data-joins=\"\">\n",
            "  <div class=\"sheet\">\n",
            "  <div class=\"board\">\n",
            "    <div class=\"cell lane emd-corner\"></div>\n",
            "  </div>\n",
            "  </div>\n",
            "</main>"
        )
        .to_string();
    }

    let corridors = CorridorPlan::compute(state);
    let pro_pairs = state.pro_pairs();
    let svc_violations = state.rmo_svc_violations();
    let mut out = String::with_capacity(slices * 2048);

    out.push_str(r#"<main class="emd" style="--slices: "#);
    let _ = write!(out, "{slices}");
    out.push_str(r#"" data-joins=""#);
    for (i, j) in state.joins.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_esc(&mut out, &j.from_id);
        out.push(':');
        push_esc(&mut out, &j.to_id);
    }
    out.push_str("\">\n<div class=\"sheet\">\n<div class=\"board\">\n<div class=\"cell lane emd-corner\"></div>\n");

    // WFL row
    if !state.wfls.is_empty() {
        let mut ordered = state.wfls.clone();
        ordered.sort_by_key(|w| w.start);
        let mut cursor = 1usize;
        for w in &ordered {
            let span = w.end.saturating_sub(w.start).saturating_add(1).max(1);
            while cursor < w.start {
                let _ = writeln!(out, r#"<div class="cell wfl" data-slc="{cursor}"></div>"#);
                cursor += 1;
            }
            out.push_str(r#"<div class="cell wfl" data-slc=""#);
            let _ = write!(out, "{}", w.start);
            out.push_str(r#"" data-span=""#);
            let _ = write!(out, "{span}");
            out.push('"');
            if span > 1 {
                let _ = write!(out, r#" style="grid-column: span {span}""#);
            }
            out.push_str("><span>");
            push_esc(&mut out, &w.goal);
            out.push_str("</span></div>\n");
            cursor = w.start + span;
        }
        while cursor <= slices {
            let _ = writeln!(out, r#"<div class="cell wfl" data-slc="{cursor}"></div>"#);
            cursor += 1;
        }
    } else {
        out.push_str(r#"<div class="cell wfl" data-slc="1" data-span=""#);
        let _ = write!(out, "{slices}");
        out.push('"');
        if slices > 1 {
            let _ = write!(out, r#" style="grid-column: span {slices}""#);
        }
        out.push_str("><span>");
        push_esc(&mut out, &state.title);
        out.push_str("</span></div>\n");
    }

    // UBA rows
    for (u_idx, usr) in state.usrs.iter().enumerate() {
        out.push_str(r#"<div class="cell lane open">"#);
        push_esc(&mut out, &usr.name);
        out.push_str("</div>\n");
        for s in 1..=slices {
            out.push_str(r#"<div class="cell uba" data-slc=""#);
            let _ = write!(out, "{s}");
            out.push_str(r#"" data-lane=""#);
            push_esc(&mut out, &usr.lane);
            out.push_str(r#"">"#);
            for c in state
                .cards
                .iter()
                .filter(|c| c.slc == s && c.band == "uba" && c.lane == usr.lane)
            {
                if c.kind == "pro"
                    && let Some(pair) = pro_pairs
                        .iter()
                        .find(|p| p.left_pro_id == c.id || p.right_pro_id == c.id)
                {
                    let is_right = pair.right_pro_id == c.id;
                    let left_card = state.card(&pair.left_pro_id);
                    let right_card = state.card(&pair.right_pro_id);
                    let pro_props: &[Prop] = left_card
                        .map(|lc| lc.props.as_slice())
                        .filter(|p| !p.is_empty())
                        .or_else(|| {
                            right_card
                                .map(|rc| rc.props.as_slice())
                                .filter(|p| !p.is_empty())
                        })
                        .unwrap_or(&[]);
                    let has_card = !pro_props.is_empty();
                    out.push_str(match (is_right, has_card) {
                        (true, true) => r#"<div class="pro-dock pro-dock-right has-pro-card" data-pro-pair=""#,
                        (false, true) => r#"<div class="pro-dock pro-dock-left has-pro-card" data-pro-pair=""#,
                        (true, false) => r#"<div class="pro-dock pro-dock-right" data-pro-pair=""#,
                        (false, false) => r#"<div class="pro-dock pro-dock-left" data-pro-pair=""#,
                    });
                    push_esc(&mut out, &pair.left_pro_id);
                    out.push(':');
                    push_esc(&mut out, &pair.right_pro_id);
                    out.push_str(r#"">"#);
                    if !is_right {
                        if has_card {
                            out.push_str(r#"<article class="pro pro-card pro-half-left" id=""#);
                            push_esc(&mut out, &c.id);
                            out.push_str(r#""><h2>"#);
                            push_esc(&mut out, &c.title);
                            out.push_str("</h2>");
                            write_props_html(&mut out, pro_props);
                            out.push_str("</article>");
                            out.push_str(r#"<div class="pro-gear-row"><div class="pro-route-left"><div class="tile turn-br"></div><div class="arr h"><div class="shaft"></div><div class="tile arrow-right"></div></div></div>"#);
                            write_pro_half_svg(&mut out, false);
                            out.push_str("</div>");
                        } else {
                            out.push_str(r#"<div class="pro-route-left"><div class="tile turn-br"></div><div class="arr h"><div class="shaft"></div><div class="tile arrow-right"></div></div></div>"#);
                            out.push_str(r#"<article class="pro pro-half-left" id=""#);
                            push_esc(&mut out, &c.id);
                            out.push_str(r#""><h2>"#);
                            push_esc(&mut out, &c.title);
                            out.push_str("</h2>");
                            write_pro_half_svg(&mut out, false);
                            out.push_str("</article>");
                        }
                    } else {
                        if has_card {
                            out.push_str(r#"<article class="pro pro-card-ghost pro-half-right" id=""#);
                            push_esc(&mut out, &c.id);
                            out.push_str(r#""><h2>"#);
                            push_esc(&mut out, &c.title);
                            out.push_str("</h2></article>");
                            out.push_str(r#"<div class="pro-gear-row">"#);
                            write_pro_half_svg(&mut out, true);
                            out.push_str(r#"<div class="pro-route-right"><div class="arr h"><div class="shaft"></div></div><div class="tile turn-bl"></div></div></div>"#);
                        } else {
                            out.push_str(r#"<article class="pro pro-half-right" id=""#);
                            push_esc(&mut out, &c.id);
                            out.push_str(r#""><h2>"#);
                            push_esc(&mut out, &c.title);
                            out.push_str("</h2>");
                            write_pro_half_svg(&mut out, true);
                            out.push_str("</article>");
                            out.push_str(r#"<div class="pro-route-right"><div class="arr h"><div class="shaft"></div></div><div class="tile turn-bl"></div></div>"#);
                        }
                    }
                    out.push_str("</div>");
                } else {
                    write_card_article(&mut out, c);
                }
            }
            match corridors.uba_gap_mode(state, s, u_idx) {
                UbaGapMode::ArrowUpShaft => out.push_str(GAP_UP),
                UbaGapMode::Shaft => out.push_str(GAP_SHAFT),
                UbaGapMode::None => {}
            }
            out.push_str("</div>\n");
        }
    }

    // Upper connector band
    out.push_str("<div class=\"cell lane open\"></div>\n");
    for s in 1..=slices {
        let _ = writeln!(
            out,
            r#"<div class="cell connector connector-upper" data-slc="{s}"></div>"#
        );
    }

    // MBA row
    out.push_str("<div class=\"cell lane open\"></div>\n");
    for s in 1..=slices {
        let mba_cards: Vec<&Card> = state
            .cards
            .iter()
            .filter(|c| c.slc == s && c.band == "mba")
            .collect();
        let _ = write!(out, r#"<div class="cell mba" data-slc="{s}">"#);
        if !mba_cards.is_empty() {
            let mut maps_html = String::new();
            for m in state.maps.iter().filter(|m| m.slc == s) {
                maps_html.push_str(r#"<p class="map">"#);
                push_esc(&mut maps_html, strip_map_prefix(&m.text));
                maps_html.push_str("</p>");
            }
            let has_uba = state.cards.iter().any(|c| c.slc == s && c.band == "uba");
            let has_lba = state.cards.iter().any(|c| c.slc == s && c.band == "lba");
            for (idx, c) in mba_cards.iter().enumerate() {
                if c.kind == "com" {
                    out.push_str(if has_uba {
                        GAP_DOWN
                    } else {
                        r#"<div class="gap"></div>"#
                    });
                    write_card_article(&mut out, c);
                    if idx == mba_cards.len() - 1 {
                        out.push_str(&maps_html);
                    }
                    out.push_str(if has_lba {
                        GAP_SHAFT
                    } else {
                        r#"<div class="gap"></div>"#
                    });
                } else {
                    out.push_str(if has_uba {
                        GAP_SHAFT
                    } else {
                        r#"<div class="gap"></div>"#
                    });
                    write_card_article(&mut out, c);
                    if c.kind == "rmo"
                        && let Some(svcs) = svc_violations.get(&c.id)
                    {
                        out.push_str(r#"<p class="emd-svc-warn" title="RMOs may only project EVTs from one SVC; use a PRO to cross services: "#);
                        push_esc(&mut out, &svcs.join(", "));
                        out.push_str(r#"">⚠ Multi-SVC ("#);
                        push_esc(&mut out, &svcs.join(" / "));
                        out.push_str(")</p>");
                    }
                    if idx == mba_cards.len() - 1 {
                        out.push_str(&maps_html);
                    }
                    out.push_str(r#"<div class="gap"></div>"#);
                }
            }
        }
        out.push_str("</div>\n");
    }

    // Lower connector band
    out.push_str("<div class=\"cell lane open\"></div>\n");
    for s in 1..=slices {
        let _ = writeln!(out, r#"<div class="cell connector" data-slc="{s}"></div>"#);
    }

    // LBA rows
    for (svc_idx, svc) in state.svcs.iter().enumerate() {
        let is_head = svc_idx == 0;
        let is_foot = svc_idx == state.svcs.len() - 1;
        if is_head {
            out.push_str(
                r#"<div class="cell lane open lba-head"><div class="lba-head-gap" aria-hidden="true"></div><div class="lba-head-label">"#,
            );
            push_esc(&mut out, &svc.name);
            out.push_str("</div></div>\n");
        } else {
            let foot_cls = if is_foot { " foot" } else { "" };
            out.push_str(r#"<div class="cell lane open"#);
            out.push_str(foot_cls);
            out.push_str(r#"">"#);
            push_esc(&mut out, &svc.name);
            out.push_str("</div>\n");
        }
        let foot_cls = if is_foot { " foot" } else { "" };
        for s in 1..=slices {
            out.push_str(r#"<div class="cell lba"#);
            out.push_str(foot_cls);
            out.push_str(r#"" data-slc=""#);
            let _ = write!(out, "{s}");
            out.push_str(r#"" data-lane=""#);
            push_esc(&mut out, &svc.lane);
            out.push_str(r#"">"#);
            let cell_cards: Vec<&Card> = state
                .cards
                .iter()
                .filter(|c| c.slc == s && c.band == "lba" && c.lane == svc.lane)
                .collect();
            if cell_cards.is_empty() {
                if corridors.lba_needs_passthrough(state, s, svc_idx) {
                    out.push_str(GAP_SHAFT);
                }
            } else {
                let has_com = state
                    .cards
                    .iter()
                    .any(|c| c.slc == s && c.band == "mba" && c.kind == "com");
                for c in cell_cards {
                    out.push_str(if has_com {
                        GAP_DOWN
                    } else {
                        r#"<div class="gap"></div>"#
                    });
                    write_card_article(&mut out, c);
                }
            }
            out.push_str("</div>\n");
        }
    }

    // GWT row
    out.push_str("<div class=\"cell lane open\">GWT</div>\n");
    for s in 1..=slices {
        let _ = write!(out, r#"<div class="cell gwt" data-slc="{s}">"#);
        for g in state.gwts.iter().filter(|g| g.slc == s) {
            if g.is_emd {
                out.push_str(r#"<div class="emd-gwt-label">EMD GWT</div>"#);
            }
            let cls = if g.is_emd {
                "timeline emd-gwt"
            } else {
                "timeline"
            };
            out.push_str(r#"<div class=""#);
            out.push_str(cls);
            out.push('"');
            if !g.id.is_empty() {
                out.push_str(r#" id=""#);
                push_esc(&mut out, &g.id);
                out.push('"');
            }
            out.push('>');
            for (ci, c) in g.cards.iter().enumerate() {
                if ci > 0 {
                    out.push_str(r#"<div class="arr v"><div class="shaft"></div><div class="tile arrow-down"></div></div>"#);
                }
                out.push_str(r#"<article class=""#);
                push_esc(&mut out, &c.kind);
                out.push_str(r#""><h2>"#);
                push_esc(&mut out, &c.title);
                out.push_str("</h2>");
                write_props_html(&mut out, &c.props);
                write_collections_html(&mut out, &c.collections);
                out.push_str("</article>");
            }
            out.push_str("</div>");
        }
        out.push_str("</div>\n");
    }

    out.push_str("</div>\n</div>\n</main>");
    out
}

pub fn render_standalone_html(
    state: &BoardState,
    events: Option<&[BoardEvent]>,
    diagram_base: &str,
) -> String {
    let prefix = if diagram_base.ends_with('/') {
        diagram_base.to_string()
    } else {
        format!("{diagram_base}/")
    };
    let mut esc_title = String::new();
    push_esc(
        &mut esc_title,
        if state.title.is_empty() {
            "EMD"
        } else {
            &state.title
        },
    );

    if let Some(evs) = events
        && !evs.is_empty()
        && !evs
            .iter()
            .any(|e| matches!(e, BoardEvent::BoardSnapshotRecorded { .. }))
    {
        let empty = render_state_to_board_html(&BoardState::default());
        let json = serde_json::to_string(evs)
            .unwrap_or_else(|_| "[]".to_string())
            .replace("</script>", r"<\/script>");
        return format!(
            "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1, viewport-fit=cover\">\n  <title>{esc_title}</title>\n  <link rel=\"stylesheet\" href=\"{prefix}diagram.css\">\n</head>\n<body>\n{empty}\n<script type=\"application/json\" id=\"emd-events\">{json}</script>\n<script src=\"{prefix}builder.js\"></script>\n<script src=\"{prefix}connectors.js\"></script>\n<script src=\"{prefix}settings.js\"></script>\n<script src=\"{prefix}modules.js\"></script>\n</body>\n</html>\n"
        );
    }

    let board = render_state_to_board_html(state);
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1, viewport-fit=cover\">\n  <title>{esc_title}</title>\n  <link rel=\"stylesheet\" href=\"{prefix}diagram.css\">\n</head>\n<body>\n{board}\n<script src=\"{prefix}builder.js\"></script>\n<script src=\"{prefix}connectors.js\"></script>\n<script src=\"{prefix}settings.js\"></script>\n<script src=\"{prefix}modules.js\"></script>\n</body>\n</html>\n"
    )
}
