use crate::theme::{com_data_fill, rmo_data_fill, scr_bg, wire_ink};
use emd_core::{TableCell, WireNode};
use gpui_kit::{AnyElement, Hsla, IntoElement, ParentElement, Styled, div, px, rgb};

fn data_fill(data_class: &str) -> Option<Hsla> {
    if data_class.contains("com-data") {
        Some(com_data_fill())
    } else if data_class.contains("rmo-data") {
        Some(rmo_data_fill())
    } else {
        None
    }
}

fn table_cell_text(cell: &TableCell) -> String {
    match cell {
        TableCell::Text(s) => s.clone(),
        TableCell::RichText { text, value, .. } => {
            text.as_deref().or(value.as_deref()).unwrap_or("").to_string()
        }
        TableCell::CellWrapper { content, .. } => table_cell_text(content),
        TableCell::Node(n) => match n.as_ref() {
            WireNode::Span { text, .. } => text.clone(),
            WireNode::Button { text, .. } => format!("[{text}]"),
            WireNode::Heading { text } => text.clone(),
            WireNode::Label { text, .. } => text.clone(),
            WireNode::Radio { checked, label, .. } => {
                let mark = if *checked { "◉" } else { "○" };
                match label.as_deref() {
                    Some(lbl) => format!("{mark} {}", table_cell_text(lbl)),
                    None => mark.to_string(),
                }
            }
            _ => String::new(),
        },
    }
}

fn table_cell_data_class(cell: &TableCell) -> &str {
    match cell {
        TableCell::CellWrapper { data_class, .. } => data_class,
        TableCell::RichText { data_class, .. } => data_class,
        TableCell::Node(n) => match n.as_ref() {
            WireNode::Span { data_class, .. }
            | WireNode::Button { data_class, .. }
            | WireNode::Radio { data_class, .. } => data_class,
            _ => "",
        },
        TableCell::Text(_) => "",
    }
}

/// Renders a Balsamiq-style screen wireframe tree using bundled Patrick Hand type.
pub fn render_wireframe(node: &WireNode, scale: f32) -> AnyElement {
    let ink = wire_ink();
    let base_font = (13.0 * scale).clamp(9.0, 22.0);
    let sm_font = (11.5 * scale).clamp(8.0, 19.0);

    match node {
        WireNode::Col { children } => div()
            .flex()
            .flex_col()
            .gap(px(4.0 * scale))
            .font_family("Patrick Hand")
            .text_color(ink)
            .text_size(px(base_font))
            .children(children.iter().map(|ch| render_wireframe(ch, scale)))
            .into_any_element(),

        WireNode::Row { align, children } => {
            let mut row = div().flex().flex_row().flex_wrap().items_center().gap(px(5.0 * scale));
            if align == "end" {
                row = row.justify_end();
            }
            row.children(children.iter().map(|ch| render_wireframe(ch, scale)))
                .into_any_element()
        }

        WireNode::Area { legend, children } | WireNode::Group { legend, children, .. } => {
            let is_area = matches!(node, WireNode::Area { .. });
            div()
                .flex()
                .flex_col()
                .gap(px(4.0 * scale))
                .p(px(5.0 * scale))
                .border_1()
                .border_color(if is_area { rgb(0x7c8798).into() } else { wire_ink() })
                .rounded(px(4.0 * scale))
                .bg(scr_bg())
                .child(
                    div()
                        .text_size(px(sm_font))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(ink)
                        .child(legend.clone()),
                )
                .children(children.iter().map(|ch| render_wireframe(ch, scale)))
                .into_any_element()
        }

        WireNode::Heading { text } => div()
            .text_size(px((15.0 * scale).clamp(10.0, 24.0)))
            .font_weight(gpui_kit::FontWeight::BOLD)
            .text_color(ink)
            .child(text.clone())
            .into_any_element(),

        WireNode::Label {
            caption,
            text,
            data_class,
            ..
        } => {
            let mut row = div().flex().flex_row().gap(px(4.0)).items_center();
            if !caption.is_empty() {
                row = row.child(div().text_size(px(sm_font)).text_color(ink).child(caption.clone()));
            }
            let mut val = div().px(px(3.0)).rounded(px(3.0)).text_size(px(sm_font)).child(text.clone());
            if let Some(bg) = data_fill(data_class) {
                val = val.bg(bg);
            }
            row.child(val).into_any_element()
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
            let mut wrap = div().flex().flex_col().gap(px(2.0));
            if !caption.is_empty() {
                wrap = wrap.child(div().text_size(px(sm_font)).child(caption.clone()));
            }
            let mut box_el = div()
                .px(px(6.0 * scale))
                .py(px(2.5 * scale))
                .border_1()
                .border_color(ink)
                .rounded(px(3.0 * scale))
                .min_h(px(20.0 * scale))
                .text_size(px(sm_font))
                .bg(data_fill(data_class).unwrap_or_else(scr_bg))
                .child(value.clone());
            if value.is_empty() {
                box_el = box_el.text_color(rgb(0x9ca3af)).child(" ");
            }
            wrap.child(box_el).into_any_element()
        }

        WireNode::Dropdown {
            caption,
            selected,
            data_class,
            ..
        } => {
            let mut wrap = div().flex().flex_col().gap(px(2.0));
            if !caption.is_empty() {
                wrap = wrap.child(div().text_size(px(sm_font)).child(caption.clone()));
            }
            wrap.child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .px(px(6.0 * scale))
                    .py(px(2.5 * scale))
                    .border_1()
                    .border_color(ink)
                    .rounded(px(3.0 * scale))
                    .bg(data_fill(data_class).unwrap_or_else(scr_bg))
                    .text_size(px(sm_font))
                    .child(selected.clone())
                    .child("▾"),
            )
            .into_any_element()
        }

        WireNode::Radio {
            label,
            checked,
            data_class,
            ..
        } => {
            let mark = if *checked { "◉" } else { "○" };
            let txt = label.as_deref().map(table_cell_text).unwrap_or_default();
            let mut pill = div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .px(px(4.0))
                .py(px(1.5))
                .rounded(px(3.0))
                .text_size(px(sm_font));
            if let Some(bg) = data_fill(data_class) {
                pill = pill.bg(bg);
            }
            pill.child(mark).child(txt).into_any_element()
        }

        WireNode::Span {
            text, data_class, ..
        } => {
            let mut sp = div().px(px(2.0)).rounded(px(2.0)).text_size(px(sm_font)).child(text.clone());
            if let Some(bg) = data_fill(data_class) {
                sp = sp.bg(bg);
            }
            sp.into_any_element()
        }

        WireNode::Button {
            text, data_class, ..
        } => div()
            .px(px(8.0 * scale))
            .py(px(3.0 * scale))
            .border_1()
            .border_color(ink)
            .rounded(px(4.0 * scale))
            .bg(data_fill(data_class).unwrap_or_else(|| rgb(0xf9fafb).into()))
            .text_size(px(sm_font))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .child(if text.is_empty() {
                "Action".to_string()
            } else {
                text.clone()
            })
            .into_any_element(),

        WireNode::Table { headers, rows } => {
            let mut tbl = div()
                .flex()
                .flex_col()
                .border_1()
                .border_color(ink)
                .rounded(px(3.0))
                .overflow_hidden();

            if !headers.is_empty() {
                let hdr_row = div()
                    .flex()
                    .flex_row()
                    .bg(rgb(0xf3f4f6))
                    .border_b_1()
                    .border_color(ink)
                    .children(headers.iter().map(|h| {
                        div()
                            .flex_1()
                            .px(px(4.0))
                            .py(px(2.0))
                            .text_size(px(sm_font))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .child(table_cell_text(h))
                    }));
                tbl = tbl.child(hdr_row);
            }

            for r in rows {
                let r_el = div()
                    .flex()
                    .flex_row()
                    .border_b_1()
                    .border_color(rgb(0xe5e7eb))
                    .children(r.iter().map(|cell| {
                        let txt = table_cell_text(cell);
                        let mut td = div()
                            .flex_1()
                            .px(px(4.0))
                            .py(px(2.0))
                            .text_size(px(sm_font))
                            .child(txt);
                        if let Some(bg) = data_fill(table_cell_data_class(cell)) {
                            td = td.bg(bg);
                        }
                        td
                    }));
                tbl = tbl.child(r_el);
            }

            tbl.into_any_element()
        }
    }
}
