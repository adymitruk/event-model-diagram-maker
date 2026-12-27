use crate::text_edit::TextEditBuffer;
use crate::theme::{
    accent_bg_soft, accent_border, border_subtle, com_data_fill, err_data_fill, err_hdr,
    rmo_data_fill, surface_bg, surface_elevated, surface_muted, table_hdr_fill, table_row_alt,
    table_rule_color, text_muted, text_primary, wire_btn_bg, wire_ink,
};
use emd_core::{Card, TableCell, WireNode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    Styled, Window, div, px,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireSlot {
    Title,
    Value,
    DataProp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditTarget {
    BoardTitle,
    Workflow(usize),
    Lane {
        band: &'static str,
        lane: String,
    },
    CardTitle(String),
    MapNote(usize),
    HeadName(String),
    CardPropName {
        card_id: String,
        prop_idx: usize,
    },
    CardPropVal {
        card_id: String,
        prop_idx: usize,
    },
    CardColCaption {
        card_id: String,
        col_idx: usize,
    },
    CardColHeader {
        card_id: String,
        col_idx: usize,
        col_pos: usize,
    },
    CardColCell {
        card_id: String,
        col_idx: usize,
        row_idx: usize,
        col_pos: usize,
    },
    CardWireItem {
        card_id: String,
        path: Vec<usize>,
        slot: WireSlot,
    },
}

#[derive(Debug, Clone)]
pub struct InlineEdit {
    pub target: EditTarget,
    pub buf: TextEditBuffer,
}

impl InlineEdit {
    pub fn render_or_fallback(
        &self,
        expected: &EditTarget,
        fallback: String,
        font_size: f32,
        text_color: Hsla,
    ) -> AnyElement {
        if &self.target == expected {
            self.buf
                .render_inline(font_size, text_color, accent_border(), accent_bg_soft())
        } else {
            div()
                .text_size(px(font_size))
                .text_color(text_color)
                .child(fallback)
                .into_any_element()
        }
    }
}

pub fn render_target_text(
    active: Option<&InlineEdit>,
    target: &EditTarget,
    fallback: String,
    font_size: f32,
    text_color: Hsla,
) -> AnyElement {
    if let Some(edit) = active
        && &edit.target == target
    {
        return edit
            .buf
            .render_inline(font_size, text_color, accent_border(), accent_bg_soft());
    }
    div()
        .text_size(px(font_size))
        .text_color(text_color)
        .child(fallback)
        .into_any_element()
}

pub enum InlineCardAction {
    StartEdit { target: EditTarget, initial: String },
    AddProp { card_id: String },
    RemoveProp { card_id: String, prop_idx: usize },
    AddCollection { card_id: String },
    RemoveCollection { card_id: String, col_idx: usize },
    AddCollectionRow { card_id: String, col_idx: usize },
    AddWireField { card_id: String },
    AddWireButton { card_id: String },
    RemoveWireNode { card_id: String, path: Vec<usize> },
    CycleWireDataClass { card_id: String, path: Vec<usize> },
    AddGameElement { card_id: String, kind: String },
    RemoveGameElement { card_id: String, index: usize },
    CycleGameElementVariant { card_id: String, index: usize },
}

fn wire_children_mut(node: &mut WireNode) -> Option<&mut Vec<WireNode>> {
    match node {
        WireNode::Col { children }
        | WireNode::Row { children, .. }
        | WireNode::Area { children, .. }
        | WireNode::Group { children, .. } => Some(children),
        _ => None,
    }
}

pub fn wire_node_at_mut<'a>(root: &'a mut WireNode, path: &[usize]) -> Option<&'a mut WireNode> {
    let mut cur = root;
    for &idx in path {
        cur = wire_children_mut(cur)?.get_mut(idx)?;
    }
    Some(cur)
}

pub fn apply_wire_slot_edit(root: &mut WireNode, path: &[usize], slot: WireSlot, val: String) -> bool {
    let Some(node) = wire_node_at_mut(root, path) else {
        return false;
    };
    match (node, slot) {
        (WireNode::Heading { text }, WireSlot::Title) => *text = val,
        (WireNode::Area { legend, .. }, WireSlot::Title) => *legend = val,
        (WireNode::Group { legend, .. }, WireSlot::Title) => *legend = val,
        (
            WireNode::Label {
                caption,
                text,
                data_prop,
                ..
            },
            s,
        ) => match s {
            WireSlot::Title => *caption = val,
            WireSlot::Value => *text = val,
            WireSlot::DataProp => *data_prop = val,
        },
        (
            WireNode::Text {
                caption,
                value,
                data_prop,
                ..
            },
            s,
        )
        | (
            WireNode::Date {
                caption,
                value,
                data_prop,
                ..
            },
            s,
        ) => match s {
            WireSlot::Title => *caption = val,
            WireSlot::Value => *value = val,
            WireSlot::DataProp => *data_prop = val,
        },
        (
            WireNode::Dropdown {
                caption,
                selected,
                data_prop,
                ..
            },
            s,
        ) => match s {
            WireSlot::Title => *caption = val,
            WireSlot::Value => *selected = val,
            WireSlot::DataProp => *data_prop = val,
        },
        (
            WireNode::Button {
                text, data_prop, ..
            },
            s,
        ) => match s {
            WireSlot::Title | WireSlot::Value => *text = val,
            WireSlot::DataProp => *data_prop = val,
        },
        (
            WireNode::Span {
                text, data_prop, ..
            },
            s,
        ) => match s {
            WireSlot::Title | WireSlot::Value => *text = val,
            WireSlot::DataProp => *data_prop = val,
        },
        _ => return false,
    }
    true
}

pub fn remove_wire_node_at(root: &mut WireNode, path: &[usize]) -> bool {
    let Some((&last, prefix)) = path.split_last() else {
        return false;
    };
    let Some(parent) = wire_node_at_mut(root, prefix) else {
        return false;
    };
    let Some(children) = wire_children_mut(parent) else {
        return false;
    };
    if last < children.len() {
        children.remove(last);
        true
    } else {
        false
    }
}

pub fn cycle_wire_data_class_at(root: &mut WireNode, path: &[usize]) -> bool {
    let Some(node) = wire_node_at_mut(root, path) else {
        return false;
    };
    let dc = match node {
        WireNode::Label { data_class, .. }
        | WireNode::Text { data_class, .. }
        | WireNode::Date { data_class, .. }
        | WireNode::Dropdown { data_class, .. }
        | WireNode::Button { data_class, .. }
        | WireNode::Span { data_class, .. } => data_class,
        _ => return false,
    };
    *dc = match dc.as_str() {
        "" => "com-data".to_string(),
        "com-data" => "rmo-data".to_string(),
        "rmo-data" => "err-data".to_string(),
        _ => "".to_string(),
    };
    true
}

pub fn append_wire_node(card: &Card, node: WireNode) -> WireNode {
    match &card.wire {
        Some(WireNode::Col { children }) => {
            let mut next = children.clone();
            next.push(node);
            WireNode::Col { children: next }
        }
        Some(other) => WireNode::Col {
            children: vec![other.clone(), node],
        },
        None => WireNode::Col {
            children: vec![node],
        },
    }
}

fn wire_data_fill(dc: &str) -> Option<Hsla> {
    if dc.contains("com-data") {
        Some(com_data_fill())
    } else if dc.contains("rmo-data") {
        Some(rmo_data_fill())
    } else if dc.contains("err-data") {
        Some(err_data_fill())
    } else {
        None
    }
}

pub fn render_editable_card_body<V: Render + 'static>(
    card: &Card,
    card_idx: usize,
    scale: f32,
    active: Option<&InlineEdit>,
    show_table_btn: bool,
    cx: &mut Context<V>,
    on_action: impl Fn(&mut V, InlineCardAction, &mut Window, &mut Context<V>) + Copy + 'static,
) -> Vec<AnyElement> {
    let mut nodes = Vec::new();
    let txt_sz = (11.5 * scale).clamp(8.5, 18.0);
    let sm = (10.5 * scale).clamp(8.0, 16.0);
    let cid = card.id.clone();

    if !card.props.is_empty() {
        let mut rows = Vec::with_capacity(card.props.len());
        for (pi, p) in card.props.iter().enumerate() {
            let name_t = EditTarget::CardPropName {
                card_id: cid.clone(),
                prop_idx: pi,
            };
            let val_t = EditTarget::CardPropVal {
                card_id: cid.clone(),
                prop_idx: pi,
            };
            let name_editing = active.is_some_and(|e| e.target == name_t);
            let val_editing = active.is_some_and(|e| e.target == val_t);
            let p_name = p.name.clone();
            let p_val = p.value.clone();
            let cid_n = cid.clone();
            let cid_v = cid.clone();
            let cid_d = cid.clone();
            let nt_click = name_t.clone();
            let vt_click = val_t.clone();

            rows.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(4.0 * scale))
                    .text_size(px(txt_sz))
                    .child(
                        div()
                            .id(("ed-pn", card_idx * 4096 + pi))
                            .px(px(3.0 * scale))
                            .py(px(1.0))
                            .rounded(px(3.0))
                            .bg(if name_editing {
                                surface_bg()
                            } else {
                                surface_elevated()
                            })
                            .border_1()
                            .border_color(if name_editing {
                                accent_border()
                            } else {
                                border_subtle()
                            })
                            .cursor_text()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    let _ = &cid_n;
                                    on_action(
                                        this,
                                        InlineCardAction::StartEdit {
                                            target: nt_click.clone(),
                                            initial: p_name.clone(),
                                        },
                                        window,
                                        cx,
                                    );
                                }),
                            )
                            .child(render_target_text(
                                active,
                                &name_t,
                                if p.name.is_empty() {
                                    "field".to_string()
                                } else {
                                    p.name.clone()
                                },
                                txt_sz,
                                text_muted(),
                            )),
                    )
                    .child(
                        div()
                            .id(("ed-pv", card_idx * 4096 + pi))
                            .flex_1()
                            .min_w(px(28.0))
                            .px(px(4.0 * scale))
                            .py(px(1.0))
                            .rounded(px(3.0))
                            .bg(surface_bg())
                            .border_1()
                            .border_color(if val_editing {
                                accent_border()
                            } else {
                                border_subtle()
                            })
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .cursor_text()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    let _ = &cid_v;
                                    on_action(
                                        this,
                                        InlineCardAction::StartEdit {
                                            target: vt_click.clone(),
                                            initial: p_val.clone(),
                                        },
                                        window,
                                        cx,
                                    );
                                }),
                            )
                            .child(render_target_text(
                                active,
                                &val_t,
                                if p.value.is_empty() {
                                    "…".to_string()
                                } else {
                                    p.value.clone()
                                },
                                txt_sz,
                                text_primary(),
                            )),
                    )
                    .child(
                        div()
                            .id(("ed-pdel", card_idx * 4096 + pi))
                            .px(px(4.0))
                            .py(px(0.5))
                            .rounded(px(3.0))
                            .text_size(px(10.0))
                            .text_color(err_hdr())
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    on_action(
                                        this,
                                        InlineCardAction::RemoveProp {
                                            card_id: cid_d.clone(),
                                            prop_idx: pi,
                                        },
                                        window,
                                        cx,
                                    );
                                }),
                            )
                            .child("×"),
                    )
                    .into_any_element(),
            );
        }
        nodes.push(div().flex().flex_col().gap(px(2.5 * scale)).children(rows).into_any_element());
    }

    for (ci, col) in card.collections.iter().enumerate() {
        let rule = table_rule_color();
        let cap_t = EditTarget::CardColCaption {
            card_id: cid.clone(),
            col_idx: ci,
        };
        let cap_editing = active.is_some_and(|e| e.target == cap_t);
        let cap_val = col.caption.clone();
        let cap_t_c = cap_t.clone();
        let cid_row = cid.clone();
        let cid_cdel = cid.clone();
        let n_cols = col.headers.len().max(1);

        let mut table = div()
            .flex()
            .flex_col()
            .border_1()
            .border_color(rule)
            .rounded(px(3.0))
            .bg(table_row_alt())
            .overflow_hidden();

        table = table.child(
            div()
                .flex()
                .flex_row()
                .bg(table_hdr_fill())
                .children((0..n_cols).map(|ki| {
                    let h = col.headers.get(ki).cloned().unwrap_or_default();
                    let h_t = EditTarget::CardColHeader {
                        card_id: cid.clone(),
                        col_idx: ci,
                        col_pos: ki,
                    };
                    let h_ed = active.is_some_and(|e| e.target == h_t);
                    let h_t_c = h_t.clone();
                    let h_init = h.clone();
                    div()
                        .id(("ed-ch", card_idx * 10000 + ci * 128 + ki))
                        .flex_1()
                        .min_w(px(36.0))
                        .px(px(4.0))
                        .py(px(2.0))
                        .when(ki + 1 < n_cols, |d| d.border_r_1().border_color(rule))
                        .when(h_ed, |d| d.bg(surface_bg()))
                        .text_size(px(sm))
                        .cursor_text()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_action(
                                    this,
                                    InlineCardAction::StartEdit {
                                        target: h_t_c.clone(),
                                        initial: h_init.clone(),
                                    },
                                    window,
                                    cx,
                                );
                            }),
                        )
                        .child(render_target_text(
                            active,
                            &h_t,
                            if h.is_empty() { "col".to_string() } else { h },
                            sm,
                            text_primary(),
                        ))
                })),
        );

        for (ri, row) in col.rows.iter().enumerate() {
            let cells: Vec<AnyElement> = (0..n_cols)
                .map(|ki| {
                    let v = row
                        .get(ki)
                        .map(|c| c.value_str().to_string())
                        .unwrap_or_default();
                    let cell_t = EditTarget::CardColCell {
                        card_id: cid.clone(),
                        col_idx: ci,
                        row_idx: ri,
                        col_pos: ki,
                    };
                    let c_ed = active.is_some_and(|e| e.target == cell_t);
                    let cell_t_c = cell_t.clone();
                    let v_init = v.clone();
                    div()
                        .id(("ed-cc", card_idx * 1_000_000 + ci * 20_000 + ri * 64 + ki))
                        .flex_1()
                        .min_w(px(36.0))
                        .px(px(4.0))
                        .py(px(2.0))
                        .when(ki + 1 < n_cols, |d| d.border_r_1().border_color(rule))
                        .when(c_ed, |d| d.bg(surface_bg()))
                        .text_size(px(sm))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .cursor_text()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_action(
                                    this,
                                    InlineCardAction::StartEdit {
                                        target: cell_t_c.clone(),
                                        initial: v_init.clone(),
                                    },
                                    window,
                                    cx,
                                );
                            }),
                        )
                        .child(render_target_text(
                            active,
                            &cell_t,
                            if v.is_empty() { "…".to_string() } else { v },
                            sm,
                            text_primary(),
                        ))
                        .into_any_element()
                })
                .collect();
            table = table.child(
                div()
                    .flex()
                    .flex_row()
                    .border_t_1()
                    .border_color(rule)
                    .children(cells),
            );
        }

        nodes.push(
            div()
                .flex()
                .flex_col()
                .gap(px(2.5 * scale))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            div()
                                .id(("ed-cap", card_idx * 128 + ci))
                                .px(px(3.0))
                                .rounded(px(3.0))
                                .border_1()
                                .border_color(if cap_editing {
                                    accent_border()
                                } else {
                                    border_subtle()
                                })
                                .bg(surface_bg())
                                .text_size(px(sm))
                                .font_weight(gpui_kit::FontWeight::BOLD)
                                .cursor_text()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        on_action(
                                            this,
                                            InlineCardAction::StartEdit {
                                                target: cap_t_c.clone(),
                                                initial: cap_val.clone(),
                                            },
                                            window,
                                            cx,
                                        );
                                    }),
                                )
                                .child(render_target_text(
                                    active,
                                    &cap_t,
                                    if col.caption.is_empty() {
                                        "table".to_string()
                                    } else {
                                        col.caption.clone()
                                    },
                                    sm,
                                    text_primary(),
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(3.0))
                                .child(
                                    div()
                                        .id(("ed-addrow", card_idx * 128 + ci))
                                        .px(px(5.0))
                                        .py(px(1.0))
                                        .rounded(px(3.0))
                                        .border_1()
                                        .border_color(border_subtle())
                                        .bg(surface_bg())
                                        .text_size(px(9.5))
                                        .text_color(text_muted())
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                on_action(
                                                    this,
                                                    InlineCardAction::AddCollectionRow {
                                                        card_id: cid_row.clone(),
                                                        col_idx: ci,
                                                    },
                                                    window,
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("+ row"),
                                )
                                .child(
                                    div()
                                        .id(("ed-delcol", card_idx * 128 + ci))
                                        .px(px(4.0))
                                        .py(px(1.0))
                                        .rounded(px(3.0))
                                        .text_size(px(9.5))
                                        .text_color(err_hdr())
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                on_action(
                                                    this,
                                                    InlineCardAction::RemoveCollection {
                                                        card_id: cid_cdel.clone(),
                                                        col_idx: ci,
                                                    },
                                                    window,
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("×"),
                                ),
                        ),
                )
                .child(table)
                .into_any_element(),
        );
    }

    let cid_ap = cid.clone();
    let cid_ac = cid;
    nodes.push(
        div()
            .flex()
            .flex_row()
            .gap(px(4.0))
            .pt(px(2.0))
            .child(
                div()
                    .id(("ed-add-prop", card_idx))
                    .px(px(6.0))
                    .py(px(1.5))
                    .rounded(px(3.0))
                    .border_1()
                    .border_color(border_subtle())
                    .bg(surface_bg())
                    .text_size(px(9.5))
                    .text_color(text_muted())
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            on_action(
                                this,
                                InlineCardAction::AddProp {
                                    card_id: cid_ap.clone(),
                                },
                                window,
                                cx,
                            );
                        }),
                    )
                    .child("+ prop"),
            )
            .when(show_table_btn, |d| {
                d.child(
                    div()
                        .id(("ed-add-tbl", card_idx))
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(border_subtle())
                        .bg(surface_bg())
                        .text_size(px(9.5))
                        .text_color(text_muted())
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_action(
                                    this,
                                    InlineCardAction::AddCollection {
                                        card_id: cid_ac.clone(),
                                    },
                                    window,
                                    cx,
                                );
                            }),
                        )
                        .child("+ table"),
                )
            })
            .into_any_element(),
    );

    nodes
}

pub fn render_editable_wireframe<V: Render + 'static>(
    card: &Card,
    card_idx: usize,
    scale: f32,
    active: Option<&InlineEdit>,
    cx: &mut Context<V>,
    on_action: impl Fn(&mut V, InlineCardAction, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let mut seq = 0usize;
    let body = if let Some(wire) = &card.wire {
        render_wire_node_editable(
            &card.id,
            card_idx,
            wire,
            Vec::new(),
            scale,
            active,
            &mut seq,
            cx,
            on_action,
        )
    } else {
        div()
            .text_size(px((10.5 * scale).clamp(8.0, 14.0)))
            .text_color(text_muted())
            .child("(empty screen)")
            .into_any_element()
    };

    let cid_f = card.id.clone();
    let cid_b = card.id.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(4.0 * scale))
        .text_color(wire_ink())
        .child(body)
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(4.0))
                .pt(px(2.0))
                .child(
                    div()
                        .id(("ed-wf-field", card_idx))
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(border_subtle())
                        .bg(surface_bg())
                        .text_size(px(9.5))
                        .text_color(text_muted())
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_action(
                                    this,
                                    InlineCardAction::AddWireField {
                                        card_id: cid_f.clone(),
                                    },
                                    window,
                                    cx,
                                );
                            }),
                        )
                        .child("+ field"),
                )
                .child(
                    div()
                        .id(("ed-wf-btn", card_idx))
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(border_subtle())
                        .bg(surface_bg())
                        .text_size(px(9.5))
                        .text_color(text_muted())
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_action(
                                    this,
                                    InlineCardAction::AddWireButton {
                                        card_id: cid_b.clone(),
                                    },
                                    window,
                                    cx,
                                );
                            }),
                        )
                        .child("+ button"),
                ),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_wire_node_editable<V: Render + 'static>(
    card_id: &str,
    card_idx: usize,
    node: &WireNode,
    path: Vec<usize>,
    scale: f32,
    active: Option<&InlineEdit>,
    seq: &mut usize,
    cx: &mut Context<V>,
    on_action: impl Fn(&mut V, InlineCardAction, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let my_seq = *seq;
    *seq += 1;
    let uid = card_idx * 4096 + my_seq;
    let sm = (10.5 * scale).clamp(8.0, 15.0);
    let md = (11.5 * scale).clamp(8.5, 16.0);

    let click_box = |id_tag: &'static str,
                     sub: usize,
                     target: EditTarget,
                     initial: String,
                     shown: String,
                     sz: f32,
                     color: Hsla,
                     fill: Option<Hsla>,
                     cx: &mut Context<V>| {
        let is_ed = active.is_some_and(|e| e.target == target);
        let t_c = target.clone();
        div()
            .id((id_tag, uid * 8 + sub))
            .px(px(4.0))
            .py(px(1.0))
            .rounded(px(3.0))
            .border_1()
            .border_color(if is_ed {
                accent_border()
            } else {
                border_subtle()
            })
            .bg(fill.unwrap_or_else(surface_bg))
            .text_size(px(sz))
            .text_color(color)
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    on_action(
                        this,
                        InlineCardAction::StartEdit {
                            target: t_c.clone(),
                            initial: initial.clone(),
                        },
                        window,
                        cx,
                    );
                }),
            )
            .child(render_target_text(active, &target, shown, sz, color))
    };

    match node {
        WireNode::Col { children } => div()
            .flex()
            .flex_col()
            .gap(px(3.5 * scale))
            .text_color(wire_ink())
            .children(children.iter().enumerate().map(|(i, ch)| {
                let mut p = path.clone();
                p.push(i);
                render_wire_node_editable(
                    card_id, card_idx, ch, p, scale, active, seq, cx, on_action,
                )
            }))
            .into_any_element(),
        WireNode::Row { children, .. } => div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(4.0 * scale))
            .text_color(wire_ink())
            .children(children.iter().enumerate().map(|(i, ch)| {
                let mut p = path.clone();
                p.push(i);
                render_wire_node_editable(
                    card_id, card_idx, ch, p, scale, active, seq, cx, on_action,
                )
            }))
            .into_any_element(),
        WireNode::Area { legend, children } | WireNode::Group { legend, children, .. } => {
            let t = EditTarget::CardWireItem {
                card_id: card_id.to_string(),
                path: path.clone(),
                slot: WireSlot::Title,
            };
            let leg_ed = click_box(
                "wf-area",
                0,
                t,
                legend.clone(),
                if legend.is_empty() {
                    "Area".to_string()
                } else {
                    legend.clone()
                },
                sm,
                wire_ink(),
                Some(surface_muted()),
                cx,
            );
            div()
                .p(px(4.0 * scale))
                .rounded(px(4.0))
                .border_1()
                .border_color(border_subtle())
                .text_color(wire_ink())
                .flex()
                .flex_col()
                .gap(px(3.0 * scale))
                .child(leg_ed)
                .children(children.iter().enumerate().map(|(i, ch)| {
                    let mut p = path.clone();
                    p.push(i);
                    render_wire_node_editable(
                        card_id, card_idx, ch, p, scale, active, seq, cx, on_action,
                    )
                }))
                .into_any_element()
        }
        WireNode::Heading { text } => {
            let t = EditTarget::CardWireItem {
                card_id: card_id.to_string(),
                path,
                slot: WireSlot::Title,
            };
            click_box(
                "wf-hd",
                0,
                t,
                text.clone(),
                if text.is_empty() {
                    "Heading".to_string()
                } else {
                    text.clone()
                },
                md,
                wire_ink(),
                None,
                cx,
            )
            .font_weight(gpui_kit::FontWeight::BOLD)
            .into_any_element()
        }
        WireNode::Label {
            caption,
            text,
            data_class,
            ..
        } => {
            let cap_t = EditTarget::CardWireItem {
                card_id: card_id.to_string(),
                path: path.clone(),
                slot: WireSlot::Title,
            };
            let val_t = EditTarget::CardWireItem {
                card_id: card_id.to_string(),
                path: path.clone(),
                slot: WireSlot::Value,
            };
            let cid_dc = card_id.to_string();
            let cid_del = card_id.to_string();
            let p_dc = path.clone();
            let p_del = path;
            let dc_lbl = if data_class.is_empty() {
                "·"
            } else {
                data_class.strip_suffix("-data").unwrap_or(data_class)
            };
            let cap_el = click_box(
                "wf-lc",
                0,
                cap_t,
                caption.clone(),
                if caption.is_empty() {
                    "label".into()
                } else {
                    caption.clone()
                },
                sm,
                text_muted(),
                None,
                cx,
            );
            let val_el = click_box(
                "wf-lv",
                1,
                val_t,
                text.clone(),
                if text.is_empty() {
                    "value".into()
                } else {
                    text.clone()
                },
                sm,
                text_primary(),
                wire_data_fill(data_class),
                cx,
            );
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(3.0))
                .child(cap_el)
                .child(val_el.flex_1())
                .when(!p_dc.is_empty(), |d| {
                    d.child(
                        div()
                            .id(("wf-dc", uid))
                            .px(px(3.0))
                            .rounded(px(3.0))
                            .border_1()
                            .border_color(border_subtle())
                            .text_size(px(8.5))
                            .text_color(text_muted())
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    on_action(
                                        this,
                                        InlineCardAction::CycleWireDataClass {
                                            card_id: cid_dc.clone(),
                                            path: p_dc.clone(),
                                        },
                                        window,
                                        cx,
                                    );
                                }),
                            )
                            .child(dc_lbl.to_string()),
                    )
                    .child(
                        div()
                            .id(("wf-del", uid))
                            .px(px(3.0))
                            .text_size(px(9.5))
                            .text_color(err_hdr())
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    on_action(
                                        this,
                                        InlineCardAction::RemoveWireNode {
                                            card_id: cid_del.clone(),
                                            path: p_del.clone(),
                                        },
                                        window,
                                        cx,
                                    );
                                }),
                            )
                            .child("×"),
                    )
                })
                .into_any_element()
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
            let cap_t = EditTarget::CardWireItem {
                card_id: card_id.to_string(),
                path: path.clone(),
                slot: WireSlot::Title,
            };
            let val_t = EditTarget::CardWireItem {
                card_id: card_id.to_string(),
                path: path.clone(),
                slot: WireSlot::Value,
            };
            let cid_dc = card_id.to_string();
            let cid_del = card_id.to_string();
            let p_dc = path.clone();
            let p_del = path;
            let dc_lbl = if data_class.is_empty() {
                "·"
            } else {
                data_class.strip_suffix("-data").unwrap_or(data_class)
            };
            let cap_el = click_box(
                "wf-tc",
                0,
                cap_t,
                caption.clone(),
                if caption.is_empty() {
                    "Field".into()
                } else {
                    caption.clone()
                },
                sm,
                text_muted(),
                None,
                cx,
            );
            let val_el = click_box(
                "wf-tv",
                1,
                val_t,
                value.clone(),
                if value.is_empty() {
                    "input".into()
                } else {
                    value.clone()
                },
                sm,
                text_primary(),
                wire_data_fill(data_class),
                cx,
            );
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(3.0))
                        .child(cap_el)
                        .when(!p_dc.is_empty(), |d| {
                            d.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .id(("wf-dc", uid))
                                            .px(px(3.0))
                                            .rounded(px(3.0))
                                            .border_1()
                                            .border_color(border_subtle())
                                            .text_size(px(8.5))
                                            .text_color(text_muted())
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, window, cx| {
                                                    cx.stop_propagation();
                                                    on_action(
                                                        this,
                                                        InlineCardAction::CycleWireDataClass {
                                                            card_id: cid_dc.clone(),
                                                            path: p_dc.clone(),
                                                        },
                                                        window,
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .child(dc_lbl.to_string()),
                                    )
                                    .child(
                                        div()
                                            .id(("wf-del", uid))
                                            .px(px(3.0))
                                            .text_size(px(9.5))
                                            .text_color(err_hdr())
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, window, cx| {
                                                    cx.stop_propagation();
                                                    on_action(
                                                        this,
                                                        InlineCardAction::RemoveWireNode {
                                                            card_id: cid_del.clone(),
                                                            path: p_del.clone(),
                                                        },
                                                        window,
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .child("×"),
                                    ),
                            )
                        }),
                )
                .child(val_el)
                .into_any_element()
        }
        WireNode::Button { text, .. } => {
            let t = EditTarget::CardWireItem {
                card_id: card_id.to_string(),
                path: path.clone(),
                slot: WireSlot::Title,
            };
            let cid_del = card_id.to_string();
            let b_el = click_box(
                "wf-btn",
                0,
                t,
                text.clone(),
                if text.is_empty() {
                    "Action".into()
                } else {
                    text.clone()
                },
                sm,
                wire_ink(),
                Some(wire_btn_bg()),
                cx,
            );
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(3.0))
                .child(b_el.font_weight(gpui_kit::FontWeight::BOLD))
                .when(!path.is_empty(), |d| {
                    d.child(
                        div()
                            .id(("wf-del", uid))
                            .px(px(3.0))
                            .text_size(px(9.5))
                            .text_color(err_hdr())
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    on_action(
                                        this,
                                        InlineCardAction::RemoveWireNode {
                                            card_id: cid_del.clone(),
                                            path: path.clone(),
                                        },
                                        window,
                                        cx,
                                    );
                                }),
                            )
                            .child("×"),
                    )
                })
                .into_any_element()
        }
        WireNode::Dropdown {
            caption, selected, ..
        } => {
            let t = EditTarget::CardWireItem {
                card_id: card_id.to_string(),
                path,
                slot: WireSlot::Value,
            };
            click_box(
                "wf-dd",
                0,
                t,
                selected.clone(),
                if caption.is_empty() {
                    selected.clone()
                } else {
                    format!("{caption}: {selected}")
                },
                sm,
                text_primary(),
                None,
                cx,
            )
            .into_any_element()
        }
        WireNode::Span { text, .. } => {
            let t = EditTarget::CardWireItem {
                card_id: card_id.to_string(),
                path,
                slot: WireSlot::Title,
            };
            click_box("wf-sp", 0, t, text.clone(), text.clone(), sm, text_primary(), None, cx)
                .into_any_element()
        }
        WireNode::Radio { label, checked, .. } => {
            let mark = if *checked { "◉" } else { "○" };
            let txt = label.as_deref().map(wire_table_cell_text).unwrap_or_default();
            div()
                .text_size(px(sm))
                .text_color(wire_ink())
                .child(format!("{mark} {txt}"))
                .into_any_element()
        }
        WireNode::GameScene { title, elements } => {
            let scene_title = if title.trim().is_empty() {
                "Game Scene".to_string()
            } else {
                title.clone()
            };
            div()
                .flex()
                .flex_col()
                .gap(px(4.0 * scale))
                .child(crate::game_scene::render_game_scene_canvas(
                    &scene_title,
                    elements,
                    scale,
                ))
                .into_any_element()
        }
        WireNode::Table { headers, rows } => div()
            .border_1()
            .border_color(border_subtle())
            .rounded(px(3.0))
            .p(px(3.0))
            .text_size(px(9.5))
            .text_color(text_muted())
            .child(format!(
                "Table [{}] ({} rows)",
                headers
                    .iter()
                    .map(wire_table_cell_text)
                    .collect::<Vec<_>>()
                    .join(", "),
                rows.len()
            ))
            .into_any_element(),
    }
}

fn wire_table_cell_text(c: &TableCell) -> String {
    match c {
        TableCell::Text(s) => s.clone(),
        TableCell::RichText { text, value, .. } => {
            text.as_deref().or(value.as_deref()).unwrap_or("").to_string()
        }
        TableCell::CellWrapper { content, .. } => wire_table_cell_text(content),
        TableCell::Node(_) => String::new(),
    }
}

pub fn render_editable_game_scene<V: Render + 'static>(
    card: &Card,
    card_idx: usize,
    scale: f32,
    cx: &mut Context<V>,
    on_action: impl Fn(&mut V, InlineCardAction, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let (scene_title, elements) = match &card.wire {
        Some(WireNode::GameScene { title, elements }) if !elements.is_empty() => (
            if title.trim().is_empty() {
                card.title.clone()
            } else {
                title.clone()
            },
            elements.clone(),
        ),
        _ => (
            card.title.clone(),
            crate::game_scene::default_game_scene_for_title(&card.title),
        ),
    };

    let palette = crate::game_scene::GAME_ELEMENT_KINDS
        .iter()
        .enumerate()
        .map(|(ki, &(kind, label))| {
            let cid = card.id.clone();
            let kind_s = kind.to_string();
            div()
                .id(("ed-gs-add", card_idx * 32 + ki))
                .px(px(5.0))
                .py(px(1.5))
                .rounded(px(3.0))
                .border_1()
                .border_color(border_subtle())
                .bg(surface_bg())
                .text_size(px(9.0))
                .text_color(text_primary())
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        on_action(
                            this,
                            InlineCardAction::AddGameElement {
                                card_id: cid.clone(),
                                kind: kind_s.clone(),
                            },
                            window,
                            cx,
                        );
                    }),
                )
                .child(label)
        });

    let chips = elements.iter().enumerate().map(|(ei, el)| {
        let cid_v = card.id.clone();
        let cid_d = card.id.clone();
        let chip_txt = if el.label.trim().is_empty() {
            format!("{} ({})", el.kind, el.variant)
        } else {
            format!("{}: {}", el.kind, el.label)
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(2.0))
            .px(px(4.0))
            .py(px(1.0))
            .rounded(px(3.0))
            .border_1()
            .border_color(border_subtle())
            .bg(surface_elevated())
            .text_size(px(8.5))
            .text_color(text_muted())
            .child(
                div()
                    .id(("ed-gs-var", card_idx * 256 + ei))
                    .cursor_pointer()
                    .text_color(text_primary())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            on_action(
                                this,
                                InlineCardAction::CycleGameElementVariant {
                                    card_id: cid_v.clone(),
                                    index: ei,
                                },
                                window,
                                cx,
                            );
                        }),
                    )
                    .child(chip_txt),
            )
            .child(
                div()
                    .id(("ed-gs-del", card_idx * 256 + ei))
                    .px(px(2.0))
                    .cursor_pointer()
                    .text_color(err_hdr())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            on_action(
                                this,
                                InlineCardAction::RemoveGameElement {
                                    card_id: cid_d.clone(),
                                    index: ei,
                                },
                                window,
                                cx,
                            );
                        }),
                    )
                    .child("×"),
            )
    });

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(4.0 * scale))
        .child(crate::game_scene::render_game_scene_canvas(
            &scene_title,
            &elements,
            scale,
        ))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(3.0))
                .children(palette),
        )
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(3.0))
                .children(chips),
        )
        .into_any_element()
}
