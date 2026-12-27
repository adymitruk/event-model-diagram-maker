use crate::theme::{
    com_data_fill, err_data_fill, prop_hot_bg, rmo_data_fill, scr_bg, text_muted, wire_btn_bg,
    wire_ink, wire_tbl_hdr_bg, wire_tbl_rule,
};
use emd_core::{TableCell, WireNode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Div, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Render, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};
use std::collections::HashSet;

fn data_fill(data_class: &str) -> Option<Hsla> {
    if data_class.contains("com-data") {
        Some(com_data_fill())
    } else if data_class.contains("rmo-data") {
        Some(rmo_data_fill())
    } else if data_class.contains("err-data") {
        Some(err_data_fill())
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

fn table_cell_prop_val_class<'a>(
    cell: &'a TableCell,
    fallback_hdr: Option<&'a str>,
) -> (String, String, &'a str) {
    match cell {
        TableCell::CellWrapper {
            content,
            data_class,
            data_prop,
            ..
        } => {
            let p = if !data_prop.trim().is_empty() {
                data_prop.trim().to_string()
            } else {
                fallback_hdr.unwrap_or("").trim().to_string()
            };
            (p, table_cell_text(content).trim().to_string(), data_class.as_str())
        }
        TableCell::RichText {
            text,
            value,
            data_class,
            data_prop,
        } => {
            let p = if !data_prop.trim().is_empty() {
                data_prop.trim().to_string()
            } else {
                fallback_hdr.unwrap_or("").trim().to_string()
            };
            let v = text
                .as_deref()
                .or(value.as_deref())
                .unwrap_or("")
                .trim()
                .to_string();
            (p, v, data_class.as_str())
        }
        TableCell::Node(n) => {
            let (p, v, dc) = node_explicit_prop_val_class(n);
            let prop = if !p.is_empty() {
                p
            } else {
                fallback_hdr.unwrap_or("").trim().to_string()
            };
            (prop, v, dc)
        }
        TableCell::Text(s) => (
            fallback_hdr.unwrap_or("").trim().to_string(),
            s.trim().to_string(),
            "",
        ),
    }
}

fn node_explicit_prop_val_class(node: &WireNode) -> (String, String, &str) {
    match node {
        WireNode::Label {
            text,
            data_prop,
            data_class,
            ..
        }
        | WireNode::Span {
            text,
            data_prop,
            data_class,
        }
        | WireNode::Button {
            text,
            data_prop,
            data_class,
        } => (
            data_prop.trim().to_string(),
            text.trim().to_string(),
            data_class.as_str(),
        ),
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
        } => (
            data_prop.trim().to_string(),
            value.trim().to_string(),
            data_class.as_str(),
        ),
        WireNode::Dropdown {
            selected,
            options,
            data_prop,
            data_class,
            ..
        } => {
            let v = if !selected.trim().is_empty() {
                selected.trim().to_string()
            } else {
                options
                    .first()
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default()
            };
            (data_prop.trim().to_string(), v, data_class.as_str())
        }
        WireNode::Radio {
            value,
            label,
            data_prop,
            data_class,
            ..
        } => {
            let v = value
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim().to_string())
                .or_else(|| label.as_deref().map(|l| table_cell_text(l).trim().to_string()))
                .unwrap_or_default();
            (data_prop.trim().to_string(), v, data_class.as_str())
        }
        WireNode::Group {
            data_prop,
            data_class,
            ..
        } => (data_prop.trim().to_string(), String::new(), data_class.as_str()),
        _ => (String::new(), String::new(), ""),
    }
}

fn has_explicit_data_prop(node: &WireNode) -> bool {
    match node {
        WireNode::Col { children }
        | WireNode::Row { children, .. }
        | WireNode::Area { children, .. } => children.iter().any(has_explicit_data_prop),
        WireNode::Group {
            data_prop,
            children,
            ..
        } => !data_prop.trim().is_empty() || children.iter().any(has_explicit_data_prop),
        WireNode::Label { data_prop, .. }
        | WireNode::Text { data_prop, .. }
        | WireNode::Date { data_prop, .. }
        | WireNode::Dropdown { data_prop, .. }
        | WireNode::Radio { data_prop, .. }
        | WireNode::Span { data_prop, .. }
        | WireNode::Button { data_prop, .. } => !data_prop.trim().is_empty(),
        WireNode::Table { headers, rows } => {
            headers.iter().chain(rows.iter().flatten()).any(|cell| match cell {
                TableCell::CellWrapper { data_prop, content, .. } => {
                    !data_prop.trim().is_empty()
                        || match content.as_ref() {
                            TableCell::Node(n) => has_explicit_data_prop(n),
                            _ => false,
                        }
                }
                TableCell::RichText { data_prop, .. } => !data_prop.trim().is_empty(),
                TableCell::Node(n) => has_explicit_data_prop(n),
                TableCell::Text(_) => false,
            })
        }
        WireNode::Heading { .. } | WireNode::GameScene { .. } => false,
    }
}

struct WireRenderCtx<'a, 'b, V, H, C> {
    card_idx: usize,
    interactive: bool,
    has_explicit_props: bool,
    hot_sites: Option<&'a HashSet<(usize, String, String)>>,
    err_props: Option<&'a HashSet<(String, String)>>,
    error_sites: Option<&'a HashSet<(usize, String, String)>>,
    next_id: usize,
    cx: &'a mut Context<'b, V>,
    on_hover_prop: H,
    on_click_prop: C,
}

impl<'a, 'b, V: Render + 'static, H, C> WireRenderCtx<'a, 'b, V, H, C>
where
    H: Fn(&mut V, bool, usize, String, String, &mut Window, &mut Context<V>) + Copy + 'static,
    C: Fn(&mut V, usize, String, String, &mut Window, &mut Context<V>) + Copy + 'static,
{
    fn next_el_id(&mut self) -> (&'static str, usize) {
        let id = self.next_id;
        self.next_id += 1;
        ("wire-prop", self.card_idx * 10_000 + id)
    }

    fn resolve_fill(&self, data_class: &str, prop: &str, val: &str) -> Option<Hsla> {
        if let Some(bg) = data_fill(data_class) {
            return Some(bg);
        }
        let p = prop.trim();
        let v = val.trim();
        if !p.is_empty()
            && !v.is_empty()
            && self
                .err_props
                .is_some_and(|set| set.contains(&(p.to_string(), v.to_string())))
        {
            return Some(err_data_fill());
        }
        None
    }

    fn apply_prop(
        &mut self,
        el: Stateful<Div>,
        prop: String,
        val: String,
    ) -> AnyElement {
        if prop.is_empty() {
            return el.into_any_element();
        }
        let is_hot = self
            .hot_sites
            .is_some_and(|set| set.contains(&(self.card_idx, prop.clone(), val.clone())));
        let is_err = self
            .error_sites
            .is_some_and(|set| set.contains(&(self.card_idx, prop.clone(), val.clone())));
        let dimmed = self.hot_sites.is_some() && !is_hot;

        let mut styled = el
            .when(is_err, |d| {
                d.bg(gpui_kit::hsla(0.0, 0.85, 0.55, 0.2))
                    .border_1()
                    .border_color(gpui_kit::hsla(0.0, 0.78, 0.52, 0.95))
                    .text_color(gpui_kit::hsla(0.0, 0.78, 0.52, 1.0))
            })
            .when(is_hot && !is_err, |d| d.bg(prop_hot_bg()))
            .when(dimmed, |d| d.opacity(0.35));

        if self.interactive {
            let hn = prop.clone();
            let hv = val.clone();
            let on_hover = self.on_hover_prop;
            let on_click = self.on_click_prop;
            let card_idx = self.card_idx;
            styled = styled
                .cursor_pointer()
                .on_hover(self.cx.listener(move |this, hovered, window, cx| {
                    on_hover(this, *hovered, card_idx, hn.clone(), hv.clone(), window, cx);
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    self.cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        on_click(this, card_idx, prop.clone(), val.clone(), window, cx);
                    }),
                );
        }
        styled.into_any_element()
    }
}

/// Renders a Balsamiq-style screen wireframe tree using bundled Patrick Hand type.
pub fn render_wireframe(node: &WireNode, scale: f32) -> AnyElement {
    let base_font = (13.0 * scale).clamp(9.0, 22.0);
    div()
        .font_family("Patrick Hand")
        .text_color(wire_ink())
        .text_size(px(base_font))
        .child(render_wireframe_inner(node, scale))
        .into_any_element()
}

fn render_wireframe_inner(node: &WireNode, scale: f32) -> AnyElement {
    let ink = wire_ink();
    let base_font = (13.0 * scale).clamp(9.0, 22.0);
    let sm_font = (11.5 * scale).clamp(8.0, 19.0);

    match node {
        WireNode::GameScene { title, elements } => {
            crate::game_scene::render_game_scene_canvas(title, elements, scale)
        }
        WireNode::Col { children } => div()
            .flex()
            .flex_col()
            .gap(px(4.0 * scale))
            .font_family("Patrick Hand")
            .text_color(ink)
            .text_size(px(base_font))
            .children(children.iter().map(|ch| render_wireframe_inner(ch, scale)))
            .into_any_element(),

        WireNode::Row { align, children } => {
            let mut row = div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(5.0 * scale))
                .text_color(ink);
            if align == "end" {
                row = row.justify_end();
            }
            row.children(children.iter().map(|ch| render_wireframe_inner(ch, scale)))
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
                .border_color(if is_area { text_muted() } else { wire_ink() })
                .rounded(px(4.0 * scale))
                .bg(scr_bg())
                .text_color(ink)
                .child(
                    div()
                        .text_size(px(sm_font))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(ink)
                        .child(legend.clone()),
                )
                .children(children.iter().map(|ch| render_wireframe_inner(ch, scale)))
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
            let mut val = div()
                .px(px(3.0))
                .rounded(px(3.0))
                .text_size(px(sm_font))
                .text_color(ink)
                .child(text.clone());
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
                wrap = wrap.child(div().text_size(px(sm_font)).text_color(ink).child(caption.clone()));
            }
            let mut box_el = div()
                .px(px(6.0 * scale))
                .py(px(2.5 * scale))
                .border_1()
                .border_color(ink)
                .rounded(px(3.0 * scale))
                .min_h(px(20.0 * scale))
                .text_size(px(sm_font))
                .text_color(ink)
                .bg(data_fill(data_class).unwrap_or_else(scr_bg))
                .child(value.clone());
            if value.is_empty() {
                box_el = box_el.text_color(text_muted()).child(" ");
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
                wrap = wrap.child(div().text_size(px(sm_font)).text_color(ink).child(caption.clone()));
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
                    .text_color(ink)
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
                .text_size(px(sm_font))
                .text_color(ink);
            if let Some(bg) = data_fill(data_class) {
                pill = pill.bg(bg);
            }
            pill.child(mark).child(txt).into_any_element()
        }

        WireNode::Span {
            text, data_class, ..
        } => {
            let mut sp = div()
                .px(px(2.0))
                .rounded(px(2.0))
                .text_size(px(sm_font))
                .text_color(ink)
                .child(text.clone());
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
            .bg(data_fill(data_class).unwrap_or_else(wire_btn_bg))
            .text_size(px(sm_font))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(ink)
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
                .text_color(ink)
                .overflow_hidden();

            if !headers.is_empty() {
                let hdr_row = div()
                    .flex()
                    .flex_row()
                    .bg(wire_tbl_hdr_bg())
                    .border_b_1()
                    .border_color(ink)
                    .children(headers.iter().map(|h| {
                        div()
                            .flex_1()
                            .px(px(4.0))
                            .py(px(2.0))
                            .text_size(px(sm_font))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(ink)
                            .child(table_cell_text(h))
                    }));
                tbl = tbl.child(hdr_row);
            }

            for r in rows {
                let r_el = div()
                    .flex()
                    .flex_row()
                    .border_b_1()
                    .border_color(wire_tbl_rule())
                    .children(r.iter().map(|cell| {
                        let txt = table_cell_text(cell);
                        let mut td = div()
                            .flex_1()
                            .px(px(4.0))
                            .py(px(2.0))
                            .text_size(px(sm_font))
                            .text_color(ink)
                            .child(txt);
                        if let Some(bg) = data_fill(table_cell_data_class_str(cell)) {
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

fn table_cell_data_class_str(cell: &TableCell) -> &str {
    match cell {
        TableCell::CellWrapper { data_class, .. } | TableCell::RichText { data_class, .. } => {
            data_class
        }
        TableCell::Node(n) => match n.as_ref() {
            WireNode::Span { data_class, .. }
            | WireNode::Button { data_class, .. }
            | WireNode::Radio { data_class, .. } => data_class,
            _ => "",
        },
        TableCell::Text(_) => "",
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_wireframe_interactive<V: Render + 'static>(
    card_idx: usize,
    node: &WireNode,
    scale: f32,
    interactive: bool,
    hot_sites: Option<&HashSet<(usize, String, String)>>,
    err_props: Option<&HashSet<(String, String)>>,
    error_sites: Option<&HashSet<(usize, String, String)>>,
    cx: &mut Context<V>,
    on_hover_prop: impl Fn(&mut V, bool, usize, String, String, &mut Window, &mut Context<V>) + Copy + 'static,
    on_click_prop: impl Fn(&mut V, usize, String, String, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let has_explicit = has_explicit_data_prop(node);
    let mut ctx = WireRenderCtx {
        card_idx,
        interactive,
        has_explicit_props: has_explicit,
        hot_sites,
        err_props,
        error_sites,
        next_id: 0,
        cx,
        on_hover_prop,
        on_click_prop,
    };
    let base_font = (13.0 * scale).clamp(9.0, 22.0);
    div()
        .font_family("Patrick Hand")
        .text_color(wire_ink())
        .text_size(px(base_font))
        .child(render_wire_node_ctx(node, scale, &mut ctx))
        .into_any_element()
}

fn render_wire_node_ctx<V: Render + 'static, H, C>(
    node: &WireNode,
    scale: f32,
    ctx: &mut WireRenderCtx<'_, '_, V, H, C>,
) -> AnyElement
where
    H: Fn(&mut V, bool, usize, String, String, &mut Window, &mut Context<V>) + Copy + 'static,
    C: Fn(&mut V, usize, String, String, &mut Window, &mut Context<V>) + Copy + 'static,
{
    let ink = wire_ink();
    let base_font = (13.0 * scale).clamp(9.0, 22.0);
    let sm_font = (11.5 * scale).clamp(8.0, 19.0);

    match node {
        WireNode::GameScene { title, elements } => {
            crate::game_scene::render_game_scene_canvas(title, elements, scale)
        }
        WireNode::Col { children } => {
            let items: Vec<AnyElement> = children
                .iter()
                .map(|ch| render_wire_node_ctx(ch, scale, ctx))
                .collect();
            div()
                .flex()
                .flex_col()
                .gap(px(4.0 * scale))
                .font_family("Patrick Hand")
                .text_color(ink)
                .text_size(px(base_font))
                .children(items)
                .into_any_element()
        }

        WireNode::Row { align, children } => {
            let items: Vec<AnyElement> = children
                .iter()
                .map(|ch| render_wire_node_ctx(ch, scale, ctx))
                .collect();
            let mut row = div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(5.0 * scale))
                .text_color(ink);
            if align == "end" {
                row = row.justify_end();
            }
            row.children(items).into_any_element()
        }

        WireNode::Area { legend, children } | WireNode::Group { legend, children, .. } => {
            let is_area = matches!(node, WireNode::Area { .. });
            let items: Vec<AnyElement> = children
                .iter()
                .map(|ch| render_wire_node_ctx(ch, scale, ctx))
                .collect();
            div()
                .flex()
                .flex_col()
                .gap(px(4.0 * scale))
                .p(px(5.0 * scale))
                .border_1()
                .border_color(if is_area { text_muted() } else { wire_ink() })
                .rounded(px(4.0 * scale))
                .bg(scr_bg())
                .text_color(ink)
                .child(
                    div()
                        .text_size(px(sm_font))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(ink)
                        .child(legend.clone()),
                )
                .children(items)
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
            data_prop,
            data_class,
        } => {
            let mut row = div().flex().flex_row().gap(px(4.0)).items_center();
            if !caption.is_empty() {
                row = row.child(div().text_size(px(sm_font)).text_color(ink).child(caption.clone()));
            }
            let el_id = ctx.next_el_id();
            let mut val = div()
                .id(el_id)
                .px(px(3.0))
                .rounded(px(3.0))
                .text_size(px(sm_font))
                .text_color(ink)
                .child(text.clone());
            if let Some(bg) = ctx.resolve_fill(data_class, data_prop, text) {
                val = val.bg(bg);
            }
            let val_el = ctx.apply_prop(val, data_prop.trim().to_string(), text.trim().to_string());
            row.child(val_el).into_any_element()
        }

        WireNode::Text {
            caption,
            value,
            data_prop,
            data_class,
            ..
        }
        | WireNode::Date {
            caption,
            value,
            data_prop,
            data_class,
            ..
        } => {
            let mut wrap = div().flex().flex_col().gap(px(2.0));
            if !caption.is_empty() {
                wrap = wrap.child(div().text_size(px(sm_font)).text_color(ink).child(caption.clone()));
            }
            let prop_name = if !data_prop.trim().is_empty() {
                data_prop.trim().to_string()
            } else if !ctx.has_explicit_props {
                caption.trim().to_string()
            } else {
                String::new()
            };
            let el_id = ctx.next_el_id();
            let mut box_el = div()
                .id(el_id)
                .px(px(6.0 * scale))
                .py(px(2.5 * scale))
                .border_1()
                .border_color(ink)
                .rounded(px(3.0 * scale))
                .min_h(px(20.0 * scale))
                .text_size(px(sm_font))
                .text_color(ink)
                .bg(ctx
                    .resolve_fill(data_class, &prop_name, value)
                    .unwrap_or_else(scr_bg))
                .child(value.clone());
            if value.is_empty() {
                box_el = box_el.text_color(text_muted()).child(" ");
            }
            let ctrl = ctx.apply_prop(box_el, prop_name, value.trim().to_string());
            wrap.child(ctrl).into_any_element()
        }

        WireNode::Dropdown {
            caption,
            options,
            selected,
            data_prop,
            data_class,
        } => {
            let mut wrap = div().flex().flex_col().gap(px(2.0));
            if !caption.is_empty() {
                wrap = wrap.child(div().text_size(px(sm_font)).text_color(ink).child(caption.clone()));
            }
            let prop_name = if !data_prop.trim().is_empty() {
                data_prop.trim().to_string()
            } else if !ctx.has_explicit_props {
                caption.trim().to_string()
            } else {
                String::new()
            };
            let val_str = if !selected.trim().is_empty() {
                selected.trim().to_string()
            } else {
                options
                    .first()
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default()
            };
            let el_id = ctx.next_el_id();
            let sel = div()
                .id(el_id)
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .px(px(6.0 * scale))
                .py(px(2.5 * scale))
                .border_1()
                .border_color(ink)
                .rounded(px(3.0 * scale))
                .bg(ctx
                    .resolve_fill(data_class, &prop_name, &val_str)
                    .unwrap_or_else(scr_bg))
                .text_size(px(sm_font))
                .text_color(ink)
                .child(selected.clone())
                .child("▾");
            let ctrl = ctx.apply_prop(sel, prop_name, val_str);
            wrap.child(ctrl).into_any_element()
        }

        WireNode::Radio {
            label,
            value,
            checked,
            data_prop,
            data_class,
            ..
        } => {
            let mark = if *checked { "◉" } else { "○" };
            let txt = label.as_deref().map(table_cell_text).unwrap_or_default();
            let val_str = value
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|| txt.trim().to_string());
            let el_id = ctx.next_el_id();
            let mut pill = div()
                .id(el_id)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .px(px(4.0))
                .py(px(1.5))
                .rounded(px(3.0))
                .text_size(px(sm_font))
                .text_color(ink);
            if let Some(bg) = ctx.resolve_fill(data_class, data_prop, &val_str) {
                pill = pill.bg(bg);
            }
            ctx.apply_prop(pill.child(mark).child(txt), data_prop.trim().to_string(), val_str)
        }

        WireNode::Span {
            text,
            data_prop,
            data_class,
        } => {
            let el_id = ctx.next_el_id();
            let mut sp = div()
                .id(el_id)
                .px(px(2.0))
                .rounded(px(2.0))
                .text_size(px(sm_font))
                .text_color(ink)
                .child(text.clone());
            if let Some(bg) = ctx.resolve_fill(data_class, data_prop, text) {
                sp = sp.bg(bg);
            }
            ctx.apply_prop(sp, data_prop.trim().to_string(), text.trim().to_string())
        }

        WireNode::Button {
            text,
            data_prop,
            data_class,
        } => {
            let el_id = ctx.next_el_id();
            let b = div()
                .id(el_id)
                .px(px(8.0 * scale))
                .py(px(3.0 * scale))
                .border_1()
                .border_color(ink)
                .rounded(px(4.0 * scale))
                .bg(data_fill(data_class).unwrap_or_else(wire_btn_bg))
                .text_size(px(sm_font))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(ink)
                .child(if text.is_empty() {
                    "Action".to_string()
                } else {
                    text.clone()
                });
            ctx.apply_prop(b, data_prop.trim().to_string(), text.trim().to_string())
        }

        WireNode::Table { headers, rows } => {
            let h_names: Vec<String> = headers.iter().map(table_cell_text).collect();
            let mut tbl = div()
                .flex()
                .flex_col()
                .border_1()
                .border_color(ink)
                .rounded(px(3.0))
                .text_color(ink)
                .overflow_hidden();

            if !headers.is_empty() {
                let hdr_row = div()
                    .flex()
                    .flex_row()
                    .bg(wire_tbl_hdr_bg())
                    .border_b_1()
                    .border_color(ink)
                    .children(headers.iter().map(|h| {
                        div()
                            .flex_1()
                            .px(px(4.0))
                            .py(px(2.0))
                            .text_size(px(sm_font))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(ink)
                            .child(table_cell_text(h))
                    }));
                tbl = tbl.child(hdr_row);
            }

            for r in rows {
                let cells: Vec<AnyElement> = r
                    .iter()
                    .enumerate()
                    .map(|(ci, cell)| {
                        let txt = table_cell_text(cell);
                        let fallback = if !ctx.has_explicit_props {
                            h_names.get(ci).map(String::as_str)
                        } else {
                            None
                        };
                        let (prop_name, prop_val, dc) = table_cell_prop_val_class(cell, fallback);
                        let el_id = ctx.next_el_id();
                        let mut td = div()
                            .id(el_id)
                            .flex_1()
                            .px(px(4.0))
                            .py(px(2.0))
                            .text_size(px(sm_font))
                            .text_color(ink)
                            .child(txt);
                        if let Some(bg) = ctx.resolve_fill(dc, &prop_name, &prop_val) {
                            td = td.bg(bg);
                        }
                        ctx.apply_prop(td, prop_name, prop_val)
                    })
                    .collect();
                let r_el = div()
                    .flex()
                    .flex_row()
                    .border_b_1()
                    .border_color(wire_tbl_rule())
                    .children(cells);
                tbl = tbl.child(r_el);
            }

            tbl.into_any_element()
        }
    }
}
