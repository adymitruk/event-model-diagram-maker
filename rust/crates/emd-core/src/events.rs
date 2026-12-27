use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prop {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CollectionCell {
    Text(String),
    PropVal {
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        value: Option<String>,
    },
}

impl CollectionCell {
    pub fn prop_name<'a>(&'a self, fallback_header: Option<&'a str>) -> &'a str {
        match self {
            CollectionCell::Text(_) => fallback_header.unwrap_or(""),
            CollectionCell::PropVal { name, .. } => name
                .as_deref()
                .filter(|s| !s.is_empty())
                .or(fallback_header)
                .unwrap_or(""),
        }
    }

    pub fn value_str(&self) -> &str {
        match self {
            CollectionCell::Text(s) => s.as_str(),
            CollectionCell::PropVal { value, .. } => value.as_deref().unwrap_or(""),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub show_caption: Option<bool>,
    #[serde(default)]
    pub headers: Vec<String>,
    #[serde(default)]
    pub rows: Vec<Vec<CollectionCell>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TableCell {
    Node(Box<WireNode>),
    CellWrapper {
        #[serde(rename = "cellType")]
        cell_type: String,
        content: Box<TableCell>,
        #[serde(default, rename = "dataClass")]
        data_class: String,
        #[serde(default, rename = "dataProp")]
        data_prop: String,
    },
    RichText {
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        value: Option<String>,
        #[serde(default, rename = "dataClass")]
        data_class: String,
        #[serde(default, rename = "dataProp")]
        data_prop: String,
    },
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSceneElement {
    /// "character" | "drawing" | "hitbox" | "map" | "floor" | "ceiling" | "wall" | "stairs"
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub label: String,
    /// Normalized 0..1000 scene coordinates
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default)]
    pub w: i32,
    #[serde(default)]
    pub h: i32,
    /// Variant/style (e.g. "hero"|"enemy"|"npc"|"jump", "hurt"|"attack"|"trigger",
    /// "right"|"left", "arc"|"crate"|"star"|"door", or polyline points `"x1,y1 x2,y2 ..."`)
    #[serde(default)]
    pub variant: String,
    #[serde(default)]
    pub data_prop: String,
    #[serde(default)]
    pub data_class: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum WireNode {
    #[serde(rename = "gameScene", rename_all = "camelCase")]
    GameScene {
        #[serde(default)]
        title: String,
        #[serde(default)]
        elements: Vec<GameSceneElement>,
    },
    #[serde(rename = "col")]
    Col {
        #[serde(default)]
        children: Vec<WireNode>,
    },
    #[serde(rename = "row")]
    Row {
        #[serde(default)]
        align: String,
        #[serde(default)]
        children: Vec<WireNode>,
    },
    #[serde(rename = "area")]
    Area {
        #[serde(default)]
        legend: String,
        #[serde(default)]
        children: Vec<WireNode>,
    },
    #[serde(rename = "group", rename_all = "camelCase")]
    Group {
        #[serde(default)]
        legend: String,
        #[serde(default)]
        data_prop: String,
        #[serde(default)]
        data_class: String,
        #[serde(default)]
        children: Vec<WireNode>,
    },
    #[serde(rename = "heading")]
    Heading {
        #[serde(default)]
        text: String,
    },
    #[serde(rename = "label", rename_all = "camelCase")]
    Label {
        #[serde(default)]
        caption: String,
        #[serde(default)]
        text: String,
        #[serde(default)]
        data_prop: String,
        #[serde(default)]
        data_class: String,
    },
    #[serde(rename = "text", rename_all = "camelCase")]
    Text {
        #[serde(default)]
        caption: String,
        #[serde(default)]
        value: String,
        #[serde(default)]
        data_prop: String,
        #[serde(default)]
        data_class: String,
        #[serde(default)]
        readonly: Option<bool>,
    },
    #[serde(rename = "date", rename_all = "camelCase")]
    Date {
        #[serde(default)]
        caption: String,
        #[serde(default)]
        value: String,
        #[serde(default)]
        data_prop: String,
        #[serde(default)]
        data_class: String,
        #[serde(default)]
        readonly: Option<bool>,
    },
    #[serde(rename = "dropdown", rename_all = "camelCase")]
    Dropdown {
        #[serde(default)]
        caption: String,
        #[serde(default)]
        options: Vec<String>,
        #[serde(default)]
        selected: String,
        #[serde(default)]
        data_prop: String,
        #[serde(default)]
        data_class: String,
    },
    #[serde(rename = "radio", rename_all = "camelCase")]
    Radio {
        #[serde(default)]
        label: Option<Box<TableCell>>,
        #[serde(default)]
        name: String,
        #[serde(default)]
        value: Option<String>,
        #[serde(default)]
        checked: bool,
        #[serde(default)]
        data_prop: String,
        #[serde(default)]
        data_class: String,
    },
    #[serde(rename = "span", rename_all = "camelCase")]
    Span {
        #[serde(default)]
        text: String,
        #[serde(default)]
        data_prop: String,
        #[serde(default)]
        data_class: String,
    },
    #[serde(rename = "button", rename_all = "camelCase")]
    Button {
        #[serde(default)]
        text: String,
        #[serde(default)]
        data_prop: String,
        #[serde(default)]
        data_class: String,
    },
    #[serde(rename = "table")]
    Table {
        #[serde(default)]
        headers: Vec<TableCell>,
        #[serde(default)]
        rows: Vec<Vec<TableCell>>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GwtCard {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub props: Vec<Prop>,
    #[serde(default)]
    pub collections: Vec<Collection>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BoardEvent {
    BoardTitleSet {
        #[serde(default)]
        title: String,
    },
    UserAdded {
        #[serde(default)]
        name: String,
        #[serde(default)]
        lane: Option<String>,
    },
    ServiceAdded {
        #[serde(default)]
        name: String,
        #[serde(default)]
        lane: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    LaneRenamed {
        #[serde(default)]
        band: String,
        #[serde(default)]
        lane: String,
        #[serde(default)]
        name: String,
    },
    WorkflowAdded {
        #[serde(default)]
        goal: String,
    },
    #[serde(rename_all = "camelCase")]
    WorkflowRenamed {
        #[serde(default)]
        wfl_index: usize,
        #[serde(default)]
        goal: String,
    },
    #[serde(rename_all = "camelCase")]
    SliceAdded {
        #[serde(default)]
        wfl_index: Option<usize>,
        #[serde(default)]
        slice_type: Option<String>,
        #[serde(default)]
        at: Option<usize>,
        #[serde(default)]
        auto_placeholder: Option<bool>,
    },
    SliceRemoved {
        slc: usize,
    },
    #[serde(rename_all = "camelCase")]
    CardAdded {
        #[serde(default)]
        id: Option<String>,
        #[serde(default)]
        slc: Option<usize>,
        #[serde(default)]
        band: Option<String>,
        #[serde(default)]
        lane: Option<String>,
        #[serde(default)]
        kind: Option<String>,
        #[serde(default)]
        title: String,
        #[serde(default)]
        props: Vec<Prop>,
        #[serde(default)]
        collections: Vec<Collection>,
        #[serde(default)]
        wire: Option<WireNode>,
        #[serde(default)]
        emd_gwt_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    CardRemoved {
        card_id: String,
    },
    #[serde(rename_all = "camelCase")]
    CardRenamed {
        card_id: String,
        #[serde(default)]
        title: String,
    },
    #[serde(rename_all = "camelCase")]
    EventRenamed {
        #[serde(default)]
        card_id: Option<String>,
        #[serde(default)]
        old_title: String,
        #[serde(default)]
        new_title: String,
        #[serde(default = "default_true")]
        propagate: bool,
    },
    #[serde(rename_all = "camelCase")]
    PropertyRenamed {
        #[serde(default)]
        card_id: String,
        #[serde(default)]
        old_name: String,
        #[serde(default)]
        new_name: String,
        #[serde(default)]
        propagated: bool,
    },
    #[serde(rename_all = "camelCase")]
    CardMovedLane {
        card_id: String,
        #[serde(default)]
        lane: String,
    },
    #[serde(rename_all = "camelCase")]
    CardPropsSet {
        card_id: String,
        #[serde(default)]
        props: Vec<Prop>,
    },
    #[serde(rename_all = "camelCase")]
    CardCollectionsSet {
        card_id: String,
        #[serde(default)]
        collections: Vec<Collection>,
    },
    #[serde(rename_all = "camelCase")]
    ScreenWireSet {
        card_id: String,
        #[serde(default)]
        wire: Option<WireNode>,
    },
    MapAdded {
        #[serde(default)]
        slc: usize,
        #[serde(default)]
        text: String,
    },
    #[serde(rename_all = "camelCase")]
    JoinAdded {
        from_id: String,
        to_id: String,
    },
    #[serde(rename_all = "camelCase")]
    JoinsSet {
        target_id: String,
        #[serde(default)]
        source_ids: Vec<String>,
    },
    #[serde(rename_all = "camelCase")]
    GwtTimelineAdded {
        #[serde(default)]
        slc: Option<usize>,
        #[serde(default)]
        id: Option<String>,
        #[serde(default)]
        is_emd: bool,
        #[serde(default)]
        rmo_id: Option<String>,
        #[serde(default)]
        cards: Vec<GwtCard>,
    },
    BoardSnapshotRecorded {
        #[serde(default)]
        html: String,
    },
}

impl BoardEvent {
    pub fn type_name(&self) -> &'static str {
        match self {
            BoardEvent::BoardTitleSet { .. } => "BoardTitleSet",
            BoardEvent::UserAdded { .. } => "UserAdded",
            BoardEvent::ServiceAdded { .. } => "ServiceAdded",
            BoardEvent::LaneRenamed { .. } => "LaneRenamed",
            BoardEvent::WorkflowAdded { .. } => "WorkflowAdded",
            BoardEvent::WorkflowRenamed { .. } => "WorkflowRenamed",
            BoardEvent::SliceAdded { .. } => "SliceAdded",
            BoardEvent::SliceRemoved { .. } => "SliceRemoved",
            BoardEvent::CardAdded { .. } => "CardAdded",
            BoardEvent::CardRemoved { .. } => "CardRemoved",
            BoardEvent::CardRenamed { .. } => "CardRenamed",
            BoardEvent::EventRenamed { .. } => "EventRenamed",
            BoardEvent::PropertyRenamed { .. } => "PropertyRenamed",
            BoardEvent::CardMovedLane { .. } => "CardMovedLane",
            BoardEvent::CardPropsSet { .. } => "CardPropsSet",
            BoardEvent::CardCollectionsSet { .. } => "CardCollectionsSet",
            BoardEvent::ScreenWireSet { .. } => "ScreenWireSet",
            BoardEvent::MapAdded { .. } => "MapAdded",
            BoardEvent::JoinAdded { .. } => "JoinAdded",
            BoardEvent::JoinsSet { .. } => "JoinsSet",
            BoardEvent::GwtTimelineAdded { .. } => "GwtTimelineAdded",
            BoardEvent::BoardSnapshotRecorded { .. } => "BoardSnapshotRecorded",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredEvent {
    pub seq: u64,
    #[serde(flatten)]
    pub event: BoardEvent,
}

pub fn describe_event(ev: &BoardEvent) -> String {
    match ev {
        BoardEvent::BoardTitleSet { title } => format!("Title: {title}"),
        BoardEvent::UserAdded { name, .. } => format!("Add user: {name}"),
        BoardEvent::ServiceAdded { name, .. } => format!("Add service: {name}"),
        BoardEvent::WorkflowAdded { goal } => format!("Add workflow: {goal}"),
        BoardEvent::WorkflowRenamed { goal, .. } => format!("Rename workflow: {goal}"),
        BoardEvent::LaneRenamed { name, .. } => format!("Rename lane: {name}"),
        BoardEvent::SliceAdded { slice_type, .. } => match slice_type.as_deref() {
            Some(t) if !t.is_empty() => format!("Add slice ({})", t.to_uppercase()),
            _ => "Add slice".to_string(),
        },
        BoardEvent::SliceRemoved { slc } => format!("Remove SLC{slc}"),
        BoardEvent::CardAdded { kind, title, .. } => {
            format!(
                "Add {} {}",
                kind.as_deref().unwrap_or("").to_uppercase(),
                title
            )
        }
        BoardEvent::CardRemoved { card_id } => format!("Remove card {card_id}"),
        BoardEvent::CardRenamed { title, .. } => format!("Rename card: {title}"),
        BoardEvent::EventRenamed { new_title, .. } => format!("Rename event: {new_title}"),
        BoardEvent::PropertyRenamed {
            old_name,
            new_name,
            propagated,
            ..
        } => {
            if *propagated {
                format!("Rename property everywhere: {old_name} → {new_name}")
            } else {
                format!("Rename property: {old_name} → {new_name}")
            }
        }
        BoardEvent::CardMovedLane { lane, .. } => format!("Move card to {lane}"),
        BoardEvent::CardPropsSet { card_id, .. } => format!("Set properties on {card_id}"),
        BoardEvent::CardCollectionsSet { card_id, .. } => {
            format!("Set collections on {card_id}")
        }
        BoardEvent::ScreenWireSet { card_id, .. } => format!("Build screen {card_id}"),
        BoardEvent::MapAdded { slc, .. } => format!("Add MAP (SLC{slc})"),
        BoardEvent::JoinAdded { from_id, to_id } => format!("Join {from_id} → {to_id}"),
        BoardEvent::JoinsSet { target_id, .. } => format!("Update joins → {target_id}"),
        BoardEvent::GwtTimelineAdded { slc, is_emd, .. } => {
            let prefix = if *is_emd { "Add EMD GWT" } else { "Add GWT" };
            format!("{prefix} (SLC{})", slc.unwrap_or(1))
        }
        BoardEvent::BoardSnapshotRecorded { .. } => "Edit board".to_string(),
    }
}

fn default_true() -> bool {
    true
}
