pub mod analyzer;
pub mod ast;
pub mod events;
pub mod export;
pub mod history;
pub mod html;
pub mod refactor;
pub mod replay;
pub mod state;
pub mod store;
pub mod trace;

pub use analyzer::{AnalysisIssue, AnalysisReport, analyze_board};
pub use ast::state_to_emd_markdown;
pub use events::{
    BoardEvent, Collection, GameSceneElement, GwtCard, Prop, StoredEvent, TableCell, WireNode,
    describe_event,
};
pub use export::{
    ExportCard, ExportFlow, ExportGwt, ExportLane, ExportMap, ExportModel, ExportWfl,
    build_export_model, export_drawio_xml, export_excalidraw_clipboard_json,
    export_lucid_clipboard_html, export_lucid_standard_json, export_lucid_zip, export_mermaid,
    export_miro_csv, export_miro_tsv, export_pptx, export_svg,
};
pub use history::{EventHistory, HistoryHead};
pub use html::{render_standalone_html, render_state_to_board_html};
pub use refactor::{
    BoardSearchMatch, PropertyRenamePlan, SearchMatchKind, analyze_property_rename,
    rename_prop_in_collections, rename_prop_in_map_text, rename_prop_in_wire,
    search_board_state,
};
pub use replay::{ReplayStep, RmoFamilyReplay, RmoReplayIndex};
pub use state::{
    BitSet, BoardState, Card, CorridorPlan, EventLog, Interner, JoinPair, ProPair, Sym, UbaGapMode,
};
#[cfg(not(target_arch = "wasm32"))]
pub use store::FlatFileEventStore;
pub use store::{
    events_to_json, extract_embedded_events_from_html, history_to_v2_json, parse_events_json,
    parse_history_json,
};
pub use trace::{PropGraph, PropSite, PropTraceResult, parse_map_note, same_title_instances};
