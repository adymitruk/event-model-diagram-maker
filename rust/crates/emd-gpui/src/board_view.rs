use crate::ai_chat::{
    AiCapabilities, AiChatMsg, AiChatState, AiDrawerAction, AiFocusField, AiLocalWorkerMsg,
    AiMsgRole, AiProvider, AiSubPanel, AiToolCall, AiWorkerResult, PendingEditApproval,
    build_provider_request, build_system_prompt, build_tool_definitions, is_edit_tool_name,
    ollama_base_host_port, paint_chat_icon, render_ai_drawer, spawn_ai_request, spawn_ollama_pull,
    spawn_ollama_tags,
};
use crate::connectors_view::{
    HighlightFilter, PortShaft, paint_band_canvas, paint_branch_icon, paint_burger_icon,
    paint_export_icon, paint_flex_scrub_canvas, paint_pin_icon, paint_ports_gap_fixed,
    paint_ports_gap_flex, paint_pro_gear_full, paint_pro_gear_half_dock, paint_search_icon,
    paint_settings_gear_icon, paint_vertical_riser, paint_wfl_arrow,
};
use crate::inline_edit::{
    EditTarget, InlineCardAction, InlineEdit, append_wire_node, apply_wire_slot_edit,
    cycle_wire_data_class_at, remove_wire_node_at, render_editable_card_body,
    render_editable_game_scene, render_editable_wireframe, render_target_text,
};
use crate::mcp_bridge::McpBridgeHandle;
use crate::modules::ModuleRegistry;
use crate::popovers::{
    AstAction, AstViewerState, ExportAction, MERGE_POPOUT_LIST_MAX_H, MERGE_POPOUT_LIST_PAD,
    MERGE_POPOUT_ROW_H, MergePopoutItem, SettingsAction, SettingsViewData, collect_clipped_cues,
    merge_popout_edge_velocity, merge_popout_rect, render_analyzer_popover, render_ast_popover,
    render_clipped_end_cues, render_export_popover, render_help_popover, render_merge_popout,
    render_module_help_popover, render_settings_popover, render_unlock_bar, word_bounds_at,
};
use crate::rmo_scrubber::{
    ActiveReplay, paint_clock_icon, render_card_data_body_interactive, render_rmo_scrubber,
    render_rmo_snapshot_body,
};
use crate::text_edit::TextEditBuffer;
use crate::theme::{
    ThemeMode, accent_bg, accent_bg_soft, accent_border, accent_fg, board_bg, border_subtle,
    card_colors, divider_color, emd_gwt_bg, emd_gwt_border, emd_gwt_label, err_bg, err_hdr,
    is_dark_mode, map_bg, map_fg, popover_border, prop_hot_border, rmo_bg, rmo_hdr, set_dark_mode,
    surface_bg, surface_chrome, surface_elevated, surface_glass, surface_muted, text_muted,
    text_primary, wfl_blue,
};
use crate::wireframe::render_wireframe_interactive;
use emd_core::state::kebab;
#[cfg(target_arch = "wasm32")]
use emd_core::parse_history_json;
use emd_core::{
    AnalysisReport, BitSet, BoardEvent, BoardSearchMatch, BoardState, Card, Collection,
    EventHistory, EventLog, GwtCard, Prop, PropGraph, RmoReplayIndex, SearchMatchKind, UbaGapMode,
    WireNode, analyze_board, analyze_property_rename, build_export_model, describe_event,
    events_to_json, export_drawio_xml, export_excalidraw_clipboard_json,
    export_lucid_clipboard_html, export_lucid_zip, export_mermaid, export_miro_csv,
    export_miro_tsv, export_pptx, export_svg, history_to_v2_json, render_standalone_html, render_state_to_board_html, same_title_instances,
    search_board_state, state_to_emd_markdown,
};
use emd_layout::{BoardLayout, ConnectorBand, LayoutConfig, Rect, estimate_gwt_card_size};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Bounds, ClipboardItem, CursorStyle, Context, ElementInputHandler, EntityInputHandler, FocusHandle,
    Focusable, InteractiveElement, IntoElement, KeyDownEvent, KeyUpEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Render, ScrollDelta, ScrollEvent,
    StatefulInteractiveElement, Styled, TouchPhase, UTF16Selection, Window, canvas, deferred, div,
    hsla, px, rgb,
};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::{Range, RangeInclusive};
use std::path::PathBuf;
use std::rc::Rc;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[cfg(not(target_arch = "wasm32"))]
fn now_us(start: Instant) -> u128 {
    start.elapsed().as_micros()
}

#[cfg(not(target_arch = "wasm32"))]
type LayoutTimer = Instant;
#[cfg(target_arch = "wasm32")]
type LayoutTimer = ();

#[inline]
fn start_timer() -> LayoutTimer {
    #[cfg(not(target_arch = "wasm32"))]
    {
        Instant::now()
    }
    #[cfg(target_arch = "wasm32")]
    {
        ()
    }
}

#[inline]
fn finish_timer_us(timer: LayoutTimer) -> u128 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        now_us(timer)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = timer;
        0
    }
}

#[cfg(not(target_arch = "wasm32"))]
use emd_core::FlatFileEventStore;

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

const HEADER_BAR_H: f32 = 40.0;

#[derive(Debug, Clone, Default)]
pub struct BoardLaunchOptions {
    pub initial_events: Vec<BoardEvent>,
    pub initial_history: Option<EventHistory>,
    pub store_dir: Option<PathBuf>,
    pub modules_dir: Option<PathBuf>,
    pub store_label: Option<String>,
    pub mcp_url: Option<String>,
    pub web_storage_key: Option<String>,
    pub emd_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum FocusTarget {
    Card { card_idx: usize },
    Prop { card_idx: usize, prop: String, value: String },
    Map { slc: usize },
    Connector { join_idxs: Vec<usize>, is_horizontal: bool },
}

#[derive(Debug, Clone, Copy)]
enum ExportKind {
    Markdown,
    Html,
    EventsJson,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScrollbarAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy)]
struct ScrollbarDrag {
    axis: ScrollbarAxis,
    start_mouse: f32,
    start_scroll: f32,
    usable: f32,
    max_scroll: f32,
}

fn update_replay_scroll_latch(latched: bool, phase: TouchPhase, replay_active: bool) -> bool {
    if replay_active {
        match phase {
            TouchPhase::Started => true,
            TouchPhase::Ended | TouchPhase::Cancelled => false,
            TouchPhase::Moved => latched,
        }
    } else {
        match phase {
            TouchPhase::Started | TouchPhase::Ended | TouchPhase::Cancelled => false,
            TouchPhase::Moved => latched,
        }
    }
}

#[derive(Clone)]
enum PendingClickAction {
    ClearBoardFocus,
    ToggleLock(FocusTarget),
    BandClick { upper: bool, pos_x: f32, pos_y: f32 },
}

#[derive(Clone)]
struct MergePopoutState {
    join_idxs: Vec<usize>,
    sorted_join_idxs: Vec<usize>,
    anchor: (f32, f32),
    hovered_join: Option<usize>,
    pointer_in_popout: bool,
    pinned: bool,
    scroll_y: f32,
    max_scroll: f32,
    popout_rect: Rc<Cell<(f32, f32, f32, f32)>>,
    list_screen_y: Rc<Cell<f32>>,
    list_screen_h: Rc<Cell<f32>>,
    scroll_keepalive: bool,
    autoscroll_active: bool,
    autoscroll_gen: u64,
}

impl MergePopoutState {
    fn contains_window_point(&self, x: f32, y: f32) -> bool {
        let (rx, ry, rw, rh) = self.popout_rect.get();
        rw > 1.0 && rh > 1.0 && x >= rx && x <= rx + rw && y >= ry && y <= ry + rh
    }
}

pub struct EmdBoardView {
    #[cfg(not(target_arch = "wasm32"))]
    store: Option<FlatFileEventStore>,
    #[cfg(not(target_arch = "wasm32"))]
    store_dir: Option<PathBuf>,
    #[cfg(target_arch = "wasm32")]
    web_storage_key: Option<String>,
    store_label: String,
    history: EventHistory,
    cursor: usize,
    state: BoardState,
    replay_index: RmoReplayIndex,
    prop_graph: PropGraph,
    layout: BoardLayout,
    config: LayoutConfig,
    scroll_x: f32,
    scroll_y: f32,
    viewport_w: f32,
    viewport_h: f32,
    focus_fade: f32,
    theme_mode: ThemeMode,
    hover_connectors: bool,
    hover_values: bool,
    hover_cards: bool,
    clipped_ends_cue: bool,
    hover_delay_ms: u32,
    modules: ModuleRegistry,
    emd_only: bool,
    editing: bool,
    inline_edit: Option<InlineEdit>,
    connect_picker_card_id: Option<String>,
    history_open: bool,
    history_list_open: bool,
    history_heads_open: bool,
    history_dragging: bool,
    history_scrub_accum: f32,
    pop_scrub_bounds: Rc<Cell<(f32, f32)>>,
    virtual_keyboard_active: bool,
    settings_open: bool,
    help_open: bool,
    ast_open: bool,
    export_open: bool,
    analyzer_open: bool,
    module_help_open: Option<usize>,
    analysis: AnalysisReport,
    mcp_bridge: Option<McpBridgeHandle>,
    mcp_connected_last: bool,
    mcp_url: Option<String>,
    ai_chat: AiChatState,
    ai_rx: Option<std::sync::mpsc::Receiver<AiWorkerResult>>,
    ai_local_rx: Option<std::sync::mpsc::Receiver<AiLocalWorkerMsg>>,
    ast_state: AstViewerState,
    search_open: bool,
    search_focused: bool,
    search_buf: TextEditBuffer,
    search_matches: Vec<BoardSearchMatch>,
    search_idx: usize,
    search_owns_lock: bool,
    search_rename_open: bool,
    search_rename_focused: bool,
    search_rename_buf: TextEditBuffer,
    header_open: bool,
    header_pinned: bool,
    header_opened_by_hover: bool,
    header_dismissed_top: bool,
    last_window_mouse_x: f32,
    last_window_mouse_y: f32,
    hud_tooltip: Option<String>,
    export_toast: Option<String>,
    active_replay: Option<ActiveReplay>,
    replay_scroll_latch: bool,
    lock_target: Option<FocusTarget>,
    lock_instances: Vec<usize>,
    lock_instance_idx: usize,
    hover_target: Option<FocusTarget>,
    hover_card_raw: Option<usize>,
    hover_gen: u64,
    hover_pointer: (f32, f32),
    hover_connector_y: Option<f32>,
    merge_popout: Option<MergePopoutState>,
    merge_popout_gen: u64,
    last_revealed_end: HashMap<Vec<usize>, usize>,
    panning: bool,
    pan_last: (f32, f32),
    pan_press: Option<(f32, f32)>,
    pan_moved: bool,
    pending_click: Option<PendingClickAction>,
    space_held: bool,
    scrollbar_drag: Option<ScrollbarDrag>,
    h_track_bounds: Rc<Cell<(f32, f32)>>,
    v_track_bounds: Rc<Cell<(f32, f32)>>,
    initial_focus_done: bool,
    last_layout_us: u128,
    focus_handle: FocusHandle,
}

impl EmdBoardView {
    pub fn new(opts: BoardLaunchOptions, cx: &mut Context<Self>) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let store_dir = opts.store_dir.clone();
        #[cfg(not(target_arch = "wasm32"))]
        let (store, history, store_label) = if let Some(dir) = opts.store_dir {
            let mut st = FlatFileEventStore::open(&dir).expect("open flat-file event store");
            let mut loaded = st.load_history().expect("load flat-file history");
            let seed_hist = opts
                .initial_history
                .unwrap_or_else(|| EventHistory::from_events(opts.initial_events));
            if loaded.active_log().is_empty() && !seed_hist.active_log().is_empty() {
                st.persist_history_seed(&seed_hist)
                    .expect("seed flat-file event store");
                loaded = seed_hist;
            }
            let lbl = opts
                .store_label
                .unwrap_or_else(|| dir.display().to_string());
            (Some(st), loaded, lbl)
        } else {
            let hist = opts
                .initial_history
                .unwrap_or_else(|| EventHistory::from_events(opts.initial_events));
            let lbl = opts
                .store_label
                .unwrap_or_else(|| "in-memory stream".to_string());
            (None, hist, lbl)
        };

        #[cfg(target_arch = "wasm32")]
        let web_storage_key = opts.web_storage_key.clone();
        #[cfg(target_arch = "wasm32")]
        let (history, store_label) = (
            opts.initial_history
                .unwrap_or_else(|| EventHistory::from_events(opts.initial_events)),
            opts.store_label.unwrap_or_else(|| "browser storage".to_string()),
        );

        let mut modules = ModuleRegistry::discover_and_load(opts.modules_dir.as_deref());
        if opts.emd_only {
            for m in &mut modules.modules {
                if matches!(m.id.as_str(), "edit" | "ai" | "mcp") {
                    m.enabled = false;
                }
            }
        }
        let cursor = history.active_log().len();
        let state = history.active_log().current_state().clone();
        let config = LayoutConfig::default();
        let t0 = start_timer();
        let replay_index = RmoReplayIndex::build(&state);
        let prop_graph = PropGraph::build(&state);
        let layout = BoardLayout::compute(&state, &replay_index, &config);
        let analysis = analyze_board(&state);
        let last_layout_us = finish_timer_us(t0);
        let mcp_url = opts.mcp_url.clone();
        let mcp_bridge = if modules.is_enabled("mcp") {
            let caps = crate::mcp_bridge::McpCapabilities {
                edit: true,
                analyzer: modules.is_enabled("analyzer"),
                ai: modules.is_enabled("ai"),
            };
            let url = mcp_url
                .clone()
                .unwrap_or_else(McpBridgeHandle::configured_url);
            if !url.trim().is_empty() {
                Some(McpBridgeHandle::start_with_url_and_caps(
                    url,
                    state.title.clone(),
                    caps,
                ))
            } else {
                None
            }
        } else {
            None
        };
        let mcp_connected_last = mcp_bridge.as_ref().is_some_and(|b| b.is_connected());
        let has_mcp_target = mcp_url.as_deref().is_some_and(|s| !s.trim().is_empty())
            || mcp_bridge.is_some();
        let initial_editing = !opts.emd_only
            && (cursor == 0 || state.slices == 0)
            && modules.is_enabled("edit")
            && !has_mcp_target;

        #[cfg(target_arch = "wasm32")]
        let initial_theme = match crate::web_io::storage_get("emd:v2:theme").as_deref() {
            Some("light") => ThemeMode::Light,
            Some("dark") => ThemeMode::Dark,
            _ => ThemeMode::System,
        };
        #[cfg(not(target_arch = "wasm32"))]
        let initial_theme = ThemeMode::System;

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(40))
                    .await;
                let keep_going = this
                    .update(cx, |this, cx| {
                        this.poll_mcp_bridge(cx);
                        this.poll_ai_worker(cx);
                        #[cfg(target_arch = "wasm32")]
                        this.poll_web_commands(cx);
                    })
                    .is_ok();
                if !keep_going {
                    break;
                }
            }
        })
        .detach();

        #[cfg(target_arch = "wasm32")]
        crate::web_io::notify_board_state(
            &state,
            &analysis,
            initial_editing,
            cursor,
            mcp_connected_last,
        );

        Self {
            #[cfg(not(target_arch = "wasm32"))]
            store,
            #[cfg(not(target_arch = "wasm32"))]
            store_dir,
            #[cfg(target_arch = "wasm32")]
            web_storage_key,
            store_label,
            history,
            cursor,
            state,
            replay_index,
            prop_graph,
            layout,
            config,
            scroll_x: 0.0,
            scroll_y: 0.0,
            viewport_w: 1280.0,
            viewport_h: 820.0,
            focus_fade: 0.2,
            theme_mode: initial_theme,
            hover_connectors: true,
            hover_values: true,
            hover_cards: true,
            clipped_ends_cue: true,
            hover_delay_ms: 0,
            modules,
            emd_only: opts.emd_only,
            editing: initial_editing,
            inline_edit: None,
            connect_picker_card_id: None,
            history_open: false,
            history_list_open: false,
            history_heads_open: false,
            history_dragging: false,
            history_scrub_accum: 0.0,
            pop_scrub_bounds: Rc::new(Cell::new((0.0, 0.0))),
            virtual_keyboard_active: false,
            settings_open: false,
            help_open: false,
            ast_open: false,
            export_open: false,
            analyzer_open: false,
            module_help_open: None,
            analysis,
            mcp_bridge,
            mcp_connected_last,
            mcp_url,
            ai_chat: AiChatState::default(),
            ai_rx: None,
            ai_local_rx: None,
            ast_state: AstViewerState::default(),
            search_open: false,
            search_focused: false,
            search_buf: TextEditBuffer::new(String::new()),
            search_matches: Vec::new(),
            search_idx: 0,
            search_owns_lock: false,
            search_rename_open: false,
            search_rename_focused: false,
            search_rename_buf: TextEditBuffer::new(String::new()),
            header_open: false,
            header_pinned: false,
            header_opened_by_hover: false,
            header_dismissed_top: false,
            last_window_mouse_x: 0.0,
            last_window_mouse_y: 0.0,
            hud_tooltip: None,
            export_toast: None,
            active_replay: None,
            replay_scroll_latch: false,
            lock_target: None,
            lock_instances: Vec::new(),
            lock_instance_idx: 0,
            hover_target: None,
            hover_card_raw: None,
            hover_gen: 0,
            hover_pointer: (0.0, 0.0),
            hover_connector_y: None,
            merge_popout: None,
            merge_popout_gen: 0,
            last_revealed_end: HashMap::new(),
            panning: false,
            pan_last: (0.0, 0.0),
            pan_press: None,
            pan_moved: false,
            pending_click: None,
            space_held: false,
            scrollbar_drag: None,
            h_track_bounds: Rc::new(Cell::new((0.0, 0.0))),
            v_track_bounds: Rc::new(Cell::new((0.0, 0.0))),
            initial_focus_done: false,
            last_layout_us,
            focus_handle: cx.focus_handle(),
        }
    }

    fn recompute_layout(&mut self) {
        let t0 = start_timer();
        self.replay_index = RmoReplayIndex::build(&self.state);
        self.prop_graph = PropGraph::build(&self.state);
        self.layout = BoardLayout::compute(&self.state, &self.replay_index, &self.config);
        self.analysis = analyze_board(&self.state);
        if let Some(b) = &self.mcp_bridge {
            b.update_title(self.state.title.clone());
        }
        self.last_layout_us = finish_timer_us(t0);
        if self.search_open && !self.search_buf.text.trim().is_empty() {
            self.search_matches = search_board_state(&self.state, &self.search_buf.text);
            if self.search_matches.is_empty() {
                self.search_idx = 0;
            } else {
                self.search_idx = self.search_idx.min(self.search_matches.len() - 1);
            }
        }
        self.clamp_scroll();
        #[cfg(target_arch = "wasm32")]
        self.notify_web_state();
    }

    #[cfg(target_arch = "wasm32")]
    fn notify_web_state(&self) {
        crate::web_io::notify_board_state(
            &self.state,
            &self.analysis,
            self.editing,
            self.cursor,
            self.mcp_bridge.as_ref().is_some_and(|b| b.is_connected()),
        );
    }

    #[cfg(target_arch = "wasm32")]
    fn apply_web_history(&mut self, history: EventHistory, cx: &mut Context<Self>) {
        self.history = history;
        self.cursor = self.active_log().len();
        self.state = self.active_log().current_state().clone();
        self.scroll_x = 0.0;
        self.scroll_y = 0.0;
        self.inline_edit = None;
        self.connect_picker_card_id = None;
        self.history_open = false;
        self.history_list_open = false;
        self.history_heads_open = false;
        self.history_dragging = false;
        self.settings_open = false;
        self.help_open = false;
        self.ast_open = false;
        self.export_open = false;
        self.analyzer_open = false;
        self.module_help_open = None;
        self.active_replay = None;
        self.lock_target = None;
        self.lock_instances.clear();
        self.hover_target = None;
        self.hover_gen = self.hover_gen.wrapping_add(1);
        let has_mcp = self
            .mcp_url
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
            || self.mcp_bridge.is_some();
        self.editing = !self.emd_only
            && (self.cursor == 0 || self.state.slices == 0)
            && self.modules.is_enabled("edit")
            && !has_mcp;
        self.persist_web_history();
        self.recompute_layout();
        cx.notify();
    }

    #[cfg(target_arch = "wasm32")]
    fn poll_web_commands(&mut self, cx: &mut Context<Self>) {
        let cmds = crate::web_io::drain_commands();
        if cmds.is_empty() {
            return;
        }
        for cmd in cmds {
            match cmd {
                crate::web_io::WebCommand::LoadHistoryJson(json) => {
                    match parse_history_json(&json) {
                        Ok(hist) => self.apply_web_history(hist, cx),
                        Err(e) => {
                            self.export_toast = Some(format!("Invalid board JSON: {e}"));
                            cx.notify();
                        }
                    }
                }
                crate::web_io::WebCommand::SetEditing(on) => {
                    if on
                        && !self.emd_only
                        && !self.modules.is_enabled("edit")
                        && let Some(idx) = self.modules.modules.iter().position(|m| m.id == "edit")
                    {
                        self.modules.toggle(idx);
                    }
                    self.editing = !self.emd_only && on && self.modules.is_enabled("edit");
                    if !self.editing {
                        self.commit_inline_edit(cx);
                        self.connect_picker_card_id = None;
                    } else {
                        self.lock_target = None;
                        self.clear_hover_state();
                        self.active_replay = None;
                    }
                    self.notify_web_state();
                    cx.notify();
                }
                crate::web_io::WebCommand::SetAiChatOpen(open) => {
                    if open
                        && !self.emd_only
                        && !self.modules.is_enabled("ai")
                        && let Some(idx) = self.modules.modules.iter().position(|m| m.id == "ai")
                    {
                        self.modules.toggle(idx);
                    }
                    self.ai_chat.open = !self.emd_only && open && self.modules.is_enabled("ai");
                    if self.ai_chat.open {
                        self.ai_chat.focus_field = Some(AiFocusField::Composer);
                        self.clear_hover_state();
                    } else {
                        self.ai_chat.focus_field = None;
                    }
                    cx.notify();
                }
                crate::web_io::WebCommand::PinchZoom {
                    factor,
                    center_x,
                    center_y,
                    pan_dx,
                    pan_dy,
                } => {
                    let next_scale = (self.config.scale * factor).clamp(0.2, 3.0);
                    self.zoom_at_point(next_scale, center_x, center_y, pan_dx, pan_dy);
                    cx.notify();
                }
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn persist_web_history(&self) {
        if let Some(key) = &self.web_storage_key {
            let json = history_to_v2_json(&self.history);
            crate::web_io::storage_set(key, &json);
        }
    }

    fn request_open_workbench(&mut self, action: &str, cx: &mut Context<Self>) {
        self.clear_hover_state();
        self.hud_tooltip = None;
        #[cfg(target_arch = "wasm32")]
        {
            let json = history_to_v2_json(&self.history);
            crate::web_io::notify_open_workbench(action, &self.state.title, &json);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = action;
        cx.notify();
    }

    fn handle_toolbar_edit_click(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle.focus(window, cx);
        if self.emd_only {
            self.request_open_workbench("edit", cx);
            return;
        }
        self.editing = !self.editing;
        self.hud_tooltip = None;
        if !self.editing {
            self.commit_inline_edit(cx);
            self.connect_picker_card_id = None;
        } else {
            self.lock_target = None;
            self.clear_hover_state();
            self.active_replay = None;
        }
        #[cfg(target_arch = "wasm32")]
        self.notify_web_state();
        cx.notify();
    }

    fn stage_viewport_w(&self) -> f32 {
        if self.modules.is_enabled("ai") && self.ai_chat.open {
            let drawer_w = (self.viewport_w - 12.0).clamp(260.0, 380.0);
            (self.viewport_w - drawer_w).max(160.0)
        } else {
            self.viewport_w
        }
    }

    fn max_scroll(&self) -> (f32, f32) {
        let max_x = (self.layout.board_w - self.stage_viewport_w() + 120.0).max(0.0);
        let max_y = (self.layout.board_h - self.viewport_h + 120.0).max(0.0);
        (max_x, max_y)
    }

    fn clamp_scroll(&mut self) {
        let (max_x, max_y) = self.max_scroll();
        self.scroll_x = self.scroll_x.clamp(0.0, max_x).round();
        self.scroll_y = self.scroll_y.clamp(0.0, max_y).round();
    }

    fn arm_pan_or_click(
        &mut self,
        pos: (f32, f32),
        action: Option<PendingClickAction>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.last_window_mouse_x = pos.0;
        self.last_window_mouse_y = pos.1;
        self.focus_handle.focus(window, cx);
        self.pan_press = Some(pos);
        self.pan_last = pos;
        self.pan_moved = false;
        self.panning = self.space_held;
        self.pending_click = if self.space_held { None } else { action };
        if self.space_held {
            cx.notify();
        }
    }

    fn execute_pending_click(&mut self, action: PendingClickAction, cx: &mut Context<Self>) {
        match action {
            PendingClickAction::ClearBoardFocus => {
                self.lock_target = None;
                self.lock_instances.clear();
                self.clear_hover_state();
                self.hud_tooltip = None;
                cx.notify();
            }
            PendingClickAction::ToggleLock(target) => {
                self.toggle_lock(target, cx);
            }
            PendingClickAction::BandClick {
                upper,
                pos_x,
                pos_y,
            } => {
                let band = if upper {
                    self.layout.upper_band.clone()
                } else {
                    self.layout.lower_band.clone()
                };
                self.handle_band_click(&band, pos_x, pos_y, cx);
            }
        }
    }

    fn zoom_at_point(
        &mut self,
        next_scale: f32,
        center_x: f32,
        center_y: f32,
        pan_dx: f32,
        pan_dy: f32,
    ) {
        let old_scale = self.config.scale.max(0.05);
        let clamped = next_scale.clamp(0.2, 3.0);
        let ratio = clamped / old_scale;
        let anchor_x = (center_x - self.layout.config.lane_gutter).max(0.0);
        let anchor_y =
            (center_y - self.header_offset_y() - self.layout.config.wfl_h).max(0.0);
        self.scroll_x = (self.scroll_x + anchor_x) * ratio - anchor_x + pan_dx;
        self.scroll_y = (self.scroll_y + anchor_y) * ratio - anchor_y + pan_dy;
        self.config.scale = clamped;
        self.recompute_layout();
    }

    fn active_log(&self) -> &EventLog {
        self.history.active_log()
    }

    fn append_events(&mut self, events: Vec<BoardEvent>, cx: &mut Context<Self>) {
        if events.is_empty() {
            return;
        }
        let fork_from = self.cursor;
        let (forked, active_id) = self.history.append_at(self.cursor, events.clone());
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(store) = &mut self.store {
            let _ = store.append_to_head(&active_id, &events);
            if forked || self.history.heads().len() > 1 {
                let _ = store.save_heads_manifest(&self.history);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = active_id;
            self.persist_web_history();
            crate::web_io::notify_board_activity("edit");
        }
        self.cursor = self.active_log().len();
        self.state = self.active_log().current_state().clone();
        if forked {
            self.export_toast = Some(format!(
                "Forked '{}' from #{}",
                self.history.active_head().name,
                fork_from
            ));
        }
        self.inline_edit = None;
        self.connect_picker_card_id = None;
        self.history_dragging = false;
        self.active_replay = None;
        self.lock_target = None;
        self.lock_instances.clear();
        self.hover_target = None;
        self.hover_gen = self.hover_gen.wrapping_add(1);
        self.recompute_layout();
        cx.notify();
    }

    fn fork_here(&mut self, cx: &mut Context<Self>) {
        let fork_from = self.cursor.min(self.active_log().len());
        let name = self.history.fork_from_active(fork_from, None).name.clone();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(store) = &self.store {
            let _ = store.save_heads_manifest(&self.history);
        }
        #[cfg(target_arch = "wasm32")]
        self.persist_web_history();
        self.cursor = self.active_log().len();
        self.state = self.active_log().current_state().clone();
        self.history_heads_open = false;
        self.history_list_open = false;
        self.inline_edit = None;
        self.connect_picker_card_id = None;
        self.history_dragging = false;
        self.active_replay = None;
        self.lock_target = None;
        self.lock_instances.clear();
        self.hover_target = None;
        self.hover_gen = self.hover_gen.wrapping_add(1);
        self.export_toast = Some(format!("Forked '{name}' from #{fork_from}"));
        self.recompute_layout();
        cx.notify();
    }

    fn switch_head(&mut self, head_id: String, cx: &mut Context<Self>) {
        if self.history.active_head_id() == head_id {
            self.history_heads_open = false;
            cx.notify();
            return;
        }
        if !self.history.switch_head(&head_id) {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(store) = &self.store {
            let _ = store.save_heads_manifest(&self.history);
        }
        #[cfg(target_arch = "wasm32")]
        self.persist_web_history();
        self.cursor = self.active_log().len();
        self.state = self.active_log().current_state().clone();
        self.history_heads_open = false;
        self.history_list_open = false;
        self.inline_edit = None;
        self.connect_picker_card_id = None;
        self.history_dragging = false;
        self.active_replay = None;
        self.lock_target = None;
        self.lock_instances.clear();
        self.hover_target = None;
        self.hover_gen = self.hover_gen.wrapping_add(1);
        self.recompute_layout();
        cx.notify();
    }

    fn scrub_to(&mut self, next_cursor: usize, cx: &mut Context<Self>) {
        let clamped = next_cursor.min(self.active_log().len());
        if clamped == self.cursor {
            return;
        }
        let target_ev = if clamped > 0 {
            self.active_log().events().get(clamped - 1).cloned()
        } else {
            None
        };
        let prev_removed_rect = match &target_ev {
            Some(BoardEvent::CardRemoved { card_id }) => self
                .state
                .card_by_id
                .get(card_id)
                .and_then(|&idx| self.layout.card_rects.get(idx).copied()),
            _ => None,
        };
        self.history_scrub_accum = 0.0;
        self.cursor = clamped;
        self.state = self.active_log().state_at(self.cursor);
        self.inline_edit = None;
        self.connect_picker_card_id = None;
        self.active_replay = None;
        self.lock_target = None;
        self.lock_instances.clear();
        self.hover_target = None;
        self.hover_gen = self.hover_gen.wrapping_add(1);
        self.recompute_layout();
        if self.cursor == 0 {
            self.scroll_x = 0.0;
            self.scroll_y = 0.0;
        } else if let Some(ev) = &target_ev
            && let Some(rect) =
                event_focus_rect(ev, &self.state, &self.layout).or(prev_removed_rect)
        {
            self.center_on_rect(rect);
        }
        cx.notify();
    }

    fn scrub_from_mouse_x(&mut self, mouse_x: f32, bounds: (f32, f32), cx: &mut Context<Self>) {
        let (origin_x, width) = bounds;
        let max_c = self.active_log().len();
        if max_c == 0 || width <= 1.0 {
            return;
        }
        let pad = 6.0f32;
        let usable = (width - pad * 2.0).max(1.0);
        let frac = ((mouse_x - origin_x - pad) / usable).clamp(0.0, 1.0);
        let target = (frac * max_c as f32).round() as usize;
        self.scrub_to(target, cx);
    }

    fn is_eligible_source_card(&self, candidate: &Card, target_id: &str) -> bool {
        let Some(target) = self.state.card(target_id) else {
            return false;
        };
        if candidate.slc == 0 || candidate.slc >= target.slc {
            return false;
        }
        match target.kind.as_str() {
            "rmo" => candidate.kind == "evt",
            "scr" | "pro" => candidate.kind == "rmo" || candidate.kind == "err",
            _ => false,
        }
    }

    fn eligible_sources_for(&self, target_id: &str) -> Vec<usize> {
        let mut out: Vec<usize> = self
            .state
            .cards
            .iter()
            .enumerate()
            .filter(|(_, c)| self.is_eligible_source_card(c, target_id))
            .map(|(i, _)| i)
            .collect();
        out.sort_by_key(|&i| (self.state.cards[i].slc, i));
        out
    }

    fn is_joined(&self, from_id: &str, to_id: &str) -> bool {
        self.state
            .joins
            .iter()
            .any(|j| j.from_id == from_id && j.to_id == to_id)
    }

    fn toggle_join(&mut self, from_id: String, to_id: String, cx: &mut Context<Self>) {
        if !self.is_joined(&from_id, &to_id)
            && self.state.card(&to_id).is_some_and(|c| c.kind == "rmo")
            && self.state.can_join_evt_to_rmo(&from_id, &to_id).is_err()
        {
            return;
        }
        let mut source_ids: Vec<String> = self
            .state
            .joins
            .iter()
            .filter(|j| j.to_id == to_id)
            .map(|j| j.from_id.clone())
            .collect();
        if let Some(pos) = source_ids.iter().position(|id| id == &from_id) {
            source_ids.remove(pos);
        } else {
            source_ids.push(from_id);
        }
        let keep_picker = self.connect_picker_card_id.clone();
        self.append_events(
            vec![BoardEvent::JoinsSet {
                target_id: to_id,
                source_ids,
            }],
            cx,
        );
        self.connect_picker_card_id = keep_picker;
        cx.notify();
    }

    fn scrub_track_scroll(&mut self, ev: &ScrollEvent, usable: f32, cx: &mut Context<Self>) {
        let (dx, dy) = match ev.delta {
            ScrollDelta::Pixels(p) => (f32::from(p.x), f32::from(p.y)),
            ScrollDelta::Lines(l) => (l.x * 24.0, l.y),
        };
        if dx.abs() > dy.abs() {
            let max_c = self.active_log().len().max(1);
            let step_px = (usable / max_c as f32).clamp(4.0, 24.0);
            self.history_scrub_accum += dx;
            let steps = (self.history_scrub_accum / step_px) as isize;
            if steps != 0 {
                self.history_scrub_accum -= steps as f32 * step_px;
                let next = (self.cursor as isize + steps).max(0) as usize;
                self.scrub_to(next, cx);
            }
        } else if dy > 0.0 {
            self.scrub_to(self.cursor.saturating_sub(1), cx);
        } else if dy < 0.0 {
            self.scrub_to(self.cursor + 1, cx);
        }
    }

    fn render_flex_scrub_track(
        &self,
        id: &'static str,
        bounds_cell: Rc<Cell<(f32, f32)>>,
        show_ticks: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let max_c = self.active_log().len();
        let frac = if max_c == 0 {
            0.0
        } else {
            (self.cursor as f32 / max_c as f32).clamp(0.0, 1.0)
        };
        let bounds_for_down = bounds_cell.clone();

        let bounds_for_scroll = bounds_cell.clone();
        div()
            .id(id)
            .flex_1()
            .min_w(px(64.0))
            .h(px(28.0))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.focus_handle.focus(window, cx);
                    this.history_dragging = true;
                    this.scrub_from_mouse_x(f32::from(ev.position.x), bounds_for_down.get(), cx);
                }),
            )
            .on_scroll(cx.listener(move |this, ev: &ScrollEvent, _window, cx| {
                cx.stop_propagation();
                let usable = (bounds_for_scroll.get().1 - 12.0).max(1.0);
                this.scrub_track_scroll(ev, usable, cx);
            }))
            .child(paint_flex_scrub_canvas(
                frac,
                self.cursor,
                max_c,
                show_ticks,
                bounds_cell,
            ))
            .into_any_element()
    }

    fn start_inline_edit(&mut self, target: EditTarget, initial: String, cx: &mut Context<Self>) {
        if self.inline_edit.as_ref().is_some_and(|e| e.target == target) {
            return;
        }
        if self.inline_edit.is_some() {
            self.commit_inline_edit(cx);
        }
        self.inline_edit = Some(InlineEdit {
            target,
            buf: TextEditBuffer::new(initial),
        });
        cx.notify();
    }

    fn start_inline_edit_with_ime(
        &mut self,
        target: EditTarget,
        initial: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_inline_edit(target, initial, cx);
        window.request_virtual_keyboard();
    }

    fn active_ime_buf(&self) -> Option<&TextEditBuffer> {
        if let Some(edit) = &self.inline_edit {
            Some(&edit.buf)
        } else if self.search_open && self.search_rename_focused {
            Some(&self.search_rename_buf)
        } else if self.search_open && self.search_focused {
            Some(&self.search_buf)
        } else if self.ai_chat.is_text_focused() {
            Some(&self.ai_chat.edit_buf)
        } else {
            None
        }
    }

    fn commit_inline_edit(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.inline_edit.take() else {
            return;
        };
        let val = edit.buf.text.trim().to_string();
        let mut evs: Vec<BoardEvent> = Vec::new();
        let mut post_toast: Option<String> = None;
        match edit.target {
            EditTarget::BoardTitle => {
                if !val.is_empty() && self.state.title != val {
                    evs.push(BoardEvent::BoardTitleSet { title: val });
                }
            }
            EditTarget::Workflow(wfl_index) => {
                if !val.is_empty()
                    && !self
                        .state
                        .wfls
                        .get(wfl_index)
                        .is_some_and(|w| w.goal == val)
                {
                    evs.push(BoardEvent::WorkflowRenamed {
                        wfl_index,
                        goal: val,
                    });
                }
            }
            EditTarget::Lane { band, lane } => {
                let same = if band == "usr" {
                    self.state
                        .usrs
                        .iter()
                        .find(|l| l.lane == lane)
                        .is_some_and(|l| l.name == val)
                } else {
                    self.state
                        .svcs
                        .iter()
                        .find(|l| l.lane == lane)
                        .is_some_and(|l| l.name == val)
                };
                if !val.is_empty() && !same {
                    evs.push(BoardEvent::LaneRenamed {
                        band: band.to_string(),
                        lane,
                        name: val,
                    });
                }
            }
            EditTarget::CardTitle(card_id) => {
                if !val.is_empty() && !self.state.card(&card_id).is_some_and(|c| c.title == val) {
                    if let Some(card) = self.state.card(&card_id)
                        && card.kind == "evt"
                    {
                        let old_title = card.title.clone();
                        evs.push(BoardEvent::EventRenamed {
                            card_id: Some(card_id),
                            old_title,
                            new_title: val.clone(),
                            propagate: true,
                        });
                        post_toast = Some(format!("Renamed event → {val}"));
                    } else if let Some(pair) = self.state.pro_pair_for_pro_card(&card_id) {
                        evs.push(BoardEvent::CardRenamed {
                            card_id: pair.left_pro_id.clone(),
                            title: val.clone(),
                        });
                        evs.push(BoardEvent::CardRenamed {
                            card_id: pair.right_pro_id.clone(),
                            title: val,
                        });
                    } else {
                        evs.push(BoardEvent::CardRenamed {
                            card_id,
                            title: val,
                        });
                    }
                }
            }
            EditTarget::MapNote(slc) => {
                if !val.is_empty() {
                    evs.push(BoardEvent::MapAdded { slc, text: val });
                }
            }
            EditTarget::HeadName(head_id) => {
                if !val.is_empty() && self.history.rename_head(&head_id, val) {
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(store) = &self.store {
                        let _ = store.save_heads_manifest(&self.history);
                    }
                    #[cfg(target_arch = "wasm32")]
                    self.persist_web_history();
                }
            }
            EditTarget::CardPropName { card_id, prop_idx } => {
                if !val.is_empty()
                    && let Some(card) = self.state.card(&card_id)
                    && let Some(old_prop) = card.props.get(prop_idx)
                    && old_prop.name != val
                {
                    let old_name = old_prop.name.clone();
                    let plan = analyze_property_rename(&self.state, &card_id, &old_name, &val);
                    post_toast = Some(plan.reason.clone());
                    evs.push(BoardEvent::PropertyRenamed {
                        card_id,
                        old_name,
                        new_name: val,
                        propagated: plan.propagated,
                    });
                }
            }
            EditTarget::CardPropVal { card_id, prop_idx } => {
                if let Some(card) = self.state.card(&card_id) {
                    let mut props = card.props.clone();
                    if let Some(p) = props.get_mut(prop_idx)
                        && p.value != val
                    {
                        p.value = val;
                        if let Some(pair) = self.state.pro_pair_for_pro_card(&card_id) {
                            evs.push(BoardEvent::CardPropsSet {
                                card_id: pair.left_pro_id.clone(),
                                props: props.clone(),
                            });
                            evs.push(BoardEvent::CardPropsSet {
                                card_id: pair.right_pro_id.clone(),
                                props,
                            });
                        } else {
                            evs.push(BoardEvent::CardPropsSet { card_id, props });
                        }
                    }
                }
            }
            EditTarget::CardColCaption { card_id, col_idx } => {
                if !val.is_empty()
                    && let Some(card) = self.state.card(&card_id)
                {
                    let mut cols = card.collections.clone();
                    if let Some(c) = cols.get_mut(col_idx)
                        && c.caption != val
                    {
                        c.caption = val;
                        evs.push(BoardEvent::CardCollectionsSet {
                            card_id,
                            collections: cols,
                        });
                    }
                }
            }
            EditTarget::CardColHeader {
                card_id,
                col_idx,
                col_pos,
            } => {
                if !val.is_empty()
                    && let Some(card) = self.state.card(&card_id)
                    && let Some(old_name) = card
                        .collections
                        .get(col_idx)
                        .and_then(|c| c.headers.get(col_pos))
                        .cloned()
                    && old_name != val
                {
                    let plan = analyze_property_rename(&self.state, &card_id, &old_name, &val);
                    post_toast = Some(plan.reason.clone());
                    evs.push(BoardEvent::PropertyRenamed {
                        card_id,
                        old_name,
                        new_name: val,
                        propagated: plan.propagated,
                    });
                }
            }
            EditTarget::CardColCell {
                card_id,
                col_idx,
                row_idx,
                col_pos,
            } => {
                if let Some(card) = self.state.card(&card_id) {
                    let mut cols = card.collections.clone();
                    if let Some(c) = cols.get_mut(col_idx)
                        && let Some(row) = c.rows.get_mut(row_idx)
                    {
                        while row.len() <= col_pos {
                            row.push(emd_core::events::CollectionCell::Text(String::new()));
                        }
                        if row[col_pos].value_str() != val {
                            row[col_pos] = emd_core::events::CollectionCell::Text(val);
                            evs.push(BoardEvent::CardCollectionsSet {
                                card_id,
                                collections: cols,
                            });
                        }
                    }
                }
            }
            EditTarget::CardWireItem {
                card_id,
                path,
                slot,
            } => {
                if let Some(card) = self.state.card(&card_id)
                    && let Some(mut wire) = card.wire.clone()
                    && apply_wire_slot_edit(&mut wire, &path, slot, val)
                    && Some(&wire) != card.wire.as_ref()
                {
                    evs.push(BoardEvent::ScreenWireSet {
                        card_id,
                        wire: Some(wire),
                    });
                }
            }
        }
        if !evs.is_empty() {
            self.append_events(evs, cx);
            if let Some(msg) = post_toast {
                self.export_toast = Some(msg);
                cx.notify();
            }
        } else {
            cx.notify();
        }
    }

    fn cancel_inline_edit(&mut self, cx: &mut Context<Self>) {
        if self.inline_edit.take().is_some() {
            cx.notify();
        }
    }

    fn unique_card_id_with(
        &self,
        prefix: &str,
        title: &str,
        reserved: &mut HashSet<String>,
    ) -> String {
        let base = format!(
            "{prefix}-{}",
            kebab(if title.is_empty() { "Card" } else { title })
        );
        if !self.state.card_by_id.contains_key(&base) && !reserved.contains(&base) {
            reserved.insert(base.clone());
            return base;
        }
        let mut n = 2usize;
        loop {
            let cand = format!("{base}-{n}");
            if !self.state.card_by_id.contains_key(&cand) && !reserved.contains(&cand) {
                reserved.insert(cand.clone());
                return cand;
            }
            n += 1;
        }
    }

    fn populate_slice_events(&self, slc: usize, slice_type: &str) -> Vec<BoardEvent> {
        let mut evs = Vec::new();
        let usr_lane = if let Some(u) = self.state.usrs.first() {
            u.lane.clone()
        } else {
            evs.push(BoardEvent::UserAdded {
                name: "User (Role)".to_string(),
                lane: None,
            });
            "user".to_string()
        };
        let mut reserved = HashSet::new();
        let heading_wire = Some(WireNode::Col {
            children: vec![WireNode::Heading {
                text: "Heading".to_string(),
            }],
        });

        match slice_type {
            "pro" => {
                let pro_lane = if let Some(u) = self.state.usrs.iter().find(|u| {
                    let l = u.lane.to_ascii_lowercase();
                    let n = u.name.to_ascii_lowercase();
                    l == "system" || n.contains("automation") || n.contains("system")
                }) {
                    u.lane.clone()
                } else {
                    let key = if self.state.usrs.iter().any(|u| u.lane == "system") {
                        format!("system-{}", self.state.usrs.len() + 1)
                    } else {
                        "system".to_string()
                    };
                    evs.push(BoardEvent::UserAdded {
                        name: "System (Automation)".to_string(),
                        lane: Some(key.clone()),
                    });
                    key
                };
                let svc_lane = if let Some(s) = self.state.svcs.first() {
                    s.lane.clone()
                } else {
                    evs.push(BoardEvent::ServiceAdded {
                        name: "Service".to_string(),
                        lane: None,
                    });
                    "service".to_string()
                };
                let wfl_index = self
                    .state
                    .wfls
                    .iter()
                    .position(|w| slc >= w.start && slc <= w.end)
                    .or_else(|| self.state.wfls.len().checked_sub(1));
                evs.push(BoardEvent::SliceAdded {
                    wfl_index,
                    slice_type: Some("com".to_string()),
                    at: Some(slc + 1),
                    auto_placeholder: Some(false),
                });
                let left_pro_id = self.unique_card_id_with("pro", "Processor", &mut reserved);
                evs.push(BoardEvent::CardAdded {
                    id: Some(left_pro_id),
                    slc: Some(slc),
                    band: Some("uba".to_string()),
                    lane: Some(pro_lane.clone()),
                    kind: Some("pro".to_string()),
                    title: "Processor".to_string(),
                    props: Vec::new(),
                    collections: Vec::new(),
                    wire: None,
                    emd_gwt_id: None,
                });
                let rmo_id = self.unique_card_id_with("rmo", "Processor TODO", &mut reserved);
                evs.push(BoardEvent::CardAdded {
                    id: Some(rmo_id),
                    slc: Some(slc),
                    band: Some("mba".to_string()),
                    lane: Some(String::new()),
                    kind: Some("rmo".to_string()),
                    title: "Processor TODO".to_string(),
                    props: vec![Prop {
                        name: "taskId".to_string(),
                        value: "T-1".to_string(),
                    }],
                    collections: Vec::new(),
                    wire: None,
                    emd_gwt_id: None,
                });
                let right_pro_id = self.unique_card_id_with("pro", "Processor", &mut reserved);
                evs.push(BoardEvent::CardAdded {
                    id: Some(right_pro_id),
                    slc: Some(slc + 1),
                    band: Some("uba".to_string()),
                    lane: Some(pro_lane),
                    kind: Some("pro".to_string()),
                    title: "Processor".to_string(),
                    props: Vec::new(),
                    collections: Vec::new(),
                    wire: None,
                    emd_gwt_id: None,
                });
                let com_id = self.unique_card_id_with("com", "Process Task", &mut reserved);
                evs.push(BoardEvent::CardAdded {
                    id: Some(com_id),
                    slc: Some(slc + 1),
                    band: Some("mba".to_string()),
                    lane: Some(String::new()),
                    kind: Some("com".to_string()),
                    title: "Process Task".to_string(),
                    props: vec![Prop {
                        name: "taskId".to_string(),
                        value: "T-1".to_string(),
                    }],
                    collections: Vec::new(),
                    wire: None,
                    emd_gwt_id: None,
                });
                let evt_id = self.unique_card_id_with("evt", "Task Processed", &mut reserved);
                evs.push(BoardEvent::CardAdded {
                    id: Some(evt_id),
                    slc: Some(slc + 1),
                    band: Some("lba".to_string()),
                    lane: Some(svc_lane),
                    kind: Some("evt".to_string()),
                    title: "Task Processed".to_string(),
                    props: vec![Prop {
                        name: "taskId".to_string(),
                        value: "T-1".to_string(),
                    }],
                    collections: Vec::new(),
                    wire: None,
                    emd_gwt_id: None,
                });
            }
            "com" | "err" => {
                let svc_lane = if let Some(s) = self.state.svcs.first() {
                    s.lane.clone()
                } else {
                    evs.push(BoardEvent::ServiceAdded {
                        name: "Service".to_string(),
                        lane: None,
                    });
                    "service".to_string()
                };
                let uba_id = self.unique_card_id_with("scr", "Screen", &mut reserved);
                evs.push(BoardEvent::CardAdded {
                    id: Some(uba_id),
                    slc: Some(slc),
                    band: Some("uba".to_string()),
                    lane: Some(usr_lane),
                    kind: Some("scr".to_string()),
                    title: "Screen".to_string(),
                    props: Vec::new(),
                    collections: Vec::new(),
                    wire: heading_wire,
                    emd_gwt_id: None,
                });

                let com_id = self.unique_card_id_with("com", "Command", &mut reserved);
                evs.push(BoardEvent::CardAdded {
                    id: Some(com_id),
                    slc: Some(slc),
                    band: Some("mba".to_string()),
                    lane: Some(String::new()),
                    kind: Some("com".to_string()),
                    title: "Command".to_string(),
                    props: vec![Prop {
                        name: "name".to_string(),
                        value: "value".to_string(),
                    }],
                    collections: Vec::new(),
                    wire: None,
                    emd_gwt_id: None,
                });

                let lba_kind = if slice_type == "err" { "err" } else { "evt" };
                let lba_title = if slice_type == "err" {
                    "Error"
                } else {
                    "Event"
                };
                let lba_id = self.unique_card_id_with(lba_kind, lba_title, &mut reserved);
                evs.push(BoardEvent::CardAdded {
                    id: Some(lba_id),
                    slc: Some(slc),
                    band: Some("lba".to_string()),
                    lane: Some(svc_lane),
                    kind: Some(lba_kind.to_string()),
                    title: lba_title.to_string(),
                    props: vec![Prop {
                        name: "name".to_string(),
                        value: "value".to_string(),
                    }],
                    collections: Vec::new(),
                    wire: None,
                    emd_gwt_id: None,
                });
            }
            "rmo" => {
                let scr_id = self.unique_card_id_with("scr", "Screen", &mut reserved);
                evs.push(BoardEvent::CardAdded {
                    id: Some(scr_id),
                    slc: Some(slc),
                    band: Some("uba".to_string()),
                    lane: Some(usr_lane),
                    kind: Some("scr".to_string()),
                    title: "Screen".to_string(),
                    props: Vec::new(),
                    collections: Vec::new(),
                    wire: heading_wire,
                    emd_gwt_id: None,
                });

                let rmo_id = self.unique_card_id_with("rmo", "Read model", &mut reserved);
                evs.push(BoardEvent::CardAdded {
                    id: Some(rmo_id),
                    slc: Some(slc),
                    band: Some("mba".to_string()),
                    lane: Some(String::new()),
                    kind: Some("rmo".to_string()),
                    title: "Read model".to_string(),
                    props: vec![Prop {
                        name: "name".to_string(),
                        value: "value".to_string(),
                    }],
                    collections: Vec::new(),
                    wire: None,
                    emd_gwt_id: None,
                });
            }
            "nav" => {
                let scr_id = self.unique_card_id_with("scr", "Screen", &mut reserved);
                evs.push(BoardEvent::CardAdded {
                    id: Some(scr_id),
                    slc: Some(slc),
                    band: Some("uba".to_string()),
                    lane: Some(usr_lane),
                    kind: Some("scr".to_string()),
                    title: "Screen".to_string(),
                    props: Vec::new(),
                    collections: Vec::new(),
                    wire: heading_wire,
                    emd_gwt_id: None,
                });
            }
            _ => {}
        }
        evs
    }

    fn add_workflow_and_blank_slice(&mut self, cx: &mut Context<Self>) {
        let next_wfl = self.state.wfls.len();
        let next_slc = self.state.slices + 1;
        let goal = format!("Workflow {}", next_wfl + 1);
        self.append_events(
            vec![
                BoardEvent::WorkflowAdded { goal: goal.clone() },
                BoardEvent::SliceAdded {
                    wfl_index: Some(next_wfl),
                    slice_type: Some("blank".to_string()),
                    at: Some(next_slc),
                    auto_placeholder: Some(false),
                },
            ],
            cx,
        );
        self.editing = true;
        self.start_inline_edit(EditTarget::Workflow(next_wfl), goal, cx);
    }

    fn add_typed_slice(
        &mut self,
        wfl_index: Option<usize>,
        slice_type: &str,
        at: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let mut evs = Vec::new();
        let target_wfl = if self.state.wfls.is_empty() {
            evs.push(BoardEvent::WorkflowAdded {
                goal: "Workflow 1".to_string(),
            });
            0
        } else {
            wfl_index.unwrap_or_else(|| self.state.wfls.len().saturating_sub(1))
        };
        let mut insert_at = at.unwrap_or(self.state.slices + 1);
        if self.state.is_pro_seam(insert_at) {
            insert_at += 1;
        }
        evs.push(BoardEvent::SliceAdded {
            wfl_index: Some(target_wfl),
            slice_type: Some(slice_type.to_string()),
            at: Some(insert_at),
            auto_placeholder: Some(slice_type != "blank"),
        });
        self.append_events(evs, cx);
    }

    fn open_rmo_replay(&mut self, rmo_card_idx: usize, cx: &mut Context<Self>) {
        if let Some(ar) = &self.active_replay
            && ar.rmo_card_idx == rmo_card_idx
        {
            self.active_replay = None;
            cx.notify();
            return;
        }
        let Some(fam) = self.replay_index.get(rmo_card_idx) else {
            return;
        };
        let Some(tape) = self.layout.rmo_tapes.get(&rmo_card_idx) else {
            return;
        };
        let step_idx = fam.open_index.min(fam.steps.len().saturating_sub(1));
        let scroll_y = tape.step_offsets.get(step_idx).copied().unwrap_or(0.0);
        self.active_replay = Some(ActiveReplay {
            rmo_card_idx,
            step_idx,
            scroll_y,
            dragging: false,
            drag_moved: false,
            drag_last_y: 0.0,
            tape_origin_y: Rc::new(Cell::new(0.0)),
            measured_rows: Rc::new(RefCell::new(vec![(0.0, 0.0); fam.steps.len()])),
            snap_pending: true,
        });
        cx.notify();
    }

    fn start_replay_drag(&mut self, mouse_y: f32, cx: &mut Context<Self>) {
        if let Some(ar) = &mut self.active_replay {
            ar.dragging = true;
            ar.drag_moved = false;
            ar.drag_last_y = mouse_y;
            cx.notify();
        }
    }

    fn click_replay_step(&mut self, step_idx: usize, cx: &mut Context<Self>) {
        let moved = self
            .active_replay
            .as_ref()
            .is_some_and(|ar| ar.drag_moved);
        if moved {
            return;
        }
        self.seek_replay_step(step_idx, cx);
    }

    fn seek_replay_step(&mut self, step_idx: usize, cx: &mut Context<Self>) {
        let Some(ar) = &mut self.active_replay else {
            return;
        };
        let Some(fam) = self.replay_index.get(ar.rmo_card_idx) else {
            return;
        };
        let Some(tape) = self.layout.rmo_tapes.get(&ar.rmo_card_idx) else {
            return;
        };
        let next = step_idx.min(fam.steps.len().saturating_sub(1));
        ar.step_idx = next;
        ar.snap_pending = !ar.has_measured_rows();
        ar.scroll_y = ar.step_top(next, tape);
        cx.notify();
    }

    fn handle_replay_scroll_event(&mut self, ev: &ScrollEvent, cx: &mut Context<Self>) {
        self.replay_scroll_latch = update_replay_scroll_latch(
            self.replay_scroll_latch,
            ev.touch_phase,
            true,
        );
        let dy = match ev.delta {
            ScrollDelta::Pixels(p) => -f32::from(p.y) * 0.6,
            ScrollDelta::Lines(l) => -l.y * 28.0,
        };
        self.scroll_replay_tape(dy, cx);
    }

    fn scroll_replay_tape(&mut self, delta_y: f32, cx: &mut Context<Self>) {
        let Some(ar) = &mut self.active_replay else {
            return;
        };
        let Some(tape) = self.layout.rmo_tapes.get(&ar.rmo_card_idx) else {
            return;
        };
        let max_y = ar.max_scroll(tape);
        ar.snap_pending = false;
        let prev_scroll = ar.scroll_y;
        let prev_step = ar.step_idx;
        ar.scroll_y = (ar.scroll_y + delta_y).clamp(0.0, max_y);
        ar.step_idx = ar.step_at_y(ar.scroll_y, tape);
        if (ar.scroll_y - prev_scroll).abs() > f32::EPSILON || ar.step_idx != prev_step {
            cx.notify();
        }
    }

    fn has_menu_dialog_open(&self) -> bool {
        self.settings_open
            || self.ast_open
            || self.export_open
            || self.help_open
            || self.analyzer_open
            || self.module_help_open.is_some()
            || self.history_list_open
            || self.history_heads_open
            || self.connect_picker_card_id.is_some()
    }

    fn clear_hover_state(&mut self) {
        self.hover_target = None;
        self.hover_card_raw = None;
        self.hover_connector_y = None;
        self.hover_gen = self.hover_gen.wrapping_add(1);
        self.merge_popout = None;
        self.merge_popout_gen = self.merge_popout_gen.wrapping_add(1);
    }

    fn sorted_merge_join_idxs(&self, join_idxs: &[usize]) -> Vec<usize> {
        let mut pairs: Vec<(usize, usize)> = join_idxs
            .iter()
            .filter_map(|&jid| {
                let j = self.state.joins.get(jid)?;
                let fc = self
                    .state
                    .card_by_id
                    .get(&j.from_id)
                    .and_then(|&i| self.state.cards.get(i))?;
                Some((fc.slc, jid))
            })
            .collect();
        pairs.sort_unstable();
        pairs.dedup_by_key(|p| p.1);
        pairs.into_iter().map(|(_, jid)| jid).collect()
    }

    fn new_merge_popout_state(
        &self,
        sorted_jids: Vec<usize>,
        anchor: (f32, f32),
        pinned: bool,
    ) -> MergePopoutState {
        let sorted_join_idxs = self.sorted_merge_join_idxs(&sorted_jids);
        let content_h =
            (sorted_join_idxs.len() as f32) * MERGE_POPOUT_ROW_H + MERGE_POPOUT_LIST_PAD * 2.0;
        let max_scroll = (content_h - MERGE_POPOUT_LIST_MAX_H).max(0.0);
        MergePopoutState {
            join_idxs: sorted_jids,
            sorted_join_idxs,
            anchor,
            hovered_join: None,
            pointer_in_popout: false,
            pinned,
            scroll_y: 0.0,
            max_scroll,
            popout_rect: Rc::new(Cell::new((0.0, 0.0, 0.0, 0.0))),
            list_screen_y: Rc::new(Cell::new(0.0)),
            list_screen_h: Rc::new(Cell::new(0.0)),
            scroll_keepalive: false,
            autoscroll_active: false,
            autoscroll_gen: 0,
        }
    }

    fn scroll_merge_popout(&mut self, ev: &ScrollEvent, cx: &mut Context<Self>) {
        let dy = match ev.delta {
            ScrollDelta::Pixels(p) => -f32::from(p.y),
            ScrollDelta::Lines(l) => -l.y * MERGE_POPOUT_ROW_H,
        };
        let scrolled = if let Some(p) = &mut self.merge_popout {
            p.scroll_keepalive = true;
            p.pointer_in_popout = true;
            self.merge_popout_gen = self.merge_popout_gen.wrapping_add(1);
            if p.max_scroll <= 0.5 {
                false
            } else {
                let next = (p.scroll_y + dy).clamp(0.0, p.max_scroll);
                if (next - p.scroll_y).abs() > 0.01 {
                    p.scroll_y = next;
                    true
                } else {
                    false
                }
            }
        } else {
            false
        };
        if scrolled {
            let win_y = self.last_window_mouse_y;
            let _ = self.sync_merge_popout_hover_at_y(win_y);
            cx.notify();
        }
    }

    fn sync_merge_popout_hover_at_y(&mut self, win_y: f32) -> bool {
        let Some(p) = &mut self.merge_popout else {
            return false;
        };
        if !p.pointer_in_popout {
            return false;
        }
        let list_y = p.list_screen_y.get();
        let list_h = p.list_screen_h.get();
        if list_h <= 1.0 {
            return false;
        }
        let rel_y = win_y - list_y;
        let next_jid = if rel_y >= 0.0 && rel_y <= list_h {
            let content_y = rel_y + p.scroll_y - MERGE_POPOUT_LIST_PAD;
            if content_y >= 0.0 {
                let idx = (content_y / MERGE_POPOUT_ROW_H).floor() as usize;
                p.sorted_join_idxs.get(idx).copied()
            } else {
                None
            }
        } else {
            None
        };
        if p.hovered_join == next_jid {
            return false;
        }
        p.hovered_join = next_jid;
        let target_jids = match next_jid {
            Some(jid) => vec![jid],
            None => p.join_idxs.clone(),
        };
        self.hover_gen = self.hover_gen.wrapping_add(1);
        self.hover_card_raw = None;
        self.hover_target = Some(FocusTarget::Connector {
            join_idxs: target_jids,
            is_horizontal: true,
        });
        true
    }

    fn maybe_start_merge_popout_autoscroll(&mut self, cx: &mut Context<Self>) {
        let win_y = self.last_window_mouse_y;
        let gen_id = {
            let Some(p) = &mut self.merge_popout else {
                return;
            };
            if !p.pointer_in_popout || p.max_scroll <= 0.5 || p.autoscroll_active {
                return;
            }
            let list_y = p.list_screen_y.get();
            let list_h = p.list_screen_h.get();
            let vel = merge_popout_edge_velocity(win_y - list_y, list_h);
            if vel.abs() <= 0.1
                || (vel < 0.0 && p.scroll_y <= 0.01)
                || (vel > 0.0 && p.scroll_y >= p.max_scroll - 0.01)
            {
                return;
            }
            p.autoscroll_active = true;
            p.autoscroll_gen = p.autoscroll_gen.wrapping_add(1);
            p.autoscroll_gen
        };
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(16))
                    .await;
                let keep_going = this
                    .update(cx, |this, cx| {
                        let Some(p) = &mut this.merge_popout else {
                            return false;
                        };
                        if p.autoscroll_gen != gen_id {
                            return false;
                        }
                        if !p.pointer_in_popout || p.max_scroll <= 0.5 {
                            p.autoscroll_active = false;
                            return false;
                        }
                        let list_y = p.list_screen_y.get();
                        let list_h = p.list_screen_h.get();
                        let vel =
                            merge_popout_edge_velocity(this.last_window_mouse_y - list_y, list_h);
                        if vel.abs() <= 0.1 {
                            p.autoscroll_active = false;
                            return false;
                        }
                        let dt = 0.016f32;
                        let next = (p.scroll_y + vel * dt).clamp(0.0, p.max_scroll);
                        if (next - p.scroll_y).abs() <= 0.01 {
                            p.autoscroll_active = false;
                            return false;
                        }
                        p.scroll_y = next;
                        let cur_y = this.last_window_mouse_y;
                        let _ = this.sync_merge_popout_hover_at_y(cur_y);
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    fn schedule_close_merge_popout(&mut self, cx: &mut Context<Self>) {
        if self.merge_popout.as_ref().is_none_or(|m| m.pinned) {
            return;
        }
        self.merge_popout_gen = self.merge_popout_gen.wrapping_add(1);
        let gen_id = self.merge_popout_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(180))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.merge_popout_gen == gen_id
                    && !this
                        .merge_popout
                        .as_ref()
                        .is_some_and(|p| p.pointer_in_popout || p.pinned)
                {
                    this.merge_popout = None;
                    if matches!(this.hover_target, Some(FocusTarget::Connector { .. })) {
                        this.hover_target = None;
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn schedule_hover(&mut self, target: Option<FocusTarget>, cx: &mut Context<Self>) {
        if self.editing
            || self.active_replay.is_some()
            || self.lock_target.is_some()
            || self.has_menu_dialog_open()
        {
            if self.hover_target.is_some() || self.hover_card_raw.is_some() {
                self.clear_hover_state();
                cx.notify();
            }
            return;
        }
        if self.merge_popout.is_some()
            && !matches!(target, Some(FocusTarget::Connector { .. }))
        {
            return;
        }
        self.hover_gen = self.hover_gen.wrapping_add(1);
        if target.is_none() || self.hover_delay_ms == 0 {
            if self.hover_target != target {
                self.hover_target = target;
                cx.notify();
            }
            return;
        }
        let hover_gen = self.hover_gen;
        let delay = self.hover_delay_ms as u64;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(delay))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.hover_gen == hover_gen
                    && !this.editing
                    && this.active_replay.is_none()
                    && this.lock_target.is_none()
                    && !this.has_menu_dialog_open()
                    && !(this.merge_popout.is_some()
                        && !matches!(target, Some(FocusTarget::Connector { .. })))
                {
                    this.hover_target = target;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn clear_lock(&mut self, cx: &mut Context<Self>) {
        self.lock_target = None;
        self.lock_instances.clear();
        self.lock_instance_idx = 0;
        cx.notify();
    }

    fn toggle_lock(&mut self, target: FocusTarget, cx: &mut Context<Self>) {
        if self.lock_target.as_ref() == Some(&target) {
            self.search_owns_lock = false;
            self.clear_lock(cx);
            return;
        }
        self.search_owns_lock = false;
        self.apply_lock_target(target, cx);
    }

    fn apply_lock_target(&mut self, target: FocusTarget, cx: &mut Context<Self>) {
        let (instances, seed_idx) = match &target {
            FocusTarget::Card { card_idx } => {
                let list = same_title_instances(&self.state, *card_idx);
                let pos = list.iter().position(|&i| i == *card_idx).unwrap_or(0);
                (list, pos)
            }
            FocusTarget::Prop {
                card_idx,
                prop,
                value,
            } => {
                let res = self.prop_graph.trace_site(&self.state, *card_idx, prop, value);
                let pos = res
                    .ordered_cards
                    .iter()
                    .position(|&i| i == *card_idx)
                    .unwrap_or(0);
                (res.ordered_cards, pos)
            }
            FocusTarget::Map { slc } => {
                let res = self.prop_graph.trace_map(&self.state, *slc);
                (res.ordered_cards, 0)
            }
            FocusTarget::Connector { .. } => return,
        };
        self.lock_target = Some(target);
        self.lock_instances = instances;
        self.lock_instance_idx = seed_idx;
        self.hover_target = None;
        self.hover_gen = self.hover_gen.wrapping_add(1);
        cx.notify();
    }

    fn open_search_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_open = true;
        self.search_focused = true;
        self.search_rename_focused = false;
        self.header_open = true;
        self.header_opened_by_hover = false;
        self.settings_open = false;
        self.history_open = false;
        self.history_list_open = false;
        self.history_heads_open = false;
        self.help_open = false;
        self.ast_open = false;
        self.export_open = false;
        self.analyzer_open = false;
        self.module_help_open = None;
        self.hud_tooltip = None;
        self.clear_hover_state();
        self.focus_handle.focus(window, cx);
        window.request_virtual_keyboard();
        if !self.search_buf.text.trim().is_empty() {
            self.update_search_query(cx);
        } else {
            cx.notify();
        }
    }

    fn close_search_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_open = false;
        self.search_focused = false;
        self.search_rename_open = false;
        self.search_rename_focused = false;
        if self.search_owns_lock {
            self.search_owns_lock = false;
            self.lock_target = None;
            self.lock_instances.clear();
            self.lock_instance_idx = 0;
        }
        window.dismiss_virtual_keyboard();
        self.maybe_collapse_header();
        cx.notify();
    }

    fn apply_search_match(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(m) = self.search_matches.get(idx).cloned() else {
            return;
        };
        self.search_idx = idx;
        self.search_rename_open = false;
        self.search_rename_focused = false;
        let lock_target = match m.match_kind {
            SearchMatchKind::Prop => m.card_idx.and_then(|ci| {
                Some(FocusTarget::Prop {
                    card_idx: ci,
                    prop: m.prop.clone()?,
                    value: m.value.clone().unwrap_or_default(),
                })
            }),
            SearchMatchKind::Card => m.card_idx.map(|ci| FocusTarget::Card { card_idx: ci }),
            SearchMatchKind::Map if m.slc > 0 => Some(FocusTarget::Map { slc: m.slc }),
            _ => None,
        };
        if let Some(target) = lock_target {
            self.search_owns_lock = true;
            self.apply_lock_target(target, cx);
        } else if self.search_owns_lock {
            self.search_owns_lock = false;
            self.lock_target = None;
            self.lock_instances.clear();
            self.lock_instance_idx = 0;
        }
        if let Some(ci) = m.card_idx {
            self.center_on_card(ci);
        } else if m.slc > 0 && m.slc <= self.layout.col_x.len() {
            let x0 = self.layout.col_x[m.slc - 1];
            let x1 = self.layout.col_x[m.slc];
            let (y, h) = match m.match_kind {
                SearchMatchKind::Workflow => (0.0, self.layout.config.wfl_h),
                SearchMatchKind::Gwt => (self.layout.gwt_y, self.layout.gwt_h.max(120.0)),
                _ => (self.layout.mba_y, self.layout.mba_h.max(120.0)),
            };
            self.center_on_rect(Rect {
                x: x0,
                y,
                w: (x1 - x0).max(80.0),
                h,
            });
        } else if let (Some(band), Some(lane)) = (m.band.as_deref(), m.lane.as_deref()) {
            let y = if band == "usr" {
                self.state
                    .usrs
                    .iter()
                    .position(|u| u.lane == lane)
                    .and_then(|i| self.layout.uba_y.get(i).copied())
            } else {
                self.state
                    .svcs
                    .iter()
                    .position(|s| s.lane == lane)
                    .and_then(|i| self.layout.lba_y.get(i).copied())
            };
            if let Some(y) = y {
                self.scroll_y = (y - self.layout.config.wfl_h - 40.0).max(0.0);
                self.clamp_scroll();
            }
        }
        cx.notify();
    }

    fn update_search_query(&mut self, cx: &mut Context<Self>) {
        self.search_matches = search_board_state(&self.state, &self.search_buf.text);
        self.search_idx = 0;
        self.search_rename_open = false;
        self.search_rename_focused = false;
        if self.search_matches.is_empty() {
            if self.search_owns_lock {
                self.search_owns_lock = false;
                self.lock_target = None;
                self.lock_instances.clear();
                self.lock_instance_idx = 0;
            }
            cx.notify();
        } else {
            self.apply_search_match(0, cx);
        }
    }

    fn step_search_match(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.search_matches.len();
        if n == 0 {
            return;
        }
        let next = ((self.search_idx as isize + delta).rem_euclid(n as isize)) as usize;
        self.apply_search_match(next, cx);
    }

    fn apply_search_rename(&mut self, cx: &mut Context<Self>) {
        if !self.modules.is_enabled("edit") {
            return;
        }
        let new_val = self.search_rename_buf.text.trim().to_string();
        if new_val.is_empty() {
            return;
        }
        let Some(m) = self.search_matches.get(self.search_idx).cloned() else {
            return;
        };
        let mut toast = None;
        if m.match_kind == SearchMatchKind::Prop
            && let (Some(cid), Some(old_name)) = (m.card_id.clone(), m.prop.clone())
            && old_name != new_val
        {
            let plan = analyze_property_rename(&self.state, &cid, &old_name, &new_val);
            toast = Some(plan.reason.clone());
            self.append_events(
                vec![BoardEvent::PropertyRenamed {
                    card_id: cid,
                    old_name,
                    new_name: new_val.clone(),
                    propagated: plan.propagated,
                }],
                cx,
            );
            self.search_buf.set_text(new_val);
        } else if m.match_kind == SearchMatchKind::Card
            && let (Some(cid), Some(kind), Some(old_title)) = (m.card_id, m.card_kind, m.card_title)
            && old_title != new_val
        {
            if kind == "evt" {
                toast = Some(format!("Renamed event → {new_val}"));
                self.append_events(
                    vec![BoardEvent::EventRenamed {
                        card_id: Some(cid),
                        old_title,
                        new_title: new_val.clone(),
                        propagate: true,
                    }],
                    cx,
                );
            } else {
                toast = Some(format!("Renamed card → {new_val}"));
                self.append_events(
                    vec![BoardEvent::CardRenamed {
                        card_id: cid,
                        title: new_val.clone(),
                    }],
                    cx,
                );
            }
            self.search_buf.set_text(new_val);
        }
        self.search_rename_open = false;
        self.search_rename_focused = false;
        self.search_focused = true;
        self.update_search_query(cx);
        if let Some(msg) = toast {
            self.export_toast = Some(msg);
            cx.notify();
        }
    }

    fn lock_label(&self) -> String {
        let Some(target) = &self.lock_target else {
            return String::new();
        };
        match target {
            FocusTarget::Card { card_idx } => {
                if let Some(c) = self.state.cards.get(*card_idx) {
                    let kind = c.kind.to_uppercase();
                    if c.title.trim().is_empty() {
                        kind
                    } else {
                        format!("{kind}: {}", c.title)
                    }
                } else {
                    "Card".to_string()
                }
            }
            FocusTarget::Prop {
                card_idx,
                prop,
                value,
            } => {
                let detail = if value.is_empty() {
                    prop.clone()
                } else {
                    format!("{prop}: {value}")
                };
                if let Some(c) = self.state.cards.get(*card_idx)
                    && !c.title.trim().is_empty()
                {
                    format!("{detail} · {}", c.title)
                } else {
                    detail
                }
            }
            FocusTarget::Map { slc } => {
                if let Some(m) = self.state.maps.iter().find(|m| m.slc == *slc) {
                    let raw = m.text.trim();
                    if raw.chars().count() > 38 {
                        let short: String = raw.chars().take(36).collect();
                        format!("MAP: {short}…")
                    } else {
                        format!("MAP: {raw}")
                    }
                } else {
                    format!("MAP (SLC{})", self.state.slice_label(*slc))
                }
            }
            FocusTarget::Connector { .. } => "Connector".to_string(),
        }
    }

    fn center_on_rect(&mut self, rect: Rect) {
        let gutter = self.layout.config.lane_gutter;
        let vis_w = (self.viewport_w - gutter).max(200.0);
        let vis_h = (self.viewport_h - self.layout.config.wfl_h).max(160.0);
        self.scroll_x = rect.x - gutter - (vis_w - rect.w) * 0.5;
        self.scroll_y = rect.y - self.layout.config.wfl_h - (vis_h - rect.h) * 0.5;
        self.clamp_scroll();
    }

    fn center_on_card(&mut self, card_idx: usize) {
        let Some(rect) = self.layout.card_rects.get(card_idx).copied() else {
            return;
        };
        self.center_on_rect(rect);
    }

    fn step_lock_instance(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.lock_instances.len();
        if n <= 1 {
            return;
        }
        let next = ((self.lock_instance_idx as isize + delta).rem_euclid(n as isize)) as usize;
        self.lock_instance_idx = next;
        if let Some(&card_idx) = self.lock_instances.get(next) {
            self.center_on_card(card_idx);
        }
        cx.notify();
    }

    fn reveal_join_endpoints(&mut self, join_idxs: &[usize], cx: &mut Context<Self>) {
        let gutter = self.layout.config.lane_gutter;
        let wfl_h = self.layout.config.wfl_h;
        let mut target_cards = Vec::new();
        for &jid in join_idxs {
            if let Some(j) = self.state.joins.get(jid) {
                if let Some(&fi) = self.state.card_by_id.get(&j.from_id)
                    && !target_cards.contains(&fi)
                {
                    target_cards.push(fi);
                }
                if let Some(&ti) = self.state.card_by_id.get(&j.to_id)
                    && !target_cards.contains(&ti)
                {
                    target_cards.push(ti);
                }
            }
        }
        let overflow_dist = |ci: usize| -> f32 {
            let Some(r) = self.layout.card_rects.get(ci).copied() else {
                return 0.0;
            };
            let sx0 = r.x - self.scroll_x;
            let sx1 = r.right() - self.scroll_x;
            let sy0 = r.y - self.scroll_y;
            let sy1 = r.bottom() - self.scroll_y;
            let dx = (gutter - sx0).max(0.0).max((sx1 - self.viewport_w).max(0.0));
            let dy = (wfl_h - sy0).max(0.0).max((sy1 - self.viewport_h).max(0.0));
            dx + dy
        };
        let clipped: Vec<usize> = target_cards
            .into_iter()
            .filter(|&ci| overflow_dist(ci) > 1.0)
            .collect();
        if clipped.is_empty() {
            return;
        }
        let mut key = join_idxs.to_vec();
        key.sort_unstable();
        key.dedup();
        let last = self.last_revealed_end.get(&key).copied();
        let picked = if clipped.len() == 1 {
            clipped[0]
        } else {
            let mut others: Vec<usize> = clipped
                .iter()
                .copied()
                .filter(|&ci| Some(ci) != last)
                .collect();
            if others.is_empty() {
                clipped[0]
            } else {
                others.sort_by(|&a, &b| overflow_dist(b).total_cmp(&overflow_dist(a)));
                others[0]
            }
        };
        self.last_revealed_end.insert(key, picked);
        self.center_on_card(picked);
        cx.notify();
    }

    fn handle_band_hover(
        &mut self,
        band: &ConnectorBand,
        pos_x: f32,
        pos_y: f32,
        cx: &mut Context<Self>,
    ) {
        self.hover_pointer = (pos_x, pos_y);
        if self.editing
            || self.active_replay.is_some()
            || !self.hover_connectors
            || self.has_menu_dialog_open()
        {
            return;
        }
        if self
            .merge_popout
            .as_ref()
            .is_some_and(|p| p.pointer_in_popout)
        {
            return;
        }
        let board_x = pos_x + self.scroll_x;
        let board_y = pos_y + self.scroll_y;
        let tol = (self.config.tile * 0.6).max(6.0);
        if let Some(hit) = band.hit_test(board_x, board_y, tol) {
            self.hover_connector_y = hit.h_y;
            let anchor_y = hit.h_y.map(|y| y - self.scroll_y).unwrap_or(pos_y);
            if self.config.merged_connectors && hit.join_idxs.len() >= 2 && self.lock_target.is_none() {
                self.merge_popout_gen = self.merge_popout_gen.wrapping_add(1);
                let mut sorted_jids = hit.join_idxs.clone();
                sorted_jids.sort_unstable();
                sorted_jids.dedup();
                let same_pop = self
                    .merge_popout
                    .as_ref()
                    .is_some_and(|p| p.join_idxs == sorted_jids);
                if !same_pop {
                    self.hover_card_raw = None;
                    self.merge_popout =
                        Some(self.new_merge_popout_state(sorted_jids, (pos_x, anchor_y), false));
                }
            } else {
                self.merge_popout = None;
                self.merge_popout_gen = self.merge_popout_gen.wrapping_add(1);
            }
            let next = FocusTarget::Connector {
                join_idxs: hit.join_idxs,
                is_horizontal: hit.is_horizontal,
            };
            if self.hover_target.as_ref() == Some(&next) {
                if self.clipped_ends_cue && self.lock_target.is_none() {
                    cx.notify();
                }
            } else {
                self.schedule_hover(Some(next), cx);
            }
        } else {
            self.hover_connector_y = None;
            if self.merge_popout.is_some() {
                self.schedule_close_merge_popout(cx);
            } else if matches!(self.hover_target, Some(FocusTarget::Connector { .. })) {
                self.schedule_hover(None, cx);
            }
        }
    }

    fn handle_band_click(
        &mut self,
        band: &ConnectorBand,
        pos_x: f32,
        pos_y: f32,
        cx: &mut Context<Self>,
    ) {
        if self.editing {
            return;
        }
        let board_x = pos_x + self.scroll_x;
        let board_y = pos_y + self.scroll_y;
        let tol = (self.config.tile * 0.6).max(6.0);
        if let Some(hit) = band.hit_test(board_x, board_y, tol) {
            self.hover_connector_y = hit.h_y;
            let anchor_y = hit.h_y.map(|y| y - self.scroll_y).unwrap_or(pos_y);
            if self.config.merged_connectors
                && hit.join_idxs.len() >= 2
                && self.lock_target.is_none()
            {
                let mut sorted_jids = hit.join_idxs.clone();
                sorted_jids.sort_unstable();
                sorted_jids.dedup();
                let same_pop = self
                    .merge_popout
                    .as_ref()
                    .is_some_and(|p| p.join_idxs == sorted_jids);
                if !same_pop {
                    self.merge_popout_gen = self.merge_popout_gen.wrapping_add(1);
                    self.merge_popout =
                        Some(self.new_merge_popout_state(sorted_jids, (pos_x, anchor_y), true));
                    self.schedule_hover(
                        Some(FocusTarget::Connector {
                            join_idxs: hit.join_idxs,
                            is_horizontal: hit.is_horizontal,
                        }),
                        cx,
                    );
                    cx.notify();
                    return;
                }
            }
            self.reveal_join_endpoints(&hit.join_idxs, cx);
        }
    }

    fn export_file(&mut self, kind: ExportKind, cx: &mut Context<Self>) {
        let slug = kebab(&self.state.title);
        let events_slice = &self.active_log().events()[..self.cursor];
        let (filename, mime, contents) = match kind {
            ExportKind::Markdown => (
                format!("{slug}.emd.md"),
                "text/markdown;charset=utf-8",
                state_to_emd_markdown(&self.state),
            ),
            ExportKind::Html => (
                format!("{slug}.emd.html"),
                "text/html;charset=utf-8",
                render_standalone_html(&self.state, Some(events_slice), "diagram/"),
            ),
            ExportKind::EventsJson => (
                format!("{slug}.events.json"),
                "application/json;charset=utf-8",
                if self.history.heads().len() > 1 {
                    history_to_v2_json(&self.history)
                } else {
                    events_to_json(events_slice)
                },
            ),
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = mime;
            let base_dir = self
                .store_dir
                .as_ref()
                .and_then(|d| {
                    if d.file_name().is_some_and(|n| n == "events") {
                        d.parent().map(PathBuf::from)
                    } else {
                        Some(d.clone())
                    }
                })
                .unwrap_or_else(|| PathBuf::from("."));
            let path = base_dir.join(&filename);
            self.export_toast = match std::fs::write(&path, contents) {
                Ok(()) => Some(format!("Exported {}", path.display())),
                Err(e) => Some(format!("Export failed: {e}")),
            };
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.export_toast =
                match crate::web_io::trigger_download(&filename, mime, contents.as_bytes()) {
                    Ok(()) => Some(format!("Downloaded {filename}")),
                    Err(e) => Some(format!("Download failed: {e}")),
                };
        }
        cx.notify();
    }

    fn write_html_clipboard(&self, html: &str, plain: &str, cx: &mut Context<Self>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            use std::io::Write;
            use std::process::{Command, Stdio};
            if std::env::var_os("WAYLAND_DISPLAY").is_some()
                && let Ok(mut child) = Command::new("wl-copy")
                    .args(["--type", "text/html"])
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(html.as_bytes());
                }
                if child.wait().is_ok_and(|s| s.success()) {
                    return;
                }
            }
            if std::env::var_os("DISPLAY").is_some()
                && let Ok(mut child) = Command::new("xclip")
                    .args(["-selection", "clipboard", "-t", "text/html"])
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(html.as_bytes());
                }
                if child.wait().is_ok_and(|s| s.success()) {
                    return;
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = html;
        cx.write_to_clipboard(ClipboardItem::new_string(plain.to_string()));
    }

    fn save_export_bytes(&mut self, ext: &str, bytes: &[u8]) {
        let slug = kebab(&self.state.title);
        let filename = format!("{slug}.{ext}");
        #[cfg(not(target_arch = "wasm32"))]
        {
            let base_dir = self
                .store_dir
                .as_ref()
                .and_then(|d| {
                    if d.file_name().is_some_and(|n| n == "events") {
                        d.parent().map(PathBuf::from)
                    } else {
                        Some(d.clone())
                    }
                })
                .unwrap_or_else(|| PathBuf::from("."));
            let path = base_dir.join(&filename);
            self.export_toast = match std::fs::write(&path, bytes) {
                Ok(()) => Some(format!("Saved {}", path.display())),
                Err(e) => Some(format!("Save failed: {e}")),
            };
        }
        #[cfg(target_arch = "wasm32")]
        {
            let mime = match ext {
                "svg" => "image/svg+xml;charset=utf-8",
                "drawio" => "application/xml;charset=utf-8",
                "miro.csv" => "text/csv;charset=utf-8",
                "mmd" => "text/plain;charset=utf-8",
                "lucid" => "application/zip",
                "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
                _ => "application/octet-stream",
            };
            self.export_toast = match crate::web_io::trigger_download(&filename, mime, bytes) {
                Ok(()) => Some(format!("Downloaded {filename}")),
                Err(e) => Some(format!("Download failed: {e}")),
            };
        }
    }

    fn handle_export_action(&mut self, action: ExportAction, cx: &mut Context<Self>) {
        match action {
            ExportAction::Close => {
                self.export_open = false;
                self.maybe_collapse_header();
            }
            ExportAction::CopyLucid => {
                let html = export_lucid_clipboard_html(&self.state);
                let fallback = export_mermaid(&self.state);
                self.write_html_clipboard(&html, &fallback, cx);
                self.export_toast =
                    Some("Copied for Lucidchart — press Ctrl+V on Lucidchart canvas".to_string());
            }
            ExportAction::SaveLucidZip => {
                let bytes = export_lucid_zip(&self.state);
                self.save_export_bytes("lucid", &bytes);
            }
            ExportAction::CopyDrawio => {
                let xml = export_drawio_xml(&self.state);
                cx.write_to_clipboard(ClipboardItem::new_string(xml));
                self.export_toast = Some("Copied draw.io XML to clipboard".to_string());
            }
            ExportAction::SaveDrawio => {
                let xml = export_drawio_xml(&self.state);
                self.save_export_bytes("drawio", xml.as_bytes());
            }
            ExportAction::CopyExcalidraw => {
                let json = export_excalidraw_clipboard_json(&self.state);
                cx.write_to_clipboard(ClipboardItem::new_string(json));
                self.export_toast = Some("Copied Excalidraw clipboard JSON".to_string());
            }
            ExportAction::CopyMiroStickies => {
                let tsv = export_miro_tsv(&self.state);
                cx.write_to_clipboard(ClipboardItem::new_string(tsv));
                self.export_toast =
                    Some("Copied Miro stickies grid — press Ctrl+V on Miro board".to_string());
            }
            ExportAction::SaveMiroCsv => {
                let csv = export_miro_csv(&self.state);
                self.save_export_bytes("miro.csv", csv.as_bytes());
            }
            ExportAction::CopyMermaid => {
                let mmd = export_mermaid(&self.state);
                cx.write_to_clipboard(ClipboardItem::new_string(mmd));
                self.export_toast = Some("Copied Mermaid flowchart to clipboard".to_string());
            }
            ExportAction::SaveMermaid => {
                let mmd = export_mermaid(&self.state);
                self.save_export_bytes("mmd", mmd.as_bytes());
            }
            ExportAction::CopySvg => {
                let svg = export_svg(&self.state);
                cx.write_to_clipboard(ClipboardItem::new_string(svg));
                self.export_toast = Some("Copied SVG markup to clipboard".to_string());
            }
            ExportAction::SaveSvg => {
                let svg = export_svg(&self.state);
                self.save_export_bytes("svg", svg.as_bytes());
            }
            ExportAction::SavePptx => {
                let model = build_export_model(&self.state);
                let bytes = export_pptx(&model);
                self.save_export_bytes("pptx", &bytes);
                if self
                    .export_toast
                    .as_ref()
                    .is_none_or(|t| !t.starts_with("Save failed") && !t.starts_with("Download failed"))
                {
                    self.export_toast = Some(
                        "Exported .pptx — open in Google Slides and copy/paste into Google Drawings for editable native shapes.".to_string(),
                    );
                }
            }
        }
        cx.notify();
    }

    fn handle_settings_action(
        &mut self,
        action: SettingsAction,
        cx: &mut Context<Self>,
    ) {
        match action {
            SettingsAction::EditBoardTitle => {
                if !self.modules.is_enabled("edit") {
                    return;
                }
                self.settings_open = false;
                self.start_inline_edit(EditTarget::BoardTitle, self.state.title.clone(), cx);
            }
            SettingsAction::ThemeSet(mode) => {
                self.theme_mode = mode;
                #[cfg(target_arch = "wasm32")]
                crate::web_io::storage_set(
                    "emd:v2:theme",
                    match mode {
                        ThemeMode::Light => "light",
                        ThemeMode::Dark => "dark",
                        ThemeMode::System => "system",
                    },
                );
                cx.notify();
            }
            SettingsAction::ScaleDelta(d) => {
                self.config.scale = (self.config.scale + d).clamp(0.2, 3.0);
                self.recompute_layout();
                cx.notify();
            }
            SettingsAction::ScaleSet(v) => {
                self.config.scale = v.clamp(0.2, 3.0);
                self.recompute_layout();
                cx.notify();
            }
            SettingsAction::TileDelta(d) => {
                self.config.tile = (self.config.tile + d).clamp(4.0, 32.0);
                self.recompute_layout();
                cx.notify();
            }
            SettingsAction::TileSet(v) => {
                self.config.tile = v.clamp(4.0, 32.0);
                self.recompute_layout();
                cx.notify();
            }
            SettingsAction::UbaRowHDelta(d) => {
                self.config.uba_row_h = (self.config.uba_row_h + d).clamp(48.0, 160.0);
                self.recompute_layout();
                cx.notify();
            }
            SettingsAction::UbaRowHSet(v) => {
                self.config.uba_row_h = v.clamp(48.0, 160.0);
                self.recompute_layout();
                cx.notify();
            }
            SettingsAction::ToggleMergedConnectors => {
                self.config.merged_connectors = !self.config.merged_connectors;
                self.clear_hover_state();
                self.recompute_layout();
                cx.notify();
            }
            SettingsAction::FadeDelta(d) => {
                self.focus_fade = (self.focus_fade + d).clamp(0.0, 1.0);
                cx.notify();
            }
            SettingsAction::ToggleHoverConnectors => {
                self.hover_connectors = !self.hover_connectors;
                cx.notify();
            }
            SettingsAction::ToggleHoverValues => {
                self.hover_values = !self.hover_values;
                cx.notify();
            }
            SettingsAction::ToggleHoverCards => {
                self.hover_cards = !self.hover_cards;
                cx.notify();
            }
            SettingsAction::ToggleClippedEnds => {
                self.clipped_ends_cue = !self.clipped_ends_cue;
                cx.notify();
            }
            SettingsAction::DelayDelta(d) => {
                let next = (self.hover_delay_ms as i32 + d).clamp(0, 5000) as u32;
                self.hover_delay_ms = next;
                cx.notify();
            }
            SettingsAction::DelaySet(v) => {
                self.hover_delay_ms = v.min(5000);
                cx.notify();
            }
            SettingsAction::ToggleModule(idx) => {
                if let Some(meta) = self.modules.toggle(idx) {
                    let toggled_id = meta.id.clone();
                    if toggled_id == "video-games" {
                        self.recompute_layout();
                    }
                    if !self.modules.is_enabled("edit") {
                        self.editing = false;
                        self.inline_edit = None;
                        self.connect_picker_card_id = None;
                        self.history_open = false;
                        self.history_list_open = false;
                        self.history_heads_open = false;
                        self.history_dragging = false;
                    }
                    if !self.modules.is_enabled("export") {
                        self.export_open = false;
                    }
                    if !self.modules.is_enabled("analyzer") {
                        self.analyzer_open = false;
                    }
                    if !self.modules.is_enabled("ai") {
                        self.ai_chat.open = false;
                        self.ai_chat.busy = false;
                        self.ai_chat.pending_approval = None;
                        self.ai_chat.focus_field = None;
                        self.ai_chat.generation = self.ai_chat.generation.wrapping_add(1);
                        self.ai_rx = None;
                    }
                    {
                        let caps = crate::mcp_bridge::McpCapabilities {
                            edit: true,
                            analyzer: self.modules.is_enabled("analyzer"),
                            ai: self.modules.is_enabled("ai"),
                        };
                        let want_mcp = self.modules.is_enabled("mcp");
                        if want_mcp && self.mcp_bridge.is_none() {
                            let url = self
                                .mcp_url
                                .clone()
                                .unwrap_or_else(McpBridgeHandle::configured_url);
                            if !url.trim().is_empty() {
                                let h = McpBridgeHandle::start_with_url_and_caps(
                                    url,
                                    self.state.title.clone(),
                                    caps,
                                );
                                self.mcp_connected_last = h.is_connected();
                                self.mcp_bridge = Some(h);
                            }
                        } else if !want_mcp && let Some(mut b) = self.mcp_bridge.take() {
                            b.stop();
                            self.mcp_connected_last = false;
                        } else if let Some(b) = &self.mcp_bridge {
                            b.update_capabilities(caps);
                        }
                    }
                    cx.notify();
                }
            }
            SettingsAction::ShowModuleHelp(idx) => {
                if self.module_help_open == Some(idx) {
                    self.module_help_open = None;
                } else {
                    self.module_help_open = Some(idx);
                    self.clear_hover_state();
                }
                cx.notify();
            }
            SettingsAction::ExportMarkdown => {
                if !self.modules.is_enabled("export") {
                    return;
                }
                self.export_file(ExportKind::Markdown, cx);
            }
            SettingsAction::ExportHtml => {
                if !self.modules.is_enabled("export") {
                    return;
                }
                self.export_file(ExportKind::Html, cx);
            }
            SettingsAction::ExportEventsJson => {
                if !self.modules.is_enabled("export") {
                    return;
                }
                self.export_file(ExportKind::EventsJson, cx);
            }
            SettingsAction::OpenWebSplash => {
                self.settings_open = false;
                self.maybe_collapse_header();
                #[cfg(target_arch = "wasm32")]
                crate::web_io::notify_open_splash();
                cx.notify();
            }
            SettingsAction::ResetBlankBoard => {
                self.settings_open = false;
                self.maybe_collapse_header();
                #[cfg(target_arch = "wasm32")]
                self.apply_web_history(EventHistory::new(), cx);
                cx.notify();
            }
        }
    }

    fn handle_ast_action(&mut self, action: AstAction, cx: &mut Context<Self>) {
        match action {
            AstAction::Scroll { dx, dy } => {
                let md = state_to_emd_markdown(&self.state);
                let line_count = md.split('\n').count();
                self.ast_state.scroll_x += dx;
                self.ast_state.scroll_y += dy;
                self.ast_state.clamp_scroll(line_count);
                cx.notify();
            }
            AstAction::StartSelect {
                win_x,
                win_y,
                click_count,
                shift,
            } => {
                let md = state_to_emd_markdown(&self.state);
                let (row, col) = self.ast_state.hit_test(win_x, win_y, &md);
                if shift && self.ast_state.sel_anchor.is_some() {
                    self.ast_state.sel_head = Some((row, col));
                } else if click_count >= 3 {
                    let line_len = md.split('\n').nth(row).map_or(0, str::len);
                    self.ast_state.sel_anchor = Some((row, 0));
                    self.ast_state.sel_head = Some((row, line_len));
                    self.ast_state.selecting = false;
                } else if click_count == 2 {
                    let line = md.split('\n').nth(row).unwrap_or("");
                    let (lo, hi) = word_bounds_at(line, col);
                    self.ast_state.sel_anchor = Some((row, lo));
                    self.ast_state.sel_head = Some((row, hi));
                    self.ast_state.selecting = false;
                } else {
                    self.ast_state.sel_anchor = Some((row, col));
                    self.ast_state.sel_head = Some((row, col));
                    self.ast_state.selecting = true;
                }
                cx.notify();
            }
            AstAction::CopySelection => {
                let md = state_to_emd_markdown(&self.state);
                if let Some(sel) = self.ast_state.extract_selected_text(&md) {
                    cx.write_to_clipboard(ClipboardItem::new_string(sel));
                    self.export_toast = Some("Copied selection to clipboard".to_string());
                    cx.notify();
                }
            }
            AstAction::CopyAll => {
                let md = state_to_emd_markdown(&self.state);
                cx.write_to_clipboard(ClipboardItem::new_string(md));
                self.export_toast = Some("Copied EMD.md to clipboard".to_string());
                cx.notify();
            }
            AstAction::ExportMarkdown => {
                self.export_file(ExportKind::Markdown, cx);
            }
            AstAction::Close => {
                self.ast_open = false;
                self.ast_state.selecting = false;
                self.maybe_collapse_header();
                cx.notify();
            }
        }
    }

    fn toggle_lba_kind_inline(&mut self, card_id: String, cx: &mut Context<Self>) {
        let Some(card) = self.state.card(&card_id).cloned() else {
            return;
        };
        if card.kind != "evt" && card.kind != "err" {
            return;
        }
        let next_kind = if card.kind == "evt" { "err" } else { "evt" };
        let mut next_title = card.title.trim().to_string();
        if next_kind == "err" && next_title.eq_ignore_ascii_case("event") {
            next_title = "Error".to_string();
        } else if next_kind == "evt" && next_title.eq_ignore_ascii_case("error") {
            next_title = "Event".to_string();
        } else if next_kind == "evt" && next_title.eq_ignore_ascii_case("task error") {
            next_title = "Task Processed".to_string();
        } else if next_title.is_empty() {
            next_title = if next_kind == "err" { "Error" } else { "Event" }.to_string();
        }
        let mut reserved = HashSet::new();
        reserved.insert(card.id.clone());
        let next_id = self.unique_card_id_with(next_kind, &next_title, &mut reserved);
        self.append_events(
            vec![
                BoardEvent::CardRemoved {
                    card_id: card.id.clone(),
                },
                BoardEvent::CardAdded {
                    id: Some(next_id),
                    slc: Some(card.slc),
                    band: Some("lba".to_string()),
                    lane: Some(card.lane.clone()),
                    kind: Some(next_kind.to_string()),
                    title: next_title,
                    props: card.props.clone(),
                    collections: card.collections.clone(),
                    wire: None,
                    emd_gwt_id: None,
                },
            ],
            cx,
        );
    }

    fn handle_inline_card_action(
        &mut self,
        action: InlineCardAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            InlineCardAction::StartEdit { target, initial } => {
                self.start_inline_edit_with_ime(target, initial, window, cx);
            }
            InlineCardAction::AddProp { card_id } => {
                if let Some(card) = self.state.card(&card_id).cloned() {
                    let mut props = card.props.clone();
                    let prop_idx = props.len();
                    let name = format!("prop{}", prop_idx + 1);
                    props.push(Prop {
                        name: name.clone(),
                        value: "value".to_string(),
                    });
                    let mut evs = Vec::new();
                    let edit_cid = if let Some(pair) = self.state.pro_pair_for_pro_card(&card_id) {
                        evs.push(BoardEvent::CardPropsSet {
                            card_id: pair.left_pro_id.clone(),
                            props: props.clone(),
                        });
                        evs.push(BoardEvent::CardPropsSet {
                            card_id: pair.right_pro_id.clone(),
                            props,
                        });
                        pair.left_pro_id.clone()
                    } else {
                        evs.push(BoardEvent::CardPropsSet {
                            card_id: card_id.clone(),
                            props,
                        });
                        card_id
                    };
                    self.append_events(evs, cx);
                    self.start_inline_edit_with_ime(
                        EditTarget::CardPropName {
                            card_id: edit_cid,
                            prop_idx,
                        },
                        name,
                        window,
                        cx,
                    );
                }
            }
            InlineCardAction::RemoveProp { card_id, prop_idx } => {
                if let Some(card) = self.state.card(&card_id).cloned() {
                    let mut props = card.props.clone();
                    if prop_idx < props.len() {
                        props.remove(prop_idx);
                        let mut evs = Vec::new();
                        if let Some(pair) = self.state.pro_pair_for_pro_card(&card_id) {
                            evs.push(BoardEvent::CardPropsSet {
                                card_id: pair.left_pro_id.clone(),
                                props: props.clone(),
                            });
                            evs.push(BoardEvent::CardPropsSet {
                                card_id: pair.right_pro_id.clone(),
                                props,
                            });
                        } else {
                            evs.push(BoardEvent::CardPropsSet { card_id, props });
                        }
                        self.append_events(evs, cx);
                    }
                }
            }
            InlineCardAction::AddCollection { card_id } => {
                if let Some(card) = self.state.card(&card_id).cloned() {
                    let mut cols = card.collections.clone();
                    let idx = cols.len();
                    cols.push(Collection {
                        caption: format!("items{}", idx + 1),
                        show_caption: Some(true),
                        headers: vec!["id".to_string(), "label".to_string()],
                        rows: vec![vec![
                            emd_core::events::CollectionCell::Text("1".into()),
                            emd_core::events::CollectionCell::Text("Example".into()),
                        ]],
                    });
                    self.append_events(
                        vec![BoardEvent::CardCollectionsSet {
                            card_id,
                            collections: cols,
                        }],
                        cx,
                    );
                }
            }
            InlineCardAction::RemoveCollection { card_id, col_idx } => {
                if let Some(card) = self.state.card(&card_id).cloned() {
                    let mut cols = card.collections.clone();
                    if col_idx < cols.len() {
                        cols.remove(col_idx);
                        self.append_events(
                            vec![BoardEvent::CardCollectionsSet {
                                card_id,
                                collections: cols,
                            }],
                            cx,
                        );
                    }
                }
            }
            InlineCardAction::AddCollectionRow { card_id, col_idx } => {
                if let Some(card) = self.state.card(&card_id).cloned() {
                    let mut cols = card.collections.clone();
                    if let Some(col) = cols.get_mut(col_idx) {
                        let n = col.headers.len().max(1);
                        col.rows.push(
                            (0..n)
                                .map(|_| emd_core::events::CollectionCell::Text("…".into()))
                                .collect(),
                        );
                        self.append_events(
                            vec![BoardEvent::CardCollectionsSet {
                                card_id,
                                collections: cols,
                            }],
                            cx,
                        );
                    }
                }
            }
            InlineCardAction::AddWireField { card_id } => {
                if let Some(card) = self.state.card(&card_id).cloned() {
                    let next = append_wire_node(
                        &card,
                        WireNode::Text {
                            caption: "Field".to_string(),
                            value: "value".to_string(),
                            data_prop: "field".to_string(),
                            data_class: "com-data".to_string(),
                            readonly: Some(false),
                        },
                    );
                    self.append_events(
                        vec![BoardEvent::ScreenWireSet {
                            card_id,
                            wire: Some(next),
                        }],
                        cx,
                    );
                }
            }
            InlineCardAction::AddWireButton { card_id } => {
                if let Some(card) = self.state.card(&card_id).cloned() {
                    let next = append_wire_node(
                        &card,
                        WireNode::Button {
                            text: "Submit".to_string(),
                            data_prop: String::new(),
                            data_class: String::new(),
                        },
                    );
                    self.append_events(
                        vec![BoardEvent::ScreenWireSet {
                            card_id,
                            wire: Some(next),
                        }],
                        cx,
                    );
                }
            }
            InlineCardAction::RemoveWireNode { card_id, path } => {
                if let Some(card) = self.state.card(&card_id).cloned()
                    && let Some(mut wire) = card.wire.clone()
                    && remove_wire_node_at(&mut wire, &path)
                {
                    self.append_events(
                        vec![BoardEvent::ScreenWireSet {
                            card_id,
                            wire: Some(wire),
                        }],
                        cx,
                    );
                }
            }
            InlineCardAction::CycleWireDataClass { card_id, path } => {
                if let Some(card) = self.state.card(&card_id).cloned()
                    && let Some(mut wire) = card.wire.clone()
                    && cycle_wire_data_class_at(&mut wire, &path)
                {
                    self.append_events(
                        vec![BoardEvent::ScreenWireSet {
                            card_id,
                            wire: Some(wire),
                        }],
                        cx,
                    );
                }
            }
            InlineCardAction::AddGameElement { card_id, kind } => {
                if let Some(card) = self.state.card(&card_id).cloned() {
                    let (scene_title, mut elements) = match &card.wire {
                        Some(WireNode::GameScene { title, elements }) if !elements.is_empty() => {
                            (title.clone(), elements.clone())
                        }
                        _ => (
                            card.title.clone(),
                            crate::game_scene::default_game_scene_for_title(&card.title),
                        ),
                    };
                    let next_el =
                        crate::game_scene::next_game_element_template(&kind, elements.len());
                    elements.push(next_el);
                    self.append_events(
                        vec![BoardEvent::ScreenWireSet {
                            card_id,
                            wire: Some(WireNode::GameScene {
                                title: scene_title,
                                elements,
                            }),
                        }],
                        cx,
                    );
                }
            }
            InlineCardAction::RemoveGameElement { card_id, index } => {
                if let Some(card) = self.state.card(&card_id).cloned() {
                    let (scene_title, mut elements) = match &card.wire {
                        Some(WireNode::GameScene { title, elements }) if !elements.is_empty() => {
                            (title.clone(), elements.clone())
                        }
                        _ => (
                            card.title.clone(),
                            crate::game_scene::default_game_scene_for_title(&card.title),
                        ),
                    };
                    if index < elements.len() {
                        elements.remove(index);
                        self.append_events(
                            vec![BoardEvent::ScreenWireSet {
                                card_id,
                                wire: Some(WireNode::GameScene {
                                    title: scene_title,
                                    elements,
                                }),
                            }],
                            cx,
                        );
                    }
                }
            }
            InlineCardAction::CycleGameElementVariant { card_id, index } => {
                if let Some(card) = self.state.card(&card_id).cloned() {
                    let (scene_title, mut elements) = match &card.wire {
                        Some(WireNode::GameScene { title, elements }) if !elements.is_empty() => {
                            (title.clone(), elements.clone())
                        }
                        _ => (
                            card.title.clone(),
                            crate::game_scene::default_game_scene_for_title(&card.title),
                        ),
                    };
                    if let Some(el) = elements.get_mut(index) {
                        crate::game_scene::cycle_game_element_variant(el);
                        self.append_events(
                            vec![BoardEvent::ScreenWireSet {
                                card_id,
                                wire: Some(WireNode::GameScene {
                                    title: scene_title,
                                    elements,
                                }),
                            }],
                            cx,
                        );
                    }
                }
            }
        }
    }

    fn add_starter_gwt(&mut self, slc: usize, cx: &mut Context<Self>) {
        let mba = self
            .state
            .cards
            .iter()
            .find(|c| c.slc == slc && c.band == "mba");
        let lba = self
            .state
            .cards
            .iter()
            .find(|c| c.slc == slc && c.band == "lba");
        let slc_lbl = self.state.slice_label(slc);
        let mut cards = Vec::new();
        if let Some(m) = mba {
            cards.push(GwtCard {
                kind: m.kind.clone(),
                title: m.title.clone(),
                props: m.props.clone(),
                collections: m.collections.clone(),
            });
        } else {
            cards.push(GwtCard {
                kind: "com".into(),
                title: format!("Given SLC{slc_lbl}"),
                props: vec![Prop {
                    name: "example".into(),
                    value: "value".into(),
                }],
                collections: Vec::new(),
            });
        }
        if let Some(l) = lba {
            cards.push(GwtCard {
                kind: l.kind.clone(),
                title: l.title.clone(),
                props: l.props.clone(),
                collections: l.collections.clone(),
            });
        } else {
            cards.push(GwtCard {
                kind: "evt".into(),
                title: format!("Then SLC{slc_lbl}"),
                props: vec![Prop {
                    name: "example".into(),
                    value: "value".into(),
                }],
                collections: Vec::new(),
            });
        }
        let rmo_id = mba.filter(|m| m.kind == "rmo").map(|m| m.id.clone());
        self.append_events(
            vec![BoardEvent::GwtTimelineAdded {
                slc: Some(slc),
                id: None,
                is_emd: rmo_id.is_some(),
                rmo_id,
                cards,
            }],
            cx,
        );
    }

    fn focus_card_highlight(&self, target_idx: usize) -> (BitSet, BitSet) {
        let mut active_cards = BitSet::with_capacity(self.state.cards.len());
        let mut active_joins = BitSet::with_capacity(self.state.joins.len());
        let Some(target) = self.state.cards.get(target_idx) else {
            return (active_cards, active_joins);
        };
        active_cards.set(target_idx);
        let link_direct = |id: &str, active_cards: &mut BitSet, active_joins: &mut BitSet| {
            for (j_idx, j) in self.state.joins.iter().enumerate() {
                if j.from_id == id || j.to_id == id {
                    active_joins.set(j_idx);
                    if let Some(&fi) = self.state.card_by_id.get(&j.from_id) {
                        active_cards.set(fi);
                    }
                    if let Some(&ti) = self.state.card_by_id.get(&j.to_id) {
                        active_cards.set(ti);
                    }
                }
            }
        };
        link_direct(&target.id, &mut active_cards, &mut active_joins);

        let slc = target.slc;
        if slc > 0 {
            match target.kind.as_str() {
                "com" => {
                    for (ci, c) in self.state.cards.iter().enumerate() {
                        if c.slc == slc && matches!(c.kind.as_str(), "scr" | "pro" | "evt" | "err") {
                            active_cards.set(ci);
                        }
                    }
                }
                "scr" | "pro" => {
                    let mba = self
                        .state
                        .cards
                        .iter()
                        .enumerate()
                        .find(|(_, c)| c.slc == slc && c.band == "mba" && (c.kind == "com" || c.kind == "rmo"));
                    if let Some((mba_idx, mba_card)) = mba {
                        active_cards.set(mba_idx);
                        if mba_card.kind == "com" {
                            for (ci, c) in self.state.cards.iter().enumerate() {
                                if c.slc == slc && matches!(c.kind.as_str(), "evt" | "err") {
                                    active_cards.set(ci);
                                }
                            }
                        } else if mba_card.kind == "rmo" {
                            link_direct(&mba_card.id, &mut active_cards, &mut active_joins);
                        }
                    }
                }
                "evt" | "err" => {
                    if let Some((com_idx, _)) = self
                        .state
                        .cards
                        .iter()
                        .enumerate()
                        .find(|(_, c)| c.slc == slc && c.band == "mba" && c.kind == "com")
                    {
                        active_cards.set(com_idx);
                        for (ci, c) in self.state.cards.iter().enumerate() {
                            if c.slc == slc && matches!(c.kind.as_str(), "scr" | "pro") {
                                active_cards.set(ci);
                            }
                        }
                    }
                }
                "rmo" => {
                    for (ci, c) in self.state.cards.iter().enumerate() {
                        if c.slc == slc && matches!(c.kind.as_str(), "scr" | "pro") {
                            active_cards.set(ci);
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(pair) = self.state.pro_pair_for_slice(slc)
            && (target.id == pair.left_pro_id
                || target.id == pair.right_pro_id
                || target.id == pair.rmo_id
                || target.id == pair.com_id
                || (target.slc == pair.right_slc && (target.kind == "evt" || target.kind == "err")))
        {
            for pid in [&pair.left_pro_id, &pair.right_pro_id, &pair.rmo_id, &pair.com_id] {
                if let Some(&pi) = self.state.card_by_id.get(pid) {
                    active_cards.set(pi);
                }
            }
            for (ci, c) in self.state.cards.iter().enumerate() {
                if c.slc == pair.right_slc && c.band == "lba" {
                    active_cards.set(ci);
                }
            }
            link_direct(&pair.rmo_id, &mut active_cards, &mut active_joins);
        }
        (active_cards, active_joins)
    }

    /// Computes active highlight bitsets + optional property/MAP hot-sets for O(1) repaint.
    fn current_highlight(&self) -> (HighlightFilter, Option<HashSet<(usize, String, String)>>, HashSet<usize>) {
        let an_on = self.modules.is_enabled("analyzer");
        let error_joins = if an_on {
            self.analysis.error_joins.clone()
        } else {
            BitSet::default()
        };
        let error_local_edges = if an_on {
            self.analysis.error_local_edges.clone()
        } else {
            HashSet::new()
        };

        if let Some(ar) = &self.active_replay
            && let Some(fam) = self.replay_index.get(ar.rmo_card_idx)
            && let Some(st) = fam.steps.get(ar.step_idx)
        {
            return (
                HighlightFilter {
                    active: true,
                    focus_fade: self.focus_fade,
                    active_joins: st.active_joins.clone(),
                    active_cards: st.active_cards.clone(),
                    error_joins,
                    error_local_edges,
                },
                None,
                HashSet::new(),
            );
        }

        let active_hover = if self.has_menu_dialog_open() {
            None
        } else {
            self.hover_target.as_ref()
        };
        if let Some(target) = self.lock_target.as_ref().or(active_hover) {
            match target {
                FocusTarget::Card { card_idx } => {
                    let (active_cards, active_joins) = self.focus_card_highlight(*card_idx);
                    return (
                        HighlightFilter {
                            active: true,
                            focus_fade: self.focus_fade,
                            active_joins,
                            active_cards,
                            error_joins,
                            error_local_edges,
                        },
                        None,
                        HashSet::new(),
                    );
                }
                FocusTarget::Prop {
                    card_idx,
                    prop,
                    value,
                } => {
                    let trace = self.prop_graph.trace_site(&self.state, *card_idx, prop, value);
                    return (
                        HighlightFilter {
                            active: true,
                            focus_fade: self.focus_fade,
                            active_joins: trace.active_joins,
                            active_cards: trace.active_cards,
                            error_joins,
                            error_local_edges,
                        },
                        Some(trace.hot_sites),
                        trace.hot_maps,
                    );
                }
                FocusTarget::Map { slc } => {
                    let trace = self.prop_graph.trace_map(&self.state, *slc);
                    return (
                        HighlightFilter {
                            active: true,
                            focus_fade: self.focus_fade,
                            active_joins: trace.active_joins,
                            active_cards: trace.active_cards,
                            error_joins,
                            error_local_edges,
                        },
                        Some(trace.hot_sites),
                        trace.hot_maps,
                    );
                }
                FocusTarget::Connector { join_idxs, .. } => {
                    let mut active_cards = BitSet::with_capacity(self.state.cards.len());
                    let mut active_joins = BitSet::with_capacity(self.state.joins.len());
                    for &jid in join_idxs {
                        active_joins.set(jid);
                        if let Some(j) = self.state.joins.get(jid) {
                            if let Some(&fi) = self.state.card_by_id.get(&j.from_id) {
                                active_cards.set(fi);
                            }
                            if let Some(&ti) = self.state.card_by_id.get(&j.to_id) {
                                active_cards.set(ti);
                            }
                        }
                    }
                    return (
                        HighlightFilter {
                            active: true,
                            focus_fade: self.focus_fade,
                            active_joins,
                            active_cards,
                            error_joins,
                            error_local_edges,
                        },
                        None,
                        HashSet::new(),
                    );
                }
            }
        }

        (
            HighlightFilter {
                active: false,
                focus_fade: self.focus_fade,
                active_joins: BitSet::default(),
                active_cards: BitSet::default(),
                error_joins,
                error_local_edges,
            },
            None,
            HashSet::new(),
        )
    }

    fn render_card(
        &self,
        card_idx: usize,
        filter: &HighlightFilter,
        hot_sites: Option<&HashSet<(usize, String, String)>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let card: &Card = &self.state.cards[card_idx];
        let rect = self.layout.card_rects[card_idx];
        let s_scale = self.config.scale;
        let has_replay =
            !self.editing && card.kind == "rmo" && self.replay_index.get(card_idx).is_some();
        let is_replaying = self
            .active_replay
            .as_ref()
            .is_some_and(|r| r.rmo_card_idx == card_idx);
        let is_locked = match &self.lock_target {
            Some(FocusTarget::Card { card_idx: li }) => *li == card_idx,
            Some(FocusTarget::Prop { card_idx: li, .. }) => *li == card_idx,
            _ => false,
        };
        let is_picker_target = self
            .connect_picker_card_id
            .as_deref()
            .is_some_and(|id| id == card.id);
        let picker_target_id = self
            .connect_picker_card_id
            .as_ref()
            .filter(|tgt_id| self.is_eligible_source_card(card, tgt_id))
            .cloned();
        let is_picker_linked = picker_target_id
            .as_ref()
            .is_some_and(|tgt_id| self.is_joined(&card.id, tgt_id));
        let linked_count = if card.kind == "rmo" || card.kind == "scr" || card.kind == "pro" {
            self.state
                .joins
                .iter()
                .filter(|j| j.to_id == card.id)
                .count()
        } else {
            0
        };
        let can_connect = self.editing
            && (card.kind == "rmo"
                || ((card.kind == "scr" || card.kind == "pro")
                    && (linked_count > 0 || !self.eligible_sources_for(&card.id).is_empty())));

        let opacity = if is_replaying || picker_target_id.is_some() || is_picker_target {
            1.0
        } else if filter.active && !filter.active_cards.contains(card_idx) {
            self.focus_fade
        } else {
            1.0
        };

        let (hdr_bg, body_bg) = card_colors(&card.kind);
        let title_sz = (13.0 * s_scale).clamp(3.5, 32.0);
        let cid_for_click = card.id.clone();
        let picker_tgt_click = picker_target_id.clone();

        let mut card_div = div()
            .id(("emd-card", card_idx))
            .w(px(rect.w))
            .rounded(px(4.0))
            .bg(body_bg)
            .text_color(text_primary())
            .border_1()
            .border_color(if is_locked || is_replaying || is_picker_target || is_picker_linked {
                rgb(0x2563eb)
            } else if picker_target_id.is_some() {
                rgb(0xf59e0b)
            } else {
                border_subtle().into()
            })
            .shadow_sm()
            .when(self.hover_card_raw == Some(card_idx), |d| d.shadow_lg())
            .opacity(opacity)
            .overflow_hidden()
            .on_hover(cx.listener(move |this, hovered, _window, cx| {
                if this.active_replay.is_some()
                    || this.has_menu_dialog_open()
                    || this.merge_popout.is_some()
                {
                    return;
                }
                if *hovered {
                    if this.hover_card_raw != Some(card_idx) {
                        this.hover_card_raw = Some(card_idx);
                        cx.notify();
                    }
                    if this.hover_cards && !this.editing {
                        this.schedule_hover(Some(FocusTarget::Card { card_idx }), cx);
                    }
                } else {
                    if this.hover_card_raw == Some(card_idx) {
                        this.hover_card_raw = None;
                        cx.notify();
                    }
                    if matches!(this.hover_target, Some(FocusTarget::Card { card_idx: hi }) if hi == card_idx)
                    {
                        this.schedule_hover(None, cx);
                    }
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    let pos = (f32::from(ev.position.x), f32::from(ev.position.y));
                    if this.active_replay.is_some() {
                        this.focus_handle.focus(window, cx);
                        this.active_replay = None;
                        cx.notify();
                        return;
                    }
                    if let Some(tgt_id) = &picker_tgt_click {
                        this.focus_handle.focus(window, cx);
                        this.toggle_join(cid_for_click.clone(), tgt_id.clone(), cx);
                        return;
                    }
                    let action = (!this.editing)
                        .then_some(PendingClickAction::ToggleLock(FocusTarget::Card { card_idx }));
                    this.arm_pan_or_click(pos, action, window, cx);
                }),
            );

        // Card Header
        let cid_for_edit = card.id.clone();
        let title_target = EditTarget::CardTitle(cid_for_edit.clone());
        let title_editing = self
            .inline_edit
            .as_ref()
            .is_some_and(|e| e.target == title_target);
        let cur_title = card.title.clone();
        let title_shown = if cur_title.is_empty() {
            "(untitled)".to_string()
        } else {
            cur_title.clone()
        };
        let header = div()
            .px(px(8.0 * s_scale))
            .py(px(5.0 * s_scale))
            .bg(hdr_bg)
            .flex()
            .flex_row()
            .justify_between()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .id(("card-title", card_idx))
                    .flex_1()
                    .text_size(px(title_sz))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(text_primary())
                    .when(title_editing, |d| {
                        d.px(px(4.0))
                            .py(px(1.0))
                            .rounded(px(3.0))
                            .bg(surface_bg())
                            .border_1()
                            .border_color(accent_border())
                    })
                    .when(self.editing, |d| {
                        let tgt = title_target.clone();
                        let val = cur_title.clone();
                        d.cursor_text().on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.focus_handle.focus(window, cx);
                                this.start_inline_edit_with_ime(tgt.clone(), val.clone(), window, cx);
                            }),
                        )
                    })
                    .child(render_target_text(
                        self.inline_edit.as_ref(),
                        &title_target,
                        title_shown,
                        title_sz,
                        text_primary(),
                    )),
            )
            .when(picker_target_id.is_some(), |d| {
                d.child(
                    div()
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded(px(4.0))
                        .bg(if is_picker_linked {
                            rgb(0x2563eb)
                        } else {
                            rgb(0xf59e0b)
                        })
                        .text_size(px(10.5))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(rgb(0xffffff))
                        .child(if is_picker_linked { "✓ Linked" } else { "+ Link" }),
                )
            })
            .when(can_connect, |d| {
                let cid_pick = card.id.clone();
                let label = if card.kind == "rmo" {
                    if linked_count > 0 {
                        format!("🔗 Events ({linked_count})")
                    } else {
                        "🔗 Events".to_string()
                    }
                } else {
                    format!("🔗 ({linked_count})")
                };
                d.child(
                    div()
                        .id(("connect-events-btn", card_idx))
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded(px(4.0))
                        .bg(if is_picker_target {
                            accent_border()
                        } else {
                            surface_bg()
                        })
                        .border_1()
                        .border_color(border_subtle())
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(if is_picker_target {
                            rgb(0xffffff).into()
                        } else {
                            text_primary()
                        })
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.focus_handle.focus(window, cx);
                                if this.connect_picker_card_id.as_deref() == Some(cid_pick.as_str())
                                {
                                    this.connect_picker_card_id = None;
                                } else {
                                    this.connect_picker_card_id = Some(cid_pick.clone());
                                    this.active_replay = None;
                                    this.history_open = false;
                                    this.history_list_open = false;
                                    this.history_heads_open = false;
                                    this.settings_open = false;
                                    this.clear_hover_state();
                                }
                                cx.notify();
                            }),
                        )
                        .child(label),
                )
            })
            .when(has_replay, |d| {
                let show_clock = is_replaying || self.hover_card_raw == Some(card_idx);
                let icon_sz = (15.0 * s_scale).clamp(6.0, 22.0);
                d.child(
                    div()
                        .id(("rmo-replay-btn", card_idx))
                        .p(px(2.5))
                        .rounded(px(4.0))
                        .bg(if is_replaying {
                            surface_muted()
                        } else {
                            hsla(0.0, 0.0, 0.0, 0.0)
                        })
                        .opacity(if show_clock { 1.0 } else { 0.0 })
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(show_clock, |b| b.cursor_pointer())
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.focus_handle.focus(window, cx);
                                this.open_rmo_replay(card_idx, cx);
                            }),
                        )
                        .on_scroll(cx.listener(move |this, ev: &ScrollEvent, window, cx| {
                            cx.stop_propagation();
                            this.focus_handle.focus(window, cx);
                            if this
                                .active_replay
                                .as_ref()
                                .is_none_or(|ar| ar.rmo_card_idx != card_idx)
                            {
                                this.open_rmo_replay(card_idx, cx);
                            }
                            this.handle_replay_scroll_event(ev, cx);
                        }))
                        .child(paint_clock_icon(icon_sz, text_primary())),
                )
            })
            .when(self.editing && (card.kind == "evt" || card.kind == "err"), |d| {
                let cid_flip = card.id.clone();
                let is_err = card.kind == "err";
                d.child(
                    div()
                        .id(("toggle-lba-kind-btn", card_idx))
                        .px(px(5.0))
                        .py(px(1.0))
                        .rounded(px(4.0))
                        .bg(surface_bg())
                        .border_1()
                        .border_color(border_subtle())
                        .text_size(px(9.5))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(if is_err { err_hdr() } else { text_muted() })
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.focus_handle.focus(window, cx);
                                this.toggle_lba_kind_inline(cid_flip.clone(), cx);
                            }),
                        )
                        .child(if is_err { "ERR" } else { "EVT" }),
                )
            })
            .when(self.editing && card.kind != "scr", |d| {
                let cid = card.id.clone();
                d.child(
                    div()
                        .id(("del-card-btn", card_idx))
                        .px(px(5.0))
                        .rounded(px(99.0))
                        .bg(surface_glass())
                        .text_size(px(11.0))
                        .text_color(err_hdr())
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _window, cx| {
                                cx.stop_propagation();
                                if let Some(pair) = this.state.pro_pair_for_pro_card(&cid) {
                                    this.append_events(
                                        vec![
                                            BoardEvent::SliceRemoved { slc: pair.right_slc },
                                            BoardEvent::SliceRemoved { slc: pair.left_slc },
                                        ],
                                        cx,
                                    );
                                } else {
                                    this.append_events(
                                        vec![BoardEvent::CardRemoved {
                                            card_id: cid.clone(),
                                        }],
                                        cx,
                                    );
                                }
                            }),
                        )
                        .child("×"),
                )
            });

        card_div = card_div.child(header);
        if card.kind == "rmo"
            && let Some(svcs) = self.state.rmo_svc_violations().get(&card.id)
        {
            card_div = card_div.child(
                div()
                    .px(px(7.0 * s_scale))
                    .py(px(2.5 * s_scale))
                    .bg(map_bg())
                    .border_b_1()
                    .border_color(if is_dark_mode() {
                        rgb(0xd97706)
                    } else {
                        rgb(0xf59e0b)
                    })
                    .text_size(px((10.0 * s_scale).clamp(8.5, 13.0)))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(map_fg())
                    .child(format!(
                        "⚠ Multi-SVC ({}) — use PRO to cross SVCs",
                        svcs.join(" / ")
                    )),
            );
        }

        let view_interactive = !self.editing && self.active_replay.is_none();
        // Card Body
        if card.kind == "pro" {
            let gear_col = if is_dark_mode() {
                rgb(0xcbd5e1).into()
            } else {
                rgb(0x334155).into()
            };
            if self.editing {
                let cid_add = card.id.clone();
                if card.props.is_empty() {
                    card_div = card_div.child(
                        div()
                            .p(px(8.0 * s_scale))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(4.0 * s_scale))
                            .child(paint_pro_gear_full(34.0 * s_scale, gear_col))
                            .child(
                                div()
                                    .id(("pro-body-add-prop", card_idx))
                                    .px(px(5.0))
                                    .py(px(1.5))
                                    .rounded(px(3.0))
                                    .border_1()
                                    .border_color(border_subtle())
                                    .bg(surface_bg())
                                    .text_size(px((9.5 * s_scale).clamp(8.0, 12.0)))
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .text_color(text_muted())
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.focus_handle.focus(window, cx);
                                            this.handle_inline_card_action(
                                                InlineCardAction::AddProp {
                                                    card_id: cid_add.clone(),
                                                },
                                                window,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child("+ prop"),
                            ),
                    );
                } else {
                    let body_nodes = render_editable_card_body(
                        card,
                        card_idx,
                        s_scale,
                        self.inline_edit.as_ref(),
                        false,
                        cx,
                        |this, act, window, cx| {
                            this.focus_handle.focus(window, cx);
                            this.handle_inline_card_action(act, window, cx);
                        },
                    );
                    card_div = card_div.child(
                        div()
                            .p(px(7.0 * s_scale))
                            .flex()
                            .flex_col()
                            .gap(px(4.0 * s_scale))
                            .children(body_nodes)
                            .child(
                                div()
                                    .pt(px(2.0 * s_scale))
                                    .flex()
                                    .justify_center()
                                    .child(paint_pro_gear_full(26.0 * s_scale, gear_col)),
                            ),
                    );
                }
            } else if card.props.is_empty() {
                card_div = card_div.child(
                    div()
                        .p(px(8.0 * s_scale))
                        .flex()
                        .justify_center()
                        .items_center()
                        .child(paint_pro_gear_full(34.0 * s_scale, gear_col)),
                );
            } else {
                let error_sites = self
                    .modules
                    .is_enabled("analyzer")
                    .then_some(&self.analysis.error_sites);
                let body_nodes = render_card_data_body_interactive(
                    card_idx,
                    &card.props,
                    &[],
                    s_scale,
                    view_interactive,
                    hot_sites,
                    error_sites,
                    cx,
                    |this, hovered, ci, prop, val, _window, cx| {
                        if !this.hover_values || this.merge_popout.is_some() {
                            return;
                        }
                        if hovered {
                            this.schedule_hover(
                                Some(FocusTarget::Prop {
                                    card_idx: ci,
                                    prop,
                                    value: val,
                                }),
                                cx,
                            );
                        } else if matches!(
                            &this.hover_target,
                            Some(FocusTarget::Prop { card_idx: hi, prop: hp, value: hv })
                                if *hi == ci && hp == &prop && hv == &val
                        ) {
                            this.schedule_hover(None, cx);
                        }
                    },
                    |this, ci, prop, val, window, cx| {
                        let p = window.mouse_position();
                        this.arm_pan_or_click(
                            (f32::from(p.x), f32::from(p.y)),
                            Some(PendingClickAction::ToggleLock(FocusTarget::Prop {
                                card_idx: ci,
                                prop,
                                value: val,
                            })),
                            window,
                            cx,
                        );
                    },
                );
                card_div = card_div.child(
                    div()
                        .p(px(7.0 * s_scale))
                        .flex()
                        .flex_col()
                        .gap(px(4.0 * s_scale))
                        .children(body_nodes)
                        .child(
                            div()
                                .pt(px(2.0 * s_scale))
                                .flex()
                                .justify_center()
                                .child(paint_pro_gear_full(26.0 * s_scale, gear_col)),
                        ),
                );
            }
        } else if card.kind == "scr" {
            let video_games_on = self.modules.is_enabled("video-games");
            if self.editing {
                let wf = if video_games_on {
                    render_editable_game_scene(card, card_idx, s_scale, cx, |this, act, window, cx| {
                        this.focus_handle.focus(window, cx);
                        this.handle_inline_card_action(act, window, cx);
                    })
                } else {
                    render_editable_wireframe(
                        card,
                        card_idx,
                        s_scale,
                        self.inline_edit.as_ref(),
                        cx,
                        |this, act, window, cx| {
                            this.focus_handle.focus(window, cx);
                            this.handle_inline_card_action(act, window, cx);
                        },
                    )
                };
                card_div = card_div.child(div().p(px(6.0 * s_scale)).child(wf));
            } else if video_games_on {
                let scene = match &card.wire {
                    Some(WireNode::GameScene { title, elements }) => {
                        crate::game_scene::render_game_scene_canvas(
                            if title.trim().is_empty() {
                                &card.title
                            } else {
                                title
                            },
                            elements,
                            s_scale,
                        )
                    }
                    _ => crate::game_scene::render_game_scene_canvas(
                        &card.title,
                        &crate::game_scene::default_game_scene_for_title(&card.title),
                        s_scale,
                    ),
                };
                card_div = card_div.child(div().p(px(5.0 * s_scale)).child(scene));
            } else if let Some(wire) = &card.wire {
                let mut err_props: HashSet<(String, String)> = HashSet::new();
                for j in &self.state.joins {
                    if j.to_id == card.id
                        && let Some(src) = self.state.card(&j.from_id)
                        && src.kind == "err"
                    {
                        for p in &src.props {
                            let k = p.name.trim();
                            let v = p.value.trim();
                            if !k.is_empty() && !v.is_empty() {
                                err_props.insert((k.to_string(), v.to_string()));
                            }
                        }
                    }
                }
                let error_sites = self
                    .modules
                    .is_enabled("analyzer")
                    .then_some(&self.analysis.error_sites);
                let wf = render_wireframe_interactive(
                    card_idx,
                    wire,
                    s_scale,
                    view_interactive,
                    hot_sites,
                    (!err_props.is_empty()).then_some(&err_props),
                    error_sites,
                    cx,
                    |this, hovered, ci, prop, val, _window, cx| {
                        if !this.hover_values || this.merge_popout.is_some() {
                            return;
                        }
                        if hovered {
                            this.schedule_hover(
                                Some(FocusTarget::Prop {
                                    card_idx: ci,
                                    prop,
                                    value: val,
                                }),
                                cx,
                            );
                        } else if matches!(
                            &this.hover_target,
                            Some(FocusTarget::Prop { card_idx: hi, prop: hp, value: hv })
                                if *hi == ci && hp == &prop && hv == &val
                        ) {
                            this.schedule_hover(None, cx);
                        }
                    },
                    |this, ci, prop, val, window, cx| {
                        let p = window.mouse_position();
                        this.arm_pan_or_click(
                            (f32::from(p.x), f32::from(p.y)),
                            Some(PendingClickAction::ToggleLock(FocusTarget::Prop {
                                card_idx: ci,
                                prop,
                                value: val,
                            })),
                            window,
                            cx,
                        );
                    },
                );
                card_div = card_div.child(div().p(px(6.0 * s_scale)).child(wf));
            }
        } else if is_replaying
            && let Some(snap) = self
                .active_replay
                .as_ref()
                .and_then(|ar| self.replay_index.get(card_idx)?.steps.get(ar.step_idx))
                .map(|st| &st.rmo_snapshot)
        {
            card_div = card_div.child(
                div()
                    .p(px(7.0 * s_scale))
                    .flex()
                    .flex_col()
                    .gap(px(4.0 * s_scale))
                    .children(render_rmo_snapshot_body(snap, s_scale)),
            );
        } else if self.editing {
            let body_nodes = render_editable_card_body(
                card,
                card_idx,
                s_scale,
                self.inline_edit.as_ref(),
                matches!(card.kind.as_str(), "com" | "rmo" | "err"),
                cx,
                |this, act, window, cx| {
                    this.focus_handle.focus(window, cx);
                    this.handle_inline_card_action(act, window, cx);
                },
            );
            card_div = card_div.child(
                div()
                    .w_full()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .p(px(7.0 * s_scale))
                    .flex()
                    .flex_col()
                    .gap(px(4.0 * s_scale))
                    .children(body_nodes),
            );
        } else {
            let error_sites = self
                .modules
                .is_enabled("analyzer")
                .then_some(&self.analysis.error_sites);
            let body_nodes = render_card_data_body_interactive(
                card_idx,
                &card.props,
                &card.collections,
                s_scale,
                view_interactive,
                hot_sites,
                error_sites,
                cx,
                |this, hovered, ci, prop, val, _window, cx| {
                    if !this.hover_values || this.merge_popout.is_some() {
                        return;
                    }
                    if hovered {
                        this.schedule_hover(
                            Some(FocusTarget::Prop {
                                card_idx: ci,
                                prop,
                                value: val,
                            }),
                            cx,
                        );
                    } else if matches!(
                        &this.hover_target,
                        Some(FocusTarget::Prop { card_idx: hi, prop: hp, value: hv })
                            if *hi == ci && hp == &prop && hv == &val
                    ) {
                        this.schedule_hover(None, cx);
                    }
                },
                |this, ci, prop, val, window, cx| {
                    let p = window.mouse_position();
                    this.arm_pan_or_click(
                        (f32::from(p.x), f32::from(p.y)),
                        Some(PendingClickAction::ToggleLock(FocusTarget::Prop {
                            card_idx: ci,
                            prop,
                            value: val,
                        })),
                        window,
                        cx,
                    );
                },
            );
            card_div = card_div.child(
                div()
                    .w_full()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .p(px(7.0 * s_scale))
                    .flex()
                    .flex_col()
                    .gap(px(4.0 * s_scale))
                    .children(body_nodes),
            );
        }

        card_div.into_any_element()
    }

    fn render_visible_slice_cells(
        &self,
        vis: RangeInclusive<usize>,
        ox: f32,
        oy: f32,
        filter: &HighlightFilter,
        hot_sites: Option<&HashSet<(usize, String, String)>>,
        hot_maps: &HashSet<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let s_scale = self.config.scale;
        let tile = self.config.tile;
        let an_on = self.modules.is_enabled("analyzer");
        let port_is_err = |join_idx: Option<usize>| -> bool {
            an_on && join_idx.is_some_and(|j| self.analysis.error_joins.contains(j))
        };
        let upper_local_err = |slc: usize, uba_cards: &[usize]| -> bool {
            if !an_on {
                return false;
            }
            let Some(mba_cards) = self.layout.cell_cards.get(&(slc, 1, String::new())) else {
                return false;
            };
            uba_cards.iter().any(|&uc| {
                mba_cards
                    .iter()
                    .any(|&mc| self.analysis.is_local_edge_error(uc, mc))
            })
        };
        let lower_local_err = |slc: usize| -> bool {
            if !an_on {
                return false;
            }
            let Some(mba_cards) = self.layout.cell_cards.get(&(slc, 1, String::new())) else {
                return false;
            };
            self.state
                .cards
                .iter()
                .enumerate()
                .filter(|(_, c)| c.slc == slc && c.band == "lba")
                .any(|(li, _)| mba_cards.iter().any(|&mc| self.analysis.is_local_edge_error(mc, li)))
        };
        let upper_corridor_alpha = |slc: usize| -> f32 {
            if !filter.active {
                return 1.0;
            }
            let has_uba = self.state.cards.iter().enumerate().any(|(i, c)| {
                c.slc == slc && c.band == "uba" && filter.active_cards.contains(i)
            });
            let has_mba = self.state.cards.iter().enumerate().any(|(i, c)| {
                c.slc == slc && c.band == "mba" && filter.active_cards.contains(i)
            });
            if has_uba && has_mba { 1.0 } else { self.focus_fade }
        };
        let lower_corridor_alpha = |slc: usize| -> f32 {
            if !filter.active {
                return 1.0;
            }
            let has_com = self.state.cards.iter().enumerate().any(|(i, c)| {
                c.slc == slc && c.band == "mba" && c.kind == "com" && filter.active_cards.contains(i)
            });
            let has_lba = self.state.cards.iter().enumerate().any(|(i, c)| {
                c.slc == slc && c.band == "lba" && filter.active_cards.contains(i)
            });
            if has_com && has_lba { 1.0 } else { self.focus_fade }
        };

        // Slice headers + WFL spans (sticky Y at top = 0)
        for s in vis.clone() {
            let si = s - 1;
            let x = self.layout.col_x[si] - ox;
            let w = self.layout.col_w[si];
            out.push(
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(2.0))
                    .w(px(w))
                    .px(px(6.0))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(text_muted())
                            .child(format!("SLC{}", self.state.slice_label(s))),
                    )
                    .when(self.editing, |d| {
                        d.child(
                            div()
                                .id(("del-slc", s))
                                .px(px(5.0))
                                .rounded(px(4.0))
                                .bg(err_bg())
                                .text_size(px(10.5))
                                .text_color(if is_dark_mode() { text_primary() } else { rgb(0x991b1b).into() })
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _window, cx| {
                                        cx.stop_propagation();
                                        let evs = if let Some(pair) = this.state.pro_pair_for_slice(s) {
                                            vec![
                                                BoardEvent::SliceRemoved { slc: pair.right_slc },
                                                BoardEvent::SliceRemoved { slc: pair.left_slc },
                                            ]
                                        } else {
                                            vec![BoardEvent::SliceRemoved { slc: s }]
                                        };
                                        this.append_events(evs, cx);
                                    }),
                                )
                                .child("×"),
                        )
                    })
                    .into_any_element(),
            );
        }

        let port_style = |join_idx: Option<usize>| -> (f32, bool) {
            if !filter.active {
                (1.0, false)
            } else if join_idx.is_some_and(|ji| filter.active_joins.contains(ji)) {
                (1.0, false)
            } else {
                (self.focus_fade, false)
            }
        };

        // UBA rows for visible slices only: interleaved rows share vertical space below each
        // top-aligned UI down to `upper_conn_y`. Render stems & PRO docks behind active SCRs,
        // and elevate any hovered/locked/edited SCR above overlapping sibling SCRs in the slice.
        let mut uba_pro_docks: Vec<AnyElement> = Vec::new();
        let mut uba_cards_base: Vec<AnyElement> = Vec::new();
        let mut uba_cards_elevated: Vec<AnyElement> = Vec::new();
        let uba_bottom_y = self.layout.upper_conn_y;
        let mut scr_count_by_slc: HashMap<usize, usize> = HashMap::new();
        for c in &self.state.cards {
            if c.band == "uba" && c.kind == "scr" && c.slc >= 1 {
                *scr_count_by_slc.entry(c.slc).or_default() += 1;
            }
        }
        let is_card_idx_elevated = |ci: usize| -> bool {
            if self.hover_card_raw == Some(ci) {
                return true;
            }
            if matches!(self.lock_target, Some(FocusTarget::Card { card_idx }) | Some(FocusTarget::Prop { card_idx, .. }) if card_idx == ci)
            {
                return true;
            }
            if let Some(cid) = self.state.cards.get(ci).map(|c| c.id.as_str())
                && let Some(edit) = &self.inline_edit
            {
                return match &edit.target {
                    EditTarget::CardTitle(t)
                    | EditTarget::CardPropName { card_id: t, .. }
                    | EditTarget::CardPropVal { card_id: t, .. }
                    | EditTarget::CardColCaption { card_id: t, .. }
                    | EditTarget::CardColHeader { card_id: t, .. }
                    | EditTarget::CardColCell { card_id: t, .. }
                    | EditTarget::CardWireItem { card_id: t, .. } => t == cid,
                    _ => false,
                };
            }
            false
        };

        for (u_idx, usr) in self.state.usrs.iter().enumerate() {
            let Some(&uba_y) = self.layout.uba_y.get(u_idx) else {
                continue;
            };
            if uba_bottom_y - oy < -40.0 || uba_y - oy > self.viewport_h + 40.0 {
                continue;
            }
            for s in vis.clone() {
                let si = s - 1;
                let x = self.layout.col_x[si] - ox;
                let w = self.layout.col_w[si];
                let col_x_start = self.layout.col_x[si];
                let cards_here = self
                    .layout
                    .cell_cards
                    .get(&(s, 0, usr.lane.clone()))
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                if cards_here.is_empty() {
                    continue;
                }
                let gap_mode = self.layout.corridors.uba_gap_mode(&self.state, s, u_idx);
                let shaft_alpha = upper_corridor_alpha(s);

                let u_inbound: Vec<_> = self
                    .layout
                    .upper_band
                    .inbound_ports
                    .iter()
                    .filter(|p| p.si == si)
                    .collect();
                let l_uba_inbound: Vec<_> = self
                    .layout
                    .lower_band
                    .inbound_ports
                    .iter()
                    .filter(|p| {
                        p.si == si
                            && p.card_idx
                                .and_then(|ci| self.state.cards.get(ci))
                                .is_some_and(|c| c.band == "uba")
                    })
                    .collect();

                if cards_here.len() == 1
                    && self.state.cards[cards_here[0]].kind == "pro"
                    && let Some(pair) = self
                        .layout
                        .pro_pairs
                        .iter()
                        .find(|p| {
                            p.left_pro_id == self.state.cards[cards_here[0]].id
                                || p.right_pro_id == self.state.cards[cards_here[0]].id
                        })
                {
                    let c_idx = cards_here[0];
                    let is_left = pair.left_pro_id == self.state.cards[c_idx].id;
                    let pro_alpha = if filter.active && !filter.active_cards.contains(c_idx) {
                        self.focus_fade
                    } else {
                        1.0
                    };
                    let gear_fill = if is_dark_mode() {
                        rgb(0xcbd5e1).into()
                    } else {
                        rgb(0x334155).into()
                    };
                    let dock_h = (uba_bottom_y - uba_y).max(76.0 * s_scale);
                    let lp_card = self.state.card(&pair.left_pro_id);
                    let rp_card = self.state.card(&pair.right_pro_id);
                    let has_pro_card = lp_card.is_some_and(|c| !c.props.is_empty())
                        || rp_card.is_some_and(|c| !c.props.is_empty());
                    let dock_err = an_on
                        && self
                            .state
                            .card_by_id
                            .get(if is_left { &pair.rmo_id } else { &pair.com_id })
                            .is_some_and(|&pi| self.analysis.is_local_edge_error(c_idx, pi));
                    let dock_shaft_alpha = if !filter.active {
                        1.0
                    } else {
                        upper_corridor_alpha(s)
                    };
                    let gear_top_offset = if has_pro_card {
                        let lp_rect = self
                            .state
                            .card_by_id
                            .get(&pair.left_pro_id)
                            .and_then(|&li| self.layout.card_rects.get(li))
                            .copied()
                            .unwrap_or_default();
                        ((lp_rect.y - uba_y) + lp_rect.h + (6.0 * s_scale).round()).round()
                    } else {
                        (28.0 * s_scale).round()
                    };
                    let dock_el = paint_pro_gear_half_dock(
                        is_left,
                        (44.0 * s_scale).round(),
                        gear_top_offset,
                        self.layout.col_cx(si) - col_x_start,
                        tile,
                        gear_fill,
                        pro_alpha.min(dock_shaft_alpha.max(pro_alpha * 0.85)),
                        dock_err,
                    );
                    uba_pro_docks.push(
                        div()
                            .id(("pro-half-cell", c_idx))
                            .absolute()
                            .left(px(x))
                            .top(px(uba_y - oy))
                            .w(px(w))
                            .h(px(dock_h))
                            .cursor_pointer()
                            .on_hover(cx.listener(move |this, hovered, _window, cx| {
                                        if this.active_replay.is_some()
                                            || this.has_menu_dialog_open()
                                            || this.merge_popout.is_some()
                                        {
                                            return;
                                        }
                                        if *hovered {
                                            if this.hover_card_raw != Some(c_idx) {
                                                this.hover_card_raw = Some(c_idx);
                                                cx.notify();
                                            }
                                            if this.hover_cards && !this.editing {
                                                this.schedule_hover(
                                                    Some(FocusTarget::Card { card_idx: c_idx }),
                                                    cx,
                                                );
                                            }
                                        } else {
                                            if this.hover_card_raw == Some(c_idx) {
                                                this.hover_card_raw = None;
                                                cx.notify();
                                            }
                                            if matches!(
                                                this.hover_target,
                                                Some(FocusTarget::Card { card_idx: hi }) if hi == c_idx
                                            ) {
                                                this.schedule_hover(None, cx);
                                            }
                                        }
                                    }))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                            cx.stop_propagation();
                                            let pos = (
                                                f32::from(ev.position.x),
                                                f32::from(ev.position.y),
                                            );
                                            if this.active_replay.is_some() {
                                                this.focus_handle.focus(window, cx);
                                                this.active_replay = None;
                                                cx.notify();
                                                return;
                                            }
                                            let action = (!this.editing).then_some(
                                                PendingClickAction::ToggleLock(FocusTarget::Card {
                                                    card_idx: c_idx,
                                                }),
                                            );
                                            this.arm_pan_or_click(pos, action, window, cx);
                                        }),
                                    )
                            .child(dock_el)
                            .into_any_element(),
                    );
                } else {
                    let has_card_below = ((u_idx + 1)..self.state.usrs.len()).any(|u2| {
                        self.layout
                            .cell_cards
                            .get(&(s, 0, self.state.usrs[u2].lane.clone()))
                            .is_some_and(|v| !v.is_empty())
                    });
                    let mut bottom_shafts = Vec::new();
                    if !has_card_below {
                        let has_center_inbound =
                            u_inbound.iter().chain(l_uba_inbound.iter()).any(|p| {
                                p.card_idx.is_some_and(|ci| cards_here.contains(&ci))
                                    && (p.x - col_x_start - w * 0.5).abs() < 1.5
                            });
                        if gap_mode != UbaGapMode::None && !has_center_inbound {
                            bottom_shafts.push(PortShaft {
                                rel_x: Some(self.layout.col_cx(si) - col_x_start),
                                arrow_up: gap_mode == UbaGapMode::ArrowUpShaft,
                                arrow_down: false,
                                alpha: shaft_alpha,
                                hot: false,
                                is_error: upper_local_err(s, cards_here),
                            });
                        }
                        for port in u_inbound.iter().chain(l_uba_inbound.iter()) {
                            if port.card_idx.is_some_and(|ci| cards_here.contains(&ci)) {
                                let (pa, phot) = port_style(port.join_idx);
                                bottom_shafts.push(PortShaft {
                                    rel_x: Some(port.x - col_x_start),
                                    arrow_up: true,
                                    arrow_down: false,
                                    alpha: pa,
                                    hot: phot,
                                    is_error: port_is_err(port.join_idx),
                                });
                            }
                        }
                    }

                    let cell_h = (uba_bottom_y - uba_y).max(40.0 * s_scale);
                    let elevated = scr_count_by_slc.get(&s).copied().unwrap_or(0) > 1
                        && cards_here.iter().any(|&ci| is_card_idx_elevated(ci));
                    let mut cell = div()
                        .absolute()
                        .left(px(x))
                        .top(px(uba_y - oy))
                        .w(px(w))
                        .pt(px((8.0 * s_scale).round()))
                        .flex()
                        .flex_col()
                        .items_center();
                    if !bottom_shafts.is_empty() {
                        cell = cell.h(px(cell_h));
                    }
                    for &c_idx in cards_here {
                        cell = cell.child(self.render_card(c_idx, filter, hot_sites, cx));
                    }
                    if !bottom_shafts.is_empty() {
                        cell = cell.child(paint_ports_gap_flex(8.0, tile, bottom_shafts));
                    }
                    if elevated {
                        uba_cards_elevated.push(cell.into_any_element());
                    } else {
                        uba_cards_base.push(cell.into_any_element());
                    }
                }
            }
        }
        out.extend(uba_pro_docks);
        out.extend(uba_cards_base);
        out.extend(uba_cards_elevated);

        // Centered PRO pair title overlay across the slice seam
        for (pair_idx, pair) in self.layout.pro_pairs.iter().enumerate() {
            let vis_pair = (pair.left_slc >= *vis.start() && pair.left_slc <= *vis.end())
                || (pair.right_slc >= *vis.start() && pair.right_slc <= *vis.end());
            if !vis_pair {
                continue;
            }
            let Some(u_idx) = self.state.usrs.iter().position(|u| u.lane == pair.lane) else {
                continue;
            };
            let Some(&uba_y) = self.layout.uba_y.get(u_idx) else {
                continue;
            };
            let row_y = uba_y - oy;
            if self.layout.upper_conn_y - oy < -40.0 || row_y > self.viewport_h + 40.0 {
                continue;
            }
            let Some(&lp_idx) = self.state.card_by_id.get(&pair.left_pro_id) else {
                continue;
            };
            let left_pro = &self.state.cards[lp_idx];
            let seam_x = self.layout.col_x[pair.right_slc - 1] - ox;
            let title_target = EditTarget::CardTitle(pair.left_pro_id.clone());
            let title_editing = self
                .inline_edit
                .as_ref()
                .is_some_and(|e| e.target == title_target);
            let title_sz = (12.5 * s_scale).clamp(3.5, 30.0);
            let title_str = left_pro.title.clone();
            let cid_ed = pair.left_pro_id.clone();
            let right_slc = pair.right_slc;
            let left_slc = pair.left_slc;
            let pro_alpha = if filter.active && !filter.active_cards.contains(lp_idx) {
                self.focus_fade
            } else {
                1.0
            };

            let right_pro_card = self
                .state
                .card_by_id
                .get(&pair.right_pro_id)
                .and_then(|&ri| self.state.cards.get(ri));
            let pro_props = if !left_pro.props.is_empty() {
                &left_pro.props
            } else if let Some(rc) = right_pro_card
                && !rc.props.is_empty()
            {
                &rc.props
            } else {
                &left_pro.props
            };

            if !pro_props.is_empty() {
                let lp_rect = self
                    .layout
                    .card_rects
                    .get(lp_idx)
                    .copied()
                    .unwrap_or_default();
                let card_w = (lp_rect.w * 2.0).max(176.0 * s_scale);
                let error_sites = an_on.then_some(&self.analysis.error_sites);
                let view_interactive = !self.editing && self.active_replay.is_none();
                let body_nodes = if self.editing {
                    render_editable_card_body(
                        left_pro,
                        lp_idx,
                        s_scale,
                        self.inline_edit.as_ref(),
                        false,
                        cx,
                        |this, act, window, cx| {
                            this.focus_handle.focus(window, cx);
                            this.handle_inline_card_action(act, window, cx);
                        },
                    )
                } else {
                    render_card_data_body_interactive(
                        lp_idx,
                        pro_props,
                        &[],
                        s_scale,
                        view_interactive,
                        hot_sites,
                        error_sites,
                        cx,
                        |this, hovered, ci, prop, val, _window, cx| {
                            if !this.hover_values || this.merge_popout.is_some() {
                                return;
                            }
                            if hovered {
                                this.schedule_hover(
                                    Some(FocusTarget::Prop {
                                        card_idx: ci,
                                        prop,
                                        value: val,
                                    }),
                                    cx,
                                );
                            } else if matches!(
                                &this.hover_target,
                                Some(FocusTarget::Prop { card_idx: hi, prop: hp, value: hv })
                                    if *hi == ci && hp == &prop && hv == &val
                            ) {
                                this.schedule_hover(None, cx);
                            }
                        },
                        |this, ci, prop, val, window, cx| {
                            let p = window.mouse_position();
                            this.arm_pan_or_click(
                                (f32::from(p.x), f32::from(p.y)),
                                Some(PendingClickAction::ToggleLock(FocusTarget::Prop {
                                    card_idx: ci,
                                    prop,
                                    value: val,
                                })),
                                window,
                                cx,
                            );
                        },
                    )
                };
                let card_bg = if is_dark_mode() {
                    rgb(0x171e2b)
                } else {
                    rgb(0xffffff)
                };
                let title_t2 = title_target.clone();
                let title_v2 = title_str.clone();
                let pro_card = div()
                    .id(("pro-seam-card", pair_idx))
                    .absolute()
                    .left(px(seam_x - card_w * 0.5))
                    .top(px(lp_rect.y - oy))
                    .w(px(card_w))
                    .rounded(px((9.0 * s_scale).clamp(5.0, 14.0)))
                    .bg(card_bg)
                    .text_color(text_primary())
                    .border_1()
                    .border_color(if self.analysis.error_cards.contains(lp_idx) && an_on {
                        rgb(0xef4444).into()
                    } else {
                        border_subtle()
                    })
                    .shadow_md()
                    .opacity(pro_alpha)
                    .overflow_hidden()
                    .when(!self.editing, |d| d.cursor_pointer())
                    .on_hover(cx.listener(move |this, hovered, _window, cx| {
                        if this.active_replay.is_some()
                            || this.has_menu_dialog_open()
                            || this.merge_popout.is_some()
                        {
                            return;
                        }
                        if *hovered {
                            if this.hover_card_raw != Some(lp_idx) {
                                this.hover_card_raw = Some(lp_idx);
                                cx.notify();
                            }
                            if this.hover_cards && !this.editing {
                                this.schedule_hover(Some(FocusTarget::Card { card_idx: lp_idx }), cx);
                            }
                        } else {
                            if this.hover_card_raw == Some(lp_idx) {
                                this.hover_card_raw = None;
                                cx.notify();
                            }
                            if matches!(
                                this.hover_target,
                                Some(FocusTarget::Card { card_idx: hi }) if hi == lp_idx
                            ) {
                                this.schedule_hover(None, cx);
                            }
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            let pos = (f32::from(ev.position.x), f32::from(ev.position.y));
                            if this.active_replay.is_some() {
                                this.focus_handle.focus(window, cx);
                                this.active_replay = None;
                                cx.notify();
                                return;
                            }
                            if !this.editing {
                                this.arm_pan_or_click(
                                    pos,
                                    Some(PendingClickAction::ToggleLock(FocusTarget::Card {
                                        card_idx: lp_idx,
                                    })),
                                    window,
                                    cx,
                                );
                            } else if this.inline_edit.is_some() {
                                this.focus_handle.focus(window, cx);
                                this.commit_inline_edit(cx);
                            } else {
                                this.arm_pan_or_click(pos, None, window, cx);
                            }
                        }),
                    )
                    .child(
                        div()
                            .px(px(8.0 * s_scale))
                            .pt(px(6.0 * s_scale))
                            .pb(px(3.0 * s_scale))
                            .flex()
                            .flex_row()
                            .items_start()
                            .justify_between()
                            .gap(px(6.0 * s_scale))
                            .child(
                                div()
                                    .flex_1()
                                    .when(title_editing, |d| {
                                        d.px(px(4.0))
                                            .py(px(1.0))
                                            .rounded(px(3.0))
                                            .bg(surface_bg())
                                            .border_1()
                                            .border_color(accent_border())
                                    })
                                    .text_size(px(title_sz))
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .text_color(text_primary())
                                    .when(self.editing, |d| {
                                        let tgt = title_t2.clone();
                                        let val = title_v2.clone();
                                        d.cursor_text().on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.focus_handle.focus(window, cx);
                                                this.start_inline_edit_with_ime(tgt.clone(), val.clone(), window, cx);
                                            }),
                                        )
                                    })
                                    .child(render_target_text(
                                        self.inline_edit.as_ref(),
                                        &title_target,
                                        title_str,
                                        title_sz,
                                        text_primary(),
                                    )),
                            )
                            .when(self.editing, |d| {
                                d.child(
                                    div()
                                        .id(("pro-card-del", pair_idx))
                                        .px(px(4.0))
                                        .py(px(1.0))
                                        .rounded(px(4.0))
                                        .bg(err_bg())
                                        .text_size(px(10.5))
                                        .text_color(err_hdr())
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _window, cx| {
                                                cx.stop_propagation();
                                                this.append_events(
                                                    vec![
                                                        BoardEvent::SliceRemoved { slc: right_slc },
                                                        BoardEvent::SliceRemoved { slc: left_slc },
                                                    ],
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("×"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .px(px(7.0 * s_scale))
                            .pb(px(7.0 * s_scale))
                            .flex()
                            .flex_col()
                            .gap(px(3.0 * s_scale))
                            .children(body_nodes),
                    );
                out.push(pro_card.into_any_element());
                continue;
            }

            let cid_add = cid_ed.clone();
            out.push(
                div()
                    .id(("pro-seam-title", pair_idx))
                    .absolute()
                    .left(px(seam_x - 130.0))
                    .top(px(row_y + (8.0 * s_scale).round()))
                    .w(px(260.0))
                    .flex()
                    .flex_row()
                    .justify_center()
                    .items_center()
                    .gap(px(4.0))
                    .opacity(pro_alpha)
                    .child(
                        div()
                            .id(("pro-seam-lbl", pair_idx))
                            .px(px(6.0))
                            .py(px(1.5))
                            .rounded(px(4.0))
                            .bg(surface_chrome())
                            .when(title_editing, |d| {
                                d.border_1().border_color(accent_border())
                            })
                            .text_size(px(title_sz))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(text_primary())
                            .when(self.editing, |d| {
                                let tgt = title_target.clone();
                                let val = title_str.clone();
                                d.cursor_text().on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.focus_handle.focus(window, cx);
                                        this.start_inline_edit_with_ime(tgt.clone(), val.clone(), window, cx);
                                    }),
                                )
                            })
                            .when(!self.editing, |d| {
                                d.cursor_pointer().on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                        cx.stop_propagation();
                                        this.arm_pan_or_click(
                                            (f32::from(ev.position.x), f32::from(ev.position.y)),
                                            Some(PendingClickAction::ToggleLock(
                                                FocusTarget::Card { card_idx: lp_idx },
                                            )),
                                            window,
                                            cx,
                                        );
                                    }),
                                )
                            })
                            .child(render_target_text(
                                self.inline_edit.as_ref(),
                                &title_target,
                                title_str,
                                title_sz,
                                text_primary(),
                            )),
                    )
                    .when(self.editing, |d| {
                        d.child(
                            div()
                                .id(("pro-seam-add-prop", pair_idx))
                                .px(px(4.0))
                                .py(px(1.0))
                                .rounded(px(4.0))
                                .bg(surface_bg())
                                .border_1()
                                .border_color(border_subtle())
                                .text_size(px(9.5))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(text_muted())
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.focus_handle.focus(window, cx);
                                        this.handle_inline_card_action(
                                            InlineCardAction::AddProp {
                                                card_id: cid_add.clone(),
                                            },
                                            window,
                                            cx,
                                        );
                                    }),
                                )
                                .child("+ prop"),
                        )
                        .child(
                            div()
                                .id(("pro-seam-del", pair_idx))
                                .px(px(4.0))
                                .py(px(1.0))
                                .rounded(px(4.0))
                                .bg(err_bg())
                                .text_size(px(10.5))
                                .text_color(err_hdr())
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _window, cx| {
                                        cx.stop_propagation();
                                        this.append_events(
                                            vec![
                                                BoardEvent::SliceRemoved { slc: right_slc },
                                                BoardEvent::SliceRemoved { slc: left_slc },
                                            ],
                                            cx,
                                        );
                                    }),
                                )
                                .child("×"),
                        )
                    })
                    .into_any_element(),
            );
        }

        // MBA row for visible slices only
        let mba_y = self.layout.mba_y - oy;
        let mba_h = self.layout.mba_h;
        if mba_y + mba_h >= -40.0 && mba_y <= self.viewport_h + 40.0 {
            for s in vis.clone() {
                let si = s - 1;
                let x = self.layout.col_x[si] - ox;
                let w = self.layout.col_w[si];
                let col_x_start = self.layout.col_x[si];
                let cards_here = self
                    .layout
                    .cell_cards
                    .get(&(s, 1, String::new()))
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let slice_type = self.state.slice_types.get(&s).map(String::as_str);

                if cards_here.is_empty() {
                    let bridge_y0 = self.layout.upper_conn_y + self.layout.upper_band.band_height - oy;
                    let bridge_y1 = self.layout.lower_conn_y - oy;
                    for port in self
                        .layout
                        .lower_band
                        .inbound_ports
                        .iter()
                        .filter(|p| {
                            p.si == si
                                && p.card_idx
                                    .and_then(|ci| self.state.cards.get(ci))
                                    .is_some_and(|tc| tc.band == "uba")
                        })
                    {
                        let (pa, _) = port_style(port.join_idx);
                        out.push(paint_vertical_riser(
                            port.x - ox,
                            bridge_y0,
                            bridge_y1,
                            tile,
                            pa,
                            port_is_err(port.join_idx),
                        ));
                    }
                    if self.editing && matches!(slice_type, None | Some("blank")) {
                        out.push(
                            div()
                                .absolute()
                                .left(px(x + 12.0))
                                .top(px(mba_y + 20.0))
                                .w(px(w - 24.0))
                                .p(px(8.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(border_subtle())
                                .bg(surface_elevated())
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(4.0))
                                .children(["com", "rmo", "nav", "err", "pro"].into_iter().map(|t| {
                                    div()
                                        .id(("pick-type", s * 10 + t.len()))
                                        .px(px(7.0))
                                        .py(px(3.0))
                                        .rounded(px(4.0))
                                        .bg(surface_muted())
                                        .text_color(text_primary())
                                        .text_size(px(11.0))
                                        .font_weight(gpui_kit::FontWeight::BOLD)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.focus_handle.focus(window, cx);
                                                let evs = this.populate_slice_events(s, t);
                                                this.append_events(evs, cx);
                                            }),
                                        )
                                        .child(t.to_uppercase())
                                }))
                                .into_any_element(),
                        );
                    }
                    continue;
                }

                let top_alpha = upper_corridor_alpha(s);
                let bot_alpha = lower_corridor_alpha(s);
                let mut cell = div()
                    .absolute()
                    .left(px(x))
                    .top(px(mba_y))
                    .w(px(w))
                    .h(px(mba_h))
                    .flex()
                    .flex_col()
                    .items_center();

                let c_idx = cards_here[0];
                let c = &self.state.cards[c_idx];
                let is_com = c.kind == "com";
                let has_uba_card = self
                    .state
                    .cards
                    .iter()
                    .any(|u| u.slc == s && u.band == "uba" && (u.kind == "scr" || u.kind == "pro"));

                let mut top_shafts = Vec::new();
                if has_uba_card && (c.kind == "com" || c.kind == "rmo") {
                    let slc_uba_cards: Vec<usize> = self
                        .state
                        .cards
                        .iter()
                        .enumerate()
                        .filter(|(_, u)| u.slc == s && u.band == "uba" && (u.kind == "scr" || u.kind == "pro"))
                        .map(|(i, _)| i)
                        .collect();
                    top_shafts.push(PortShaft {
                        rel_x: Some(self.layout.col_cx(si) - col_x_start),
                        arrow_up: false,
                        arrow_down: is_com,
                        alpha: top_alpha,
                        hot: false,
                        is_error: upper_local_err(s, &slc_uba_cards),
                    });
                }
                for port in self
                    .layout
                    .upper_band
                    .outbound_ports
                    .iter()
                    .filter(|p| p.si == si)
                {
                    let (pa, phot) = port_style(port.join_idx);
                    top_shafts.push(PortShaft {
                        rel_x: Some(port.x - col_x_start),
                        arrow_up: false,
                        arrow_down: false,
                        alpha: pa,
                        hot: phot,
                        is_error: port_is_err(port.join_idx),
                    });
                }
                if top_shafts.is_empty() {
                    cell = cell.child(div().h(px(tile * 2.0)));
                } else {
                    cell = cell.child(paint_ports_gap_fixed(tile * 2.0, tile, top_shafts));
                }

                cell = cell.child(self.render_card(c_idx, filter, hot_sites, cx));

                let mut slice_has_map = false;
                for m in self.state.maps.iter().filter(|m| m.slc == s) {
                    slice_has_map = true;
                    let map_target = EditTarget::MapNote(s);
                    let map_editing = self
                        .inline_edit
                        .as_ref()
                        .is_some_and(|e| e.target == map_target);
                    let is_map_locked =
                        matches!(self.lock_target, Some(FocusTarget::Map { slc }) if slc == s);
                    let is_map_hot = is_map_locked || hot_maps.contains(&s);
                    let map_text = m.text.clone();
                    let map_sz = (11.0 * s_scale).clamp(3.0, 24.0);
                    let mut map_el = div()
                        .id(("mba-map-note", s))
                        .mt(px(3.0))
                        .px(px(6.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .bg(map_bg())
                        .border_1()
                        .border_color(if map_editing {
                            accent_border()
                        } else if is_map_hot {
                            prop_hot_border()
                        } else {
                            rgb(0xe8d56a).into()
                        })
                        .when(filter.active && !hot_maps.is_empty() && !is_map_hot, |d| {
                            d.opacity(self.focus_fade)
                        })
                        .text_size(px(map_sz))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(map_fg())
                        .cursor_pointer()
                        .child(render_target_text(
                            self.inline_edit.as_ref(),
                            &map_target,
                            map_text.clone(),
                            map_sz,
                            map_fg(),
                        ));

                    if self.editing {
                        map_el = map_el.on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.focus_handle.focus(window, cx);
                                this.start_inline_edit_with_ime(
                                    EditTarget::MapNote(s),
                                    map_text.clone(),
                                    window,
                                    cx,
                                );
                            }),
                        );
                    } else if self.active_replay.is_none() {
                        map_el = map_el
                            .on_hover(cx.listener(move |this, hovered, _window, cx| {
                                if !this.hover_values || this.merge_popout.is_some() {
                                    return;
                                }
                                if *hovered {
                                    this.schedule_hover(Some(FocusTarget::Map { slc: s }), cx);
                                } else if matches!(this.hover_target, Some(FocusTarget::Map { slc }) if slc == s)
                                {
                                    this.schedule_hover(None, cx);
                                }
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                    cx.stop_propagation();
                                    this.arm_pan_or_click(
                                        (f32::from(ev.position.x), f32::from(ev.position.y)),
                                        Some(PendingClickAction::ToggleLock(FocusTarget::Map {
                                            slc: s,
                                        })),
                                        window,
                                        cx,
                                    );
                                }),
                            );
                    }
                    cell = cell.child(map_el);
                }

                if self.editing && !slice_has_map && (c.kind == "com" || c.kind == "rmo") {
                    let map_target = EditTarget::MapNote(s);
                    let map_editing = self
                        .inline_edit
                        .as_ref()
                        .is_some_and(|e| e.target == map_target);
                    cell = cell.child(
                        div()
                            .id(("add-map-btn", s))
                            .mt(px(3.0))
                            .px(px(6.0))
                            .py(px(1.5))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(if map_editing {
                                rgb(0x2563eb)
                            } else {
                                rgb(0xe2c75a)
                            })
                            .bg(map_bg())
                            .text_size(px(10.0))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(map_fg())
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.focus_handle.focus(window, cx);
                                    this.start_inline_edit_with_ime(
                                        EditTarget::MapNote(s),
                                        "MAP Note: srcProp → dstProp".into(),
                                        window,
                                        cx,
                                    );
                                }),
                            )
                            .child(render_target_text(
                                self.inline_edit.as_ref(),
                                &map_target,
                                "+ MAP".to_string(),
                                10.0,
                                map_fg(),
                            )),
                    );
                }

                let has_lba_card = self
                    .state
                    .cards
                    .iter()
                    .any(|l| l.slc == s && l.band == "lba");
                let mut bot_shafts = Vec::new();
                if is_com && has_lba_card {
                    bot_shafts.push(PortShaft {
                        rel_x: Some(self.layout.col_cx(si) - col_x_start),
                        arrow_up: false,
                        arrow_down: false,
                        alpha: bot_alpha,
                        hot: false,
                        is_error: lower_local_err(s),
                    });
                }
                for port in self
                    .layout
                    .lower_band
                    .inbound_ports
                    .iter()
                    .filter(|p| {
                        p.si == si
                            && p.card_idx
                                .and_then(|ci| self.state.cards.get(ci))
                                .is_none_or(|tc| tc.band == "mba")
                    })
                {
                    let (pa, phot) = port_style(port.join_idx);
                    bot_shafts.push(PortShaft {
                        rel_x: Some(port.x - col_x_start),
                        arrow_up: true,
                        arrow_down: false,
                        alpha: pa,
                        hot: phot,
                        is_error: port_is_err(port.join_idx),
                    });
                }
                if !bot_shafts.is_empty() {
                    cell = cell.child(paint_ports_gap_flex(12.0, tile, bot_shafts));
                }
                out.push(cell.into_any_element());
            }
        }

        // LBA outbound risers (behind LBA cards, from lower_conn_y bottom flush to EVT card top)
        if let Some(&lba_top_y) = self.layout.lba_y.first() {
            let vis_start = *vis.start();
            let vis_end = *vis.end();
            for port in &self.layout.lower_band.outbound_ports {
                let s = port.si + 1;
                if s < vis_start || s > vis_end {
                    continue;
                }
                let Some(card_idx) = port.card_idx else {
                    continue;
                };
                let Some(src_card) = self.state.cards.get(card_idx) else {
                    continue;
                };
                let Some(svc_idx) = self.state.svcs.iter().position(|sv| sv.lane == src_card.lane) else {
                    continue;
                };
                let Some(&svc_y) = self.layout.lba_y.get(svc_idx) else {
                    continue;
                };
                let y0 = lba_top_y - oy;
                let y1 = svc_y + tile * 2.0 - oy;
                let (pa, _) = port_style(port.join_idx);
                out.push(paint_vertical_riser(
                    port.x - ox,
                    y0,
                    y1,
                    tile,
                    pa,
                    port_is_err(port.join_idx),
                ));
            }
        }

        // LBA rows for visible slices only
        for (svc_idx, svc) in self.state.svcs.iter().enumerate() {
            let Some(&lba_y) = self.layout.lba_y.get(svc_idx) else {
                continue;
            };
            let Some(&row_h) = self.layout.lba_h.get(svc_idx) else {
                continue;
            };
            let row_y = lba_y - oy;
            if row_y + row_h < -40.0 || row_y > self.viewport_h + 40.0 {
                continue;
            }
            for s in vis.clone() {
                let si = s - 1;
                let col_x_start = self.layout.col_x[si];
                let x = col_x_start - ox;
                let w = self.layout.col_w[si];
                let cx_rel = self.layout.col_cx(si) - col_x_start;
                let cards_here = self
                    .layout
                    .cell_cards
                    .get(&(s, 2, svc.lane.clone()))
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let pass = self.layout.corridors.lba_needs_passthrough(&self.state, s, svc_idx);
                let shaft_alpha = lower_corridor_alpha(s);

                let mut cell = div()
                    .absolute()
                    .left(px(x))
                    .top(px(row_y))
                    .w(px(w))
                    .h(px(row_h))
                    .flex()
                    .flex_col()
                    .items_center();

                if cards_here.is_empty() {
                    if pass {
                        cell = cell.child(paint_ports_gap_fixed(
                            row_h,
                            tile,
                            vec![PortShaft {
                                rel_x: Some(cx_rel),
                                arrow_up: false,
                                arrow_down: false,
                                alpha: shaft_alpha,
                                hot: false,
                                is_error: lower_local_err(s),
                            }],
                        ));
                    }
                } else {
                    let has_com_card = self
                        .state
                        .cards
                        .iter()
                        .any(|m| m.slc == s && m.band == "mba" && m.kind == "com");
                    if has_com_card {
                        cell = cell.child(paint_ports_gap_fixed(
                            tile * 2.0,
                            tile,
                            vec![PortShaft {
                                rel_x: Some(cx_rel),
                                arrow_up: false,
                                arrow_down: true,
                                alpha: shaft_alpha,
                                hot: false,
                                is_error: lower_local_err(s),
                            }],
                        ));
                    } else {
                        cell = cell.child(div().h(px(tile * 2.0)));
                    }
                    for &c_idx in cards_here {
                        cell = cell.child(self.render_card(c_idx, filter, hot_sites, cx));
                    }
                }
                out.push(cell.into_any_element());
            }
        }

        // GWT row (full web-style vertical timelines — all GWT cards and all table rows visible)
        let gwt_y = self.layout.gwt_y - oy;
        let gwt_h = self.layout.gwt_h;
        if gwt_y + gwt_h >= -40.0 && gwt_y <= self.viewport_h + 40.0 {
            let gwt_alpha = if filter.active { self.focus_fade } else { 1.0 };
            for s in vis {
                let si = s - 1;
                let x = self.layout.col_x[si] - ox;
                let w = self.layout.col_w[si];
                let gwts: Vec<_> = self.state.gwts.iter().filter(|g| g.slc == s).collect();
                if gwts.is_empty() && !self.editing {
                    continue;
                }
                let timelines: Vec<AnyElement> = gwts
                    .into_iter()
                    .map(|g| {
                        let mut tl_cards: Vec<AnyElement> = Vec::new();
                        for (ci, gc) in g.cards.iter().enumerate() {
                            if ci > 0 {
                                tl_cards.push(paint_ports_gap_fixed(
                                    tile * 2.0,
                                    tile,
                                    vec![PortShaft {
                                        rel_x: None,
                                        arrow_up: false,
                                        arrow_down: true,
                                        alpha: 1.0,
                                        hot: false,
                                        is_error: false,
                                    }],
                                ));
                            }
                            let (hdr_bg, body_bg) = card_colors(&gc.kind);
                            let max_tl_w = (w - 16.0 * s_scale).max(180.0 * s_scale);
                            let (nat_w, _) = estimate_gwt_card_size(gc, s_scale);
                            let card_w = nat_w.min(max_tl_w);
                            tl_cards.push(
                                div()
                                    .w(px(card_w))
                                    .min_w(px(0.0))
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(border_subtle())
                                    .bg(body_bg)
                                    .text_color(text_primary())
                                    .shadow_sm()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .min_w(px(0.0))
                                            .overflow_hidden()
                                            .px(px(8.0 * s_scale))
                                            .py(px(4.5 * s_scale))
                                            .bg(hdr_bg)
                                            .text_size(px((12.0 * s_scale).clamp(3.5, 28.0)))
                                            .font_weight(gpui_kit::FontWeight::BOLD)
                                            .text_color(text_primary())
                                            .child(gc.title.clone()),
                                    )
                                    .when(!gc.props.is_empty() || !gc.collections.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .w_full()
                                                .min_w(px(0.0))
                                                .overflow_hidden()
                                                .p(px(6.0 * s_scale))
                                                .flex()
                                                .flex_col()
                                                .gap(px(4.0 * s_scale))
                                                .children(render_rmo_snapshot_body(gc, s_scale)),
                                        )
                                    })
                                    .into_any_element(),
                            );
                        }

                        div()
                            .w(px(w - 10.0))
                            .p(px(5.0))
                            .rounded(px(4.0))
                            .when(g.is_emd, |d| {
                                d.border_1()
                                    .border_color(emd_gwt_border())
                                    .bg(emd_gwt_bg())
                            })
                            .opacity(gwt_alpha)
                            .flex()
                            .flex_col()
                            .items_center()
                            .when(g.is_emd, |d| {
                                d.child(
                                    div()
                                        .w_full()
                                        .px(px(2.0 * s_scale))
                                        .mb(px(4.0))
                                        .text_size(px((10.5 * s_scale).clamp(3.0, 24.0)))
                                        .font_weight(gpui_kit::FontWeight::BOLD)
                                        .text_color(emd_gwt_label())
                                        .child("EMD GWT"),
                                )
                            })
                            .children(tl_cards)
                            .into_any_element()
                    })
                    .collect();

                out.push(
                    div()
                        .absolute()
                        .left(px(x + 5.0))
                        .top(px(gwt_y + 16.0))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .children(timelines)
                        .when(self.editing, |d| {
                            d.child(
                                div()
                                    .id(("add-gwt-btn", s))
                                    .w(px((w - 20.0).max(80.0)))
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(border_subtle())
                                    .bg(surface_elevated())
                                    .text_size(px(10.5))
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .text_color(accent_fg())
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.focus_handle.focus(window, cx);
                                            this.add_starter_gwt(s, cx);
                                        }),
                                    )
                                    .child("+ GWT"),
                            )
                        })
                        .into_any_element(),
                );
            }
        }

        out
    }

    fn render_sticky_chrome(
        &self,
        _vis: RangeInclusive<usize>,
        ox: f32,
        oy: f32,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let gutter = self.layout.config.lane_gutter;
        let wfl_clip_left = if self.header_visible() { 8.0 } else { 46.0 };

        // Sticky Top Workflow Bar — WFL names and arrows continue smoothly left past the swim-lane
        // gutter, only stopping beside the collapsed hamburger menu.
        let mut wfl_items: Vec<AnyElement> = Vec::new();
        let mut max_wfl_right = wfl_clip_left;
        let vp_right = self.viewport_w.max(wfl_clip_left + 120.0);
        for (w_idx, w) in self.state.wfls.iter().enumerate() {
            if w.end < w.start || w.start == 0 || w.end > self.layout.slices {
                continue;
            }
            let x0 = if w.start == 1 {
                46.0 - ox
            } else {
                self.layout.col_x[w.start - 1] - ox
            };
            let x1 = self.layout.col_x[w.end] - ox;
            if x1 <= wfl_clip_left + 8.0 || x0 >= vp_right {
                continue;
            }
            let left = x0.max(wfl_clip_left);
            let continues_right = x1 > vp_right;
            let right = x1.min(vp_right);
            if right <= left + 8.0 {
                continue;
            }
            let width = right - left;
            let pad_left = if x0 >= wfl_clip_left { 6.0 } else { 0.0 };
            max_wfl_right = max_wfl_right.max(left + width);
            let w_target = EditTarget::Workflow(w_idx);
            let w_editing = self
                .inline_edit
                .as_ref()
                .is_some_and(|e| e.target == w_target);
            let w_goal = w.goal.clone();
            let insert_at = w.end + 1;

            wfl_items.push(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(10.0))
                    .w(px(width))
                    .h(px(28.0))
                    .overflow_hidden()
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .child(paint_wfl_arrow(
                                width,
                                pad_left,
                                continues_right,
                                wfl_blue(),
                            )),
                    )
                    .child(
                        div()
                            .relative()
                            .size_full()
                            .pl(px(pad_left))
                            .pr(px(if continues_right { 6.0 } else { 22.0 }))
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id(("wfl-goal", w_idx))
                                    .px(px(5.0))
                                    .py(px(1.0))
                                    .bg(surface_chrome())
                                    .text_size(px(12.5))
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .text_color(text_primary())
                                    .when(w_editing, |d| {
                                        d.rounded(px(4.0))
                                            .border_1()
                                            .border_color(accent_border())
                                    })
                                    .when(self.editing, |d| {
                                        let tgt = w_target.clone();
                                        let goal_val = w_goal.clone();
                                        d.cursor_text().on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.focus_handle.focus(window, cx);
                                                this.start_inline_edit_with_ime(
                                                    tgt.clone(),
                                                    goal_val.clone(),
                                                    window,
                                                    cx,
                                                );
                                            }),
                                        )
                                    })
                                    .child(render_target_text(
                                        self.inline_edit.as_ref(),
                                        &w_target,
                                        w_goal,
                                        12.5,
                                        text_primary(),
                                    )),
                            )
                            .when(self.editing, |d| {
                                d.child(
                                    div()
                                        .id(("wfl-add-slc", w_idx))
                                        .px(px(6.0))
                                        .py(px(1.0))
                                        .rounded(px(4.0))
                                        .bg(accent_bg_soft())
                                        .border_1()
                                        .border_color(wfl_blue())
                                        .text_size(px(11.0))
                                        .font_weight(gpui_kit::FontWeight::BOLD)
                                        .text_color(wfl_blue())
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.focus_handle.focus(window, cx);
                                                this.add_typed_slice(
                                                    Some(w_idx),
                                                    "blank",
                                                    Some(insert_at),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("+"),
                                )
                            }),
                    )
                    .into_any_element(),
            );
        }

        if self.editing {
            let add_wfl_left = (max_wfl_right + 12.0).max(wfl_clip_left + 8.0);
            wfl_items.push(
                div()
                    .id("wfl-bar-add")
                    .absolute()
                    .left(px(add_wfl_left))
                    .top(px(15.0))
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .bg(accent_border())
                    .text_size(px(11.5))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(rgb(0xffffff))
                    .shadow_sm()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.focus_handle.focus(window, cx);
                            this.add_workflow_and_blank_slice(cx);
                        }),
                    )
                    .child("+ WFL")
                    .into_any_element(),
            );
        }

        out.push(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(self.layout.config.wfl_h))
                .bg(surface_chrome())
                .border_b_1()
                .border_color(divider_color())
                .children(wfl_items)
                .into_any_element(),
        );

        // Floating Left Swim-Lane Chips
        let static_chip = |y: f32, label: &str| {
            div()
                .absolute()
                .left(px(10.0))
                .top(px(y - oy + 10.0))
                .max_w(px(gutter - 16.0))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(border_subtle())
                .bg(surface_chrome())
                .shadow_sm()
                .text_size(px(11.5))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(text_primary())
                .child(label.to_string())
                .into_any_element()
        };

        for (i, u) in self.state.usrs.iter().enumerate() {
            let Some(&y) = self.layout.uba_y.get(i) else {
                continue;
            };
            if y - oy > self.layout.config.wfl_h - 16.0 && y - oy < self.viewport_h {
                let target = EditTarget::Lane {
                    band: "usr",
                    lane: u.lane.clone(),
                };
                let is_ed = self
                    .inline_edit
                    .as_ref()
                    .is_some_and(|e| e.target == target);
                let name = u.name.clone();
                let mut chip = div()
                    .id(("usr-chip", i))
                    .absolute()
                    .left(px(10.0))
                    .top(px(y - oy + 8.0))
                    .max_w(px(gutter - 16.0))
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(if is_ed {
                        accent_border()
                    } else {
                        border_subtle()
                    })
                    .bg(surface_chrome())
                    .shadow_sm()
                    .text_size(px(11.5))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(text_primary())
                    .child(render_target_text(
                        self.inline_edit.as_ref(),
                        &target,
                        name.clone(),
                        11.5,
                        text_primary(),
                    ));
                if self.editing {
                    chip = chip.cursor_text().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.focus_handle.focus(window, cx);
                            this.start_inline_edit_with_ime(target.clone(), name.clone(), window, cx);
                        }),
                    );
                }
                out.push(chip.into_any_element());
            }
        }
        for (i, s) in self.state.svcs.iter().enumerate() {
            let Some(&y) = self.layout.lba_y.get(i) else {
                continue;
            };
            if y - oy > self.layout.config.wfl_h - 16.0 && y - oy < self.viewport_h {
                let target = EditTarget::Lane {
                    band: "svc",
                    lane: s.lane.clone(),
                };
                let is_ed = self
                    .inline_edit
                    .as_ref()
                    .is_some_and(|e| e.target == target);
                let name = s.name.clone();
                let mut chip = div()
                    .id(("svc-chip", i))
                    .absolute()
                    .left(px(10.0))
                    .top(px(y - oy + 10.0))
                    .max_w(px(gutter - 16.0))
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(if is_ed {
                        accent_border()
                    } else {
                        border_subtle()
                    })
                    .bg(surface_chrome())
                    .shadow_sm()
                    .text_size(px(11.5))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(text_primary())
                    .child(render_target_text(
                        self.inline_edit.as_ref(),
                        &target,
                        name.clone(),
                        11.5,
                        text_primary(),
                    ));
                if self.editing {
                    chip = chip.cursor_text().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.focus_handle.focus(window, cx);
                            this.start_inline_edit_with_ime(target.clone(), name.clone(), window, cx);
                        }),
                    );
                }
                out.push(chip.into_any_element());
            }
        }
        if self.layout.gwt_y - oy > self.layout.config.wfl_h - 16.0
            && self.layout.gwt_y - oy < self.viewport_h
        {
            out.push(static_chip(self.layout.gwt_y, "GWT"));
        }

        out
    }

    #[inline]
    fn header_visible(&self) -> bool {
        self.header_pinned || self.header_open
    }

    #[inline]
    fn header_offset_y(&self) -> f32 {
        if self.header_visible() {
            HEADER_BAR_H
        } else {
            0.0
        }
    }

    fn has_header_popover_open(&self) -> bool {
        self.settings_open
            || self.history_open
            || self.history_heads_open
            || self.help_open
            || self.ast_open
            || self.export_open
            || self.analyzer_open
            || self.search_open
            || self.module_help_open.is_some()
            || self.history_dragging
            || matches!(
                self.inline_edit.as_ref().map(|e| &e.target),
                Some(EditTarget::BoardTitle) | Some(EditTarget::HeadName(_))
            )
    }

    fn maybe_collapse_header(&mut self) {
        if !self.header_pinned
            && self.header_opened_by_hover
            && !self.has_header_popover_open()
            && self.last_window_mouse_y > HEADER_BAR_H
        {
            self.header_open = false;
            self.header_opened_by_hover = false;
            self.hud_tooltip = None;
        }
    }

    fn with_hud_tooltip(
        el: gpui_kit::Stateful<gpui_kit::Div>,
        tip: &'static str,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        el.on_hover(cx.listener(move |this, hovered: &bool, _window, cx| {
            if *hovered {
                if this.hud_tooltip.as_deref() != Some(tip) {
                    this.hud_tooltip = Some(tip.to_string());
                    cx.notify();
                }
            } else if this.hud_tooltip.as_deref() == Some(tip) {
                this.hud_tooltip = None;
                cx.notify();
            }
        }))
    }

    fn toolbar_btn(
        id: (&'static str, usize),
        label: String,
        active: bool,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        div()
            .id(id)
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(if active {
                wfl_blue()
            } else {
                border_subtle()
            })
            .bg(if active {
                accent_bg()
            } else {
                surface_bg()
            })
            .shadow_sm()
            .text_size(px(12.0))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(if active {
                wfl_blue()
            } else {
                text_primary()
            })
            .cursor_pointer()
            .child(label)
    }

    fn render_header_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let board_title = self.state.title.clone();
        let pin_active = self.header_pinned;
        let pin_color = if pin_active { wfl_blue() } else { text_muted() };
        let burger_active_color = wfl_blue();
        let burger_btn = Self::with_hud_tooltip(
            div()
                .id("hud-burger-expanded")
                .w(px(30.0))
                .h(px(28.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(wfl_blue())
                .bg(accent_bg())
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.header_open = false;
                        this.header_pinned = false;
                        this.header_opened_by_hover = false;
                        this.header_dismissed_top = true;
                        this.settings_open = false;
                        this.history_open = false;
                        this.history_list_open = false;
                        this.history_heads_open = false;
                        this.help_open = false;
                        this.ast_open = false;
                        this.export_open = false;
                        this.analyzer_open = false;
                        this.module_help_open = None;
                        this.hud_tooltip = None;
                        cx.notify();
                    }),
                )
                .child(paint_burger_icon(burger_active_color)),
            "Collapse menu",
            cx,
        );

        let settings_btn = Self::with_hud_tooltip(
            div()
                .id("hud-settings")
                .w(px(30.0))
                .h(px(28.0))
                .flex_shrink(0.0)
                .rounded(px(6.0))
                .border_1()
                .border_color(if self.settings_open {
                    wfl_blue()
                } else {
                    border_subtle()
                })
                .bg(if self.settings_open {
                    accent_bg()
                } else {
                    surface_bg()
                })
                .shadow_sm()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.settings_open = !this.settings_open;
                        this.history_open = false;
                        this.history_list_open = false;
                        this.history_heads_open = false;
                        this.help_open = false;
                        this.ast_open = false;
                        this.export_open = false;
                        this.analyzer_open = false;
                        this.module_help_open = None;
                        this.hud_tooltip = None;
                        if this.settings_open {
                            this.clear_hover_state();
                        }
                        cx.notify();
                    }),
                )
                .child(paint_settings_gear_icon(if self.settings_open {
                    wfl_blue()
                } else {
                    text_primary()
                })),
            "Settings",
            cx,
        );

        let max_digits = self.active_log().len().max(1).to_string().len();
        let history_btn = Self::with_hud_tooltip(
            Self::toolbar_btn(
                ("hud-history", 2),
                format!("🕒 {}/{}", self.cursor, self.active_log().len()),
                self.history_open,
            )
            .px(px(7.0))
            .when(self.history_open, |d| {
                d.w(px((44.0 + max_digits as f32 * 14.0).max(80.0)))
                    .flex()
                    .items_center()
                    .justify_center()
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.history_open = !this.history_open;
                    this.history_list_open = false;
                    this.history_heads_open = false;
                    this.settings_open = false;
                    this.help_open = false;
                    this.ast_open = false;
                    this.export_open = false;
                    this.analyzer_open = false;
                    this.module_help_open = None;
                    this.hud_tooltip = None;
                    cx.notify();
                }),
            ),
            "Event history & branches",
            cx,
        );

        let pin_btn = Self::with_hud_tooltip(
            div()
                .id("hud-header-pin")
                .w(px(30.0))
                .h(px(28.0))
                .flex_shrink(0.0)
                .rounded(px(6.0))
                .border_1()
                .border_color(if pin_active {
                    wfl_blue()
                } else {
                    border_subtle()
                })
                .bg(if pin_active {
                    accent_bg()
                } else {
                    surface_bg()
                })
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.header_pinned = !this.header_pinned;
                        if this.header_pinned {
                            this.header_open = true;
                        }
                        this.hud_tooltip = None;
                        cx.notify();
                    }),
                )
                .child(paint_pin_icon(pin_active, pin_color)),
            if pin_active {
                "Unpin toolbar"
            } else {
                "Pin toolbar"
            },
            cx,
        );

        let narrow = self.viewport_w < 640.0;
        let ultra_narrow = self.viewport_w < 520.0;
        let hist_drop_w = (self.viewport_w * 0.34).clamp(88.0, 270.0);
        let head_pick_w = (self.viewport_w * 0.22).clamp(64.0, 152.0);
        let bar_gap = if narrow { 3.0 } else { 5.0 };

        let mut bar = div()
            .id("emd-header-bar")
            .w_full()
            .h(px(HEADER_BAR_H))
            .flex_shrink(0.0)
            .px(px(if narrow { 4.0 } else { 8.0 }))
            .bg(surface_bg())
            .text_color(text_primary())
            .border_b_1()
            .border_color(border_subtle())
            .shadow_sm()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(if narrow { 3.0 } else { 6.0 }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                if !*hovered {
                    if this.hud_tooltip.is_some() {
                        this.hud_tooltip = None;
                    }
                    if !this.header_pinned && this.header_opened_by_hover && !this.has_header_popover_open() {
                        this.header_open = false;
                        this.header_opened_by_hover = false;
                    }
                    cx.notify();
                }
            }));

        let edit_enabled = self.modules.is_enabled("edit");
        let export_enabled = self.modules.is_enabled("export");
        let analyzer_enabled = self.modules.is_enabled("analyzer");
        let ai_enabled = self.modules.is_enabled("ai");
        let ai_icon_col = if self.ai_chat.open {
            wfl_blue()
        } else {
            text_primary()
        };

        if self.history_open && (edit_enabled || self.emd_only) {
            let full_desc = if self.cursor == 0 {
                "Initial empty board".to_string()
            } else {
                describe_event(&self.active_log().events()[self.cursor - 1])
            };
            let short_desc: String = if full_desc.chars().count() > 30 {
                let prefix: String = full_desc.chars().take(29).collect();
                format!("{prefix}…")
            } else {
                full_desc
            };

            let active_head = self.history.active_head();
            let head_count = self.history.heads().len();
            let is_fork = active_head.parent_id.is_some();
            let short_head_name: String = if active_head.name.chars().count() > 14 {
                let p: String = active_head.name.chars().take(13).collect();
                format!("{p}…")
            } else {
                active_head.name.clone()
            };

            let hist_edit_btn = Self::with_hud_tooltip(
                Self::toolbar_btn(
                    ("hud-hist-edit", 8),
                    if self.editing {
                        "✓".to_string()
                    } else {
                        "✎".to_string()
                    },
                    self.editing,
                )
                .w(px(30.0))
                .h(px(28.0))
                .px(px(0.0))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.handle_toolbar_edit_click(window, cx);
                    }),
                ),
                if self.emd_only {
                    "Edit in Workbench (new window)"
                } else if self.editing {
                    "Exit edit mode"
                } else {
                    "Edit board"
                },
                cx,
            );

            let head_picker_btn = Self::with_hud_tooltip(
                div()
                    .id("hud-history-heads")
                    .w(px(head_pick_w))
                    .h(px(28.0))
                    .flex_shrink(0.0)
                    .px(px(7.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(if self.history_heads_open || is_fork {
                        wfl_blue()
                    } else {
                        border_subtle()
                    })
                    .bg(if self.history_heads_open || is_fork {
                        accent_bg()
                    } else {
                        surface_elevated()
                    })
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .overflow_hidden()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.focus_handle.focus(window, cx);
                            this.history_heads_open = !this.history_heads_open;
                            this.history_list_open = false;
                            this.hud_tooltip = None;
                            if this.history_heads_open {
                                this.clear_hover_state();
                            }
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .flex_shrink(0.0)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(paint_branch_icon(if is_fork || self.history_heads_open {
                                wfl_blue()
                            } else {
                                text_muted()
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .text_size(px(11.5))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(text_primary())
                            .child(short_head_name),
                    )
                    .when(head_count > 1, |d| {
                        d.child(
                            div()
                                .flex_shrink(0.0)
                                .text_size(px(10.0))
                                .font_weight(gpui_kit::FontWeight::BOLD)
                                .text_color(accent_fg())
                                .child(format!("({head_count})")),
                        )
                    })
                    .child(
                        div()
                            .flex_shrink(0.0)
                            .text_size(px(10.5))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(if self.history_heads_open {
                                wfl_blue()
                            } else {
                                text_muted()
                            })
                            .child(if self.history_heads_open { "▴" } else { "▾" }),
                    ),
                "Switch or fork history head",
                cx,
            );

            bar = bar
                .child(
                    div()
                        .flex_shrink(0.0)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(bar_gap))
                        .child(burger_btn)
                        .child(settings_btn)
                        .when(!narrow, |d| d.child(history_btn))
                        .child(hist_edit_btn)
                        .when(!ultra_narrow || head_count > 1, |d| d.child(head_picker_btn))
                        .child(Self::with_hud_tooltip(
                            Self::toolbar_btn(("hud-hist-prev", 6), "◀".to_string(), false)
                                .px(px(6.0))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.focus_handle.focus(window, cx);
                                        this.scrub_to(this.cursor.saturating_sub(1), cx);
                                    }),
                                ),
                            "Previous event",
                            cx,
                        )),
                )
                .child(self.render_flex_scrub_track(
                    "hdr-scrub-track",
                    self.pop_scrub_bounds.clone(),
                    true,
                    cx,
                ))
                .child(
                    div()
                        .flex_shrink(0.0)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(5.0))
                        .child(Self::with_hud_tooltip(
                            Self::toolbar_btn(("hud-hist-next", 7), "▶".to_string(), false)
                                .px(px(6.0))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.focus_handle.focus(window, cx);
                                        this.scrub_to(this.cursor + 1, cx);
                                    }),
                                ),
                            "Next event",
                            cx,
                        ))
                        .child(Self::with_hud_tooltip(
                            div()
                                .id("hud-history-dropdown")
                                .w(px(hist_drop_w))
                                .h(px(28.0))
                                .flex_shrink(0.0)
                                .px(px(8.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(if self.history_list_open {
                                    wfl_blue()
                                } else {
                                    border_subtle()
                                })
                                .bg(if self.history_list_open {
                                    accent_bg()
                                } else {
                                    surface_elevated()
                                })
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .overflow_hidden()
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.history_list_open = !this.history_list_open;
                                        this.history_heads_open = false;
                                        this.hud_tooltip = None;
                                        if this.history_list_open {
                                            this.clear_hover_state();
                                        }
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    div()
                                        .flex_shrink(0.0)
                                        .text_size(px(11.0))
                                        .font_weight(gpui_kit::FontWeight::BOLD)
                                        .text_color(accent_fg())
                                        .child(format!("#{}", self.cursor)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .overflow_hidden()
                                        .text_size(px(11.5))
                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                        .text_color(text_primary())
                                        .child(short_desc),
                                )
                                .child(
                                    div()
                                        .flex_shrink(0.0)
                                        .text_size(px(10.5))
                                        .font_weight(gpui_kit::FontWeight::BOLD)
                                        .text_color(if self.history_list_open {
                                            wfl_blue()
                                        } else {
                                            text_muted()
                                        })
                                        .child(if self.history_list_open { "▴" } else { "▾" }),
                                ),
                            "Inspect nearby events",
                            cx,
                        ))
                        .child(pin_btn),
                );
        } else {
            let export_icon_col = if self.export_open {
                wfl_blue()
            } else {
                text_primary()
            };
            bar = bar
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(bar_gap))
                        .child(burger_btn)
                        .child(settings_btn)
                        .when(edit_enabled || self.emd_only, |d| d.child(history_btn))
                        .when(edit_enabled || self.emd_only, |d| {
                            d.child(Self::with_hud_tooltip(
                                Self::toolbar_btn(
                                    ("hud-edit", 3),
                                    if narrow {
                                        if self.editing {
                                            "✓".to_string()
                                        } else {
                                            "✎".to_string()
                                        }
                                    } else if self.editing {
                                        "✓ Done".to_string()
                                    } else {
                                        "✎ Edit".to_string()
                                    },
                                    self.editing,
                                )
                                .px(px(if narrow { 6.0 } else { 7.0 }))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.handle_toolbar_edit_click(window, cx);
                                    }),
                                ),
                                if self.emd_only {
                                    "Edit in Workbench (new window)"
                                } else if self.editing {
                                    "Exit edit mode"
                                } else {
                                    "Edit board"
                                },
                                cx,
                            ))
                        })
                        .child(Self::with_hud_tooltip(
                            Self::toolbar_btn(("hud-ast", 4), "AST".to_string(), self.ast_open)
                                .px(px(7.0))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.ast_open = !this.ast_open;
                                        this.settings_open = false;
                                        this.history_open = false;
                                        this.history_list_open = false;
                                        this.history_heads_open = false;
                                        this.help_open = false;
                                        this.export_open = false;
                                        this.analyzer_open = false;
                                        this.module_help_open = None;
                                        this.hud_tooltip = None;
                                        if this.ast_open {
                                            this.clear_hover_state();
                                        }
                                        cx.notify();
                                    }),
                                ),
                            "View EMD Markdown (AST)",
                            cx,
                        ))
                        .when(export_enabled, |d| {
                            d.child(Self::with_hud_tooltip(
                                div()
                                    .id("hud-export")
                                    .w(px(30.0))
                                    .h(px(28.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(if self.export_open {
                                        wfl_blue()
                                    } else {
                                        border_subtle()
                                    })
                                    .bg(if self.export_open {
                                        accent_bg()
                                    } else {
                                        surface_bg()
                                    })
                                    .shadow_sm()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.export_open = !this.export_open;
                                            this.settings_open = false;
                                            this.history_open = false;
                                            this.history_list_open = false;
                                            this.history_heads_open = false;
                                            this.ast_open = false;
                                            this.help_open = false;
                                            this.analyzer_open = false;
                                            this.module_help_open = None;
                                            this.hud_tooltip = None;
                                            if this.export_open {
                                                this.clear_hover_state();
                                            }
                                            cx.notify();
                                        }),
                                    )
                                    .child(paint_export_icon(export_icon_col)),
                                "Export & copy to Lucidchart, Google Drawings, Miro…",
                                cx,
                            ))
                        })
                        .child(Self::with_hud_tooltip(
                            Self::toolbar_btn(("hud-help", 5), "?".to_string(), self.help_open)
                                .px(px(7.0))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.help_open = !this.help_open;
                                        this.settings_open = false;
                                        this.history_open = false;
                                        this.history_list_open = false;
                                        this.history_heads_open = false;
                                        this.ast_open = false;
                                        this.export_open = false;
                                        this.analyzer_open = false;
                                        this.module_help_open = None;
                                        this.hud_tooltip = None;
                                        if this.help_open {
                                            this.clear_hover_state();
                                        }
                                        cx.notify();
                                    }),
                                ),
                            "About & shortcuts",
                            cx,
                        ))
                        .when(!narrow, |d| {
                            d.child(div().w(px(1.0)).h(px(18.0)).mx(px(4.0)).bg(border_subtle()))
                                .child(
                                    div()
                                        .id("hud-board-title")
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(4.0))
                                        .when(
                                            self.inline_edit
                                                .as_ref()
                                                .is_some_and(|e| e.target == EditTarget::BoardTitle),
                                            |d| {
                                                d.bg(surface_elevated())
                                                    .border_1()
                                                    .border_color(accent_border())
                                            },
                                        )
                                        .text_size(px(12.5))
                                        .font_weight(gpui_kit::FontWeight::BOLD)
                                        .text_color(text_primary())
                                        .when(self.editing, |d| {
                                            let cur_title = board_title.clone();
                                            d.cursor_text().on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, window, cx| {
                                                    cx.stop_propagation();
                                                    this.focus_handle.focus(window, cx);
                                                    this.start_inline_edit(
                                                        EditTarget::BoardTitle,
                                                        cur_title.clone(),
                                                        cx,
                                                    );
                                                    window.request_virtual_keyboard();
                                                }),
                                            )
                                        })
                                        .child(render_target_text(
                                            self.inline_edit.as_ref(),
                                            &EditTarget::BoardTitle,
                                            board_title,
                                            12.5,
                                            text_primary(),
                                        )),
                                )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(bar_gap))
                        .child(Self::with_hud_tooltip(
                            div()
                                .id("hud-search")
                                .w(px(30.0))
                                .h(px(28.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(if self.search_open {
                                    wfl_blue()
                                } else {
                                    border_subtle()
                                })
                                .bg(if self.search_open {
                                    accent_bg()
                                } else {
                                    surface_bg()
                                })
                                .shadow_sm()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, window, cx| {
                                        cx.stop_propagation();
                                        if this.search_open {
                                            this.close_search_bar(window, cx);
                                        } else {
                                            this.open_search_bar(window, cx);
                                        }
                                    }),
                                )
                                .child(paint_search_icon(if self.search_open {
                                    wfl_blue()
                                } else {
                                    text_primary()
                                })),
                            "Search cards, events & properties (Ctrl+F)",
                            cx,
                        ))
                        .when(analyzer_enabled, |d| {
                            let issue_count = self.analysis.issues.len();
                            let has_err = issue_count > 0;
                            let badge_lbl = if has_err {
                                format!("⚠ {issue_count}")
                            } else {
                                "✓ 0".to_string()
                            };
                            d.child(Self::with_hud_tooltip(
                                div()
                                    .id("hud-analyzer")
                                    .h(px(28.0))
                                    .px(px(8.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(if self.analyzer_open {
                                        wfl_blue()
                                    } else if has_err {
                                        err_hdr()
                                    } else {
                                        rmo_hdr()
                                    })
                                    .bg(if has_err { err_bg() } else { rmo_bg() })
                                    .shadow_sm()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(11.0))
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .text_color(if has_err {
                                        hsla(0.0, 0.78, 0.48, 1.0)
                                    } else {
                                        text_primary()
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.analyzer_open = !this.analyzer_open;
                                            this.settings_open = false;
                                            this.module_help_open = None;
                                            this.history_open = false;
                                            this.history_list_open = false;
                                            this.history_heads_open = false;
                                            this.ast_open = false;
                                            this.help_open = false;
                                            this.export_open = false;
                                            this.hud_tooltip = None;
                                            if this.analyzer_open {
                                                this.clear_hover_state();
                                            }
                                            cx.notify();
                                        }),
                                    )
                                    .child(badge_lbl),
                                "Information Correctness Analyzer",
                                cx,
                            ))
                        })
                        .when(ai_enabled || self.emd_only, |d| {
                            d.child(Self::with_hud_tooltip(
                                div()
                                    .id("hud-ai")
                                    .w(px(30.0))
                                    .h(px(28.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(if self.ai_chat.open {
                                        wfl_blue()
                                    } else {
                                        border_subtle()
                                    })
                                    .bg(if self.ai_chat.open {
                                        accent_bg()
                                    } else {
                                        surface_bg()
                                    })
                                    .shadow_sm()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.focus_handle.focus(window, cx);
                                            if this.emd_only {
                                                this.request_open_workbench("ai", cx);
                                                return;
                                            }
                                            this.ai_chat.open = !this.ai_chat.open;
                                            if this.ai_chat.open {
                                                this.ai_chat.focus_field =
                                                    Some(AiFocusField::Composer);
                                                this.clear_hover_state();
                                                window.request_virtual_keyboard();
                                            } else {
                                                this.ai_chat.focus_field = None;
                                                window.dismiss_virtual_keyboard();
                                            }
                                            this.hud_tooltip = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child(paint_chat_icon(ai_icon_col)),
                                if self.emd_only {
                                    "AI Chat in Workbench (new window)"
                                } else {
                                    "AI Chat"
                                },
                                cx,
                            ))
                        })
                        .child(pin_btn),
                );
        }

        bar.into_any_element()
    }

    fn render_hud(&self, cx: &mut Context<Self>) -> (Vec<AnyElement>, Vec<AnyElement>) {
        let mut out = Vec::new();
        let mut header_popovers = Vec::new();
        let btn = Self::toolbar_btn;

        if !self.header_visible() {
            let narrow = self.viewport_w < 640.0;
            let burger = Self::with_hud_tooltip(
                div()
                    .id("hud-burger-collapsed")
                    .absolute()
                    .left(px(if narrow { 6.0 } else { 8.0 }))
                    .top(px(if narrow { 6.0 } else { 8.0 }))
                    .w(px(if narrow { 38.0 } else { 30.0 }))
                    .h(px(if narrow { 36.0 } else { 28.0 }))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(border_subtle())
                    .bg(surface_bg())
                    .shadow_sm()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.focus_handle.focus(window, cx);
                            this.header_open = true;
                            this.header_opened_by_hover = false;
                            this.header_dismissed_top = false;
                            this.hud_tooltip = None;
                            cx.notify();
                        }),
                    )
                    .child(paint_burger_icon(text_primary())),
                "Open menu",
                cx,
            );
            out.push(burger.into_any_element());
        }

        if let Some(edit) = &self.inline_edit
            && edit.target == EditTarget::BoardTitle
        {
            header_popovers.push(
                deferred(
                    div()
                        .absolute()
                        .left(px(10.0))
                        .top(px(42.0))
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(accent_border())
                        .bg(surface_bg())
                        .shadow_md()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(12.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(text_primary())
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child("Board Title:")
                        .child(render_target_text(
                            self.inline_edit.as_ref(),
                            &EditTarget::BoardTitle,
                            self.state.title.clone(),
                            12.0,
                            text_primary(),
                        ))
                        .child("· Enter saves · Esc cancels"),
                )
                .with_priority(24)
                .into_any_element(),
            );
        }

        if self.lock_target.is_some() && !self.editing && self.active_replay.is_none() {
            let label = self.lock_label();
            let bar = render_unlock_bar(
                label,
                self.lock_instance_idx,
                self.lock_instances.len(),
                cx,
                |this, delta, window, cx| {
                    this.focus_handle.focus(window, cx);
                    this.step_lock_instance(delta, cx);
                },
                |this, window, cx| {
                    this.focus_handle.focus(window, cx);
                    this.clear_lock(cx);
                },
            );
            out.push(
                deferred(
                    div()
                        .absolute()
                        .right(px(12.0))
                        .top(px(10.0))
                        .text_color(text_primary())
                        .child(bar),
                )
                .with_priority(22)
                .into_any_element(),
            );
        }

        if self.editing {
            let narrow_bar = self.viewport_w < 760.0;
            let authoring_bar = div()
                .absolute()
                .when(narrow_bar, |d| {
                    d.left(px(8.0)).right(px(8.0)).bottom(px(62.0)).flex_wrap()
                })
                .when(!narrow_bar, |d| d.right(px(18.0)).bottom(px(18.0)))
                .p(px(5.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(border_subtle())
                .bg(surface_chrome())
                .text_color(text_primary())
                .shadow_md()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(5.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .id("hud-add-wfl")
                        .px(px(9.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .bg(accent_border())
                        .text_size(px(11.5))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(rgb(0xffffff))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.focus_handle.focus(window, cx);
                                this.add_workflow_and_blank_slice(cx);
                            }),
                        )
                        .child("+ WFL"),
                )
                .children(["com", "rmo", "nav", "err", "pro"].into_iter().enumerate().map(
                    |(idx, st)| {
                        btn(("hud-add-slice", idx + 10), format!("+ {}", st.to_uppercase()), false)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.focus_handle.focus(window, cx);
                                    this.add_typed_slice(None, st, None, cx);
                                }),
                            )
                    },
                ))
                .child(
                    btn(("hud-add-usr", 20), "+ User".into(), false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.focus_handle.focus(window, cx);
                            this.append_events(
                                vec![BoardEvent::UserAdded {
                                    name: format!("User {} (Role)", this.state.usrs.len() + 1),
                                    lane: None,
                                }],
                                cx,
                            );
                        }),
                    ),
                )
                .child(
                    btn(("hud-add-svc", 21), "+ Service".into(), false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.focus_handle.focus(window, cx);
                            this.append_events(
                                vec![BoardEvent::ServiceAdded {
                                    name: format!("Service {}", this.state.svcs.len() + 1),
                                    lane: None,
                                }],
                                cx,
                            );
                        }),
                    ),
                );
            out.push(authoring_bar.into_any_element());
        }

        if self.state.slices == 0 {
            let gutter = self.layout.config.lane_gutter;
            out.push(
                div()
                    .absolute()
                    .left(px(gutter + 24.0))
                    .top(px(self.layout.config.wfl_h + 24.0))
                    .p(px(14.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(border_subtle())
                    .bg(surface_chrome())
                    .text_color(text_primary())
                    .shadow_sm()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(text_primary())
                            .child("Blank Event Model — Start by adding a Workflow or Slice"),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(text_muted())
                            .child("Click + WFL in the top bar (or bottom-right bar) to add a workflow & first blank slice, or click any WFL/Lane/Card title while Editing to rename it."),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("empty-add-wfl")
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(0x2563eb))
                                    .text_size(px(12.0))
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .text_color(rgb(0xffffff))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.focus_handle.focus(window, cx);
                                            this.add_workflow_and_blank_slice(cx);
                                        }),
                                    )
                                    .child("+ Add Workflow (WFL)"),
                            )
                            .child(
                                btn(("empty-add-com", 1), "+ Command Slice".into(), false)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.focus_handle.focus(window, cx);
                                            this.add_typed_slice(None, "com", None, cx);
                                        }),
                                    ),
                            ),
                    )
                    .into_any_element(),
            );
        }

        // History Heads popover (switch, fork at current cursor, or rename branches)
        if self.modules.is_enabled("edit") && self.history_open && self.history_heads_open {
            let active_id = self.history.active_head_id().to_string();
            let active_len = self.active_log().len();
            let head_count = self.history.heads().len();
            let can_auto_fork = self.cursor < active_len;

            let head_rows: Vec<AnyElement> = self
                .history
                .heads()
                .iter()
                .enumerate()
                .map(|(idx, h)| {
                    let is_active = h.id == active_id;
                    let hid_switch = h.id.clone();
                    let hid_rename = h.id.clone();
                    let cur_name_for_edit = h.name.clone();
                    let head_target = EditTarget::HeadName(h.id.clone());
                    let is_head_editing = self
                        .inline_edit
                        .as_ref()
                        .is_some_and(|e| e.target == head_target);
                    let meta = match h.parent_id.as_deref() {
                        Some(pid) => {
                            let parent_name = self
                                .history
                                .head(pid)
                                .map(|p| p.name.as_str())
                                .unwrap_or(pid);
                            format!("{} events · forked from {parent_name} #{}", h.log.len(), h.fork_step)
                        }
                        None => format!("{} events · root", h.log.len()),
                    };

                    div()
                        .id(("hist-head-row", idx))
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(5.0))
                        .bg(if is_active {
                            accent_bg()
                        } else {
                            surface_elevated()
                        })
                        .border_1()
                        .border_color(if is_active {
                            accent_border()
                        } else {
                            divider_color()
                        })
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.focus_handle.focus(window, cx);
                                this.switch_head(hid_switch.clone(), cx);
                            }),
                        )
                        .child(
                            div()
                                .flex_shrink(0.0)
                                .text_size(px(11.0))
                                .text_color(if is_active { wfl_blue() } else { text_muted() })
                                .child(if is_active { "●" } else { "○" }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_col()
                                .gap(px(1.5))
                                .child(if is_head_editing {
                                    div()
                                        .px(px(5.0))
                                        .py(px(1.5))
                                        .rounded(px(3.0))
                                        .border_1()
                                        .border_color(wfl_blue())
                                        .bg(surface_bg())
                                        .text_size(px(11.5))
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(text_primary())
                                        .child(render_target_text(
                                            self.inline_edit.as_ref(),
                                            &head_target,
                                            h.name.clone(),
                                            11.5,
                                            text_primary(),
                                        ))
                                        .into_any_element()
                                } else {
                                    div()
                                        .text_size(px(11.5))
                                        .font_weight(if is_active {
                                            gpui_kit::FontWeight::BOLD
                                        } else {
                                            gpui_kit::FontWeight::SEMIBOLD
                                        })
                                        .text_color(text_primary())
                                        .child(h.name.clone())
                                        .into_any_element()
                                })
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(if is_active { accent_fg() } else { text_muted() })
                                        .child(meta),
                                ),
                        )
                        .child(
                            div()
                                .id(("hist-head-rename", idx))
                                .flex_shrink(0.0)
                                .px(px(5.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(border_subtle())
                                .bg(surface_bg())
                                .text_size(px(10.5))
                                .text_color(text_primary())
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.focus_handle.focus(window, cx);
                                        this.start_inline_edit_with_ime(
                                            EditTarget::HeadName(hid_rename.clone()),
                                            cur_name_for_edit.clone(),
                                            window,
                                            cx,
                                        );
                                    }),
                                )
                                .child("✎"),
                        )
                        .into_any_element()
                })
                .collect();

            let narrow_heads = self.viewport_w < 540.0;
            let heads_w = (self.viewport_w - 16.0).clamp(240.0, 330.0);
            let pop = deferred(
                div()
                    .absolute()
                    .when(narrow_heads, |d| d.left(px(8.0)))
                    .when(!narrow_heads, |d| d.left(px(196.0)))
                    .top(px(42.0))
                    .w(px(heads_w))
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(popover_border())
                    .bg(surface_bg())
                    .text_color(text_primary())
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .text_color(text_primary())
                                    .child(format!("History Heads ({head_count})")),
                            )
                            .child(
                                btn(("hist-fork-here", 1), "+ Fork here".into(), false)
                                    .px(px(7.0))
                                    .py(px(2.5))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.focus_handle.focus(window, cx);
                                            this.fork_here(cx);
                                        }),
                                    ),
                            ),
                    )
                    .when(can_auto_fork, |d| {
                        d.child(
                            div()
                                .px(px(7.0))
                                .py(px(4.0))
                                .rounded(px(4.0))
                                .bg(accent_bg_soft())
                                .border_1()
                                .border_color(accent_border())
                                .text_size(px(10.5))
                                .text_color(accent_fg())
                                .child(format!(
                                    "At #{}/{} — editing will fork a new head",
                                    self.cursor, active_len
                                )),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .children(head_rows),
                    ),
            )
            .with_priority(15);
            header_popovers.push(pop.into_any_element());
        }

        // Relative-events dropdown (opened on demand via the dropdown button next to current event)
        if self.modules.is_enabled("edit") && self.history_open && self.history_list_open {
            let max_c = self.active_log().len();
            let list_end = (self.cursor + 4).min(max_c);
            let list_start = list_end.saturating_sub(9);
            let step_rows: Vec<AnyElement> = (list_start..=list_end)
                .rev()
                .map(|step| {
                    let is_cur = step == self.cursor;
                    let desc = if step == 0 {
                        "Initial empty board".to_string()
                    } else {
                        describe_event(&self.active_log().events()[step - 1])
                    };
                    div()
                        .id(("hist-row", step))
                        .px(px(7.0))
                        .py(px(3.5))
                        .rounded(px(4.0))
                        .bg(if is_cur { accent_bg() } else { surface_elevated() })
                        .border_1()
                        .border_color(if is_cur {
                            accent_border()
                        } else {
                            divider_color()
                        })
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.focus_handle.focus(window, cx);
                                this.scrub_to(step, cx);
                            }),
                        )
                        .child(
                            div()
                                .w(px(32.0))
                                .text_size(px(10.5))
                                .font_weight(gpui_kit::FontWeight::BOLD)
                                .text_color(if is_cur {
                                    accent_fg()
                                } else {
                                    text_muted()
                                })
                                .child(format!("#{step}")),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(11.0))
                                .font_weight(if is_cur {
                                    gpui_kit::FontWeight::SEMIBOLD
                                } else {
                                    gpui_kit::FontWeight::NORMAL
                                })
                                .text_color(text_primary())
                                .child(desc),
                        )
                        .into_any_element()
                })
                .collect();

            let narrow_list = self.viewport_w < 540.0;
            let list_w = (self.viewport_w - 16.0).clamp(240.0, 340.0);
            let pop = deferred(
                div()
                    .absolute()
                    .when(narrow_list, |d| d.left(px(8.0)))
                    .when(!narrow_list, |d| d.right(px(44.0)))
                    .top(px(42.0))
                    .w(px(list_w))
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(popover_border())
                    .bg(surface_bg())
                    .text_color(text_primary())
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .text_color(text_primary())
                                    .child(format!("Events around #{} of {}", self.cursor, max_c)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(4.0))
                                    .child(
                                        btn(("hist-start", 1), "|◀ Start".into(), false)
                                            .px(px(6.0))
                                            .py(px(2.0))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, window, cx| {
                                                    cx.stop_propagation();
                                                    this.focus_handle.focus(window, cx);
                                                    this.scrub_to(0, cx);
                                                }),
                                            ),
                                    )
                                    .child(
                                        btn(("hist-end", 4), "End ▶|".into(), false)
                                            .px(px(6.0))
                                            .py(px(2.0))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, window, cx| {
                                                    cx.stop_propagation();
                                                    this.focus_handle.focus(window, cx);
                                                    this.scrub_to(max_c, cx);
                                                }),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .children(step_rows),
                    ),
            )
            .with_priority(15);
            header_popovers.push(pop.into_any_element());
        }

        // Settings popover (Board Title, Scale zoom, Connector tiles, Focus fade, Hover highlights, Exports)
        if self.settings_open {
            let native_export_enabled = true;
            let mcp_connected = self.mcp_bridge.as_ref().is_some_and(|b| b.is_connected());
            header_popovers.push(render_settings_popover(
                SettingsViewData {
                    title: self.state.title.clone(),
                    store_label: self.store_label.clone(),
                    theme_mode: self.theme_mode,
                    scale: self.config.scale,
                    tile: self.config.tile,
                    uba_row_h: self.config.uba_row_h,
                    merged_connectors: self.config.merged_connectors,
                    focus_fade: self.focus_fade,
                    hover_connectors: self.hover_connectors,
                    hover_values: self.hover_values,
                    hover_cards: self.hover_cards,
                    clipped_ends_cue: self.clipped_ends_cue,
                    hover_delay_ms: self.hover_delay_ms,
                    native_export_enabled,
                    web_studio_enabled: cfg!(target_arch = "wasm32") && !self.emd_only,
                    edit_enabled: self.modules.is_enabled("edit"),
                    export_enabled: self.modules.is_enabled("export"),
                    viewport_w: self.viewport_w,
                    viewport_h: self.viewport_h + self.header_offset_y(),
                    mcp_connected,
                    modules: if self.emd_only {
                        Vec::new()
                    } else {
                        self.modules.modules.clone()
                    },
                },
                cx,
                |this, act, window, cx| {
                    this.focus_handle.focus(window, cx);
                    this.handle_settings_action(act, cx);
                },
            ));
        }

        if let Some(mod_idx) = self.module_help_open
            && let Some(meta) = self.modules.modules.get(mod_idx)
        {
            let dep_names: Vec<String> = meta
                .dependencies
                .iter()
                .map(|d| self.modules.name_for(d))
                .collect();
            let dependent_names = self.modules.dependents_of(&meta.id);
            let optional_integrations: Vec<crate::popovers::OptionalIntegrationHelp> = meta
                .optional_dependencies
                .iter()
                .map(|opt_id| {
                    let effect = meta
                        .optional_dependency_effects
                        .iter()
                        .find(|(k, _)| k == opt_id)
                        .map(|(_, v)| v.clone())
                        .unwrap_or_default();
                    crate::popovers::OptionalIntegrationHelp {
                        name: self.modules.name_for(opt_id),
                        enabled: self.modules.is_enabled(opt_id),
                        effect,
                    }
                })
                .collect();
            header_popovers.push(render_module_help_popover(
                meta,
                &dep_names,
                &dependent_names,
                &optional_integrations,
                self.viewport_w,
                self.viewport_h + self.header_offset_y(),
                cx,
                |this, _window, cx| {
                    this.module_help_open = None;
                    this.maybe_collapse_header();
                    cx.notify();
                },
            ));
        }

        if self.modules.is_enabled("analyzer") && self.analyzer_open {
            header_popovers.push(render_analyzer_popover(
                &self.analysis.issues,
                self.viewport_w,
                self.viewport_h + self.header_offset_y(),
                cx,
                |this, card_idx, slc, _window, cx| {
                    if let Some(ci) = card_idx {
                        this.center_on_card(ci);
                    } else if slc > 0 && slc <= this.layout.col_x.len() {
                        let gutter = this.layout.config.lane_gutter;
                        this.scroll_x = (this.layout.col_x[slc - 1] - gutter - 40.0).max(0.0);
                        this.clamp_scroll();
                    }
                    cx.notify();
                },
                |this, _window, cx| {
                    this.analyzer_open = false;
                    this.maybe_collapse_header();
                    cx.notify();
                },
            ));
        }

        if self.help_open {
            header_popovers.push(render_help_popover(
                &self.state,
                self.active_log().len(),
                self.viewport_w,
                cx,
                |this, _window, cx| {
                    this.help_open = false;
                    this.maybe_collapse_header();
                    cx.notify();
                },
            ));
        }

        if self.ast_open {
            let native_export_enabled = true;
            let md = state_to_emd_markdown(&self.state);
            header_popovers.push(render_ast_popover(
                md,
                &self.ast_state,
                self.viewport_w,
                self.viewport_h + self.header_offset_y(),
                native_export_enabled,
                cx,
                |this, act, window, cx| {
                    this.focus_handle.focus(window, cx);
                    this.handle_ast_action(act, cx);
                },
            ));
        }

        if self.modules.is_enabled("export") && self.export_open {
            let native_export_enabled = true;
            header_popovers.push(render_export_popover(
                native_export_enabled,
                self.viewport_w,
                cx,
                |this, act, window, cx| {
                    this.focus_handle.focus(window, cx);
                    this.handle_export_action(act, cx);
                },
            ));
        }

        if self.search_open {
            let narrow = self.viewport_w < 540.0;
            let sw = (self.viewport_w - 16.0).clamp(240.0, 390.0);
            let total = self.search_matches.len();
            let count_lbl = if self.search_buf.text.trim().is_empty() {
                "Type…".to_string()
            } else if total == 0 {
                "0 / 0".to_string()
            } else {
                format!("{} / {}", self.search_idx + 1, total)
            };
            let active_match = self.search_matches.get(self.search_idx).cloned();
            let can_rename = self.modules.is_enabled("edit")
                && active_match.as_ref().is_some_and(|m| {
                    m.match_kind == SearchMatchKind::Prop
                        || (m.match_kind == SearchMatchKind::Card
                            && m.card_kind.as_deref() == Some("evt"))
                });
            let search_text_el = if self.search_focused {
                self.search_buf
                    .render_inline(12.0, text_primary(), wfl_blue(), accent_bg_soft())
            } else if self.search_buf.text.is_empty() {
                div()
                    .text_size(px(12.0))
                    .text_color(text_muted())
                    .child("Search card, event, property…")
                    .into_any_element()
            } else {
                div()
                    .text_size(px(12.0))
                    .text_color(text_primary())
                    .child(self.search_buf.text.clone())
                    .into_any_element()
            };
            let rename_text_el = if self.search_rename_focused {
                self.search_rename_buf
                    .render_inline(11.5, text_primary(), wfl_blue(), accent_bg_soft())
            } else if self.search_rename_buf.text.is_empty() {
                div()
                    .text_size(px(11.5))
                    .text_color(text_muted())
                    .child("New name…")
                    .into_any_element()
            } else {
                div()
                    .text_size(px(11.5))
                    .text_color(text_primary())
                    .child(self.search_rename_buf.text.clone())
                    .into_any_element()
            };

            let pop = deferred(
                div()
                    .id("search-bar-pop")
                    .absolute()
                    .top(px(42.0))
                    .when(narrow, |d| d.left(px(8.0)))
                    .when(!narrow, |d| d.right(px(14.0)))
                    .w(px(sw))
                    .p(px(8.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(popover_border())
                    .bg(surface_bg())
                    .text_color(text_primary())
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .id("search-input-box")
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(if self.search_focused {
                                        wfl_blue()
                                    } else {
                                        border_subtle()
                                    })
                                    .bg(surface_elevated())
                                    .overflow_hidden()
                                    .cursor_text()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.focus_handle.focus(window, cx);
                                            this.search_focused = true;
                                            this.search_rename_focused = false;
                                            window.request_virtual_keyboard();
                                            cx.notify();
                                        }),
                                    )
                                    .child(search_text_el),
                            )
                            .child(
                                div()
                                    .px(px(6.0))
                                    .py(px(4.0))
                                    .rounded(px(5.0))
                                    .bg(surface_muted())
                                    .text_size(px(10.5))
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .text_color(text_muted())
                                    .child(count_lbl),
                            )
                            .child(
                                btn(("search-prev", 1), "◀".into(), false)
                                    .px(px(6.0))
                                    .py(px(3.0))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.focus_handle.focus(window, cx);
                                            this.step_search_match(-1, cx);
                                        }),
                                    ),
                            )
                            .child(
                                btn(("search-next", 2), "▶".into(), false)
                                    .px(px(6.0))
                                    .py(px(3.0))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.focus_handle.focus(window, cx);
                                            this.step_search_match(1, cx);
                                        }),
                                    ),
                            )
                            .child(
                                btn(("search-close", 3), "✕".into(), false)
                                    .px(px(6.0))
                                    .py(px(3.0))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.close_search_bar(window, cx);
                                        }),
                                    ),
                            ),
                    )
                    .when_some(active_match, |d, m| {
                        d.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .text_size(px(11.0))
                                        .text_color(text_muted())
                                        .overflow_hidden()
                                        .child(m.label.clone()),
                                )
                                .when(can_rename, |row| {
                                    let seed = if m.match_kind == SearchMatchKind::Prop {
                                        m.prop.clone().unwrap_or_default()
                                    } else {
                                        m.card_title.clone().unwrap_or_default()
                                    };
                                    row.child(
                                        btn(
                                            ("search-rename-toggle", 4),
                                            "Rename".into(),
                                            self.search_rename_open,
                                        )
                                        .px(px(7.0))
                                        .py(px(2.5))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.focus_handle.focus(window, cx);
                                                this.search_rename_open = !this.search_rename_open;
                                                if this.search_rename_open {
                                                    this.search_rename_buf.set_text(seed.clone());
                                                    this.search_rename_focused = true;
                                                    this.search_focused = false;
                                                    window.request_virtual_keyboard();
                                                } else {
                                                    this.search_rename_focused = false;
                                                    this.search_focused = true;
                                                }
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                }),
                        )
                    })
                    .when(self.search_rename_open && can_rename, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .id("search-rename-box")
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .px(px(8.0))
                                        .py(px(4.5))
                                        .rounded(px(6.0))
                                        .border_1()
                                        .border_color(if self.search_rename_focused {
                                            wfl_blue()
                                        } else {
                                            border_subtle()
                                        })
                                        .bg(surface_elevated())
                                        .overflow_hidden()
                                        .cursor_text()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.focus_handle.focus(window, cx);
                                                this.search_rename_focused = true;
                                                this.search_focused = false;
                                                window.request_virtual_keyboard();
                                                cx.notify();
                                            }),
                                        )
                                        .child(rename_text_el),
                                )
                                .child(
                                    btn(("search-rename-apply", 5), "Apply".into(), true)
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.focus_handle.focus(window, cx);
                                                this.apply_search_rename(cx);
                                            }),
                                        ),
                                ),
                        )
                    }),
            )
            .with_priority(20);
            header_popovers.push(pop.into_any_element());
        }

        if let Some(msg) = &self.export_toast {
            out.push(
                deferred(
                    div()
                        .id("export-toast")
                        .absolute()
                        .right(px(14.0))
                        .top(px(46.0))
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(rmo_hdr())
                        .bg(rmo_bg())
                        .shadow_md()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(11.5))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(text_primary())
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.export_toast = None;
                                cx.notify();
                            }),
                        )
                        .child(msg.clone())
                        .child("×"),
                )
                .with_priority(26)
                .into_any_element(),
            );
        }

        // Bottom-left compact zoom & slice badge (history scrubber lives in the top menu only)
        let vis = self.layout.visible_slices(self.scroll_x, self.viewport_w);
        let vis_count = if vis.is_empty() {
            0
        } else {
            *vis.end() - *vis.start() + 1
        };
        let narrow_status = self.viewport_w < 640.0;
        let ultra_narrow_status = self.viewport_w < 480.0;
        let status = div()
            .absolute()
            .left(px(10.0))
            .bottom(px(18.0))
            .px(px(6.0))
            .py(px(4.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(border_subtle())
            .bg(surface_chrome())
            .text_color(text_primary())
            .shadow_sm()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(5.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                btn(("zoom-out-btn", 4), "−".into(), false)
                    .px(px(6.0))
                    .py(px(2.0))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.focus_handle.focus(window, cx);
                            let next = (this.config.scale * 0.85).clamp(0.2, 3.0);
                            this.zoom_at_point(
                                next,
                                this.viewport_w * 0.5,
                                this.viewport_h * 0.5,
                                0.0,
                                0.0,
                            );
                            cx.notify();
                        }),
                    ),
            )
            .child(
                btn(("zoom-in-btn", 5), "+".into(), false)
                    .px(px(6.0))
                    .py(px(2.0))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.focus_handle.focus(window, cx);
                            let next = (this.config.scale * 1.18).clamp(0.2, 3.0);
                            this.zoom_at_point(
                                next,
                                this.viewport_w * 0.5,
                                this.viewport_h * 0.5,
                                0.0,
                                0.0,
                            );
                            cx.notify();
                        }),
                    ),
            )
            .when(!ultra_narrow_status, |d| {
                d.child(
                    div()
                        .px(px(4.0))
                        .text_size(px(11.0))
                        .text_color(text_muted())
                        .child(if narrow_status {
                            format!("{vis_count}/{}", self.state.slices)
                        } else {
                            format!("{vis_count}/{} slc", self.state.slices)
                        }),
                )
            });
        out.push(status.into_any_element());

        let (max_x, max_y) = self.max_scroll();
        let has_h = max_x > 0.5;
        let has_v = max_y > 0.5;
        let stage_w = self.stage_viewport_w();

        if has_h {
            let right_pad = if has_v { 18.0 } else { 8.0 };
            let track_w = (stage_w - 8.0 - right_pad).max(48.0);
            let thumb_w = ((stage_w / (stage_w + max_x)) * track_w).clamp(44.0, track_w);
            let usable = (track_w - thumb_w).max(1.0);
            let thumb_x = (self.scroll_x / max_x).clamp(0.0, 1.0) * usable;
            let active_h = self
                .scrollbar_drag
                .is_some_and(|d| d.axis == ScrollbarAxis::Horizontal);
            let bounds_for_canvas = self.h_track_bounds.clone();
            let bounds_for_down = self.h_track_bounds.clone();
            out.push(
                div()
                    .id("board-scrollbar-x")
                    .absolute()
                    .left(px(8.0))
                    .right(px(right_pad))
                    .bottom(px(2.0))
                    .h(px(12.0))
                    .rounded(px(99.0))
                    .bg(if is_dark_mode() {
                        hsla(0.0, 0.0, 1.0, 0.08)
                    } else {
                        hsla(0.0, 0.0, 0.0, 0.07)
                    })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.focus_handle.focus(window, cx);
                            let (orig_x, measured_w) = bounds_for_down.get();
                            let sw = this.stage_viewport_w();
                            let cur_max_x = this.max_scroll().0;
                            let cur_has_v = this.max_scroll().1 > 0.5;
                            let rp = if cur_has_v { 18.0 } else { 8.0 };
                            let fallback_tw = (sw - 8.0 - rp).max(48.0);
                            let orig = if measured_w > 20.0 { orig_x } else { 8.0 };
                            let tw = if measured_w > 20.0 {
                                measured_w
                            } else {
                                fallback_tw
                            };
                            let tw_thumb =
                                ((sw / (sw + cur_max_x.max(1.0))) * tw).clamp(44.0, tw);
                            let tw_usable = (tw - tw_thumb).max(1.0);
                            let cur_thumb_x = if cur_max_x > 0.0 {
                                (this.scroll_x / cur_max_x).clamp(0.0, 1.0) * tw_usable
                            } else {
                                0.0
                            };
                            let mx = f32::from(ev.position.x);
                            let local_x = mx - orig;
                            if local_x < cur_thumb_x || local_x > cur_thumb_x + tw_thumb {
                                this.scroll_x = ((local_x - tw_thumb * 0.5) / tw_usable)
                                    .clamp(0.0, 1.0)
                                    * cur_max_x;
                                this.clamp_scroll();
                            }
                            this.scrollbar_drag = Some(ScrollbarDrag {
                                axis: ScrollbarAxis::Horizontal,
                                start_mouse: mx,
                                start_scroll: this.scroll_x,
                                usable: tw_usable,
                                max_scroll: cur_max_x,
                            });
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(thumb_x))
                            .top(px(2.0))
                            .w(px(thumb_w))
                            .h(px(8.0))
                            .rounded(px(99.0))
                            .bg(if active_h {
                                accent_border()
                            } else if is_dark_mode() {
                                hsla(0.0, 0.0, 1.0, 0.36)
                            } else {
                                hsla(0.0, 0.0, 0.0, 0.32)
                            }),
                    )
                    .child(
                        canvas(
                            move |bounds: Bounds<Pixels>, _window, _cx| {
                                bounds_for_canvas.set((
                                    f32::from(bounds.origin.x),
                                    f32::from(bounds.size.width),
                                ));
                            },
                            move |_bounds, _, _window, _cx| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .into_any_element(),
            );
        }

        if has_v {
            let top_pad = self.layout.config.wfl_h + 4.0;
            let bottom_pad = if has_h { 18.0 } else { 8.0 };
            let track_h = (self.viewport_h - top_pad - bottom_pad).max(48.0);
            let thumb_h = ((self.viewport_h / (self.viewport_h + max_y)) * track_h)
                .clamp(44.0, track_h);
            let usable = (track_h - thumb_h).max(1.0);
            let thumb_y = (self.scroll_y / max_y).clamp(0.0, 1.0) * usable;
            let active_v = self
                .scrollbar_drag
                .is_some_and(|d| d.axis == ScrollbarAxis::Vertical);
            let bounds_for_canvas = self.v_track_bounds.clone();
            let bounds_for_down = self.v_track_bounds.clone();
            out.push(
                div()
                    .id("board-scrollbar-y")
                    .absolute()
                    .right(px(2.0))
                    .top(px(top_pad))
                    .bottom(px(bottom_pad))
                    .w(px(12.0))
                    .rounded(px(99.0))
                    .bg(if is_dark_mode() {
                        hsla(0.0, 0.0, 1.0, 0.08)
                    } else {
                        hsla(0.0, 0.0, 0.0, 0.07)
                    })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.focus_handle.focus(window, cx);
                            let (orig_y, measured_h) = bounds_for_down.get();
                            let vh = this.viewport_h;
                            let cur_max_y = this.max_scroll().1;
                            let cur_has_h = this.max_scroll().0 > 0.5;
                            let tp = this.layout.config.wfl_h + 4.0;
                            let bp = if cur_has_h { 18.0 } else { 8.0 };
                            let fallback_th = (vh - tp - bp).max(48.0);
                            let orig = if measured_h > 20.0 {
                                orig_y
                            } else {
                                this.header_offset_y() + tp
                            };
                            let th = if measured_h > 20.0 {
                                measured_h
                            } else {
                                fallback_th
                            };
                            let th_thumb =
                                ((vh / (vh + cur_max_y.max(1.0))) * th).clamp(44.0, th);
                            let th_usable = (th - th_thumb).max(1.0);
                            let cur_thumb_y = if cur_max_y > 0.0 {
                                (this.scroll_y / cur_max_y).clamp(0.0, 1.0) * th_usable
                            } else {
                                0.0
                            };
                            let my = f32::from(ev.position.y);
                            let local_y = my - orig;
                            if local_y < cur_thumb_y || local_y > cur_thumb_y + th_thumb {
                                this.scroll_y = ((local_y - th_thumb * 0.5) / th_usable)
                                    .clamp(0.0, 1.0)
                                    * cur_max_y;
                                this.clamp_scroll();
                            }
                            this.scrollbar_drag = Some(ScrollbarDrag {
                                axis: ScrollbarAxis::Vertical,
                                start_mouse: my,
                                start_scroll: this.scroll_y,
                                usable: th_usable,
                                max_scroll: cur_max_y,
                            });
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(2.0))
                            .top(px(thumb_y))
                            .w(px(8.0))
                            .h(px(thumb_h))
                            .rounded(px(99.0))
                            .bg(if active_v {
                                accent_border()
                            } else if is_dark_mode() {
                                hsla(0.0, 0.0, 1.0, 0.36)
                            } else {
                                hsla(0.0, 0.0, 0.0, 0.32)
                            }),
                    )
                    .child(
                        canvas(
                            move |bounds: Bounds<Pixels>, _window, _cx| {
                                bounds_for_canvas.set((
                                    f32::from(bounds.origin.y),
                                    f32::from(bounds.size.height),
                                ));
                            },
                            move |_bounds, _, _window, _cx| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .into_any_element(),
            );
        }

        if let Some(tip) = &self.hud_tooltip {
            let tip_x = (self.last_window_mouse_x - 24.0)
                .clamp(8.0, (self.viewport_w - 260.0).max(8.0));
            header_popovers.push(
                deferred(
                    div()
                        .absolute()
                        .left(px(tip_x))
                        .top(px(44.0))
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(5.0))
                        .border_1()
                        .border_color(popover_border())
                        .bg(surface_bg())
                        .shadow_md()
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(text_primary())
                        .child(tip.clone()),
                )
                .with_priority(30)
                .into_any_element(),
            );
        }

        (out, header_popovers)
    }
}

impl Focusable for EmdBoardView {
    fn focus_handle(&self, _cx: &gpui_kit::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for EmdBoardView {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let buf = self.active_ime_buf()?;
        let (text, clamped) = buf.text_for_utf16_range(range);
        *adjusted_range = Some(clamped);
        Some(text)
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let buf = self.active_ime_buf()?;
        let range = buf.selected_utf16_range();
        let reversed = buf.anchor.is_some_and(|a| a > buf.cursor);
        Some(UTF16Selection { range, reversed })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(edit) = &mut self.inline_edit {
            let clean = text.replace(['\r', '\n'], "");
            if clean.is_empty() && range.as_ref().is_none_or(|r| r.is_empty()) {
                return;
            }
            edit.buf.replace_utf16_range(range, &clean);
            cx.notify();
        } else if self.search_open && self.search_rename_focused {
            let clean = text.replace(['\r', '\n'], "");
            if clean.is_empty() && range.as_ref().is_none_or(|r| r.is_empty()) {
                return;
            }
            self.search_rename_buf.replace_utf16_range(range, &clean);
            cx.notify();
        } else if self.search_open && self.search_focused {
            let clean = text.replace(['\r', '\n'], "");
            if clean.is_empty() && range.as_ref().is_none_or(|r| r.is_empty()) {
                return;
            }
            self.search_buf.replace_utf16_range(range, &clean);
            self.update_search_query(cx);
        } else if self.ai_chat.is_text_focused() {
            let allow_nl = self.ai_chat.focus_field == Some(AiFocusField::Composer);
            let clean = if allow_nl {
                text.replace("\r\n", "\n").replace('\r', "\n")
            } else {
                text.replace(['\r', '\n'], "")
            };
            self.ai_chat.edit_buf.replace_utf16_range(range, &clean);
            self.ai_chat.commit_edit_buf_to_field();
            cx.notify();
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(edit) = &mut self.inline_edit {
            let clean = new_text.replace(['\r', '\n'], "");
            edit.buf.replace_utf16_range(range, &clean);
            if let Some(sel) = new_selected_range {
                let s = edit.buf.utf16_to_byte(sel.start);
                let e = edit.buf.utf16_to_byte(sel.end);
                edit.buf.anchor = (s != e).then_some(s);
                edit.buf.cursor = e;
            }
            cx.notify();
        } else if self.search_open && self.search_rename_focused {
            let clean = new_text.replace(['\r', '\n'], "");
            self.search_rename_buf.replace_utf16_range(range, &clean);
            if let Some(sel) = new_selected_range {
                let s = self.search_rename_buf.utf16_to_byte(sel.start);
                let e = self.search_rename_buf.utf16_to_byte(sel.end);
                self.search_rename_buf.anchor = (s != e).then_some(s);
                self.search_rename_buf.cursor = e;
            }
            cx.notify();
        } else if self.search_open && self.search_focused {
            let clean = new_text.replace(['\r', '\n'], "");
            self.search_buf.replace_utf16_range(range, &clean);
            if let Some(sel) = new_selected_range {
                let s = self.search_buf.utf16_to_byte(sel.start);
                let e = self.search_buf.utf16_to_byte(sel.end);
                self.search_buf.anchor = (s != e).then_some(s);
                self.search_buf.cursor = e;
            }
            self.update_search_query(cx);
        } else if self.ai_chat.is_text_focused() {
            let allow_nl = self.ai_chat.focus_field == Some(AiFocusField::Composer);
            let clean = if allow_nl {
                new_text.replace("\r\n", "\n").replace('\r', "\n")
            } else {
                new_text.replace(['\r', '\n'], "")
            };
            self.ai_chat.edit_buf.replace_utf16_range(range, &clean);
            if let Some(sel) = new_selected_range {
                let s = self.ai_chat.edit_buf.utf16_to_byte(sel.start);
                let e = self.ai_chat.edit_buf.utf16_to_byte(sel.end);
                self.ai_chat.edit_buf.anchor = (s != e).then_some(s);
                self.ai_chat.edit_buf.cursor = e;
            }
            self.ai_chat.commit_edit_buf_to_field();
            cx.notify();
        }
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(element_bounds)
    }

    fn character_index_for_point(
        &mut self,
        _point: gpui_kit::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        self.active_ime_buf().map(|b| b.byte_to_utf16(b.cursor))
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(edit) = &mut self.inline_edit {
            let s = edit.buf.utf16_to_byte(range_utf16.start);
            let e = edit.buf.utf16_to_byte(range_utf16.end);
            edit.buf.anchor = (s != e).then_some(s);
            edit.buf.cursor = e;
            cx.notify();
        } else if self.search_open && self.search_rename_focused {
            let s = self.search_rename_buf.utf16_to_byte(range_utf16.start);
            let e = self.search_rename_buf.utf16_to_byte(range_utf16.end);
            self.search_rename_buf.anchor = (s != e).then_some(s);
            self.search_rename_buf.cursor = e;
            cx.notify();
        } else if self.search_open && self.search_focused {
            let s = self.search_buf.utf16_to_byte(range_utf16.start);
            let e = self.search_buf.utf16_to_byte(range_utf16.end);
            self.search_buf.anchor = (s != e).then_some(s);
            self.search_buf.cursor = e;
            cx.notify();
        } else if self.ai_chat.is_text_focused() {
            let s = self.ai_chat.edit_buf.utf16_to_byte(range_utf16.start);
            let e = self.ai_chat.edit_buf.utf16_to_byte(range_utf16.end);
            self.ai_chat.edit_buf.anchor = (s != e).then_some(s);
            self.ai_chat.edit_buf.cursor = e;
            cx.notify();
        }
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        self.active_ime_buf().map(|b| b.byte_to_utf16(b.text.len()))
    }

    fn accepts_text_input(&self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        self.inline_edit.is_some()
            || (self.search_open && (self.search_focused || self.search_rename_focused))
            || self.ai_chat.is_text_focused()
    }
}

impl Render for EmdBoardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let system_dark = matches!(
            window.appearance(),
            gpui_kit::WindowAppearance::Dark | gpui_kit::WindowAppearance::VibrantDark
        );
        let dark = match self.theme_mode {
            ThemeMode::System => system_dark,
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
        };
        set_dark_mode(dark);

        let vp = window.viewport_size();
        self.viewport_w = f32::from(vp.width).max(320.0);
        self.viewport_h = (f32::from(vp.height) - self.header_offset_y()).max(200.0);
        if !self.initial_focus_done {
            self.initial_focus_done = true;
            self.focus_handle.focus(window, cx);
        }
        self.clamp_scroll();

        let wants_ime = self.inline_edit.is_some()
            || (self.search_open && (self.search_focused || self.search_rename_focused))
            || self.ai_chat.is_text_focused();
        if wants_ime && !self.virtual_keyboard_active {
            window.request_virtual_keyboard();
        } else if !wants_ime && self.virtual_keyboard_active {
            window.dismiss_virtual_keyboard();
        }
        self.virtual_keyboard_active = wants_ime;

        if self.active_replay.as_ref().is_some_and(|ar| ar.snap_pending) {
            cx.on_next_frame(window, |this, _window, cx| {
                if let Some(ar) = &mut this.active_replay
                    && ar.snap_pending
                    && ar.has_measured_rows()
                    && let Some(tape) = this.layout.rmo_tapes.get(&ar.rmo_card_idx)
                {
                    ar.snap_pending = false;
                    let snapped = ar.step_top(ar.step_idx, tape);
                    if (ar.scroll_y - snapped).abs() > 0.5 {
                        ar.scroll_y = snapped;
                    }
                    cx.notify();
                }
            });
        }

        let vis = self.layout.visible_slices(self.scroll_x, self.viewport_w);
        let (filter, hot_sites, hot_maps) = self.current_highlight();
        let ox = self.scroll_x.round();
        let oy = self.scroll_y.round();

        let vis_x0 = if vis.is_empty() {
            ox
        } else {
            self.layout.col_x[*vis.start() - 1]
        };
        let vis_x1 = if vis.is_empty() {
            ox + self.viewport_w
        } else {
            self.layout.col_x[*vis.end()]
        };

        let mut slice_elements = self.render_visible_slice_cells(
            vis.clone(),
            ox,
            oy,
            &filter,
            hot_sites.as_ref(),
            &hot_maps,
            cx,
        );

        // Interactive Dual-band connector GPU canvases (strictly clipped to [vis_x0, vis_x1])
        let band_w = (vis_x1 - vis_x0).max(1.0);
        let conn_hover_active =
            !self.editing && matches!(self.hover_target, Some(FocusTarget::Connector { .. }));
        if self.layout.slices > 0 {
            let tile = self.config.tile;
            let upper_y_top = self.layout.upper_conn_y;
            let upper_h = self.layout.upper_band.band_height.max(12.0);
            let upper_el = div()
                .id("upper-conn-band")
                .absolute()
                .left(px(vis_x0 - ox))
                .top(px(upper_y_top - oy))
                .w(px(band_w))
                .h(px(upper_h))
                .when(conn_hover_active, |d| d.cursor_pointer())
                .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                    if !*hovered {
                        if this.merge_popout.is_some() {
                            this.schedule_close_merge_popout(cx);
                        } else if matches!(this.hover_target, Some(FocusTarget::Connector { .. })) {
                            this.schedule_hover(None, cx);
                        }
                    }
                }))
                .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _window, cx| {
                    let band = this.layout.upper_band.clone();
                    this.handle_band_hover(
                        &band,
                        f32::from(ev.position.x),
                        f32::from(ev.position.y) - this.header_offset_y(),
                        cx,
                    );
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                        let pos_x = f32::from(ev.position.x);
                        let pos_y = f32::from(ev.position.y) - this.header_offset_y();
                        let board_x = pos_x + this.scroll_x;
                        let board_y = pos_y + this.scroll_y;
                        let tol = (this.config.tile * 0.6).max(6.0);
                        if !this.editing
                            && this.layout.upper_band.hit_test(board_x, board_y, tol).is_some()
                        {
                            cx.stop_propagation();
                            this.arm_pan_or_click(
                                (f32::from(ev.position.x), f32::from(ev.position.y)),
                                Some(PendingClickAction::BandClick {
                                    upper: true,
                                    pos_x,
                                    pos_y,
                                }),
                                window,
                                cx,
                            );
                        }
                    }),
                )
                .child(paint_band_canvas(
                    self.layout.upper_band.clone(),
                    vis_x0,
                    vis_x0,
                    vis_x1,
                    band_w,
                    tile,
                    filter.clone(),
                ))
                .into_any_element();

            let lower_y_top = self.layout.lower_conn_y;
            let lower_h = self.layout.lower_band.band_height.max(12.0);
            let lower_el = div()
                .id("lower-conn-band")
                .absolute()
                .left(px(vis_x0 - ox))
                .top(px(lower_y_top - oy))
                .w(px(band_w))
                .h(px(lower_h))
                .when(conn_hover_active, |d| d.cursor_pointer())
                .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                    if !*hovered {
                        if this.merge_popout.is_some() {
                            this.schedule_close_merge_popout(cx);
                        } else if matches!(this.hover_target, Some(FocusTarget::Connector { .. })) {
                            this.schedule_hover(None, cx);
                        }
                    }
                }))
                .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _window, cx| {
                    let band = this.layout.lower_band.clone();
                    this.handle_band_hover(
                        &band,
                        f32::from(ev.position.x),
                        f32::from(ev.position.y) - this.header_offset_y(),
                        cx,
                    );
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                        let pos_x = f32::from(ev.position.x);
                        let pos_y = f32::from(ev.position.y) - this.header_offset_y();
                        let board_x = pos_x + this.scroll_x;
                        let board_y = pos_y + this.scroll_y;
                        let tol = (this.config.tile * 0.6).max(6.0);
                        if !this.editing
                            && this.layout.lower_band.hit_test(board_x, board_y, tol).is_some()
                        {
                            cx.stop_propagation();
                            this.arm_pan_or_click(
                                (f32::from(ev.position.x), f32::from(ev.position.y)),
                                Some(PendingClickAction::BandClick {
                                    upper: false,
                                    pos_x,
                                    pos_y,
                                }),
                                window,
                                cx,
                            );
                        }
                    }),
                )
                .child(paint_band_canvas(
                    self.layout.lower_band.clone(),
                    vis_x0,
                    vis_x0,
                    vis_x1,
                    band_w,
                    tile,
                    filter.clone(),
                ))
                .into_any_element();
            slice_elements.push(upper_el);
            slice_elements.push(lower_el);
        }

        let hide_multi_cues = self
            .merge_popout
            .as_ref()
            .is_some_and(|p| p.hovered_join.is_none());
        let cue_pointer = if self.merge_popout.is_some() {
            (
                self.last_window_mouse_x,
                (self.last_window_mouse_y - self.header_offset_y()).max(0.0),
            )
        } else {
            self.hover_pointer
        };
        let clipped_cues_overlay = if self.clipped_ends_cue
            && !hide_multi_cues
            && self.lock_target.is_none()
            && !self.editing
            && self.active_replay.is_none()
            && !self.has_menu_dialog_open()
            && let Some(FocusTarget::Connector {
                join_idxs,
                is_horizontal: true,
            }) = &self.hover_target
        {
            let cues = collect_clipped_cues(
                &self.state,
                &self.layout,
                &self.replay_index,
                join_idxs,
                cue_pointer.0,
                ox,
                oy,
                self.viewport_w,
                self.viewport_h,
                self.layout.config.lane_gutter,
                self.layout.config.wfl_h,
            );
            let (connector_y, avoid_x_range) = if let Some(pop) = &self.merge_popout {
                let content_h = (pop.sorted_join_idxs.len() as f32) * MERGE_POPOUT_ROW_H
                    + MERGE_POPOUT_LIST_PAD * 2.0;
                let est_h = content_h.min(MERGE_POPOUT_LIST_MAX_H) + 30.0;
                let (pop_left, pop_top, pop_w) =
                    merge_popout_rect(pop.anchor, est_h, self.viewport_w, self.viewport_h);
                (pop.anchor.1.min(pop_top + 12.0), Some((pop_left, pop_left + pop_w)))
            } else {
                (
                    self.hover_connector_y
                        .map(|y| y - oy)
                        .unwrap_or(cue_pointer.1),
                    None,
                )
            };
            render_clipped_end_cues(
                &cues,
                cue_pointer.0,
                connector_y,
                avoid_x_range,
                self.modules.is_enabled("video-games"),
                self.viewport_w,
                self.viewport_h,
            )
        } else {
            None
        };

        let merge_popout_overlay = if !self.editing
            && self.lock_target.is_none()
            && self.active_replay.is_none()
            && !self.has_menu_dialog_open()
            && let Some(pop) = &self.merge_popout
        {
            let mut items: Vec<MergePopoutItem> = pop
                .join_idxs
                .iter()
                .filter_map(|&jid| {
                    let j = self.state.joins.get(jid)?;
                    let fc = self
                        .state
                        .card_by_id
                        .get(&j.from_id)
                        .and_then(|&i| self.state.cards.get(i))?;
                    let tc = self
                        .state
                        .card_by_id
                        .get(&j.to_id)
                        .and_then(|&i| self.state.cards.get(i))?;
                    Some(MergePopoutItem {
                        join_idx: jid,
                        from_slc: fc.slc,
                        from_slc_label: self.state.slice_label(fc.slc),
                        from_kind: fc.kind.clone(),
                        from_title: if fc.title.trim().is_empty() {
                            fc.kind.to_uppercase()
                        } else {
                            fc.title.clone()
                        },
                        to_title: if tc.title.trim().is_empty() {
                            tc.kind.to_uppercase()
                        } else {
                            tc.title.clone()
                        },
                    })
                })
                .collect();
            items.sort_by_key(|it| (it.from_slc, it.join_idx));
            render_merge_popout(
                &items,
                pop.hovered_join,
                pop.anchor,
                pop.scroll_y,
                pop.popout_rect.clone(),
                (pop.list_screen_y.clone(), pop.list_screen_h.clone()),
                self.viewport_w,
                self.viewport_h,
                cx,
                |this, inside, _w, cx| {
                    if let Some(p) = &mut this.merge_popout {
                        if inside {
                            p.pointer_in_popout = true;
                            this.merge_popout_gen = this.merge_popout_gen.wrapping_add(1);
                            this.hover_gen = this.hover_gen.wrapping_add(1);
                            this.hover_card_raw = None;
                            this.maybe_start_merge_popout_autoscroll(cx);
                        } else if p.scroll_keepalive
                            && p.contains_window_point(
                                this.last_window_mouse_x,
                                this.last_window_mouse_y,
                            )
                        {
                            // Ignore spurious hover-exit caused by gpui-pre overwriting
                            // window.mouse_position on ScrollEvent while pointer stays inside.
                            p.pointer_in_popout = true;
                        } else {
                            p.pointer_in_popout = false;
                            p.hovered_join = None;
                            p.autoscroll_active = false;
                            p.autoscroll_gen = p.autoscroll_gen.wrapping_add(1);
                            this.schedule_close_merge_popout(cx);
                        }
                    }
                },
                |this, jid, hovered, _w, cx| {
                    if hovered {
                        this.hover_gen = this.hover_gen.wrapping_add(1);
                        this.hover_card_raw = None;
                        if let Some(p) = &mut this.merge_popout {
                            p.hovered_join = Some(jid);
                        }
                        this.hover_target = Some(FocusTarget::Connector {
                            join_idxs: vec![jid],
                            is_horizontal: true,
                        });
                        this.maybe_start_merge_popout_autoscroll(cx);
                        cx.notify();
                    } else if let Some(p) = &mut this.merge_popout
                        && p.hovered_join == Some(jid)
                    {
                        let all_jids = p.join_idxs.clone();
                        p.hovered_join = None;
                        this.hover_target = Some(FocusTarget::Connector {
                            join_idxs: all_jids,
                            is_horizontal: true,
                        });
                        cx.notify();
                    }
                },
                |this, jid, _w, cx| {
                    this.reveal_join_endpoints(&[jid], cx);
                },
                |this, ev, _w, cx| {
                    this.scroll_merge_popout(ev, cx);
                },
            )
        } else {
            None
        };

        let sticky = self.render_sticky_chrome(vis, ox, oy, cx);
        let (stage_hud, header_popovers) = self.render_hud(cx);

        // Zero-reflow floating RMO history scrubber overlay
        let replay_overlay = self.active_replay.as_ref().and_then(|ar| {
            let fam = self.replay_index.get(ar.rmo_card_idx)?;
            let tape = self.layout.rmo_tapes.get(&ar.rmo_card_idx)?;
            let r_board = self.layout.card_rects[ar.rmo_card_idx];
            let r_screen = Rect {
                x: r_board.x - ox,
                y: r_board.y - oy,
                w: r_board.w,
                h: r_board.h,
            };
            Some(render_rmo_scrubber(
                ar,
                fam,
                tape,
                r_screen,
                self.viewport_w,
                self.viewport_h,
                self.config.scale,
                cx,
                |this, mouse_y, window, cx| {
                    this.focus_handle.focus(window, cx);
                    this.start_replay_drag(mouse_y, cx);
                },
                |this, step_idx, _w, cx| this.click_replay_step(step_idx, cx),
                |this, ev, _w, cx| this.handle_replay_scroll_event(ev, cx),
            ))
        });

        // Floating Source Picker Overlay (Event -> RMO / RMO|ERR -> SCR|PRO)
        let connect_overlay = self.connect_picker_card_id.as_ref().and_then(|target_id| {
            let target_idx = *self.state.card_by_id.get(target_id)?;
            let target_card = self.state.cards.get(target_idx)?;
            let r_board = self.layout.card_rects.get(target_idx)?;
            let r_x = r_board.x - ox;
            let r_y = r_board.y - oy;
            let pop_w = (self.viewport_w - 16.0).clamp(240.0, 290.0);
            let candidates = self.eligible_sources_for(target_id);
            let rows_h = (candidates.len().max(1) as f32 * 38.0).min(260.0);
            let pop_h = rows_h + 78.0;
            let right_x = r_x + r_board.w + 10.0;
            let pop_x = if right_x + pop_w <= self.viewport_w - 12.0 {
                right_x
            } else {
                (r_x - pop_w - 10.0).clamp(12.0, (self.viewport_w - pop_w - 12.0).max(12.0))
            };
            let pop_y = r_y.clamp(52.0, (self.viewport_h - pop_h - 56.0).max(52.0));
            let target_id_owned = target_id.clone();
            let title_text = if target_card.kind == "rmo" {
                format!("Connect Events → {}", target_card.title)
            } else {
                format!("Connect Sources → {}", target_card.title)
            };
            let empty_hint = if target_card.kind == "rmo" {
                "No earlier EVT cards to connect yet."
            } else {
                "No earlier RMO or ERR cards to connect yet."
            };

            let list_content: AnyElement = if candidates.is_empty() {
                div()
                    .p(px(8.0))
                    .rounded(px(5.0))
                    .bg(surface_elevated())
                    .text_size(px(11.5))
                    .text_color(text_muted())
                    .child(empty_hint)
                    .into_any_element()
            } else {
                let locked_svc = if target_card.kind == "rmo" {
                    self.state.rmo_locked_svc_lane(target_id)
                } else {
                    None
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .max_h(px(260.0))
                    .overflow_hidden()
                    .children(candidates.into_iter().enumerate().map(|(row_i, src_idx)| {
                        let src = &self.state.cards[src_idx];
                        let checked = self.is_joined(&src.id, &target_id_owned);
                        let from_id = src.id.clone();
                        let to_id = target_id_owned.clone();
                        let svc_label = if src.kind == "evt" && !src.lane.is_empty() {
                            Some(self.state.svc_name_for_lane(&src.lane))
                        } else {
                            None
                        };
                        let blocked = !checked
                            && src.kind == "evt"
                            && locked_svc
                                .as_ref()
                                .is_some_and(|l| !src.lane.is_empty() && &src.lane != l);
                        let preview = if blocked {
                            "Different SVC — use a PRO to cross services".to_string()
                        } else {
                            src.props
                                .first()
                                .map(|p| format!("{}: {}", p.name, p.value))
                                .unwrap_or_default()
                        };
                        div()
                            .id(("pick-join-src", row_i))
                            .px(px(7.0))
                            .py(px(5.0))
                            .rounded(px(5.0))
                            .border_1()
                            .border_color(if checked {
                                accent_border()
                            } else {
                                border_subtle()
                            })
                            .bg(if checked {
                                accent_bg_soft()
                            } else {
                                surface_elevated()
                            })
                            .when(blocked, |d| d.opacity(0.45))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .when(!blocked, |d| {
                                d.cursor_pointer().on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.focus_handle.focus(window, cx);
                                        this.toggle_join(from_id.clone(), to_id.clone(), cx);
                                    }),
                                )
                            })
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .text_color(if checked {
                                        accent_fg()
                                    } else {
                                        text_muted()
                                    })
                                    .child(if checked {
                                        "☑"
                                    } else if blocked {
                                        "⊘"
                                    } else {
                                        "☐"
                                    }),
                            )
                            .child(
                                div()
                                    .px(px(4.0))
                                    .py(px(1.0))
                                    .rounded(px(3.0))
                                    .bg(surface_muted())
                                    .text_size(px(10.0))
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .text_color(text_muted())
                                    .child(format!("SLC{}", self.state.slice_label(src.slc))),
                            )
                            .when_some(svc_label, |d, lbl| {
                                d.child(
                                    div()
                                        .px(px(4.0))
                                        .py(px(1.0))
                                        .rounded(px(3.0))
                                        .bg(surface_muted())
                                        .text_size(px(9.5))
                                        .text_color(text_muted())
                                        .child(lbl),
                                )
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .font_weight(gpui_kit::FontWeight::BOLD)
                                            .text_color(text_primary())
                                            .child(src.title.clone()),
                                    )
                                    .when(!preview.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .text_size(px(10.0))
                                                .text_color(text_muted())
                                                .child(preview),
                                        )
                                    }),
                            )
                    }))
                    .into_any_element()
            };

            Some(
                deferred(
                    div()
                        .absolute()
                        .left(px(pop_x))
                        .top(px(pop_y))
                        .w(px(pop_w))
                        .p(px(10.0))
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(popover_border())
                        .bg(surface_bg())
                        .text_color(text_primary())
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(gpui_kit::FontWeight::BOLD)
                                        .text_color(text_primary())
                                        .child(title_text),
                                )
                                .child(
                                    div()
                                        .id("connect-picker-done")
                                        .px(px(7.0))
                                        .py(px(2.0))
                                        .rounded(px(4.0))
                                        .bg(surface_muted())
                                        .text_size(px(11.0))
                                        .font_weight(gpui_kit::FontWeight::BOLD)
                                        .text_color(text_primary())
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.focus_handle.focus(window, cx);
                                                this.connect_picker_card_id = None;
                                                cx.notify();
                                            }),
                                        )
                                        .child("Done"),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(text_muted())
                                .child("Toggle below or click any highlighted card on board"),
                        )
                        .child(list_content),
                )
                .with_priority(18)
                .into_any_element(),
            )
        });

        div()
            .id("emd-root-viewport")
            .track_focus(&self.focus_handle)
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(board_bg())
            .text_color(text_primary())
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _window, cx| {
                let win_x = f32::from(ev.position.x);
                let win_y = f32::from(ev.position.y);
                this.last_window_mouse_x = win_x;
                this.last_window_mouse_y = win_y;
                this.hover_pointer = (win_x, win_y - this.header_offset_y());
                if let Some(p) = &mut this.merge_popout {
                    p.scroll_keepalive = false;
                    if p.pointer_in_popout && !p.contains_window_point(win_x, win_y) {
                        p.pointer_in_popout = false;
                        p.hovered_join = None;
                        p.autoscroll_active = false;
                        p.autoscroll_gen = p.autoscroll_gen.wrapping_add(1);
                        this.schedule_close_merge_popout(cx);
                    } else if p.pointer_in_popout {
                        this.maybe_start_merge_popout_autoscroll(cx);
                    }
                }
                if win_y > HEADER_BAR_H {
                    this.header_dismissed_top = false;
                }
                if !this.header_visible()
                    && !this.header_dismissed_top
                    && !this.panning
                    && this.active_replay.is_none()
                    && win_y <= 8.0
                {
                    this.header_open = true;
                    this.header_opened_by_hover = true;
                    cx.notify();
                } else if this.header_open
                    && !this.header_pinned
                    && this.header_opened_by_hover
                    && !this.has_header_popover_open()
                    && win_y > HEADER_BAR_H
                {
                    this.header_open = false;
                    this.header_opened_by_hover = false;
                    this.hud_tooltip = None;
                    cx.notify();
                }
                if this.ast_open && this.ast_state.selecting {
                    let md = state_to_emd_markdown(&this.state);
                    let (_, vy, _, vh) = this.ast_state.viewport_rect.get();
                    if win_y < vy + 8.0 {
                        this.ast_state.scroll_y -= 16.0;
                    } else if win_y > vy + vh - 8.0 {
                        this.ast_state.scroll_y += 16.0;
                    }
                    this.ast_state.clamp_scroll(md.split('\n').count());
                    let pos = this.ast_state.hit_test(win_x, win_y, &md);
                    this.ast_state.sel_head = Some(pos);
                    cx.notify();
                }
                if ev.pressed_button.is_none()
                    && (this.panning || this.pan_press.is_some() || this.scrollbar_drag.is_some())
                {
                    this.panning = false;
                    this.pan_press = None;
                    this.pan_moved = false;
                    this.pending_click = None;
                    this.scrollbar_drag = None;
                    cx.notify();
                }
                if let Some(sd) = this.scrollbar_drag {
                    let delta_px = match sd.axis {
                        ScrollbarAxis::Horizontal => win_x - sd.start_mouse,
                        ScrollbarAxis::Vertical => win_y - sd.start_mouse,
                    };
                    let next = sd.start_scroll + (delta_px / sd.usable.max(1.0)) * sd.max_scroll;
                    match sd.axis {
                        ScrollbarAxis::Horizontal => this.scroll_x = next,
                        ScrollbarAxis::Vertical => this.scroll_y = next,
                    }
                    this.clamp_scroll();
                    cx.notify();
                    return;
                }
                if !this.panning
                    && let Some((sx, sy)) = this.pan_press
                    && (win_x - sx).hypot(win_y - sy) > 4.0
                {
                    this.panning = true;
                    this.pan_moved = true;
                    this.pending_click = None;
                    this.pan_last = (sx, sy);
                }
                if this.panning {
                    let dx = this.pan_last.0 - win_x;
                    let dy = this.pan_last.1 - win_y;
                    this.pan_last = (win_x, win_y);
                    this.scroll_x += dx;
                    this.scroll_y += dy;
                    this.clamp_scroll();
                    cx.notify();
                }
                if this.history_dragging {
                    let bounds = this.pop_scrub_bounds.get();
                    this.scrub_from_mouse_x(win_x, bounds, cx);
                }
                if let Some(ar) = &mut this.active_replay
                    && ar.dragging
                {
                    let dy = ar.drag_last_y - win_y;
                    if dy.abs() > 2.0 {
                        ar.drag_moved = true;
                    }
                    ar.drag_last_y = win_y;
                    this.scroll_replay_tape(dy, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.focus_handle.focus(window, cx);
                    this.panning = true;
                    this.pan_press = None;
                    this.pan_moved = true;
                    this.pending_click = None;
                    this.pan_last = (f32::from(ev.position.x), f32::from(ev.position.y));
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.focus_handle.focus(window, cx);
                    this.panning = true;
                    this.pan_press = None;
                    this.pan_moved = true;
                    this.pending_click = None;
                    this.pan_last = (f32::from(ev.position.x), f32::from(ev.position.y));
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|this, _: &MouseUpEvent, _window, cx| {
                    this.panning = false;
                    this.pan_press = None;
                    this.pan_moved = false;
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Right,
                cx.listener(|this, _: &MouseUpEvent, _window, cx| {
                    this.panning = false;
                    this.pan_press = None;
                    this.pan_moved = false;
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _window, cx| {
                    this.history_dragging = false;
                    this.scrollbar_drag = None;
                    this.ast_state.selecting = false;
                    if let Some(ar) = &mut this.active_replay {
                        ar.dragging = false;
                    }
                    let pending = this.pending_click.take();
                    let was_drag = this.pan_moved || this.panning;
                    this.panning = false;
                    this.pan_press = None;
                    this.pan_moved = false;
                    if !was_drag
                        && let Some(action) = pending
                    {
                        this.execute_pending_click(action, cx);
                    } else if was_drag {
                        cx.notify();
                    }
                }),
            )
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _window, cx| {
                if !ev.modifiers.control {
                    if this.merge_popout.as_ref().is_some_and(|p| {
                        p.pointer_in_popout
                            || p.contains_window_point(
                                this.last_window_mouse_x,
                                this.last_window_mouse_y,
                            )
                    }) {
                        this.scroll_merge_popout(ev, cx);
                        return;
                    }
                    if this.active_replay.is_some() {
                        this.handle_replay_scroll_event(ev, cx);
                        return;
                    }
                    if this.replay_scroll_latch {
                        let next_latch = update_replay_scroll_latch(
                            this.replay_scroll_latch,
                            ev.touch_phase,
                            false,
                        );
                        this.replay_scroll_latch = next_latch;
                        if ev.touch_phase != TouchPhase::Started {
                            return;
                        }
                    }
                }
                let (dx, dy) = match ev.delta {
                    ScrollDelta::Pixels(p) => (-f32::from(p.x), -f32::from(p.y)),
                    ScrollDelta::Lines(l) => (-l.x * 48.0, -l.y * 48.0),
                };
                if ev.modifiers.control {
                    let factor = if dy < 0.0 { 1.08 } else { 1.0 / 1.08 };
                    let next = (this.config.scale * factor).clamp(0.2, 3.0);
                    this.zoom_at_point(
                        next,
                        f32::from(ev.position.x),
                        f32::from(ev.position.y),
                        0.0,
                        0.0,
                    );
                } else if ev.modifiers.shift {
                    let horiz = if dy.abs() > 0.01 { dy } else { dx };
                    this.scroll_x += horiz;
                    this.clamp_scroll();
                } else {
                    let (max_x, max_y) = this.max_scroll();
                    if max_y <= 0.5 && max_x > 0.5 && dx.abs() < 0.01 && dy.abs() > 0.01 {
                        this.scroll_x += dy;
                    } else {
                        this.scroll_x += dx;
                        this.scroll_y += dy;
                    }
                    this.clamp_scroll();
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    let win_x = f32::from(ev.position.x);
                    let win_y = f32::from(ev.position.y);
                    this.last_window_mouse_x = win_x;
                    this.last_window_mouse_y = win_y;
                    this.focus_handle.focus(window, cx);
                    if this.inline_edit.is_some() {
                        this.commit_inline_edit(cx);
                        window.dismiss_virtual_keyboard();
                    }
                    this.connect_picker_card_id = None;
                    this.history_dragging = false;
                    this.active_replay = None;
                    this.history_open = false;
                    this.history_list_open = false;
                    this.history_heads_open = false;
                    this.settings_open = false;
                    this.help_open = false;
                    this.ast_open = false;
                    this.export_open = false;
                    this.analyzer_open = false;
                    this.module_help_open = None;
                    this.search_focused = false;
                    this.search_rename_focused = false;
                    this.ast_state.selecting = false;
                    if !this.header_pinned && win_y > HEADER_BAR_H {
                        this.header_open = false;
                        this.header_opened_by_hover = false;
                    } else {
                        this.maybe_collapse_header();
                    }
                    this.arm_pan_or_click(
                        (win_x, win_y),
                        Some(PendingClickAction::ClearBoardFocus),
                        window,
                        cx,
                    );
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                let key = ev.keystroke.key.as_str();
                if this.inline_edit.is_some() {
                    match key {
                        "enter" => {
                            this.commit_inline_edit(cx);
                            window.dismiss_virtual_keyboard();
                        }
                        "tab" => {
                            let cur_target = this.inline_edit.as_ref().map(|e| e.target.clone());
                            this.commit_inline_edit(cx);
                            match cur_target {
                                Some(EditTarget::CardPropName { card_id, prop_idx }) => {
                                    if let Some(val) = this
                                        .state
                                        .card(&card_id)
                                        .and_then(|c| c.props.get(prop_idx))
                                        .map(|p| p.value.clone())
                                    {
                                        this.start_inline_edit_with_ime(
                                            EditTarget::CardPropVal { card_id, prop_idx },
                                            val,
                                            window,
                                            cx,
                                        );
                                    } else {
                                        window.dismiss_virtual_keyboard();
                                    }
                                }
                                Some(EditTarget::CardPropVal { card_id, prop_idx }) => {
                                    if let Some(next_name) = this
                                        .state
                                        .card(&card_id)
                                        .and_then(|c| c.props.get(prop_idx + 1))
                                        .map(|p| p.name.clone())
                                    {
                                        this.start_inline_edit_with_ime(
                                            EditTarget::CardPropName {
                                                card_id,
                                                prop_idx: prop_idx + 1,
                                            },
                                            next_name,
                                            window,
                                            cx,
                                        );
                                    } else {
                                        window.dismiss_virtual_keyboard();
                                    }
                                }
                                _ => window.dismiss_virtual_keyboard(),
                            }
                        }
                        "escape" => {
                            this.cancel_inline_edit(cx);
                            window.dismiss_virtual_keyboard();
                        }
                        _ => {
                            if let Some(edit) = &mut this.inline_edit
                                && edit.buf.handle_key_event(
                                    ev,
                                    || cx.read_from_clipboard().and_then(|c| c.text()),
                                    |s| cx.write_to_clipboard(ClipboardItem::new_string(s)),
                                    false,
                                )
                            {
                                cx.notify();
                            }
                        }
                    }
                    cx.stop_propagation();
                    return;
                }
                if this.search_open && this.search_rename_focused {
                    match key {
                        "enter" => {
                            this.apply_search_rename(cx);
                        }
                        "escape" => {
                            this.search_rename_open = false;
                            this.search_rename_focused = false;
                            this.search_focused = true;
                            cx.notify();
                        }
                        _ => {
                            if this.search_rename_buf.handle_key_event(
                                ev,
                                || cx.read_from_clipboard().and_then(|c| c.text()),
                                |s| cx.write_to_clipboard(ClipboardItem::new_string(s)),
                                false,
                            ) {
                                cx.notify();
                            }
                        }
                    }
                    cx.stop_propagation();
                    return;
                }
                if this.search_open && this.search_focused {
                    let cmd = ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform;
                    match key {
                        "escape" => {
                            this.close_search_bar(window, cx);
                        }
                        "enter" => {
                            let delta = if ev.keystroke.modifiers.shift { -1 } else { 1 };
                            this.step_search_match(delta, cx);
                        }
                        "f" if cmd => {
                            this.search_buf.cursor = this.search_buf.text.len();
                            this.search_buf.anchor = Some(0);
                            cx.notify();
                        }
                        _ => {
                            if this.search_buf.handle_key_event(
                                ev,
                                || cx.read_from_clipboard().and_then(|c| c.text()),
                                |s| cx.write_to_clipboard(ClipboardItem::new_string(s)),
                                false,
                            ) {
                                this.update_search_query(cx);
                            }
                        }
                    }
                    cx.stop_propagation();
                    return;
                }
                if this.ai_chat.is_text_focused() {
                    let focused = this.ai_chat.focus_field;
                    match key {
                        "escape" => {
                            this.ai_chat.focus_field = None;
                            window.dismiss_virtual_keyboard();
                            cx.notify();
                        }
                        "enter" if !ev.keystroke.modifiers.shift => {
                            if focused == Some(AiFocusField::Composer) {
                                let text = this.ai_chat.draft.trim().to_string();
                                if !text.is_empty() && !this.ai_chat.busy {
                                    this.ai_chat.draft.clear();
                                    this.ai_chat.edit_buf.set_text(String::new());
                                    this.ai_start_prompt(text, cx);
                                }
                            } else {
                                this.ai_chat.focus_field = None;
                                window.dismiss_virtual_keyboard();
                                cx.notify();
                            }
                        }
                        _ => {
                            if this.ai_chat.handle_focused_key(
                                ev,
                                || cx.read_from_clipboard().and_then(|c| c.text()),
                                |s| cx.write_to_clipboard(ClipboardItem::new_string(s)),
                            ) {
                                cx.notify();
                            }
                        }
                    }
                    cx.stop_propagation();
                    return;
                }
                if this.ast_open && this.inline_edit.is_none() {
                    let cmd = ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform;
                    match key {
                        "c" if cmd => {
                            let md = state_to_emd_markdown(&this.state);
                            if let Some(sel) = this.ast_state.extract_selected_text(&md) {
                                cx.write_to_clipboard(ClipboardItem::new_string(sel));
                                this.export_toast = Some("Copied selection to clipboard".to_string());
                            } else {
                                cx.write_to_clipboard(ClipboardItem::new_string(md));
                                this.export_toast = Some("Copied EMD.md to clipboard".to_string());
                            }
                            cx.notify();
                            return;
                        }
                        "a" if cmd => {
                            let md = state_to_emd_markdown(&this.state);
                            this.ast_state.select_all(&md);
                            cx.notify();
                            return;
                        }
                        "up" | "down" | "pageup" | "pagedown" => {
                            let md = state_to_emd_markdown(&this.state);
                            let line_count = md.split('\n').count();
                            let (_, _, _, vh) = this.ast_state.viewport_rect.get();
                            let step = match key {
                                "up" => -36.0,
                                "down" => 36.0,
                                "pageup" => -(vh * 0.8).max(90.0),
                                _ => (vh * 0.8).max(90.0),
                            };
                            this.ast_state.scroll_y += step;
                            this.ast_state.clamp_scroll(line_count);
                            cx.notify();
                            return;
                        }
                        _ => {}
                    }
                }
                match key {
                    "f" if ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform => {
                        this.open_search_bar(window, cx);
                        cx.stop_propagation();
                        return;
                    }
                    "/" if !ev.keystroke.modifiers.control && !ev.keystroke.modifiers.platform => {
                        this.open_search_bar(window, cx);
                        cx.stop_propagation();
                        return;
                    }
                    "escape" => {
                        if this.search_open {
                            this.close_search_bar(window, cx);
                            return;
                        }
                        this.connect_picker_card_id = None;
                        this.history_dragging = false;
                        this.active_replay = None;
                        this.lock_target = None;
                        this.lock_instances.clear();
                        this.clear_hover_state();
                        this.hud_tooltip = None;
                        this.history_open = false;
                        this.history_list_open = false;
                        this.history_heads_open = false;
                        this.settings_open = false;
                        this.help_open = false;
                        this.ast_open = false;
                        this.export_open = false;
                        this.analyzer_open = false;
                        this.module_help_open = None;
                        this.ast_state.selecting = false;
                        this.maybe_collapse_header();
                        cx.notify();
                    }
                    "left" if this.modules.is_enabled("edit") && (this.history_open || ev.keystroke.modifiers.alt) => {
                        this.scrub_to(this.cursor.saturating_sub(1), cx);
                    }
                    "right" if this.modules.is_enabled("edit") && (this.history_open || ev.keystroke.modifiers.alt) => {
                        this.scrub_to(this.cursor + 1, cx);
                    }
                    "home" if this.modules.is_enabled("edit") && this.history_open => {
                        this.scrub_to(0, cx);
                    }
                    "end" if this.modules.is_enabled("edit") && this.history_open => {
                        this.scrub_to(this.active_log().len(), cx);
                    }
                    "left" => {
                        let step = if ev.keystroke.modifiers.shift { 360.0 } else { 120.0 };
                        this.scroll_x -= step;
                        this.clamp_scroll();
                        cx.notify();
                    }
                    "right" => {
                        let step = if ev.keystroke.modifiers.shift { 360.0 } else { 120.0 };
                        this.scroll_x += step;
                        this.clamp_scroll();
                        cx.notify();
                    }
                    "up" => {
                        if let Some(ar) = &this.active_replay {
                            let next = ar.step_idx.saturating_sub(1);
                            this.seek_replay_step(next, cx);
                        } else {
                            let step = if ev.keystroke.modifiers.shift { 360.0 } else { 120.0 };
                            this.scroll_y -= step;
                            this.clamp_scroll();
                            cx.notify();
                        }
                    }
                    "down" => {
                        if let Some(ar) = &this.active_replay {
                            let next = ar.step_idx + 1;
                            this.seek_replay_step(next, cx);
                        } else {
                            let step = if ev.keystroke.modifiers.shift { 360.0 } else { 120.0 };
                            this.scroll_y += step;
                            this.clamp_scroll();
                            cx.notify();
                        }
                    }
                    "pageup" => {
                        let max_y = this.max_scroll().1;
                        if ev.keystroke.modifiers.shift || max_y <= 0.5 {
                            this.scroll_x -= (this.stage_viewport_w() * 0.8).max(160.0);
                        } else {
                            this.scroll_y -= (this.viewport_h * 0.8).max(160.0);
                        }
                        this.clamp_scroll();
                        cx.notify();
                    }
                    "pagedown" => {
                        let max_y = this.max_scroll().1;
                        if ev.keystroke.modifiers.shift || max_y <= 0.5 {
                            this.scroll_x += (this.stage_viewport_w() * 0.8).max(160.0);
                        } else {
                            this.scroll_y += (this.viewport_h * 0.8).max(160.0);
                        }
                        this.clamp_scroll();
                        cx.notify();
                    }
                    "home" => {
                        this.scroll_x = 0.0;
                        this.clamp_scroll();
                        cx.notify();
                    }
                    "end" => {
                        this.scroll_x = this.max_scroll().0;
                        this.clamp_scroll();
                        cx.notify();
                    }
                    "space" => {
                        this.space_held = true;
                        cx.notify();
                    }
                    "z" if this.modules.is_enabled("edit") && ev.keystroke.modifiers.control && !ev.keystroke.modifiers.shift => {
                        this.scrub_to(this.cursor.saturating_sub(1), cx);
                    }
                    "z" if this.modules.is_enabled("edit") && ev.keystroke.modifiers.control && ev.keystroke.modifiers.shift => {
                        this.scrub_to(this.cursor + 1, cx);
                    }
                    "y" if this.modules.is_enabled("edit") && ev.keystroke.modifiers.control => {
                        this.scrub_to(this.cursor + 1, cx);
                    }
                    "e" if this.modules.is_enabled("edit") && !ev.keystroke.modifiers.control => {
                        this.editing = !this.editing;
                        #[cfg(target_arch = "wasm32")]
                        this.notify_web_state();
                        cx.notify();
                    }
                    _ => {}
                }
            }))
            .on_key_up(cx.listener(|this, ev: &KeyUpEvent, _window, cx| {
                if ev.keystroke.key.as_str() == "space" {
                    this.space_held = false;
                    cx.notify();
                }
            }))
            .when(self.header_visible(), |d| d.child(self.render_header_bar(cx)))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .flex()
                    .flex_row()
                    .child(
                        div()
                            .id("emd-board-stage")
                            .flex_1()
                            .min_h(px(0.0))
                            .min_w(px(0.0))
                            .h_full()
                            .relative()
                            .overflow_hidden()
                            .cursor(if self.panning {
                                CursorStyle::ClosedHand
                            } else {
                                CursorStyle::OpenHand
                            })
                            .children(slice_elements)
                            .children(sticky)
                            .children(stage_hud)
                            .when_some(connect_overlay, |d, el| d.child(el))
                            .when_some(replay_overlay, |d, el| d.child(el))
                            .when_some(merge_popout_overlay, |d, el| d.child(el))
                            .when_some(clipped_cues_overlay, |d, el| d.child(el)),
                    )
                    .when(self.modules.is_enabled("ai") && self.ai_chat.open, |row| {
                        let caps = self.ai_capabilities();
                        row.child(render_ai_drawer(
                            &self.ai_chat,
                            caps,
                            self.viewport_w,
                            cx,
                            |this, action, window, cx| {
                                this.handle_ai_action(action, window, cx);
                            },
                        ))
                    }),
            )
            .when(wants_ime, |d| {
                let ime_focus = self.focus_handle.clone();
                let ime_entity = cx.entity();
                d.child(
                    canvas(
                        |_bounds: Bounds<Pixels>, _window, _cx| {},
                        move |bounds, _, window, cx| {
                            window.handle_input(
                                &ime_focus,
                                ElementInputHandler::new(bounds, ime_entity.clone()),
                                cx,
                            );
                        },
                    )
                    .absolute()
                    .w(px(1.0))
                    .h(px(1.0)),
                )
            })
            .children(header_popovers)
    }
}

impl EmdBoardView {
    fn poll_mcp_bridge(&mut self, cx: &mut Context<Self>) {
        if !self.modules.is_enabled("mcp") {
            return;
        }
        let mut pending = Vec::new();
        let connected_now = if let Some(b) = &self.mcp_bridge {
            while let Some(call) = b.try_recv() {
                pending.push(call);
            }
            b.is_connected()
        } else {
            false
        };
        let was_connected = self.mcp_connected_last;
        let mut changed = connected_now != self.mcp_connected_last;
        self.mcp_connected_last = connected_now;
        if !was_connected && connected_now && self.state.slices == 0 && self.editing {
            self.editing = false;
            #[cfg(target_arch = "wasm32")]
            self.notify_web_state();
            changed = true;
        }

        for call in pending {
            let res = self.handle_mcp_call(&call.method, &call.params, cx);
            call.reply(res);
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    fn view_prefs_json(&self) -> serde_json::Value {
        serde_json::json!({
            "theme": match self.theme_mode {
                ThemeMode::System => "system",
                ThemeMode::Light => "light",
                ThemeMode::Dark => "dark",
            },
            "scale": self.config.scale,
            "fade": self.focus_fade,
            "tile": self.config.tile,
            "usrSpace": self.config.uba_row_h,
            "mergedConnectors": self.config.merged_connectors,
            "hoverConnectors": self.hover_connectors,
            "hoverValues": self.hover_values,
            "hoverCards": self.hover_cards,
            "hoverClippedEnds": self.clipped_ends_cue,
            "hoverDelay": (self.hover_delay_ms as f64) / 1000.0,
        })
    }

    fn hover_lock_json(&self) -> serde_json::Value {
        match &self.lock_target {
            None => serde_json::Value::Null,
            Some(target) => {
                let mut obj = serde_json::json!({
                    "locked": true,
                    "label": self.lock_label(),
                    "index": self.lock_instance_idx,
                    "count": self.lock_instances.len(),
                });
                match target {
                    FocusTarget::Card { card_idx } => {
                        if let Some(c) = self.state.cards.get(*card_idx) {
                            obj["cardId"] = serde_json::json!(c.id);
                        }
                    }
                    FocusTarget::Prop {
                        card_idx,
                        prop,
                        value,
                    } => {
                        if let Some(c) = self.state.cards.get(*card_idx) {
                            obj["cardId"] = serde_json::json!(c.id);
                        }
                        obj["prop"] = serde_json::json!(prop);
                        obj["value"] = serde_json::json!(value);
                    }
                    FocusTarget::Map { slc } => {
                        obj["slc"] = serde_json::json!(slc);
                    }
                    FocusTarget::Connector { .. } => {}
                }
                obj
            }
        }
    }

    fn mcp_parse_props(val: &serde_json::Value) -> Result<Vec<Prop>, String> {
        serde_json::from_value::<Vec<Prop>>(val.clone())
            .map_err(|e| format!("Invalid props array: {e}"))
    }

    fn mcp_parse_collections(val: &serde_json::Value) -> Result<Vec<Collection>, String> {
        serde_json::from_value::<Vec<Collection>>(val.clone())
            .map_err(|e| format!("Invalid collections array: {e}"))
    }

    fn mcp_parse_wire(val: &serde_json::Value) -> Result<Option<WireNode>, String> {
        if val.is_null() {
            return Ok(None);
        }
        serde_json::from_value::<WireNode>(val.clone())
            .map(Some)
            .map_err(|e| format!("Invalid wire object: {e}"))
    }

    fn mcp_wire_from_params(
        o: Option<&serde_json::Map<String, serde_json::Value>>,
        default_dc: &str,
        submit_lbl: Option<&str>,
    ) -> Result<Option<WireNode>, String> {
        let Some(map) = o else {
            return Ok(None);
        };
        if let Some(w) = map.get("wire")
            && !w.is_null()
        {
            return Self::mcp_parse_wire(w);
        }
        let fields = map.get("screenFields").and_then(|v| v.as_array());
        let areas = map.get("screenAreas").and_then(|v| v.as_array());
        if fields.is_none_or(|a| a.is_empty()) && areas.is_none_or(|a| a.is_empty()) {
            return Ok(None);
        }
        let node_for = |f: &serde_json::Value| -> Option<WireNode> {
            let obj = f.as_object()?;
            let name = obj.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let caption = obj
                .get("caption")
                .and_then(|v| v.as_str())
                .map(String::from)
                .unwrap_or_else(|| name.clone());
            let val = match obj.get("value") {
                Some(serde_json::Value::String(s)) => s.clone(),
                Some(serde_json::Value::Null) | None => String::new(),
                Some(other) => other.to_string(),
            };
            let kind = obj
                .get("kind")
                .and_then(|v| v.as_str())
                .unwrap_or(if default_dc == "com-data" { "text" } else { "label" })
                .to_ascii_lowercase();
            let dc = obj
                .get("dataClass")
                .and_then(|v| v.as_str())
                .unwrap_or(default_dc)
                .to_string();
            match kind.as_str() {
                "label" | "display" => Some(WireNode::Label {
                    caption: if caption.is_empty() { String::new() } else { format!("{caption}:") },
                    text: val,
                    data_prop: name,
                    data_class: dc,
                }),
                "button" => Some(WireNode::Button {
                    text: if !caption.is_empty() { caption } else if !val.is_empty() { val } else { "Action".to_string() },
                    data_prop: name,
                    data_class: dc,
                }),
                "date" => Some(WireNode::Date {
                    caption,
                    value: val,
                    data_prop: name,
                    data_class: dc,
                    readonly: Some(false),
                }),
                _ => Some(WireNode::Text {
                    caption,
                    value: val,
                    data_prop: name,
                    data_class: dc,
                    readonly: Some(false),
                }),
            }
        };
        let mut children = Vec::new();
        if let Some(arr) = areas {
            for a in arr {
                let Some(ao) = a.as_object() else { continue };
                let legend = ao
                    .get("legend")
                    .or_else(|| ao.get("title"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let sub = ao
                    .get("items")
                    .or_else(|| ao.get("fields"))
                    .and_then(|v| v.as_array())
                    .map(|items| items.iter().filter_map(node_for).collect())
                    .unwrap_or_default();
                children.push(WireNode::Area { legend, children: sub });
            }
        }
        let mut field_count = 0usize;
        if let Some(arr) = fields {
            for f in arr {
                if let Some(n) = node_for(f) {
                    children.push(n);
                    field_count += 1;
                }
            }
        }
        if let Some(btn) = submit_lbl
            && !btn.is_empty()
            && field_count > 0
        {
            children.push(WireNode::Row {
                align: "end".to_string(),
                children: vec![WireNode::Button {
                    text: btn.to_string(),
                    data_prop: String::new(),
                    data_class: String::new(),
                }],
            });
        }
        Ok(Some(WireNode::Col { children }))
    }

    fn mcp_append_annotations(
        evs: &mut Vec<BoardEvent>,
        slc: usize,
        is_emd: bool,
        rmo_id: Option<&str>,
        o: Option<&serde_json::Map<String, serde_json::Value>>,
    ) -> Result<(), String> {
        let Some(map) = o else {
            return Ok(());
        };
        if let Some(maps) = map.get("maps").and_then(|v| v.as_array()) {
            for m in maps {
                let text = match m {
                    serde_json::Value::String(s) => s.trim().to_string(),
                    serde_json::Value::Object(mo) => mo
                        .get("text")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string(),
                    _ => String::new(),
                };
                if !text.is_empty() {
                    evs.push(BoardEvent::MapAdded { slc, text });
                }
            }
        }
        let gwt_items: Vec<serde_json::Value> =
            if let Some(gwts) = map.get("gwt").and_then(|v| v.as_array()) {
                gwts.clone()
            } else if map.contains_key("given") || map.contains_key("when") || map.contains_key("then") {
                vec![serde_json::Value::Object(map.clone())]
            } else {
                Vec::new()
            };
        if !gwt_items.is_empty() {
            let push_entry = |entry: &serde_json::Value, fallback: &str, out: &mut Vec<GwtCard>| {
                match entry {
                    serde_json::Value::String(s) if !s.trim().is_empty() => out.push(GwtCard {
                        kind: fallback.to_string(),
                        title: s.trim().to_string(),
                        props: Vec::new(),
                        collections: Vec::new(),
                    }),
                    serde_json::Value::Object(obj) => {
                        let title = obj
                            .get("title")
                            .or_else(|| obj.get("text"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        let props = obj
                            .get("props")
                            .and_then(|v| Self::mcp_parse_props(v).ok())
                            .unwrap_or_default();
                        let collections = obj
                            .get("collections")
                            .and_then(|v| Self::mcp_parse_collections(v).ok())
                            .unwrap_or_default();
                        if !title.is_empty() || !props.is_empty() || !collections.is_empty() {
                            out.push(GwtCard {
                                kind: obj
                                    .get("kind")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or(fallback)
                                    .to_ascii_lowercase(),
                                title: if title.is_empty() {
                                    fallback.to_ascii_uppercase()
                                } else {
                                    title
                                },
                                props,
                                collections,
                            });
                        }
                    }
                    _ => {}
                }
            };
            let mut explicit_cards = Vec::new();
            let flush_explicit = |buf: &mut Vec<GwtCard>, evs: &mut Vec<BoardEvent>| {
                if !buf.is_empty() {
                    evs.push(BoardEvent::GwtTimelineAdded {
                        slc: Some(slc),
                        id: None,
                        is_emd,
                        rmo_id: rmo_id.map(String::from),
                        cards: std::mem::take(buf),
                    });
                }
            };
            for item in &gwt_items {
                let Some(obj) = item.as_object() else { continue };
                if obj.get("kind").is_some() && obj.get("title").is_some() {
                    push_entry(item, "evt", &mut explicit_cards);
                    continue;
                }
                flush_explicit(&mut explicit_cards, evs);
                let mut scenario_cards = Vec::new();
                for (key, fk) in [("given", "evt"), ("when", "com"), ("then", "evt")] {
                    if let Some(v) = obj.get(key) {
                        if let Some(arr) = v.as_array() {
                            for el in arr {
                                push_entry(el, fk, &mut scenario_cards);
                            }
                        } else {
                            push_entry(v, fk, &mut scenario_cards);
                        }
                    }
                }
                if !scenario_cards.is_empty() {
                    evs.push(BoardEvent::GwtTimelineAdded {
                        slc: Some(slc),
                        id: None,
                        is_emd,
                        rmo_id: rmo_id.map(String::from),
                        cards: scenario_cards,
                    });
                }
            }
            flush_explicit(&mut explicit_cards, evs);
        }
        Ok(())
    }

    fn mcp_resolve_macro_target(
        &self,
        o: Option<&serde_json::Map<String, serde_json::Value>>,
    ) -> Result<(bool, usize, usize), String> {
        let wfl_count = self.state.wfls.len();
        let req_wfl = o.and_then(|m| m.get("wflIndex")).filter(|v| !v.is_null());
        let (need_new_wfl, target_wfl) = if let Some(val) = req_wfl {
            let idx = val
                .as_u64()
                .ok_or_else(|| format!("wflIndex {val} out of range (valid: 0..{}).", wfl_count.saturating_sub(1)))?
                as usize;
            if idx >= wfl_count {
                return Err(format!(
                    "wflIndex {idx} is out of range (valid: {}). Call edit_add_workflow first.",
                    if wfl_count == 0 {
                        "none yet".to_string()
                    } else {
                        format!("0..{}", wfl_count - 1)
                    }
                ));
            }
            (false, idx)
        } else if wfl_count > 0 {
            (false, wfl_count - 1)
        } else {
            (true, 0)
        };

        let insert_at = if let Some(at_val) = o.and_then(|m| m.get("at")).filter(|v| !v.is_null()) {
            let req = at_val
                .as_u64()
                .ok_or_else(|| format!("Invalid 'at' position; valid range is 1..={}.", self.state.slices + 1))?
                as usize;
            if req < 1 || req > self.state.slices + 1 {
                return Err(format!(
                    "Invalid 'at' position {req}; valid range is 1..={}.",
                    self.state.slices + 1
                ));
            }
            if self.state.is_pro_seam(req) {
                return Err(format!(
                    "Cannot insert inside a locked PRO unit between SLC{} and SLC{}.",
                    self.state.slice_label(req - 1),
                    self.state.slice_label(req)
                ));
            }
            let strict = o.and_then(|m| m.get("strict")).and_then(|v| v.as_bool()) == Some(true);
            let allow_insert = o.and_then(|m| m.get("insert")).and_then(|v| v.as_bool()) == Some(true);
            if strict && req <= self.state.slices && !allow_insert {
                return Err(format!(
                    "Slice {req} (SLC{}) is already occupied (strict mode). Omit 'at' to append, or pass insert: true.",
                    self.state.slice_label(req)
                ));
            }
            req
        } else if need_new_wfl {
            self.state.slices + 1
        } else {
            let owner = &self.state.wfls[target_wfl];
            if owner.end >= owner.start {
                owner.end + 1
            } else {
                let prev_end = self.state.wfls[..target_wfl]
                    .iter()
                    .rev()
                    .find(|w| w.end >= w.start)
                    .map(|w| w.end)
                    .unwrap_or(0);
                prev_end + 1
            }
        };

        Ok((need_new_wfl, target_wfl, insert_at))
    }

    fn mcp_validate_canonical_join(
        &self,
        from_id: &str,
        to_id: &str,
        virtual_to: Option<(&str, usize, &str)>,
        incoming_override: Option<&[String]>,
    ) -> Result<(), String> {
        let from_card = self
            .state
            .card(from_id)
            .ok_or_else(|| format!("Source card not found: {from_id}"))?;
        let (to_kind, to_slc, to_title) = if let Some((k, s, t)) = virtual_to {
            (k.to_ascii_lowercase(), s, t.to_string())
        } else {
            let tc = self
                .state
                .card(to_id)
                .ok_or_else(|| format!("Target card not found: {to_id}"))?;
            (tc.kind.to_ascii_lowercase(), tc.slc, tc.title.clone())
        };
        let from_kind = from_card.kind.to_ascii_lowercase();
        let allowed = matches!(
            (from_kind.as_str(), to_kind.as_str()),
            ("evt", "rmo") | ("rmo", "scr") | ("err", "scr")
        );
        if !allowed {
            return Err(format!(
                "Invalid join {} '{}' -> {} '{}'. Only cross-slice EVT->RMO, RMO->SCR, and ERR->SCR connectors are stored.",
                from_kind.to_ascii_uppercase(),
                from_card.title,
                to_kind.to_ascii_uppercase(),
                to_title
            ));
        }
        if !(from_card.slc < to_slc) {
            return Err(format!(
                "Connector from '{}' (SLC{}) to '{}' (SLC{}) must flow strictly left -> right (from.slc < to.slc).",
                from_card.title,
                self.state.slice_label(from_card.slc),
                to_title,
                to_slc
            ));
        }
        if from_kind == "evt" && to_kind == "rmo" {
            if let Some(src_ids) = incoming_override {
                let mut lanes = HashSet::new();
                for sid in src_ids {
                    if let Some(sc) = self.state.card(sid)
                        && sc.kind == "evt"
                        && !sc.lane.is_empty()
                    {
                        lanes.insert(sc.lane.clone());
                    }
                }
                if !from_card.lane.is_empty() {
                    lanes.insert(from_card.lane.clone());
                }
                if lanes.len() > 1 {
                    return Err(format!(
                        "RMO '{to_title}' may only project EVTs from one SVC lane; use add_processor_unit to cross services."
                    ));
                }
            } else {
                self.state.can_join_evt_to_rmo(from_id, to_id)?;
            }
        }
        Ok(())
    }

    fn handle_mcp_call(
        &mut self,
        method: &str,
        params: &serde_json::Value,
        cx: &mut Context<Self>,
    ) -> Result<serde_json::Value, String> {
        let p = params.as_object();
        let require_edit = |this: &Self| -> Result<(), String> {
            if let Some(exp) = p.and_then(|o| o.get("expectedCursor")).and_then(|v| v.as_u64())
                && this.cursor != exp as usize
            {
                return Err(format!(
                    "Cursor conflict: expectedCursor={exp}, actual={}.",
                    this.cursor
                ));
            }
            Ok(())
        };

        match method {
            "get_ast" | "export_ast" => Ok(serde_json::json!(state_to_emd_markdown(&self.state))),
            "get_board_html" => Ok(serde_json::json!(render_state_to_board_html(&self.state))),
            "list_workflows" => {
                let list: Vec<_> = self
                    .state
                    .wfls
                    .iter()
                    .enumerate()
                    .map(|(i, w)| {
                        serde_json::json!({
                            "wfl": i + 1,
                            "goal": w.goal,
                            "start": w.start,
                            "end": w.end,
                            "startLabel": if w.end >= w.start { self.state.slice_label(w.start) } else { String::new() },
                            "endLabel": if w.end >= w.start { self.state.slice_label(w.end) } else { String::new() },
                        })
                    })
                    .collect();
                Ok(serde_json::json!(list))
            }
            "list_slices" => {
                let list: Vec<_> = (1..=self.state.slices)
                    .map(|slc| {
                        let st = self
                            .state
                            .slice_types
                            .get(&slc)
                            .map(|s| s.to_uppercase())
                            .unwrap_or_else(|| {
                                if self
                                    .state
                                    .cards
                                    .iter()
                                    .any(|c| c.slc == slc && c.kind == "com")
                                {
                                    "COM".to_string()
                                } else if self
                                    .state
                                    .cards
                                    .iter()
                                    .any(|c| c.slc == slc && c.kind == "rmo")
                                {
                                    "RMO".to_string()
                                } else {
                                    "NAV".to_string()
                                }
                            });
                        let has_err = self
                            .state
                            .cards
                            .iter()
                            .any(|c| c.slc == slc && c.kind == "err");
                        let wfl = self
                            .state
                            .wfls
                            .iter()
                            .position(|w| w.end >= w.start && slc >= w.start && slc <= w.end)
                            .map(|i| i + 1);
                        serde_json::json!({
                            "slc": slc,
                            "slcLabel": self.state.slice_label(slc),
                            "type": st,
                            "hasErr": has_err,
                            "wfl": wfl,
                        })
                    })
                    .collect();
                Ok(serde_json::json!(list))
            }
            "list_users" => {
                let list: Vec<_> = self
                    .state
                    .usrs
                    .iter()
                    .map(|u| serde_json::json!({ "name": u.name, "lane": u.lane }))
                    .collect();
                Ok(serde_json::json!(list))
            }
            "list_services" => {
                let list: Vec<_> = self
                    .state
                    .svcs
                    .iter()
                    .map(|s| serde_json::json!({ "name": s.name, "lane": s.lane }))
                    .collect();
                Ok(serde_json::json!(list))
            }
            "list_cards" => {
                let kind_f = p.and_then(|o| o.get("kind")).and_then(|v| v.as_str()).map(|s| s.to_lowercase());
                let slc_f = p.and_then(|o| o.get("slc")).and_then(|v| v.as_u64()).map(|n| n as usize);
                let lane_f = p.and_then(|o| o.get("lane")).and_then(|v| v.as_str()).map(|s| s.to_string());
                let title_f = p.and_then(|o| o.get("title")).and_then(|v| v.as_str()).map(|s| s.to_lowercase());
                let list: Vec<_> = self
                    .state
                    .cards
                    .iter()
                    .filter(|c| {
                        kind_f.as_ref().is_none_or(|k| &c.kind == k)
                            && slc_f.is_none_or(|s| c.slc == s)
                            && lane_f.as_ref().is_none_or(|l| &c.lane == l)
                            && title_f.as_ref().is_none_or(|t| c.title.to_lowercase().contains(t))
                    })
                    .map(|c| {
                        serde_json::json!({
                            "id": c.id,
                            "kind": c.kind.to_uppercase(),
                            "title": c.title,
                            "slc": c.slc,
                            "slcLabel": self.state.slice_label(c.slc),
                            "band": c.band,
                            "lane": c.lane,
                            "props": c.props,
                            "collections": c.collections,
                        })
                    })
                    .collect();
                Ok(serde_json::json!(list))
            }
            "list_joins" => {
                let list: Vec<_> = self
                    .state
                    .joins
                    .iter()
                    .map(|j| {
                        let fc = self.state.card(&j.from_id);
                        let tc = self.state.card(&j.to_id);
                        let band = if tc.is_some_and(|c| c.band == "uba") {
                            "upper"
                        } else {
                            "lower"
                        };
                        serde_json::json!({
                            "fromId": j.from_id,
                            "toId": j.to_id,
                            "fromSlc": fc.map(|c| c.slc),
                            "toSlc": tc.map(|c| c.slc),
                            "fromTitle": fc.map(|c| c.title.as_str()).unwrap_or(""),
                            "toTitle": tc.map(|c| c.title.as_str()).unwrap_or(""),
                            "band": band,
                        })
                    })
                    .collect();
                Ok(serde_json::json!(list))
            }
            "get_property_flow" => {
                let prop_f = p.and_then(|o| o.get("prop")).and_then(|v| v.as_str());
                let card_f = p.and_then(|o| o.get("cardId")).and_then(|v| v.as_str());
                let mut nodes = Vec::new();
                for (ci, c) in self.state.cards.iter().enumerate() {
                    if let Some(cid) = card_f
                        && c.id != cid
                    {
                        continue;
                    }
                    for s in self.prop_graph.card_sites(ci) {
                        if let Some(pf) = prop_f
                            && s.prop != pf
                        {
                            continue;
                        }
                        nodes.push(serde_json::json!({
                            "cardId": c.id,
                            "slc": c.slc,
                            "kind": c.kind.to_uppercase(),
                            "title": c.title,
                            "prop": s.prop,
                            "value": s.value,
                        }));
                    }
                }
                let joins_json: Vec<_> = self
                    .state
                    .joins
                    .iter()
                    .map(|j| serde_json::json!({ "fromId": j.from_id, "toId": j.to_id }))
                    .collect();
                let maps_json: Vec<_> = self
                    .state
                    .maps
                    .iter()
                    .map(|m| serde_json::json!({ "slc": m.slc, "text": m.text }))
                    .collect();
                Ok(serde_json::json!({
                    "nodes": nodes,
                    "joins": joins_json,
                    "maps": maps_json,
                }))
            }
            "analyze_board" => {
                if !self.modules.is_enabled("analyzer") {
                    return Err("Analyzer module is disabled on this desktop board.".to_string());
                }
                let report = analyze_board(&self.state);
                Ok(serde_json::json!({
                    "ok": report.issues.is_empty(),
                    "issueCount": report.issues.len(),
                    "issues": report.issues,
                }))
            }
            "get_view_prefs" => Ok(self.view_prefs_json()),
            "set_view_prefs" => {
                let mut relayout = false;
                if let Some(o) = p {
                    if let Some(t) = o.get("theme").and_then(|v| v.as_str()) {
                        self.theme_mode = match t {
                            "light" => ThemeMode::Light,
                            "dark" => ThemeMode::Dark,
                            _ => ThemeMode::System,
                        };
                    }
                    if let Some(s) = o.get("scale").and_then(|v| v.as_f64()) {
                        self.config.scale = (s as f32).clamp(0.2, 3.0);
                        relayout = true;
                    }
                    if let Some(f) = o.get("fade").and_then(|v| v.as_f64()) {
                        self.focus_fade = (f as f32).clamp(0.0, 1.0);
                    }
                    if let Some(t) = o.get("tile").and_then(|v| v.as_f64()) {
                        self.config.tile = (t as f32).clamp(4.0, 32.0);
                        relayout = true;
                    }
                    if let Some(u) = o.get("usrSpace").and_then(|v| v.as_f64()) {
                        self.config.uba_row_h = (u as f32).clamp(48.0, 160.0);
                        relayout = true;
                    }
                    if let Some(m) = o.get("mergedConnectors").and_then(|v| v.as_bool()) {
                        self.config.merged_connectors = m;
                        relayout = true;
                    }
                    if let Some(b) = o.get("hoverConnectors").and_then(|v| v.as_bool()) {
                        self.hover_connectors = b;
                    }
                    if let Some(b) = o.get("hoverValues").and_then(|v| v.as_bool()) {
                        self.hover_values = b;
                    }
                    if let Some(b) = o.get("hoverCards").and_then(|v| v.as_bool()) {
                        self.hover_cards = b;
                    }
                    if let Some(b) = o.get("hoverClippedEnds").and_then(|v| v.as_bool()) {
                        self.clipped_ends_cue = b;
                    }
                    if let Some(d) = o.get("hoverDelay").and_then(|v| v.as_f64()) {
                        self.hover_delay_ms = ((d * 1000.0).round() as i64).clamp(0, 5000) as u32;
                    }
                }
                if relayout {
                    self.recompute_layout();
                }
                cx.notify();
                Ok(self.view_prefs_json())
            }
            "get_hover_lock" => Ok(self.hover_lock_json()),
            "set_hover_lock" => {
                if p.and_then(|o| o.get("clear")).and_then(|v| v.as_bool()) == Some(true) {
                    self.clear_lock(cx);
                    return Ok(serde_json::Value::Null);
                }
                if let Some(slc) = p.and_then(|o| o.get("slc")).and_then(|v| v.as_u64()) {
                    self.toggle_lock(FocusTarget::Map { slc: slc as usize }, cx);
                    return Ok(self.hover_lock_json());
                }
                if let Some(cid) = p.and_then(|o| o.get("cardId")).and_then(|v| v.as_str()) {
                    let &ci = self
                        .state
                        .card_by_id
                        .get(cid)
                        .ok_or_else(|| format!("Card not found: {cid}"))?;
                    if let Some(prop) = p.and_then(|o| o.get("prop")).and_then(|v| v.as_str()) {
                        let val = p
                            .and_then(|o| o.get("value"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        self.toggle_lock(
                            FocusTarget::Prop {
                                card_idx: ci,
                                prop: prop.to_string(),
                                value: val,
                            },
                            cx,
                        );
                    } else {
                        self.toggle_lock(FocusTarget::Card { card_idx: ci }, cx);
                    }
                    return Ok(self.hover_lock_json());
                }
                Err("Specify clear, cardId, or slc.".to_string())
            }
            "focus_locked_instance" => {
                let dir = p
                    .and_then(|o| o.get("dir"))
                    .and_then(|v| v.as_i64())
                    .unwrap_or(1) as isize;
                self.step_lock_instance(dir, cx);
                Ok(self.hover_lock_json())
            }
            "open_rmo_replayer" => {
                if p.and_then(|o| o.get("close")).and_then(|v| v.as_bool()) == Some(true) {
                    self.active_replay = None;
                    cx.notify();
                    return Ok(serde_json::json!({ "open": false }));
                }
                let cid = p
                    .and_then(|o| o.get("cardId"))
                    .and_then(|v| v.as_str())
                    .ok_or("cardId is required")?;
                let &ci = self
                    .state
                    .card_by_id
                    .get(cid)
                    .ok_or_else(|| format!("Card not found: {cid}"))?;
                self.open_rmo_replay(ci, cx);
                let step = self.active_replay.as_ref().map(|r| r.step_idx);
                Ok(serde_json::json!({
                    "open": self.active_replay.is_some(),
                    "cardId": cid,
                    "step": step,
                }))
            }
            "seek_rmo_replayer" => {
                let step = p
                    .and_then(|o| o.get("step"))
                    .and_then(|v| v.as_u64())
                    .ok_or("step is required")? as usize;
                self.seek_replay_step(step, cx);
                Ok(serde_json::json!({
                    "open": self.active_replay.is_some(),
                    "step": self.active_replay.as_ref().map(|r| r.step_idx),
                }))
            }
            "scroll_connector_end" => {
                let cid = p
                    .and_then(|o| o.get("cardId"))
                    .and_then(|v| v.as_str())
                    .or_else(|| p.and_then(|o| o.get("toId")).and_then(|v| v.as_str()))
                    .or_else(|| p.and_then(|o| o.get("fromId")).and_then(|v| v.as_str()))
                    .ok_or("cardId, fromId, or toId required")?;
                let &ci = self
                    .state
                    .card_by_id
                    .get(cid)
                    .ok_or_else(|| format!("Card not found: {cid}"))?;
                self.center_on_card(ci);
                cx.notify();
                Ok(serde_json::json!({ "scrolled": true, "cardId": cid }))
            }
            "edit_set_board_title" => {
                require_edit(self)?;
                let title = p
                    .and_then(|o| o.get("title"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or("title is required")?
                    .to_string();
                self.append_events(vec![BoardEvent::BoardTitleSet { title: title.clone() }], cx);
                Ok(serde_json::json!({ "title": title, "appliedCursor": self.cursor }))
            }
            "edit_add_workflow" => {
                require_edit(self)?;
                let goal = p
                    .and_then(|o| o.get("goal"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("New workflow")
                    .to_string();
                let next_slc = self.state.slices + 1;
                let wfl_index = self.state.wfls.len();
                self.append_events(vec![BoardEvent::WorkflowAdded { goal: goal.clone() }], cx);
                Ok(serde_json::json!({
                    "wflIndex": wfl_index,
                    "slc": next_slc,
                    "goal": goal,
                    "appliedCursor": self.cursor,
                    "workflowCount": self.state.wfls.len(),
                }))
            }
            "edit_rename_workflow" => {
                require_edit(self)?;
                let wfl_index = p
                    .and_then(|o| o.get("wflIndex"))
                    .and_then(|v| v.as_u64())
                    .ok_or("wflIndex is required")? as usize;
                let goal = p
                    .and_then(|o| o.get("goal"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or("goal is required")?
                    .to_string();
                if wfl_index >= self.state.wfls.len() {
                    return Err(format!("Workflow index {wfl_index} out of bounds"));
                }
                self.append_events(
                    vec![BoardEvent::WorkflowRenamed {
                        wfl_index,
                        goal: goal.clone(),
                    }],
                    cx,
                );
                Ok(serde_json::json!({ "wflIndex": wfl_index, "goal": goal, "appliedCursor": self.cursor }))
            }
            "edit_add_user" => {
                require_edit(self)?;
                let name = p
                    .and_then(|o| o.get("name"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or("name is required")?
                    .to_string();
                self.append_events(
                    vec![BoardEvent::UserAdded {
                        name: name.clone(),
                        lane: None,
                    }],
                    cx,
                );
                Ok(serde_json::json!({ "name": name, "appliedCursor": self.cursor }))
            }
            "edit_add_service" => {
                require_edit(self)?;
                let name = p
                    .and_then(|o| o.get("name"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or("name is required")?
                    .to_string();
                self.append_events(
                    vec![BoardEvent::ServiceAdded {
                        name: name.clone(),
                        lane: None,
                    }],
                    cx,
                );
                Ok(serde_json::json!({ "name": name, "appliedCursor": self.cursor }))
            }
            "edit_rename_lane" => {
                require_edit(self)?;
                let band = p
                    .and_then(|o| o.get("band"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_lowercase())
                    .ok_or("band ('usr'|'svc') is required")?;
                let lane = p
                    .and_then(|o| o.get("lane"))
                    .and_then(|v| v.as_str())
                    .ok_or("lane is required")?
                    .to_string();
                let name = p
                    .and_then(|o| o.get("name"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or("name is required")?
                    .to_string();
                self.append_events(
                    vec![BoardEvent::LaneRenamed {
                        band: band.clone(),
                        lane: lane.clone(),
                        name: name.clone(),
                    }],
                    cx,
                );
                Ok(serde_json::json!({ "band": band, "lane": lane, "name": name, "appliedCursor": self.cursor }))
            }
            "edit_add_slice" => {
                require_edit(self)?;
                let wfl_idx = p
                    .and_then(|o| o.get("wflIndex"))
                    .and_then(|v| v.as_u64())
                    .map(|n| n as usize);
                let at = p
                    .and_then(|o| o.get("at"))
                    .and_then(|v| v.as_u64())
                    .map(|n| n as usize);
                if let Some(pos) = at
                    && self.state.is_pro_seam(pos)
                {
                    return Err("Cannot insert a slice between halves of a locked PRO unit.".to_string());
                }
                let st = p
                    .and_then(|o| o.get("type"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("blank")
                    .to_lowercase();
                let insert_at = at.unwrap_or(self.state.slices + 1);
                self.add_typed_slice(wfl_idx, &st, at, cx);
                if st == "pro" {
                    Ok(serde_json::json!({ "slc": insert_at, "rightSlc": insert_at + 1, "type": st, "appliedCursor": self.cursor }))
                } else {
                    Ok(serde_json::json!({ "slc": insert_at, "type": st, "appliedCursor": self.cursor }))
                }
            }
            "edit_remove_slice" => {
                require_edit(self)?;
                let slc = p
                    .and_then(|o| o.get("slc"))
                    .and_then(|v| v.as_u64())
                    .ok_or("slc is required")? as usize;
                self.append_events(vec![BoardEvent::SliceRemoved { slc }], cx);
                Ok(serde_json::json!({ "removedSlc": slc, "appliedCursor": self.cursor }))
            }
            "edit_add_card" => {
                require_edit(self)?;
                let slc = p
                    .and_then(|o| o.get("slc"))
                    .and_then(|v| v.as_u64())
                    .ok_or("slc is required")? as usize;
                let kind = p
                    .and_then(|o| o.get("kind"))
                    .and_then(|v| v.as_str())
                    .ok_or("kind is required")?
                    .to_lowercase();
                let title = p
                    .and_then(|o| o.get("title"))
                    .and_then(|v| v.as_str())
                    .ok_or("title is required")?
                    .to_string();
                let band = p
                    .and_then(|o| o.get("band"))
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| {
                        if kind == "scr" || kind == "pro" {
                            "uba".to_string()
                        } else if kind == "evt" || kind == "err" {
                            "lba".to_string()
                        } else {
                            "mba".to_string()
                        }
                    });
                let lane = p
                    .and_then(|o| o.get("lane"))
                    .and_then(|v| v.as_str())
                    .map(String::from);
                let mut reserved = HashSet::new();
                let id = p
                    .and_then(|o| o.get("id"))
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| self.unique_card_id_with(&kind, &title, &mut reserved));
                let props = match p.and_then(|o| o.get("props")) {
                    Some(v) => Self::mcp_parse_props(v)?,
                    None => Vec::new(),
                };
                if kind == "scr" && !props.is_empty() {
                    return Err("SCR cards store example data in their wireframe ('wire' or macro 'screenFields'), not in card 'props'.".to_string());
                }
                let collections = match p.and_then(|o| o.get("collections")) {
                    Some(v) => Self::mcp_parse_collections(v)?,
                    None => Vec::new(),
                };
                let wire = match p.and_then(|o| o.get("wire")) {
                    Some(v) => Self::mcp_parse_wire(v)?,
                    None => None,
                };
                self.append_events(
                    vec![BoardEvent::CardAdded {
                        id: Some(id.clone()),
                        slc: Some(slc),
                        band: Some(band.clone()),
                        lane: lane.clone(),
                        kind: Some(kind.clone()),
                        title: title.clone(),
                        props,
                        collections,
                        wire,
                        emd_gwt_id: None,
                    }],
                    cx,
                );
                Ok(serde_json::json!({
                    "id": id,
                    "slc": slc,
                    "band": band,
                    "lane": lane.unwrap_or_default(),
                    "kind": kind,
                    "title": title,
                    "appliedCursor": self.cursor,
                }))
            }
            "edit_update_card" => {
                require_edit(self)?;
                let card_id = p
                    .and_then(|o| o.get("cardId"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or("cardId is required")?
                    .to_string();
                let is_scr = {
                    let card = self
                        .state
                        .card(&card_id)
                        .ok_or_else(|| format!("Card not found: {card_id}"))?;
                    card.kind == "scr"
                };
                let mut evs = Vec::new();
                if let Some(o) = p {
                    if let Some(title) = o.get("title").and_then(|v| v.as_str()) {
                        evs.push(BoardEvent::CardRenamed {
                            card_id: card_id.clone(),
                            title: title.to_string(),
                        });
                    }
                    if let Some(lane) = o.get("lane").and_then(|v| v.as_str()) {
                        evs.push(BoardEvent::CardMovedLane {
                            card_id: card_id.clone(),
                            lane: lane.to_string(),
                        });
                    }
                    if let Some(props_val) = o.get("props") {
                        let parsed = Self::mcp_parse_props(props_val)?;
                        if is_scr && !parsed.is_empty() {
                            return Err("SCR cards store example data in their wireframe ('wire' or macro 'screenFields'), not in card 'props'.".to_string());
                        }
                        evs.push(BoardEvent::CardPropsSet {
                            card_id: card_id.clone(),
                            props: parsed,
                        });
                    }
                    if let Some(cols_val) = o.get("collections") {
                        evs.push(BoardEvent::CardCollectionsSet {
                            card_id: card_id.clone(),
                            collections: Self::mcp_parse_collections(cols_val)?,
                        });
                    }
                    if let Some(wire_val) = o.get("wire") {
                        evs.push(BoardEvent::ScreenWireSet {
                            card_id: card_id.clone(),
                            wire: Self::mcp_parse_wire(wire_val)?,
                        });
                    }
                }
                if evs.is_empty() {
                    return Err("No update fields provided.".to_string());
                }
                let count = evs.len();
                self.append_events(evs, cx);
                Ok(serde_json::json!({ "cardId": card_id, "updatedEvents": count, "appliedCursor": self.cursor }))
            }
            "edit_remove_card" => {
                require_edit(self)?;
                let card_id = p
                    .and_then(|o| o.get("cardId"))
                    .and_then(|v| v.as_str())
                    .ok_or("cardId is required")?
                    .to_string();
                if self.state.card(&card_id).is_none() {
                    return Err(format!("Card not found: {card_id}"));
                }
                self.append_events(vec![BoardEvent::CardRemoved { card_id: card_id.clone() }], cx);
                Ok(serde_json::json!({ "removedCardId": card_id, "appliedCursor": self.cursor }))
            }
            "edit_add_join" => {
                require_edit(self)?;
                let from_id = p
                    .and_then(|o| o.get("fromId"))
                    .and_then(|v| v.as_str())
                    .ok_or("fromId is required")?
                    .to_string();
                let to_id = p
                    .and_then(|o| o.get("toId"))
                    .and_then(|v| v.as_str())
                    .ok_or("toId is required")?
                    .to_string();
                self.mcp_validate_canonical_join(&from_id, &to_id, None, None)?;
                self.append_events(
                    vec![BoardEvent::JoinAdded {
                        from_id: from_id.clone(),
                        to_id: to_id.clone(),
                    }],
                    cx,
                );
                Ok(serde_json::json!({
                    "fromId": from_id,
                    "toId": to_id,
                    "appliedCursor": self.cursor,
                }))
            }
            "edit_set_joins" => {
                require_edit(self)?;
                let target_id = p
                    .and_then(|o| o.get("targetId"))
                    .and_then(|v| v.as_str())
                    .ok_or("targetId is required")?
                    .to_string();
                let source_ids: Vec<String> = p
                    .and_then(|o| o.get("sourceIds"))
                    .and_then(|v| v.as_array())
                    .ok_or("sourceIds array is required")?
                    .iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect();
                for sid in &source_ids {
                    self.mcp_validate_canonical_join(sid, &target_id, None, Some(&source_ids))?;
                }
                self.append_events(
                    vec![BoardEvent::JoinsSet {
                        target_id: target_id.clone(),
                        source_ids: source_ids.clone(),
                    }],
                    cx,
                );
                Ok(serde_json::json!({
                    "targetId": target_id,
                    "sourceIds": source_ids,
                    "appliedCursor": self.cursor,
                }))
            }
            "edit_add_map" => {
                require_edit(self)?;
                let slc = p
                    .and_then(|o| o.get("slc"))
                    .and_then(|v| v.as_u64())
                    .ok_or("slc is required")? as usize;
                let text = p
                    .and_then(|o| o.get("text"))
                    .and_then(|v| v.as_str())
                    .ok_or("text is required")?
                    .to_string();
                self.append_events(
                    vec![BoardEvent::MapAdded {
                        slc,
                        text: text.clone(),
                    }],
                    cx,
                );
                Ok(serde_json::json!({
                    "slc": slc,
                    "text": text,
                    "cursor": self.cursor,
                    "appliedCursor": self.cursor,
                }))
            }
            "search_board" => {
                let query = p
                    .and_then(|o| o.get("query"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let lock_first = p
                    .and_then(|o| o.get("lockFirst"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let matches = search_board_state(&self.state, query);
                if lock_first && !matches.is_empty() {
                    self.search_open = true;
                    self.search_buf.set_text(query.to_string());
                    self.search_matches = matches.clone();
                    self.apply_search_match(0, cx);
                }
                Ok(serde_json::json!({
                    "query": query,
                    "matchCount": matches.len(),
                    "matches": matches,
                }))
            }
            "edit_rename_event" => {
                require_edit(self)?;
                let new_title = p
                    .and_then(|o| o.get("newTitle"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or("newTitle is required")?
                    .to_string();
                let card_id_opt = p
                    .and_then(|o| o.get("cardId"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from);
                let old_title_opt = p
                    .and_then(|o| o.get("oldTitle"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from);
                let propagate = p
                    .and_then(|o| o.get("propagate"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let mut resolved_id = card_id_opt;
                let mut resolved_old = old_title_opt.unwrap_or_default();
                if let Some(cid) = resolved_id.as_deref() {
                    let c = self
                        .state
                        .card(cid)
                        .ok_or_else(|| format!("Card not found: {cid}"))?;
                    if resolved_old.is_empty() {
                        resolved_old = c.title.clone();
                    }
                } else {
                    if resolved_old.is_empty() {
                        return Err("Either cardId or oldTitle is required".to_string());
                    }
                    resolved_id = self
                        .state
                        .cards
                        .iter()
                        .find(|c| c.kind == "evt" && c.title.trim() == resolved_old)
                        .map(|c| c.id.clone());
                    if resolved_id.is_none() {
                        return Err(format!("No EVT card found with title '{resolved_old}'"));
                    }
                }
                let updated_cards = self
                    .state
                    .cards
                    .iter()
                    .filter(|c| {
                        resolved_id.as_deref() == Some(c.id.as_str())
                            || (propagate && c.kind == "evt" && c.title.trim() == resolved_old)
                    })
                    .count();
                self.append_events(
                    vec![BoardEvent::EventRenamed {
                        card_id: resolved_id.clone(),
                        old_title: resolved_old.clone(),
                        new_title: new_title.clone(),
                        propagate,
                    }],
                    cx,
                );
                Ok(serde_json::json!({
                    "cardId": resolved_id,
                    "oldTitle": resolved_old,
                    "newTitle": new_title,
                    "propagate": propagate,
                    "updatedCards": updated_cards,
                    "appliedCursor": self.cursor,
                }))
            }
            "edit_rename_property" => {
                require_edit(self)?;
                let old_name = p
                    .and_then(|o| o.get("oldName"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or("oldName is required")?
                    .to_string();
                let new_name = p
                    .and_then(|o| o.get("newName"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or("newName is required")?
                    .to_string();
                let card_id = if let Some(cid) = p
                    .and_then(|o| o.get("cardId"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    if self.state.card(cid).is_none() {
                        return Err(format!("Card not found: {cid}"));
                    }
                    cid.to_string()
                } else if let Some(ev_title) = p
                    .and_then(|o| o.get("eventTitle"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    self.state
                        .cards
                        .iter()
                        .find(|c| {
                            c.kind == "evt"
                                && c.title.trim() == ev_title
                                && c.props.iter().any(|pr| pr.name.trim() == old_name)
                        })
                        .map(|c| c.id.clone())
                        .ok_or_else(|| format!("No EVT '{ev_title}' carries property '{old_name}'"))?
                } else {
                    self.state
                        .cards
                        .iter()
                        .find(|c| c.props.iter().any(|pr| pr.name.trim() == old_name))
                        .map(|c| c.id.clone())
                        .ok_or_else(|| format!("No card carries property '{old_name}'"))?
                };
                let plan = analyze_property_rename(&self.state, &card_id, &old_name, &new_name);
                if old_name != new_name {
                    self.append_events(
                        vec![BoardEvent::PropertyRenamed {
                            card_id: card_id.clone(),
                            old_name: plan.old_name.clone(),
                            new_name: plan.new_name.clone(),
                            propagated: plan.propagated,
                        }],
                        cx,
                    );
                }
                Ok(serde_json::json!({
                    "cardId": card_id,
                    "oldName": plan.old_name,
                    "newName": plan.new_name,
                    "oldNameUnique": plan.old_name_unique,
                    "newNameUnique": plan.new_name_unique,
                    "propagated": plan.propagated,
                    "reason": plan.reason,
                    "updatedCards": plan.affected_cards,
                    "updatedWireframes": plan.affected_wireframes,
                    "updatedMaps": plan.affected_maps,
                    "updatedGwts": plan.affected_gwts,
                    "appliedCursor": self.cursor,
                }))
            }
            "edit_add_gwt" => {
                require_edit(self)?;
                let slc = p
                    .and_then(|o| o.get("slc"))
                    .and_then(|v| v.as_u64())
                    .ok_or("slc is required")? as usize;
                if slc < 1 || slc > self.state.slices {
                    return Err(format!("Invalid slc {slc}; valid range is 1..={}.", self.state.slices));
                }
                let is_emd = p.and_then(|o| o.get("isEmd")).and_then(|v| v.as_bool()).unwrap_or(false);
                let rmo_id = p.and_then(|o| o.get("rmoId")).and_then(|v| v.as_str()).map(String::from);
                let mut tmp_evs = Vec::new();
                if let Some(cards_val) = p.and_then(|o| o.get("cards")).filter(|v| v.is_array()) {
                    let wrapped = serde_json::json!({ "gwt": cards_val });
                    Self::mcp_append_annotations(&mut tmp_evs, slc, is_emd, rmo_id.as_deref(), wrapped.as_object())?;
                } else {
                    Self::mcp_append_annotations(&mut tmp_evs, slc, is_emd, rmo_id.as_deref(), p)?;
                }
                let timeline_count = tmp_evs.len();
                let card_count: usize = tmp_evs
                    .iter()
                    .map(|ev| match ev {
                        BoardEvent::GwtTimelineAdded { cards, .. } => cards.len(),
                        _ => 0,
                    })
                    .sum();
                if card_count == 0 {
                    return Err("Provide non-empty gwt ([{given, when, then}]) or cards ([{kind, title, props}]).".to_string());
                }
                self.append_events(tmp_evs, cx);
                Ok(serde_json::json!({
                    "slc": slc,
                    "slcLabel": self.state.slice_label(slc),
                    "timelineCount": timeline_count,
                    "cardCount": card_count,
                    "cursor": self.cursor,
                    "appliedCursor": self.cursor,
                }))
            }
            "list_events" => {
                let events = self.active_log().events();
                let off = p
                    .and_then(|o| o.get("offset"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as usize;
                let lim = p
                    .and_then(|o| o.get("limit"))
                    .and_then(|v| v.as_u64())
                    .map(|n| n as usize)
                    .filter(|&n| n > 0)
                    .unwrap_or(events.len());
                let slice: Vec<_> = events.iter().skip(off).take(lim).cloned().collect();
                Ok(serde_json::json!({
                    "headId": self.history.active_head_id(),
                    "cursor": self.cursor,
                    "total": events.len(),
                    "events": slice,
                }))
            }
            "export_events" => {
                let events = self.active_log().events();
                let cur = self.cursor.min(events.len());
                let slice: Vec<_> = events[..cur].to_vec();
                Ok(serde_json::json!({
                    "headId": self.history.active_head_id(),
                    "cursor": cur,
                    "total": events.len(),
                    "events": slice,
                }))
            }
            "export_pptx" => {
                let model = build_export_model(&self.state);
                let width_px = model.total_w.max(640);
                let height_px = model.total_h.max(360);
                let bytes = export_pptx(&model);
                Ok(serde_json::json!({
                    "pptxBase64": encode_base64(&bytes),
                    "bytes": bytes.len(),
                    "widthPx": width_px,
                    "heightPx": height_px,
                }))
            }
            "list_branches" => {
                let heads: Vec<_> = self
                    .history
                    .heads()
                    .iter()
                    .map(|h| {
                        serde_json::json!({
                            "id": h.id,
                            "name": h.name,
                            "parentId": h.parent_id,
                            "forkStep": h.fork_step,
                            "length": h.log.len(),
                        })
                    })
                    .collect();
                Ok(serde_json::json!({
                    "headId": self.history.active_head_id(),
                    "cursor": self.cursor,
                    "heads": heads,
                }))
            }
            "seek_history" => {
                require_edit(self)?;
                let target = p
                    .and_then(|o| o.get("cursor"))
                    .and_then(|v| v.as_u64())
                    .ok_or("cursor is required")? as usize;
                self.scrub_to(target, cx);
                Ok(serde_json::json!({
                    "headId": self.history.active_head_id(),
                    "cursor": self.cursor,
                    "appliedCursor": self.cursor,
                    "max": self.active_log().len(),
                }))
            }
            "fork_branch" => {
                require_edit(self)?;
                self.fork_here(cx);
                if let Some(name) = p
                    .and_then(|o| o.get("name"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let head_id = self.history.active_head_id().to_string();
                    self.history.rename_head(&head_id, name.to_string());
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(store) = &self.store {
                        let _ = store.save_heads_manifest(&self.history);
                    }
                    #[cfg(target_arch = "wasm32")]
                    self.persist_web_history();
                }
                Ok(serde_json::json!({
                    "headId": self.history.active_head_id(),
                    "name": self.history.active_head().name,
                    "cursor": self.cursor,
                    "appliedCursor": self.cursor,
                }))
            }
            "switch_branch" => {
                require_edit(self)?;
                let head_id = p
                    .and_then(|o| o.get("headId"))
                    .and_then(|v| v.as_str())
                    .ok_or("headId is required")?
                    .to_string();
                self.switch_head(head_id.clone(), cx);
                Ok(serde_json::json!({
                    "headId": self.history.active_head_id(),
                    "cursor": self.cursor,
                    "appliedCursor": self.cursor,
                }))
            }
            "undo" => {
                require_edit(self)?;
                self.scrub_to(self.cursor.saturating_sub(1), cx);
                Ok(serde_json::json!({
                    "headId": self.history.active_head_id(),
                    "cursor": self.cursor,
                    "appliedCursor": self.cursor,
                }))
            }
            "redo" => {
                require_edit(self)?;
                self.scrub_to(self.cursor + 1, cx);
                Ok(serde_json::json!({
                    "headId": self.history.active_head_id(),
                    "cursor": self.cursor,
                    "appliedCursor": self.cursor,
                }))
            }
            "add_command_slice" => {
                require_edit(self)?;
                let command_title = p
                    .and_then(|o| o.get("commandTitle"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or("commandTitle is required")?
                    .to_string();
                let screen_title = p
                    .and_then(|o| o.get("screenTitle"))
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| command_title.clone());
                let event_title = p
                    .and_then(|o| o.get("eventTitle"))
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| format!("{command_title} Done"));
                let (need_new_wfl, target_wfl, insert_at) = self.mcp_resolve_macro_target(p)?;
                let mut evs = Vec::new();
                if need_new_wfl {
                    let goal = p
                        .and_then(|o| o.get("workflowGoal"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("Workflow 1")
                        .to_string();
                    evs.push(BoardEvent::WorkflowAdded { goal });
                }
                let user_lane = match p.and_then(|o| o.get("userLane")).and_then(|v| v.as_str()) {
                    Some(l) if !l.trim().is_empty() => l.trim().to_string(),
                    _ => match self.state.usrs.first() {
                        Some(u) => u.lane.clone(),
                        None => {
                            evs.push(BoardEvent::UserAdded {
                                name: "User".to_string(),
                                lane: Some("user".to_string()),
                            });
                            "user".to_string()
                        }
                    },
                };
                let svc_lane = match p.and_then(|o| o.get("serviceLane")).and_then(|v| v.as_str()) {
                    Some(l) if !l.trim().is_empty() => l.trim().to_string(),
                    _ => match self.state.svcs.first() {
                        Some(s) => s.lane.clone(),
                        None => {
                            evs.push(BoardEvent::ServiceAdded {
                                name: "Service".to_string(),
                                lane: Some("service".to_string()),
                            });
                            "service".to_string()
                        }
                    },
                };
                let props = match p.and_then(|o| o.get("props")) {
                    Some(v) => Self::mcp_parse_props(v)?,
                    None => Vec::new(),
                };
                let com_props = match p.and_then(|o| o.get("comProps")) {
                    Some(v) => Self::mcp_parse_props(v)?,
                    None => props.clone(),
                };
                let evt_props = match p.and_then(|o| o.get("evtProps")) {
                    Some(v) => Self::mcp_parse_props(v)?,
                    None => props,
                };
                let collections = match p.and_then(|o| o.get("collections")) {
                    Some(v) => Self::mcp_parse_collections(v)?,
                    None => Vec::new(),
                };
                let scr_wire = Self::mcp_wire_from_params(p, "com-data", Some(&command_title))?;
                let mut reserved = HashSet::new();
                let scr_id = self.unique_card_id_with("scr", &screen_title, &mut reserved);
                let com_id = self.unique_card_id_with("com", &command_title, &mut reserved);
                let evt_id = self.unique_card_id_with("evt", &event_title, &mut reserved);
                evs.extend([
                    BoardEvent::SliceAdded {
                        wfl_index: Some(target_wfl),
                        slice_type: Some("com".to_string()),
                        at: Some(insert_at),
                        auto_placeholder: Some(false),
                    },
                    BoardEvent::CardAdded {
                        id: Some(scr_id.clone()),
                        slc: Some(insert_at),
                        band: Some("uba".to_string()),
                        lane: Some(user_lane),
                        kind: Some("scr".to_string()),
                        title: screen_title,
                        props: Vec::new(),
                        collections: Vec::new(),
                        wire: scr_wire,
                        emd_gwt_id: None,
                    },
                    BoardEvent::CardAdded {
                        id: Some(com_id.clone()),
                        slc: Some(insert_at),
                        band: Some("mba".to_string()),
                        lane: Some(String::new()),
                        kind: Some("com".to_string()),
                        title: command_title,
                        props: com_props,
                        collections,
                        wire: None,
                        emd_gwt_id: None,
                    },
                    BoardEvent::CardAdded {
                        id: Some(evt_id.clone()),
                        slc: Some(insert_at),
                        band: Some("lba".to_string()),
                        lane: Some(svc_lane),
                        kind: Some("evt".to_string()),
                        title: event_title,
                        props: evt_props,
                        collections: Vec::new(),
                        wire: None,
                        emd_gwt_id: None,
                    },
                ]);
                Self::mcp_append_annotations(&mut evs, insert_at, false, None, p)?;
                self.append_events(evs, cx);
                Ok(serde_json::json!({
                    "slc": insert_at,
                    "slcLabel": self.state.slice_label(insert_at),
                    "scrId": scr_id,
                    "comId": com_id,
                    "evtId": evt_id,
                    "cursor": self.cursor,
                    "appliedCursor": self.cursor,
                    "sliceCount": self.state.slices,
                    "workflowCount": self.state.wfls.len(),
                }))
            }
            "add_read_model_slice" => {
                require_edit(self)?;
                let rmo_title = p
                    .and_then(|o| o.get("rmoTitle"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or("rmoTitle is required")?
                    .to_string();
                let (need_new_wfl, target_wfl, insert_at) = self.mcp_resolve_macro_target(p)?;
                let mut reserved = HashSet::new();
                let rmo_id = self.unique_card_id_with("rmo", &rmo_title, &mut reserved);
                let src_ids: Vec<String> = p
                    .and_then(|o| o.get("sourceEventIds"))
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                for sid in &src_ids {
                    self.mcp_validate_canonical_join(
                        sid,
                        &rmo_id,
                        Some(("rmo", insert_at, &rmo_title)),
                        Some(&src_ids),
                    )?;
                }
                let mut evs = Vec::new();
                if need_new_wfl {
                    let goal = p
                        .and_then(|o| o.get("workflowGoal"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("Workflow 1")
                        .to_string();
                    evs.push(BoardEvent::WorkflowAdded { goal });
                }
                let props = match p.and_then(|o| o.get("props")) {
                    Some(v) => Self::mcp_parse_props(v)?,
                    None => Vec::new(),
                };
                let collections = match p.and_then(|o| o.get("collections")) {
                    Some(v) => Self::mcp_parse_collections(v)?,
                    None => Vec::new(),
                };
                evs.push(BoardEvent::SliceAdded {
                    wfl_index: Some(target_wfl),
                    slice_type: Some("rmo".to_string()),
                    at: Some(insert_at),
                    auto_placeholder: Some(false),
                });
                evs.push(BoardEvent::CardAdded {
                    id: Some(rmo_id.clone()),
                    slc: Some(insert_at),
                    band: Some("mba".to_string()),
                    lane: Some(String::new()),
                    kind: Some("rmo".to_string()),
                    title: rmo_title,
                    props,
                    collections,
                    wire: None,
                    emd_gwt_id: None,
                });
                for sid in src_ids {
                    evs.push(BoardEvent::JoinAdded {
                        from_id: sid,
                        to_id: rmo_id.clone(),
                    });
                }
                let scr_id = if let Some(stitle) = p
                    .and_then(|o| o.get("screenTitle"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let user_lane = match p.and_then(|o| o.get("userLane")).and_then(|v| v.as_str()) {
                        Some(l) if !l.trim().is_empty() => l.trim().to_string(),
                        _ => match self.state.usrs.first() {
                            Some(u) => u.lane.clone(),
                            None => {
                                evs.push(BoardEvent::UserAdded {
                                    name: "User".to_string(),
                                    lane: Some("user".to_string()),
                                });
                                "user".to_string()
                            }
                        },
                    };
                    let scr_wire = Self::mcp_wire_from_params(p, "", None)?;
                    let sid = self.unique_card_id_with("scr", stitle, &mut reserved);
                    evs.push(BoardEvent::CardAdded {
                        id: Some(sid.clone()),
                        slc: Some(insert_at),
                        band: Some("uba".to_string()),
                        lane: Some(user_lane),
                        kind: Some("scr".to_string()),
                        title: stitle.to_string(),
                        props: Vec::new(),
                        collections: Vec::new(),
                        wire: scr_wire,
                        emd_gwt_id: None,
                    });
                    Some(sid)
                } else {
                    None
                };
                Self::mcp_append_annotations(&mut evs, insert_at, false, Some(&rmo_id), p)?;
                self.append_events(evs, cx);
                Ok(serde_json::json!({
                    "slc": insert_at,
                    "slcLabel": self.state.slice_label(insert_at),
                    "rmoId": rmo_id,
                    "scrId": scr_id,
                    "cursor": self.cursor,
                    "appliedCursor": self.cursor,
                    "sliceCount": self.state.slices,
                    "workflowCount": self.state.wfls.len(),
                }))
            }
            "add_processor_unit" => {
                require_edit(self)?;
                let pro_title = p
                    .and_then(|o| o.get("processorTitle"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or("processorTitle is required")?
                    .to_string();
                let com_title = p
                    .and_then(|o| o.get("commandTitle"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or("commandTitle is required")?
                    .to_string();
                let todo_title = p
                    .and_then(|o| o.get("todoTitle"))
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| format!("TODO: {pro_title}"));
                let evt_title = p
                    .and_then(|o| o.get("eventTitle"))
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| format!("{com_title} Done"));
                let (need_new_wfl, target_wfl, insert_at) = self.mcp_resolve_macro_target(p)?;
                let mut reserved = HashSet::new();
                let rmo_id = self.unique_card_id_with("rmo", &todo_title, &mut reserved);
                let src_ids: Vec<String> = p
                    .and_then(|o| o.get("sourceEventIds"))
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                for sid in &src_ids {
                    self.mcp_validate_canonical_join(
                        sid,
                        &rmo_id,
                        Some(("rmo", insert_at, &todo_title)),
                        Some(&src_ids),
                    )?;
                }
                let mut evs = Vec::new();
                if need_new_wfl {
                    let goal = p
                        .and_then(|o| o.get("workflowGoal"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("Workflow 1")
                        .to_string();
                    evs.push(BoardEvent::WorkflowAdded { goal });
                }
                let user_lane = match p.and_then(|o| o.get("userLane")).and_then(|v| v.as_str()) {
                    Some(l) if !l.trim().is_empty() => l.trim().to_string(),
                    _ => match self.state.usrs.first() {
                        Some(u) => u.lane.clone(),
                        None => {
                            evs.push(BoardEvent::UserAdded {
                                name: "System".to_string(),
                                lane: Some("system".to_string()),
                            });
                            "system".to_string()
                        }
                    },
                };
                let svc_lane = match p.and_then(|o| o.get("targetServiceLane")).and_then(|v| v.as_str()) {
                    Some(l) if !l.trim().is_empty() => l.trim().to_string(),
                    _ => match self.state.svcs.first() {
                        Some(s) => s.lane.clone(),
                        None => {
                            evs.push(BoardEvent::ServiceAdded {
                                name: "Service".to_string(),
                                lane: Some("service".to_string()),
                            });
                            "service".to_string()
                        }
                    },
                };
                let props = match p.and_then(|o| o.get("props")) {
                    Some(v) => Self::mcp_parse_props(v)?,
                    None => Vec::new(),
                };
                let com_props = match p.and_then(|o| o.get("comProps")) {
                    Some(v) => Self::mcp_parse_props(v)?,
                    None => props.clone(),
                };
                let evt_props = match p.and_then(|o| o.get("evtProps")) {
                    Some(v) => Self::mcp_parse_props(v)?,
                    None => props.clone(),
                };
                let todo_props = match p.and_then(|o| o.get("todoProps")) {
                    Some(v) => Self::mcp_parse_props(v)?,
                    None => props,
                };
                let pro_props = match p.and_then(|o| o.get("proProps")) {
                    Some(v) => Self::mcp_parse_props(v)?,
                    None => Vec::new(),
                };
                let collections = match p.and_then(|o| o.get("collections")) {
                    Some(v) => Self::mcp_parse_collections(v)?,
                    None => Vec::new(),
                };
                let pro_l_id = self.unique_card_id_with("pro", &format!("{pro_title}-l"), &mut reserved);
                let pro_r_id = self.unique_card_id_with("pro", &format!("{pro_title}-r"), &mut reserved);
                let com_id = self.unique_card_id_with("com", &com_title, &mut reserved);
                let evt_id = self.unique_card_id_with("evt", &evt_title, &mut reserved);
                evs.extend([
                    BoardEvent::SliceAdded {
                        wfl_index: Some(target_wfl),
                        slice_type: Some("rmo".to_string()),
                        at: Some(insert_at),
                        auto_placeholder: Some(false),
                    },
                    BoardEvent::SliceAdded {
                        wfl_index: Some(target_wfl),
                        slice_type: Some("com".to_string()),
                        at: Some(insert_at + 1),
                        auto_placeholder: Some(false),
                    },
                    BoardEvent::CardAdded {
                        id: Some(rmo_id.clone()),
                        slc: Some(insert_at),
                        band: Some("mba".to_string()),
                        lane: Some(String::new()),
                        kind: Some("rmo".to_string()),
                        title: todo_title,
                        props: todo_props,
                        collections,
                        wire: None,
                        emd_gwt_id: None,
                    },
                    BoardEvent::CardAdded {
                        id: Some(pro_l_id.clone()),
                        slc: Some(insert_at),
                        band: Some("uba".to_string()),
                        lane: Some(user_lane.clone()),
                        kind: Some("pro".to_string()),
                        title: pro_title.clone(),
                        props: pro_props.clone(),
                        collections: Vec::new(),
                        wire: None,
                        emd_gwt_id: None,
                    },
                    BoardEvent::CardAdded {
                        id: Some(pro_r_id.clone()),
                        slc: Some(insert_at + 1),
                        band: Some("uba".to_string()),
                        lane: Some(user_lane),
                        kind: Some("pro".to_string()),
                        title: pro_title,
                        props: pro_props,
                        collections: Vec::new(),
                        wire: None,
                        emd_gwt_id: None,
                    },
                    BoardEvent::CardAdded {
                        id: Some(com_id.clone()),
                        slc: Some(insert_at + 1),
                        band: Some("mba".to_string()),
                        lane: Some(String::new()),
                        kind: Some("com".to_string()),
                        title: com_title,
                        props: com_props,
                        collections: Vec::new(),
                        wire: None,
                        emd_gwt_id: None,
                    },
                    BoardEvent::CardAdded {
                        id: Some(evt_id.clone()),
                        slc: Some(insert_at + 1),
                        band: Some("lba".to_string()),
                        lane: Some(svc_lane),
                        kind: Some("evt".to_string()),
                        title: evt_title,
                        props: evt_props,
                        collections: Vec::new(),
                        wire: None,
                        emd_gwt_id: None,
                    },
                ]);
                for sid in src_ids {
                    evs.push(BoardEvent::JoinAdded {
                        from_id: sid,
                        to_id: rmo_id.clone(),
                    });
                }
                Self::mcp_append_annotations(&mut evs, insert_at + 1, false, Some(&rmo_id), p)?;
                self.append_events(evs, cx);
                Ok(serde_json::json!({
                    "slc": insert_at,
                    "rightSlc": insert_at + 1,
                    "slcLabel": self.state.slice_label(insert_at),
                    "rightSlcLabel": self.state.slice_label(insert_at + 1),
                    "rmoId": rmo_id,
                    "proLeftId": pro_l_id,
                    "proRightId": pro_r_id,
                    "comId": com_id,
                    "evtId": evt_id,
                    "cursor": self.cursor,
                    "appliedCursor": self.cursor,
                    "sliceCount": self.state.slices,
                    "workflowCount": self.state.wfls.len(),
                }))
            }
            other => Err(format!("Unknown MCP method: {other}")),
        }
    }
}

impl EmdBoardView {
    fn ai_capabilities(&self) -> AiCapabilities {
        AiCapabilities {
            edit: self.modules.is_enabled("edit"),
            analyzer: self.modules.is_enabled("analyzer"),
            mcp: self.modules.is_enabled("mcp"),
        }
    }

    fn handle_ai_action(
        &mut self,
        action: AiDrawerAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            AiDrawerAction::Close => {
                self.ai_chat.open = false;
                self.ai_chat.focus_field = None;
                window.dismiss_virtual_keyboard();
                self.focus_handle.focus(window, cx);
                cx.notify();
            }
            AiDrawerAction::ToggleSetup => {
                self.ai_chat.subpanel = if self.ai_chat.subpanel == AiSubPanel::Setup {
                    AiSubPanel::None
                } else {
                    AiSubPanel::Setup
                };
                cx.notify();
            }
            AiDrawerAction::ToggleSettings => {
                self.ai_chat.subpanel = if self.ai_chat.subpanel == AiSubPanel::Settings {
                    AiSubPanel::None
                } else {
                    AiSubPanel::Settings
                };
                if self.ai_chat.subpanel == AiSubPanel::Settings {
                    self.ai_trigger_ollama_tags();
                }
                cx.notify();
            }
            AiDrawerAction::ClearChat => {
                self.ai_chat.clear_chat();
                self.ai_rx = None;
                cx.notify();
            }
            AiDrawerAction::SendOrStop => {
                if self.ai_chat.busy {
                    self.ai_chat.busy = false;
                    self.ai_chat.generation = self.ai_chat.generation.wrapping_add(1);
                    self.ai_rx = None;
                    cx.notify();
                } else {
                    let text = self.ai_chat.draft.trim().to_string();
                    if !text.is_empty() {
                        self.ai_chat.draft.clear();
                        if self.ai_chat.focus_field == Some(AiFocusField::Composer) {
                            self.ai_chat.edit_buf.set_text(String::new());
                        }
                        self.ai_start_prompt(text, cx);
                    }
                }
            }
            AiDrawerAction::QuickPrompt(prompt) => {
                if !self.ai_chat.busy {
                    self.ai_start_prompt(prompt, cx);
                }
            }
            AiDrawerAction::SelectProvider(prov) => {
                self.ai_chat.config.provider = prov;
                self.ai_chat.config.endpoint = prov.default_endpoint().to_string();
                self.ai_chat.config.model = prov.default_model().to_string();
                self.ai_chat.config.save();
                cx.notify();
            }
            AiDrawerAction::ToggleConfirmEdits => {
                self.ai_chat.config.confirm_edits = !self.ai_chat.config.confirm_edits;
                self.ai_chat.config.save();
                cx.notify();
            }
            AiDrawerAction::ToggleUseHermesMcp => {
                self.ai_chat.config.use_hermes_mcp = !self.ai_chat.config.use_hermes_mcp;
                self.ai_chat.config.save();
                cx.notify();
            }
            AiDrawerAction::FocusField(field) => {
                self.focus_handle.focus(window, cx);
                self.ai_chat.focus_on(field);
                window.request_virtual_keyboard();
                cx.notify();
            }
            AiDrawerAction::ApprovePendingEdit => {
                self.ai_resolve_pending_edit(true, cx);
            }
            AiDrawerAction::SkipPendingEdit => {
                self.ai_resolve_pending_edit(false, cx);
            }
            AiDrawerAction::CopySnippet(code) => {
                cx.write_to_clipboard(ClipboardItem::new_string(code));
                self.export_toast = Some("Copied snippet to clipboard".to_string());
                cx.notify();
            }
            AiDrawerAction::SelectHardwareTier(tier) => {
                self.ai_chat.selected_tier = tier;
                cx.notify();
            }
            AiDrawerAction::RefreshLocalModels => {
                self.ai_trigger_ollama_tags();
                cx.notify();
            }
            AiDrawerAction::SelectLocalModel(tag) => {
                let (h, p, _) = ollama_base_host_port(&self.ai_chat.config.endpoint);
                let ep = format!("http://{h}:{p}/v1/chat/completions");
                self.ai_chat.config.provider = AiProvider::Local;
                self.ai_chat.config.endpoint = ep;
                self.ai_chat.config.model = tag.clone();
                self.ai_chat.config.api_key.clear();
                self.ai_chat.config.save();
                self.ai_chat.local_status = Some(format!("Selected local model {tag}."));
                cx.notify();
            }
            AiDrawerAction::DownloadLocalModel(tag) => {
                let (h, p, _) = ollama_base_host_port(&self.ai_chat.config.endpoint);
                let ep = format!("http://{h}:{p}/v1/chat/completions");
                self.ai_chat.config.provider = AiProvider::Local;
                self.ai_chat.config.endpoint = ep.clone();
                self.ai_chat.config.model = tag.clone();
                self.ai_chat.config.api_key.clear();
                self.ai_chat.config.save();
                if !self.ai_chat.local_pull_busy {
                    self.ai_chat.local_pull_busy = true;
                    self.ai_chat.local_status = Some(format!("Pulling {tag} from Ollama..."));
                    self.ai_local_rx = Some(spawn_ollama_pull(ep, tag));
                }
                cx.notify();
            }
        }
    }

    fn ai_trigger_ollama_tags(&mut self) {
        self.ai_chat.ollama_online = None;
        self.ai_local_rx = Some(spawn_ollama_tags(self.ai_chat.config.endpoint.clone()));
    }

    fn ai_start_prompt(&mut self, text: String, cx: &mut Context<Self>) {
        if !self.modules.is_enabled("ai") || self.ai_chat.busy {
            return;
        }
        self.ai_chat.messages.push(AiChatMsg {
            role: AiMsgRole::User,
            content: text.clone(),
            ui_text: text,
            tool_calls: Vec::new(),
            tool_call_id: None,
            tool_name: None,
        });
        self.ai_chat.busy = true;
        self.ai_chat.generation = self.ai_chat.generation.wrapping_add(1);
        self.ai_continue_loop(6, cx);
        cx.notify();
    }

    fn ai_continue_loop(&mut self, steps_left: usize, cx: &mut Context<Self>) {
        if steps_left == 0 {
            self.ai_chat.busy = false;
            self.ai_chat.messages.push(AiChatMsg {
                role: AiMsgRole::Error,
                content: "Stopped after maximum AI tool steps.".to_string(),
                ui_text: "Stopped after maximum AI tool steps.".to_string(),
                tool_calls: Vec::new(),
                tool_call_id: None,
                tool_name: None,
            });
            cx.notify();
            return;
        }
        let caps = self.ai_capabilities();
        let tools = build_tool_definitions(caps.edit, caps.analyzer);
        let ast = state_to_emd_markdown(&self.state);
        let analysis_ref = caps.analyzer.then_some(&self.analysis);
        let sys = build_system_prompt(&self.state.title, &ast, caps, analysis_ref);
        let req = build_provider_request(&self.ai_chat.config, &sys, &self.ai_chat.messages, &tools);
        let gen_id = self.ai_chat.generation;
        self.ai_chat.remaining_steps = steps_left;
        self.ai_rx = Some(spawn_ai_request(gen_id, req));
        cx.notify();
    }

    fn ai_execute_tool(
        &mut self,
        name: &str,
        args: &serde_json::Value,
        cx: &mut Context<Self>,
    ) -> Result<serde_json::Value, String> {
        self.handle_mcp_call(name, args, cx)
    }

    fn ai_run_tool_calls(
        &mut self,
        calls: Vec<AiToolCall>,
        idx: usize,
        steps_left: usize,
        cx: &mut Context<Self>,
    ) {
        if idx >= calls.len() {
            self.ai_continue_loop(steps_left, cx);
            return;
        }
        let call = calls[idx].clone();
        if is_edit_tool_name(&call.name) && self.ai_chat.config.confirm_edits {
            self.ai_chat.pending_approval = Some(PendingEditApproval {
                call,
                remaining: calls[idx + 1..].to_vec(),
                steps_left,
            });
            cx.notify();
            return;
        }
        let out_str = match self.ai_execute_tool(&call.name, &call.arguments, cx) {
            Ok(v) => v.to_string(),
            Err(e) => serde_json::json!({ "error": e }).to_string(),
        };
        let preview = if out_str.len() > 220 {
            format!("{}…", &out_str[..220])
        } else {
            out_str.clone()
        };
        self.ai_chat.messages.push(AiChatMsg {
            role: AiMsgRole::Tool,
            content: out_str,
            ui_text: format!("Tool {} -> {preview}", call.name),
            tool_calls: Vec::new(),
            tool_call_id: Some(call.id),
            tool_name: Some(call.name),
        });
        self.ai_run_tool_calls(calls, idx + 1, steps_left, cx);
    }

    fn ai_resolve_pending_edit(&mut self, approved: bool, cx: &mut Context<Self>) {
        let Some(pend) = self.ai_chat.pending_approval.take() else {
            return;
        };
        let out_str = if approved {
            match self.ai_execute_tool(&pend.call.name, &pend.call.arguments, cx) {
                Ok(v) => v.to_string(),
                Err(e) => serde_json::json!({ "error": e }).to_string(),
            }
        } else {
            serde_json::json!({ "skipped": true, "reason": "User skipped edit." }).to_string()
        };
        let label = if approved { "Applied" } else { "Skipped" };
        self.ai_chat.messages.push(AiChatMsg {
            role: AiMsgRole::Tool,
            content: out_str,
            ui_text: format!("{label} {}", pend.call.name),
            tool_calls: Vec::new(),
            tool_call_id: Some(pend.call.id),
            tool_name: Some(pend.call.name),
        });
        self.ai_run_tool_calls(pend.remaining, 0, pend.steps_left, cx);
    }

    fn poll_ai_worker(&mut self, cx: &mut Context<Self>) {
        if let Some(local_rx) = self.ai_local_rx.take() {
            let mut keep_rx = true;
            let mut changed = false;
            loop {
                match local_rx.try_recv() {
                    Ok(AiLocalWorkerMsg::Tags(res)) => {
                        keep_rx = false;
                        changed = true;
                        match res {
                            Ok(tags) => {
                                self.ai_chat.ollama_online = Some(true);
                                self.ai_chat.ollama_installed = tags;
                            }
                            Err(err) => {
                                self.ai_chat.ollama_online = Some(false);
                                self.ai_chat.ollama_installed.clear();
                                if self.ai_chat.local_status.is_none() {
                                    self.ai_chat.local_status = Some(err);
                                }
                            }
                        }
                        break;
                    }
                    Ok(AiLocalWorkerMsg::PullProgress { status, .. }) => {
                        changed = true;
                        self.ai_chat.local_status = Some(status);
                    }
                    Ok(AiLocalWorkerMsg::PullDone { tag, result }) => {
                        keep_rx = false;
                        changed = true;
                        self.ai_chat.local_pull_busy = false;
                        match result {
                            Ok(()) => {
                                self.ai_chat.ollama_online = Some(true);
                                if !self.ai_chat.ollama_installed.iter().any(|t| t == &tag) {
                                    self.ai_chat.ollama_installed.push(tag.clone());
                                }
                                self.ai_chat.local_status =
                                    Some(format!("Ready: {tag} downloaded and selected."));
                                self.ai_local_rx =
                                    Some(spawn_ollama_tags(self.ai_chat.config.endpoint.clone()));
                            }
                            Err(err) => {
                                self.ai_chat.local_status =
                                    Some(format!("Download failed ({err}). CLI: ollama pull {tag}"));
                            }
                        }
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        keep_rx = false;
                        break;
                    }
                }
            }
            if keep_rx && self.ai_local_rx.is_none() {
                self.ai_local_rx = Some(local_rx);
            }
            if changed {
                cx.notify();
            }
        }

        let Some(rx) = &self.ai_rx else {
            return;
        };
        let Ok(res) = rx.try_recv() else {
            return;
        };
        self.ai_rx = None;
        if res.generation != self.ai_chat.generation {
            return;
        }
        let _ = res.format;
        match res.outcome {
            Err(err) => {
                self.ai_chat.busy = false;
                self.ai_chat.messages.push(AiChatMsg {
                    role: AiMsgRole::Error,
                    content: err.clone(),
                    ui_text: err,
                    tool_calls: Vec::new(),
                    tool_call_id: None,
                    tool_name: None,
                });
                cx.notify();
            }
            Ok((text, tool_calls)) => {
                if !text.is_empty() || !tool_calls.is_empty() {
                    self.ai_chat.messages.push(AiChatMsg {
                        role: AiMsgRole::Assistant,
                        content: text.clone(),
                        ui_text: text,
                        tool_calls: tool_calls.clone(),
                        tool_call_id: None,
                        tool_name: None,
                    });
                }
                if tool_calls.is_empty() {
                    self.ai_chat.busy = false;
                    cx.notify();
                } else {
                    let next_steps = self.ai_chat.remaining_steps.saturating_sub(1);
                    self.ai_run_tool_calls(tool_calls, 0, next_steps, cx);
                }
            }
        }
    }
}

fn slice_focus_rect(slc: usize, y: f32, h: f32, layout: &BoardLayout) -> Option<Rect> {
    if layout.slices == 0 || layout.col_w.is_empty() {
        return None;
    }
    let clamped = slc.clamp(1, layout.slices);
    let idx = clamped - 1;
    let x = layout.col_x.get(idx).copied()?;
    let w = layout.col_w.get(idx).copied().unwrap_or(220.0);
    Some(Rect {
        x,
        y,
        w,
        h: h.max(40.0),
    })
}

fn card_rect_by_id(card_id: &str, state: &BoardState, layout: &BoardLayout) -> Option<Rect> {
    state
        .card_by_id
        .get(card_id)
        .and_then(|&idx| layout.card_rects.get(idx).copied())
}

pub(crate) fn event_focus_rect(
    ev: &BoardEvent,
    state: &BoardState,
    layout: &BoardLayout,
) -> Option<Rect> {
    match ev {
        BoardEvent::BoardTitleSet { .. } => Some(Rect {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        }),
        BoardEvent::UserAdded { name, lane } => {
            let key = lane
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(emd_core::state::lane_key_of)
                .unwrap_or_else(|| emd_core::state::lane_key_of(name));
            let idx = state
                .usrs
                .iter()
                .position(|l| l.lane == key || l.name == *name)?;
            let y = layout.uba_y.get(idx).copied().unwrap_or(layout.wfl_y);
            let h = layout
                .uba_h
                .get(idx)
                .copied()
                .unwrap_or(layout.config.uba_row_h);
            Some(Rect {
                x: layout.config.lane_gutter,
                y,
                w: 220.0,
                h,
            })
        }
        BoardEvent::ServiceAdded { name, lane } => {
            let key = lane
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(emd_core::state::lane_key_of)
                .unwrap_or_else(|| emd_core::state::lane_key_of(name));
            let idx = state
                .svcs
                .iter()
                .position(|l| l.lane == key || l.name == *name)?;
            let y = layout.lba_y.get(idx).copied().unwrap_or(layout.mba_y);
            let h = layout
                .lba_h
                .get(idx)
                .copied()
                .unwrap_or(120.0);
            Some(Rect {
                x: layout.config.lane_gutter,
                y,
                w: 220.0,
                h,
            })
        }
        BoardEvent::LaneRenamed { band, lane, name } => {
            let key = emd_core::state::lane_key_of(lane);
            if band.eq_ignore_ascii_case("lba") {
                let idx = state
                    .svcs
                    .iter()
                    .position(|l| l.lane == key || l.name == *name)?;
                let y = layout.lba_y.get(idx).copied().unwrap_or(layout.mba_y);
                let h = layout
                    .lba_h
                    .get(idx)
                    .copied()
                    .unwrap_or(120.0);
                Some(Rect {
                    x: layout.config.lane_gutter,
                    y,
                    w: 220.0,
                    h,
                })
            } else {
                let idx = state
                    .usrs
                    .iter()
                    .position(|l| l.lane == key || l.name == *name)?;
                let y = layout.uba_y.get(idx).copied().unwrap_or(layout.wfl_y);
                let h = layout
                    .uba_h
                    .get(idx)
                    .copied()
                    .unwrap_or(layout.config.uba_row_h);
                Some(Rect {
                    x: layout.config.lane_gutter,
                    y,
                    w: 220.0,
                    h,
                })
            }
        }
        BoardEvent::WorkflowAdded { goal } => {
            let wfl = state
                .wfls
                .iter()
                .rfind(|w| w.goal == *goal)
                .or_else(|| state.wfls.last())?;
            slice_focus_rect(wfl.start.max(1), layout.wfl_y, layout.config.wfl_h, layout)
        }
        BoardEvent::WorkflowRenamed { wfl_index, goal } => {
            let wfl = state
                .wfls
                .get(*wfl_index)
                .or_else(|| state.wfls.iter().find(|w| w.goal == *goal))?;
            slice_focus_rect(wfl.start.max(1), layout.wfl_y, layout.config.wfl_h, layout)
        }
        BoardEvent::SliceAdded { wfl_index, at, .. } => {
            let target_slc = at
                .filter(|&s| s > 0)
                .or_else(|| wfl_index.and_then(|wi| state.wfls.get(wi)).map(|w| w.end))
                .unwrap_or(state.slices.max(1));
            slice_focus_rect(target_slc, layout.mba_y, layout.mba_h.max(120.0), layout)
        }
        BoardEvent::SliceRemoved { slc } => {
            slice_focus_rect(*slc, layout.mba_y, layout.mba_h.max(120.0), layout)
        }
        BoardEvent::CardAdded {
            id,
            slc,
            band,
            lane,
            title,
            ..
        } => {
            if let Some(cid) = id.as_deref()
                && let Some(rect) = card_rect_by_id(cid, state, layout)
            {
                return Some(rect);
            }
            let target_slc = slc.unwrap_or(state.slices.max(1));
            if let Some((idx, _)) = state.cards.iter().enumerate().rev().find(|(_, c)| {
                c.slc == target_slc
                    && c.title == *title
                    && band.as_deref().is_none_or(|b| c.band == b)
            }) && let Some(rect) = layout.card_rects.get(idx).copied()
            {
                return Some(rect);
            }
            let lane_key = lane.as_deref().map(emd_core::state::lane_key_of);
            let (y, h) = match band.as_deref() {
                Some("uba") => {
                    let ui = lane_key
                        .as_deref()
                        .and_then(|k| state.usrs.iter().position(|u| u.lane == k))
                        .unwrap_or(0);
                    (
                        layout.uba_y.get(ui).copied().unwrap_or(layout.wfl_y),
                        layout
                            .uba_h
                            .get(ui)
                            .copied()
                            .unwrap_or(layout.config.uba_row_h),
                    )
                }
                Some("lba") => {
                    let li = lane_key
                        .as_deref()
                        .and_then(|k| state.svcs.iter().position(|s| s.lane == k))
                        .unwrap_or(0);
                    (
                        layout.lba_y.get(li).copied().unwrap_or(layout.mba_y),
                        layout
                            .lba_h
                            .get(li)
                            .copied()
                            .unwrap_or(120.0),
                    )
                }
                _ => (layout.mba_y, layout.mba_h.max(120.0)),
            };
            slice_focus_rect(target_slc, y, h, layout)
        }
        BoardEvent::CardRenamed { card_id, .. }
        | BoardEvent::CardMovedLane { card_id, .. }
        | BoardEvent::CardPropsSet { card_id, .. }
        | BoardEvent::CardCollectionsSet { card_id, .. }
        | BoardEvent::ScreenWireSet { card_id, .. }
        | BoardEvent::PropertyRenamed { card_id, .. } => card_rect_by_id(card_id, state, layout),
        BoardEvent::EventRenamed {
            card_id,
            new_title,
            old_title,
            ..
        } => card_id
            .as_deref()
            .and_then(|cid| card_rect_by_id(cid, state, layout))
            .or_else(|| {
                state
                    .cards
                    .iter()
                    .enumerate()
                    .find(|(_, c)| {
                        c.kind == "evt"
                            && (c.title.trim() == new_title.trim()
                                || c.title.trim() == old_title.trim())
                    })
                    .and_then(|(idx, _)| layout.card_rects.get(idx).copied())
            }),
        BoardEvent::JoinAdded { from_id, to_id } => {
            card_rect_by_id(to_id, state, layout).or_else(|| card_rect_by_id(from_id, state, layout))
        }
        BoardEvent::JoinsSet { target_id, .. } => card_rect_by_id(target_id, state, layout),
        BoardEvent::MapAdded { slc, .. } => state
            .cards
            .iter()
            .enumerate()
            .find(|(_, c)| c.slc == *slc && c.band == "mba")
            .and_then(|(idx, _)| layout.card_rects.get(idx).copied())
            .or_else(|| slice_focus_rect(*slc, layout.mba_y, layout.mba_h.max(120.0), layout)),
        BoardEvent::GwtTimelineAdded { slc, rmo_id, .. } => {
            let target_slc = slc
                .filter(|&s| s > 0)
                .or_else(|| {
                    rmo_id
                        .as_deref()
                        .and_then(|rid| state.card(rid))
                        .map(|c| c.slc)
                })
                .unwrap_or(state.slices.max(1));
            slice_focus_rect(target_slc, layout.gwt_y, layout.gwt_h.max(120.0), layout)
        }
        BoardEvent::CardRemoved { .. } | BoardEvent::BoardSnapshotRecorded { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MERGE_POPOUT_LIST_MAX_H, TouchPhase, event_focus_rect, merge_popout_edge_velocity,
        merge_popout_rect, update_replay_scroll_latch,
    };
    use emd_core::{BoardEvent, BoardState, EventLog, GwtCard, Prop, RmoReplayIndex};
    use emd_layout::{BoardLayout, LayoutConfig};

    fn apply_all(events: &[BoardEvent]) -> BoardState {
        EventLog::from_events(events.to_vec()).current_state().clone()
    }

    #[test]
    fn event_focus_rect_tracks_affected_cards_lanes_maps_and_gwts() {
        let events = vec![
            BoardEvent::BoardTitleSet {
                title: "Scrub Pan Test".into(),
            },
            BoardEvent::UserAdded {
                name: "Alex".into(),
                lane: Some("alex".into()),
            },
            BoardEvent::ServiceAdded {
                name: "Orders".into(),
                lane: Some("orders".into()),
            },
            BoardEvent::WorkflowAdded {
                goal: "Place order".into(),
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("com".into()),
                at: None,
                auto_placeholder: None,
            },
            BoardEvent::CardAdded {
                id: Some("com-place".into()),
                slc: Some(1),
                band: Some("mba".into()),
                lane: None,
                kind: Some("com".into()),
                title: "Place Order".into(),
                props: vec![],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::CardAdded {
                id: Some("evt-placed".into()),
                slc: Some(1),
                band: Some("lba".into()),
                lane: Some("orders".into()),
                kind: Some("evt".into()),
                title: "Order Placed".into(),
                props: vec![],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::WorkflowAdded {
                goal: "View orders".into(),
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(1),
                slice_type: Some("rmo".into()),
                at: None,
                auto_placeholder: None,
            },
            BoardEvent::CardAdded {
                id: Some("rmo-orders".into()),
                slc: Some(2),
                band: Some("mba".into()),
                lane: None,
                kind: Some("rmo".into()),
                title: "Orders List".into(),
                props: vec![],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::CardPropsSet {
                card_id: "evt-placed".into(),
                props: vec![Prop {
                    name: "orderId".into(),
                    value: "O-1".into(),
                }],
            },
            BoardEvent::JoinAdded {
                from_id: "evt-placed".into(),
                to_id: "rmo-orders".into(),
            },
            BoardEvent::MapAdded {
                slc: 2,
                text: "Summary: orderId -> summary".into(),
            },
            BoardEvent::GwtTimelineAdded {
                slc: Some(2),
                id: Some("gwt-2".into()),
                is_emd: false,
                rmo_id: None,
                cards: vec![GwtCard {
                    kind: "evt".into(),
                    title: "Order Placed".into(),
                    props: vec![],
                    collections: vec![],
                }],
            },
        ];

        let state = apply_all(&events);
        let replay = RmoReplayIndex::build(&state);
        let layout = BoardLayout::compute(&state, &replay, &LayoutConfig::default());

        let r_evt = event_focus_rect(&events[6], &state, &layout).expect("evt focus rect");
        let r_rmo = event_focus_rect(&events[9], &state, &layout).expect("rmo focus rect");
        assert!(
            r_rmo.x > r_evt.x,
            "later slice card ({}) should pan further right than earlier slice card ({})",
            r_rmo.x,
            r_evt.x
        );
        assert!(
            r_evt.y > r_rmo.y,
            "LBA EVT ({}) sits lower vertically than MBA RMO ({})",
            r_evt.y,
            r_rmo.y
        );

        let r_props = event_focus_rect(&events[10], &state, &layout).expect("props rect");
        assert_eq!(r_props.x, r_evt.x);

        let r_join = event_focus_rect(&events[11], &state, &layout).expect("join rect");
        assert_eq!(r_join.x, r_rmo.x);

        let r_map = event_focus_rect(&events[12], &state, &layout).expect("map rect");
        assert_eq!(r_map.x, r_rmo.x);

        let r_gwt = event_focus_rect(&events[13], &state, &layout).expect("gwt rect");
        assert_eq!(r_gwt.y, layout.gwt_y);
        assert!(
            r_gwt.x <= r_rmo.x && r_rmo.right() <= r_gwt.right(),
            "GWT column [{}, {}] should contain RMO [{}, {}]",
            r_gwt.x,
            r_gwt.right(),
            r_rmo.x,
            r_rmo.right()
        );

        let r_usr = event_focus_rect(&events[1], &state, &layout).expect("usr rect");
        let r_svc = event_focus_rect(&events[2], &state, &layout).expect("svc rect");
        assert!(r_svc.y > r_usr.y);

        let r_title = event_focus_rect(&events[0], &state, &layout).expect("title rect");
        assert_eq!((r_title.x, r_title.y), (0.0, 0.0));
        let r_wfl = event_focus_rect(&events[7], &state, &layout).expect("workflow rect");
        assert!(r_wfl.x <= r_rmo.x && r_rmo.right() <= r_wfl.right());
    }

    #[test]
    fn zoom_at_point_preserves_anchor_and_clamps_scale() {
        let mut scale = 1.0f32;
        let mut scroll_x = 120.0f32;
        let mut scroll_y = 40.0f32;
        let anchor_x = 300.0f32;
        let anchor_y = 200.0f32;

        // Board coordinate under (anchor_x, anchor_y) before zoom:
        let board_x_before = (scroll_x + anchor_x) / scale;
        let board_y_before = (scroll_y + anchor_y) / scale;

        let new_scale = (scale * 2.0).clamp(0.2, 3.0);
        let ratio = new_scale / scale;
        scroll_x = ((scroll_x + anchor_x) * ratio - anchor_x).max(0.0);
        scroll_y = ((scroll_y + anchor_y) * ratio - anchor_y).max(0.0);
        scale = new_scale;

        let board_x_after = (scroll_x + anchor_x) / scale;
        let board_y_after = (scroll_y + anchor_y) / scale;
        assert!((board_x_after - board_x_before).abs() < 1e-3);
        assert!((board_y_after - board_y_before).abs() < 1e-3);
        assert_eq!(scale, 2.0);
        assert_eq!((scale * 5.0).clamp(0.2, 3.0), 3.0);
        assert_eq!((scale * 0.01).clamp(0.2, 3.0), 0.2);
    }

    #[test]
    fn replay_scroll_latch_swallows_momentum_tail_without_sticking() {
        // Active replay: Started latches, Moved keeps latched, Ended clears.
        assert!(update_replay_scroll_latch(false, TouchPhase::Started, true));
        assert!(update_replay_scroll_latch(true, TouchPhase::Moved, true));
        assert!(!update_replay_scroll_latch(true, TouchPhase::Ended, true));
        // Non-touch wheel Moved without prior Started must not stick latch.
        assert!(!update_replay_scroll_latch(false, TouchPhase::Moved, true));
        // Dismissed replay while coasting: Moved stays latched (swallowed), Ended clears (swallowed),
        // and a fresh Started clears and allows normal canvas scrolling.
        assert!(update_replay_scroll_latch(true, TouchPhase::Moved, false));
        assert!(!update_replay_scroll_latch(true, TouchPhase::Ended, false));
        assert!(!update_replay_scroll_latch(true, TouchPhase::Started, false));
    }

    #[test]
    fn merge_popout_edge_velocity_scales_with_proximity() {
        let list_h = MERGE_POPOUT_LIST_MAX_H;
        assert_eq!(merge_popout_edge_velocity(list_h * 0.5, list_h), 0.0);
        assert_eq!(merge_popout_edge_velocity(list_h * 0.4, list_h), 0.0);
        assert_eq!(merge_popout_edge_velocity(list_h * 0.6, list_h), 0.0);
        assert_eq!(merge_popout_edge_velocity(-5.0, list_h), 0.0);
        assert_eq!(merge_popout_edge_velocity(list_h + 5.0, list_h), 0.0);
        assert_eq!(merge_popout_edge_velocity(0.0, 0.0), 0.0);

        let top_inner = merge_popout_edge_velocity(40.0, list_h);
        let top_edge = merge_popout_edge_velocity(2.0, list_h);
        assert!(top_inner < 0.0, "near top edge should scroll up");
        assert!(
            top_edge < top_inner,
            "closer to top edge ({top_edge}) should scroll up faster than inner edge ({top_inner})"
        );

        let bot_inner = merge_popout_edge_velocity(list_h - 40.0, list_h);
        let bot_edge = merge_popout_edge_velocity(list_h - 2.0, list_h);
        assert!(bot_inner > 0.0, "near bottom edge should scroll down");
        assert!(
            bot_edge > bot_inner,
            "closer to bottom edge ({bot_edge}) should scroll down faster than inner edge ({bot_inner})"
        );
    }

    #[test]
    fn merge_popout_rect_places_above_line_and_picks_side_by_space() {
        let (left_r, top_r, w_r) = merge_popout_rect((400.0, 300.0), 200.0, 1280.0, 800.0);
        assert!(top_r < 300.0, "top edge ({top_r}) should be above line y=300");
        assert!(
            left_r > 400.0,
            "should open to the right ({left_r}) when space is available"
        );
        assert_eq!(w_r, 320.0);

        let (left_l, top_l, w_l) = merge_popout_rect((1100.0, 300.0), 200.0, 1280.0, 800.0);
        assert!(top_l < 300.0, "top edge ({top_l}) should be above line y=300");
        assert!(
            left_l + w_l < 1100.0,
            "should open to the left ({left_l}..{}) near right edge",
            left_l + w_l
        );
    }
}
