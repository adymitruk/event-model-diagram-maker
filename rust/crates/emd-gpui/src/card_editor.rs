use crate::theme::{
    accent_bg, accent_bg_soft, accent_border, accent_fg, border_subtle, card_colors,
    popover_border, surface_bg, surface_elevated, text_muted, text_primary,
};
use emd_core::events::CollectionCell;
use emd_core::state::Lane;
use emd_core::{BoardEvent, Card, Collection, Prop, TableCell, WireNode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    Styled, Window, deferred, div, px, rgb,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorField {
    Title,
    PropName(usize),
    PropVal(usize),
    ColCaption(usize),
    ColHeaders(usize),
    ColCell(usize, usize, usize),
    WirePrimary(usize),
    WireSecondary(usize),
    WireDataProp(usize),
}

#[derive(Debug, Clone)]
pub struct CardEditorState {
    pub card_id: String,
    pub kind: String,
    pub slc: usize,
    pub slc_label: String,
    pub lane: String,
    pub title: String,
    pub props: Vec<Prop>,
    pub collections: Vec<Collection>,
    pub col_headers_draft: Vec<String>,
    pub wire_items: Vec<WireNode>,
    pub has_wire: bool,
    pub focused: EditorField,
}

#[derive(Clone)]
pub enum CardEditorAction {
    FocusField(EditorField),
    MoveLane(String),
    ToggleLbaKind,
    AddProp,
    RemoveProp(usize),
    AddCollection,
    RemoveCollection(usize),
    AddRow(usize),
    RemoveRow(usize, usize),
    AddWireHeading,
    AddWireInput,
    AddWireLabel,
    AddWireButton,
    AddWireTable,
    CycleWireDataClass(usize),
    RemoveWireItem(usize),
    Apply,
    Close,
}

impl CardEditorState {
    pub fn from_card(card: &Card) -> Self {
        let col_headers_draft: Vec<String> = card
            .collections
            .iter()
            .map(|c| c.headers.join(", "))
            .collect();
        let (has_wire, wire_items) = match &card.wire {
            Some(WireNode::Col { children }) => (true, children.clone()),
            Some(other) => (true, vec![other.clone()]),
            None => (card.kind == "scr", Vec::new()),
        };
        Self {
            card_id: card.id.clone(),
            kind: card.kind.clone(),
            slc: card.slc,
            slc_label: card.slc.to_string(),
            lane: card.lane.clone(),
            title: card.title.clone(),
            props: card.props.clone(),
            collections: card.collections.clone(),
            col_headers_draft,
            wire_items,
            has_wire,
            focused: EditorField::Title,
        }
    }

    pub fn with_slc_label(mut self, slc_label: String) -> Self {
        self.slc_label = slc_label;
        self
    }

    pub fn push_str_to_focused(&mut self, ch: &str) {
        match &self.focused {
            EditorField::Title => self.title.push_str(ch),
            EditorField::PropName(i) => {
                if let Some(p) = self.props.get_mut(*i) {
                    p.name.push_str(ch);
                }
            }
            EditorField::PropVal(i) => {
                if let Some(p) = self.props.get_mut(*i) {
                    p.value.push_str(ch);
                }
            }
            EditorField::ColCaption(ci) => {
                if let Some(col) = self.collections.get_mut(*ci) {
                    col.caption.push_str(ch);
                }
            }
            EditorField::ColHeaders(ci) => {
                if let Some(draft) = self.col_headers_draft.get_mut(*ci) {
                    draft.push_str(ch);
                    self.sync_collection_headers(*ci);
                }
            }
            EditorField::ColCell(ci, ri, ki) => {
                if let Some(col) = self.collections.get_mut(*ci)
                    && let Some(row) = col.rows.get_mut(*ri)
                    && let Some(cell) = row.get_mut(*ki)
                {
                    cell_text_mut(cell).push_str(ch);
                }
            }
            EditorField::WirePrimary(wi) => {
                if let Some(item) = self.wire_items.get_mut(*wi)
                    && let Some(s) = wire_primary_mut(item)
                {
                    s.push_str(ch);
                }
            }
            EditorField::WireSecondary(wi) => {
                if let Some(item) = self.wire_items.get_mut(*wi)
                    && let Some(s) = wire_secondary_mut(item)
                {
                    s.push_str(ch);
                }
            }
            EditorField::WireDataProp(wi) => {
                if let Some(item) = self.wire_items.get_mut(*wi)
                    && let Some(s) = wire_data_prop_mut(item)
                {
                    s.push_str(ch);
                }
            }
        }
    }

    pub fn backspace_focused(&mut self) {
        match &self.focused {
            EditorField::Title => {
                self.title.pop();
            }
            EditorField::PropName(i) => {
                if let Some(p) = self.props.get_mut(*i) {
                    p.name.pop();
                }
            }
            EditorField::PropVal(i) => {
                if let Some(p) = self.props.get_mut(*i) {
                    p.value.pop();
                }
            }
            EditorField::ColCaption(ci) => {
                if let Some(col) = self.collections.get_mut(*ci) {
                    col.caption.pop();
                }
            }
            EditorField::ColHeaders(ci) => {
                if let Some(draft) = self.col_headers_draft.get_mut(*ci) {
                    draft.pop();
                    self.sync_collection_headers(*ci);
                }
            }
            EditorField::ColCell(ci, ri, ki) => {
                if let Some(col) = self.collections.get_mut(*ci)
                    && let Some(row) = col.rows.get_mut(*ri)
                    && let Some(cell) = row.get_mut(*ki)
                {
                    cell_text_mut(cell).pop();
                }
            }
            EditorField::WirePrimary(wi) => {
                if let Some(item) = self.wire_items.get_mut(*wi)
                    && let Some(s) = wire_primary_mut(item)
                {
                    s.pop();
                }
            }
            EditorField::WireSecondary(wi) => {
                if let Some(item) = self.wire_items.get_mut(*wi)
                    && let Some(s) = wire_secondary_mut(item)
                {
                    s.pop();
                }
            }
            EditorField::WireDataProp(wi) => {
                if let Some(item) = self.wire_items.get_mut(*wi)
                    && let Some(s) = wire_data_prop_mut(item)
                {
                    s.pop();
                }
            }
        }
    }

    fn sync_collection_headers(&mut self, ci: usize) {
        let Some(col) = self.collections.get_mut(ci) else {
            return;
        };
        let Some(draft) = self.col_headers_draft.get(ci) else {
            return;
        };
        let headers: Vec<String> = draft
            .split(',')
            .map(|h| h.trim().to_string())
            .filter(|h| !h.is_empty())
            .collect();
        let n = headers.len().max(1);
        col.headers = headers;
        for row in &mut col.rows {
            if row.len() < n {
                row.resize_with(n, || CollectionCell::Text(String::new()));
            } else if row.len() > n {
                row.truncate(n);
            }
        }
    }

    fn all_fields(&self) -> Vec<EditorField> {
        let mut fields = vec![EditorField::Title];
        if self.kind == "scr" {
            for (wi, item) in self.wire_items.iter().enumerate() {
                if wire_primary_read(item).is_some() {
                    fields.push(EditorField::WirePrimary(wi));
                }
                if wire_secondary_read(item).is_some() {
                    fields.push(EditorField::WireSecondary(wi));
                }
                if wire_data_prop_read(item).is_some() {
                    fields.push(EditorField::WireDataProp(wi));
                }
            }
        } else {
            for i in 0..self.props.len() {
                fields.push(EditorField::PropName(i));
                fields.push(EditorField::PropVal(i));
            }
            for (ci, col) in self.collections.iter().enumerate() {
                fields.push(EditorField::ColCaption(ci));
                fields.push(EditorField::ColHeaders(ci));
                for (ri, row) in col.rows.iter().enumerate() {
                    for ki in 0..row.len() {
                        fields.push(EditorField::ColCell(ci, ri, ki));
                    }
                }
            }
        }
        fields
    }

    pub fn cycle_field(&mut self, forward: bool) {
        let fields = self.all_fields();
        if fields.is_empty() {
            return;
        }
        let cur = fields.iter().position(|f| f == &self.focused).unwrap_or(0);
        let next = if forward {
            (cur + 1) % fields.len()
        } else if cur == 0 {
            fields.len() - 1
        } else {
            cur - 1
        };
        self.focused = fields[next].clone();
    }

    pub fn apply_action(&mut self, action: CardEditorAction) {
        match action {
            CardEditorAction::FocusField(f) => self.focused = f,
            CardEditorAction::AddProp => {
                let idx = self.props.len();
                self.props.push(Prop {
                    name: format!("prop{}", idx + 1),
                    value: "value".to_string(),
                });
                self.focused = EditorField::PropName(idx);
            }
            CardEditorAction::RemoveProp(i) => {
                if i < self.props.len() {
                    self.props.remove(i);
                    self.focused = EditorField::Title;
                }
            }
            CardEditorAction::AddCollection => {
                let idx = self.collections.len();
                let headers = vec!["id".to_string(), "label".to_string()];
                self.col_headers_draft.push(headers.join(", "));
                self.collections.push(Collection {
                    caption: format!("items{}", idx + 1),
                    show_caption: Some(true),
                    headers,
                    rows: vec![vec![
                        CollectionCell::Text("1".into()),
                        CollectionCell::Text("Example".into()),
                    ]],
                });
                self.focused = EditorField::ColCaption(idx);
            }
            CardEditorAction::RemoveCollection(ci) => {
                if ci < self.collections.len() {
                    self.collections.remove(ci);
                    if ci < self.col_headers_draft.len() {
                        self.col_headers_draft.remove(ci);
                    }
                    self.focused = EditorField::Title;
                }
            }
            CardEditorAction::AddRow(ci) => {
                if let Some(col) = self.collections.get_mut(ci) {
                    let cols = col.headers.len().max(1);
                    let ri = col.rows.len();
                    col.rows
                        .push(vec![CollectionCell::Text(String::new()); cols]);
                    self.focused = EditorField::ColCell(ci, ri, 0);
                }
            }
            CardEditorAction::RemoveRow(ci, ri) => {
                if let Some(col) = self.collections.get_mut(ci)
                    && ri < col.rows.len()
                {
                    col.rows.remove(ri);
                    self.focused = EditorField::ColCaption(ci);
                }
            }
            CardEditorAction::AddWireHeading => {
                let idx = self.wire_items.len();
                self.wire_items.push(WireNode::Heading {
                    text: "Section".into(),
                });
                self.has_wire = true;
                self.focused = EditorField::WirePrimary(idx);
            }
            CardEditorAction::AddWireInput => {
                let idx = self.wire_items.len();
                self.wire_items.push(WireNode::Text {
                    caption: "Field".into(),
                    value: "Example".into(),
                    data_prop: "field".into(),
                    data_class: "com-data".into(),
                    readonly: None,
                });
                self.has_wire = true;
                self.focused = EditorField::WirePrimary(idx);
            }
            CardEditorAction::AddWireLabel => {
                let idx = self.wire_items.len();
                self.wire_items.push(WireNode::Label {
                    caption: "Status".into(),
                    text: "Ready".into(),
                    data_prop: "status".into(),
                    data_class: "rmo-data".into(),
                });
                self.has_wire = true;
                self.focused = EditorField::WireSecondary(idx);
            }
            CardEditorAction::AddWireButton => {
                let idx = self.wire_items.len();
                self.wire_items.push(WireNode::Button {
                    text: "Submit".into(),
                    data_prop: String::new(),
                    data_class: String::new(),
                });
                self.has_wire = true;
                self.focused = EditorField::WirePrimary(idx);
            }
            CardEditorAction::AddWireTable => {
                self.wire_items.push(WireNode::Table {
                    headers: vec![TableCell::Text("Column".into())],
                    rows: vec![vec![TableCell::Text("Value".into())]],
                });
                self.has_wire = true;
            }
            CardEditorAction::CycleWireDataClass(wi) => {
                if let Some(item) = self.wire_items.get_mut(wi) {
                    cycle_wire_data_class(item);
                }
            }
            CardEditorAction::RemoveWireItem(wi) => {
                if wi < self.wire_items.len() {
                    self.wire_items.remove(wi);
                    self.focused = EditorField::Title;
                }
            }
            CardEditorAction::MoveLane(lane) => {
                self.lane = lane;
            }
            CardEditorAction::ToggleLbaKind => {}
            CardEditorAction::Apply | CardEditorAction::Close => {}
        }
    }

    pub fn diff_events(&self, orig: &Card) -> Vec<BoardEvent> {
        let mut out = Vec::new();
        let trimmed_title = self.title.trim();
        if !trimmed_title.is_empty() && trimmed_title != orig.title {
            out.push(BoardEvent::CardRenamed {
                card_id: orig.id.clone(),
                title: trimmed_title.to_string(),
            });
        }
        if self.kind == "scr" {
            let next_wire = if self.wire_items.is_empty() && orig.wire.is_none() {
                None
            } else {
                Some(WireNode::Col {
                    children: self.wire_items.clone(),
                })
            };
            if next_wire != orig.wire {
                out.push(BoardEvent::ScreenWireSet {
                    card_id: orig.id.clone(),
                    wire: next_wire,
                });
            }
        } else {
            let clean_props: Vec<Prop> = self
                .props
                .iter()
                .filter(|p| !p.name.trim().is_empty())
                .cloned()
                .collect();
            if clean_props != orig.props {
                out.push(BoardEvent::CardPropsSet {
                    card_id: orig.id.clone(),
                    props: clean_props,
                });
            }
            if self.collections != orig.collections {
                out.push(BoardEvent::CardCollectionsSet {
                    card_id: orig.id.clone(),
                    collections: self.collections.clone(),
                });
            }
        }
        out
    }
}

fn cell_text_mut(cell: &mut CollectionCell) -> &mut String {
    match cell {
        CollectionCell::Text(s) => s,
        CollectionCell::PropVal { value, .. } => value.get_or_insert_with(String::new),
    }
}

fn wire_kind_label(node: &WireNode) -> &'static str {
    match node {
        WireNode::Heading { .. } => "Heading",
        WireNode::Label { .. } => "Label",
        WireNode::Text { .. } => "Input",
        WireNode::Date { .. } => "Date",
        WireNode::Dropdown { .. } => "Dropdown",
        WireNode::Button { .. } => "Button",
        WireNode::Span { .. } => "Span",
        WireNode::Radio { .. } => "Radio",
        WireNode::Table { .. } => "Table",
        WireNode::Area { .. } => "Area",
        WireNode::Group { .. } => "Group",
        WireNode::Row { .. } => "Row",
        WireNode::Col { .. } => "Col",
    }
}

fn wire_primary_read(node: &WireNode) -> Option<&str> {
    match node {
        WireNode::Heading { text }
        | WireNode::Button { text, .. }
        | WireNode::Span { text, .. } => Some(text.as_str()),
        WireNode::Label { caption, .. }
        | WireNode::Text { caption, .. }
        | WireNode::Date { caption, .. }
        | WireNode::Dropdown { caption, .. } => Some(caption.as_str()),
        WireNode::Area { legend, .. } | WireNode::Group { legend, .. } => Some(legend.as_str()),
        _ => None,
    }
}

fn wire_primary_mut(node: &mut WireNode) -> Option<&mut String> {
    match node {
        WireNode::Heading { text }
        | WireNode::Button { text, .. }
        | WireNode::Span { text, .. } => Some(text),
        WireNode::Label { caption, .. }
        | WireNode::Text { caption, .. }
        | WireNode::Date { caption, .. }
        | WireNode::Dropdown { caption, .. } => Some(caption),
        WireNode::Area { legend, .. } | WireNode::Group { legend, .. } => Some(legend),
        _ => None,
    }
}

fn wire_secondary_read(node: &WireNode) -> Option<&str> {
    match node {
        WireNode::Label { text, .. } => Some(text.as_str()),
        WireNode::Text { value, .. } | WireNode::Date { value, .. } => Some(value.as_str()),
        WireNode::Dropdown { selected, .. } => Some(selected.as_str()),
        _ => None,
    }
}

fn wire_secondary_mut(node: &mut WireNode) -> Option<&mut String> {
    match node {
        WireNode::Label { text, .. } => Some(text),
        WireNode::Text { value, .. } | WireNode::Date { value, .. } => Some(value),
        WireNode::Dropdown { selected, .. } => Some(selected),
        _ => None,
    }
}

fn wire_data_prop_read(node: &WireNode) -> Option<&str> {
    match node {
        WireNode::Label { data_prop, .. }
        | WireNode::Text { data_prop, .. }
        | WireNode::Date { data_prop, .. }
        | WireNode::Dropdown { data_prop, .. }
        | WireNode::Button { data_prop, .. }
        | WireNode::Span { data_prop, .. }
        | WireNode::Radio { data_prop, .. }
        | WireNode::Group { data_prop, .. } => Some(data_prop.as_str()),
        _ => None,
    }
}

fn wire_data_prop_mut(node: &mut WireNode) -> Option<&mut String> {
    match node {
        WireNode::Label { data_prop, .. }
        | WireNode::Text { data_prop, .. }
        | WireNode::Date { data_prop, .. }
        | WireNode::Dropdown { data_prop, .. }
        | WireNode::Button { data_prop, .. }
        | WireNode::Span { data_prop, .. }
        | WireNode::Radio { data_prop, .. }
        | WireNode::Group { data_prop, .. } => Some(data_prop),
        _ => None,
    }
}

fn wire_data_class_str(node: &WireNode) -> &str {
    match node {
        WireNode::Label { data_class, .. }
        | WireNode::Text { data_class, .. }
        | WireNode::Date { data_class, .. }
        | WireNode::Dropdown { data_class, .. }
        | WireNode::Button { data_class, .. }
        | WireNode::Span { data_class, .. }
        | WireNode::Radio { data_class, .. }
        | WireNode::Group { data_class, .. } => data_class.as_str(),
        _ => "",
    }
}

fn cycle_wire_data_class(node: &mut WireNode) {
    let slot = match node {
        WireNode::Label { data_class, .. }
        | WireNode::Text { data_class, .. }
        | WireNode::Date { data_class, .. }
        | WireNode::Dropdown { data_class, .. }
        | WireNode::Button { data_class, .. }
        | WireNode::Span { data_class, .. }
        | WireNode::Radio { data_class, .. }
        | WireNode::Group { data_class, .. } => data_class,
        _ => return,
    };
    *slot = match slot.as_str() {
        "" => "com-data".to_string(),
        "com-data" => "rmo-data".to_string(),
        "rmo-data" => "err-data".to_string(),
        _ => String::new(),
    };
}

pub fn render_card_editor_popover<V: Render + 'static>(
    ed: &CardEditorState,
    users: &[Lane],
    services: &[Lane],
    cx: &mut Context<V>,
    on_action: impl Fn(&mut V, CardEditorAction, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let field_box = |id: (&'static str, usize),
                     val: &str,
                     placeholder: &'static str,
                     field: EditorField,
                     focused: &EditorField,
                     cx: &mut Context<V>| {
        let is_foc = focused == &field;
        div()
            .id(id)
            .flex_1()
            .min_h(px(22.0))
            .px(px(6.0))
            .py(px(3.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(if is_foc {
                accent_border()
            } else {
                border_subtle()
            })
            .bg(if is_foc { accent_bg_soft() } else { surface_bg() })
            .text_size(px(11.0))
            .text_color(if val.is_empty() {
                text_muted()
            } else {
                text_primary()
            })
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    on_action(this, CardEditorAction::FocusField(field.clone()), window, cx);
                }),
            )
            .child(if val.is_empty() {
                placeholder.to_string()
            } else if is_foc {
                format!("{val}│")
            } else {
                val.to_string()
            })
    };

    let small_btn = |id: (&'static str, usize),
                     label: String,
                     act: CardEditorAction,
                     cx: &mut Context<V>| {
        div()
            .id(id)
            .px(px(6.0))
            .py(px(2.5))
            .rounded(px(4.0))
            .border_1()
            .border_color(border_subtle())
            .bg(surface_bg())
            .text_size(px(10.5))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(accent_fg())
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    on_action(this, act.clone(), window, cx);
                }),
            )
            .child(label)
    };

    let (hdr_bg, _body_bg) = card_colors(&ed.kind);
    let title_box = field_box(
        ("ed-title", 1),
        &ed.title,
        "Card title...",
        EditorField::Title,
        &ed.focused,
        cx,
    );

    let lane_choices: &[Lane] = if ed.kind == "scr" || ed.kind == "pro" {
        users
    } else if ed.kind == "evt" || ed.kind == "err" {
        services
    } else {
        &[]
    };
    let lane_pills: Vec<AnyElement> = lane_choices
        .iter()
        .enumerate()
        .map(|(li, lane)| {
            let active = lane.lane == ed.lane;
            let key = lane.lane.clone();
            div()
                .id(("ed-lane", li))
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(if active {
                    accent_border()
                } else {
                    border_subtle()
                })
                .bg(if active {
                    accent_bg()
                } else {
                    surface_bg()
                })
                .text_size(px(10.5))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(if active {
                    accent_fg()
                } else {
                    text_primary()
                })
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        on_action(this, CardEditorAction::MoveLane(key.clone()), window, cx);
                    }),
                )
                .child(lane.name.clone())
                .into_any_element()
        })
        .collect();

    let mut body_sections: Vec<AnyElement> = Vec::new();
    if ed.kind == "scr" {
        let mut wire_rows: Vec<AnyElement> = Vec::new();
        for (wi, item) in ed.wire_items.iter().enumerate() {
            let kind_lbl = wire_kind_label(item);
            let mut row = div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .child(
                    div()
                        .w(px(52.0))
                        .text_size(px(10.0))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(text_muted())
                        .child(kind_lbl),
                );
            if let Some(p) = wire_primary_read(item) {
                let b = field_box(
                    ("ed-wp", wi),
                    p,
                    "caption/text",
                    EditorField::WirePrimary(wi),
                    &ed.focused,
                    cx,
                );
                row = row.child(b);
            }
            if let Some(sec) = wire_secondary_read(item) {
                let b = field_box(
                    ("ed-ws", wi),
                    sec,
                    "value",
                    EditorField::WireSecondary(wi),
                    &ed.focused,
                    cx,
                );
                row = row.child(b);
            }
            if let Some(dp) = wire_data_prop_read(item) {
                let b = field_box(
                    ("ed-wdp", wi),
                    dp,
                    "data-prop",
                    EditorField::WireDataProp(wi),
                    &ed.focused,
                    cx,
                );
                row = row.child(b);
                let dc = wire_data_class_str(item);
                let dc_lbl = if dc.contains("com-data") {
                    "COM"
                } else if dc.contains("rmo-data") {
                    "RMO"
                } else if dc.contains("err-data") {
                    "ERR"
                } else {
                    "plain"
                };
                row = row.child(small_btn(
                    ("ed-wdc", wi),
                    dc_lbl.into(),
                    CardEditorAction::CycleWireDataClass(wi),
                    cx,
                ));
            }
            row = row.child(small_btn(
                ("ed-wdel", wi),
                "×".into(),
                CardEditorAction::RemoveWireItem(wi),
                cx,
            ));
            wire_rows.push(row.into_any_element());
        }
        let b_h = small_btn(("ed-add-wh", 1), "+ Heading".into(), CardEditorAction::AddWireHeading, cx);
        let b_i = small_btn(("ed-add-wi", 1), "+ Input".into(), CardEditorAction::AddWireInput, cx);
        let b_l = small_btn(("ed-add-wl", 1), "+ Label".into(), CardEditorAction::AddWireLabel, cx);
        let b_b = small_btn(("ed-add-wb", 1), "+ Button".into(), CardEditorAction::AddWireButton, cx);
        let b_t = small_btn(("ed-add-wt", 1), "+ Table".into(), CardEditorAction::AddWireTable, cx);

        body_sections.push(
            div()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(div().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::BOLD).child("Screen Wireframe"))
                .children(wire_rows)
                .child(div().flex().flex_row().flex_wrap().gap(px(4.0)).child(b_h).child(b_i).child(b_l).child(b_b).child(b_t))
                .into_any_element(),
        );
    } else {
        if ed.kind == "pro" {
            body_sections.push(
                div()
                    .p(px(7.0))
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(border_subtle())
                    .bg(surface_elevated())
                    .text_size(px(11.0))
                    .text_color(text_muted())
                    .child("Locked 2-slice PRO unit (RMO TODO -> PRO -> COM -> EVT). Adding properties turns it into a white card with the gear in the top right.")
                    .into_any_element(),
            );
        }
        let mut prop_rows: Vec<AnyElement> = Vec::new();
        for (pi, p) in ed.props.iter().enumerate() {
            let bn = field_box(("ed-pn", pi), &p.name, "name", EditorField::PropName(pi), &ed.focused, cx);
            let bv = field_box(("ed-pv", pi), &p.value, "value", EditorField::PropVal(pi), &ed.focused, cx);
            let bdel = small_btn(("ed-pdel", pi), "×".into(), CardEditorAction::RemoveProp(pi), cx);
            prop_rows.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(bn)
                    .child(bv)
                    .child(bdel)
                    .into_any_element(),
            );
        }
        let b_add_prop = small_btn(("ed-add-prop", 1), "+ Property".into(), CardEditorAction::AddProp, cx);
        body_sections.push(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .child(div().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::BOLD).child("Properties"))
                        .child(b_add_prop),
                )
                .children(prop_rows)
                .into_any_element(),
        );

        let mut col_sections: Vec<AnyElement> = Vec::new();
        for (ci, col) in ed.collections.iter().enumerate() {
            let b_cap = field_box(("ed-ccap", ci), &col.caption, "table caption", EditorField::ColCaption(ci), &ed.focused, cx);
            let hdr_str = ed.col_headers_draft.get(ci).map(String::as_str).unwrap_or("");
            let b_hdr = field_box(("ed-chdr", ci), hdr_str, "col1, col2", EditorField::ColHeaders(ci), &ed.focused, cx);
            let b_add_row = small_btn(("ed-crow-add", ci), "+ Row".into(), CardEditorAction::AddRow(ci), cx);
            let b_del_col = small_btn(("ed-cdel", ci), "× Table".into(), CardEditorAction::RemoveCollection(ci), cx);

            let mut row_elems: Vec<AnyElement> = Vec::new();
            for (ri, row) in col.rows.iter().enumerate() {
                let mut cell_elems: Vec<AnyElement> = Vec::new();
                for (ki, cell) in row.iter().enumerate() {
                    let b_c = field_box(
                        ("ed-ccell", ci * 10_000 + ri * 64 + ki),
                        cell.value_str(),
                        "val",
                        EditorField::ColCell(ci, ri, ki),
                        &ed.focused,
                        cx,
                    );
                    cell_elems.push(b_c.into_any_element());
                }
                let b_rdel = small_btn(
                    ("ed-rdel", ci * 1_000 + ri),
                    "×".into(),
                    CardEditorAction::RemoveRow(ci, ri),
                    cx,
                );
                row_elems.push(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(3.0))
                        .children(cell_elems)
                        .child(b_rdel)
                        .into_any_element(),
                );
            }

            col_sections.push(
                div()
                    .p(px(6.0))
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(border_subtle())
                    .bg(surface_elevated())
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().flex().flex_row().items_center().gap(px(4.0)).child(b_cap).child(b_add_row).child(b_del_col))
                    .child(b_hdr)
                    .children(row_elems)
                    .into_any_element(),
            );
        }

        let b_add_col = small_btn(("ed-add-col", 1), "+ Table".into(), CardEditorAction::AddCollection, cx);
        body_sections.push(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .child(div().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::BOLD).child("Collections"))
                        .child(b_add_col),
                )
                .children(col_sections)
                .into_any_element(),
        );
    }

    let b_apply = div()
        .id("ed-apply")
        .px(px(10.0))
        .py(px(4.0))
        .rounded(px(4.0))
        .bg(rgb(0x2563eb))
        .text_size(px(11.5))
        .font_weight(gpui_kit::FontWeight::BOLD)
        .text_color(rgb(0xffffff))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                on_action(this, CardEditorAction::Apply, window, cx);
            }),
        )
        .child("Apply");
    let b_close = small_btn(("ed-close", 1), "Close".into(), CardEditorAction::Close, cx);

    deferred(
        div()
            .id("card-editor-popover")
            .absolute()
            .right(px(14.0))
            .top(px(48.0))
            .w(px(460.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(popover_border())
            .bg(surface_bg())
            .text_color(text_primary())
            .shadow_lg()
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px(px(10.0))
                    .py(px(7.0))
                    .bg(hdr_bg)
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(text_primary())
                            .child(format!("Edit {} · SLC{}", ed.kind.to_uppercase(), ed.slc_label)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .child(b_apply)
                            .child(b_close),
                    ),
            )
            .child(
                div()
                    .p(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(div().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::BOLD).child("Title"))
                            .child(title_box),
                    )
                    .when(!lane_pills.is_empty(), |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap(px(4.0))
                                .child(div().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::BOLD).child("Lane:"))
                                .children(lane_pills),
                        )
                    })
                    .when(ed.kind == "evt" || ed.kind == "err", |d| {
                        let is_err = ed.kind == "err";
                        d.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(div().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::BOLD).child("Outcome:"))
                                .child(small_btn(
                                    ("ed-toggle-lba-kind", 1),
                                    if is_err { "ERR (click -> EVT)".into() } else { "EVT (click -> ERR)".into() },
                                    CardEditorAction::ToggleLbaKind,
                                    cx,
                                )),
                        )
                    })
                    .children(body_sections)
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(text_muted())
                            .child("Click any box to type · Tab cycles fields · Ctrl+V pastes · Enter applies · Esc closes"),
                    ),
            ),
    )
    .with_priority(25)
    .into_any_element()
}
