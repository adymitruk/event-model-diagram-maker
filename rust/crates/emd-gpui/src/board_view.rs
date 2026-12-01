use crate::connectors_view::{HighlightFilter, paint_band_canvas, paint_vertical_gap};
use crate::rmo_scrubber::{ActiveReplay, render_rmo_scrubber};
use crate::theme::{
    board_bg, border_subtle, card_colors, map_bg, map_fg, text_muted, text_primary, wfl_blue,
};
use crate::wireframe::render_wireframe;
use emd_core::state::kebab;
use emd_core::{
    BitSet, BoardEvent, BoardState, Card, EventLog, Prop, RmoReplayIndex, UbaGapMode, WireNode,
    describe_event,
};
use emd_layout::{BoardLayout, LayoutConfig, Rect};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Render, ScrollDelta, ScrollEvent, StatefulInteractiveElement,
    Styled, Window, deferred, div, hsla, px, rgb,
};
use std::collections::HashSet;
use std::ops::RangeInclusive;
use std::path::PathBuf;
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

#[derive(Debug, Clone, Default)]
pub struct BoardLaunchOptions {
    pub initial_events: Vec<BoardEvent>,
    pub store_dir: Option<PathBuf>,
    pub store_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum EditTarget {
    Workflow(usize),
    Lane { band: &'static str, lane: String },
    CardTitle(String),
}

#[derive(Debug, Clone)]
struct InlineEdit {
    target: EditTarget,
    draft: String,
}

pub struct EmdBoardView {
    #[cfg(not(target_arch = "wasm32"))]
    store: Option<FlatFileEventStore>,
    store_label: String,
    log: EventLog,
    cursor: usize,
    state: BoardState,
    replay_index: RmoReplayIndex,
    layout: BoardLayout,
    config: LayoutConfig,
    scroll_x: f32,
    scroll_y: f32,
    viewport_w: f32,
    viewport_h: f32,
    focus_fade: f32,
    editing: bool,
    inline_edit: Option<InlineEdit>,
    history_open: bool,
    settings_open: bool,
    active_replay: Option<ActiveReplay>,
    lock_card_idx: Option<usize>,
    hover_card_idx: Option<usize>,
    last_layout_us: u128,
    focus_handle: FocusHandle,
}

impl EmdBoardView {
    pub fn new(opts: BoardLaunchOptions, cx: &mut Context<Self>) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let (store, initial_events, store_label) = if let Some(dir) = opts.store_dir {
            let mut st = FlatFileEventStore::open(&dir).expect("open flat-file event store");
            let mut loaded: Vec<BoardEvent> = st
                .read_all()
                .expect("read flat event files")
                .into_iter()
                .map(|s| s.event)
                .collect();
            if loaded.is_empty() && !opts.initial_events.is_empty() {
                st.append_batch(&opts.initial_events)
                    .expect("seed flat-file event store");
                loaded = opts.initial_events;
            }
            let lbl = opts
                .store_label
                .unwrap_or_else(|| dir.display().to_string());
            (Some(st), loaded, lbl)
        } else {
            let lbl = opts
                .store_label
                .unwrap_or_else(|| "in-memory stream".to_string());
            (None, opts.initial_events, lbl)
        };

        #[cfg(target_arch = "wasm32")]
        let (initial_events, store_label) = (
            opts.initial_events,
            opts.store_label.unwrap_or_else(|| "wasm memory".to_string()),
        );

        let log = EventLog::from_events(initial_events);
        let cursor = log.len();
        let state = log.current_state().clone();
        let initial_editing = cursor == 0 || state.slices == 0;
        let config = LayoutConfig::default();
        let t0 = start_timer();
        let replay_index = RmoReplayIndex::build(&state);
        let layout = BoardLayout::compute(&state, &replay_index, &config);
        let last_layout_us = finish_timer_us(t0);

        Self {
            #[cfg(not(target_arch = "wasm32"))]
            store,
            store_label,
            log,
            cursor,
            state,
            replay_index,
            layout,
            config,
            scroll_x: 0.0,
            scroll_y: 0.0,
            viewport_w: 1280.0,
            viewport_h: 820.0,
            focus_fade: 0.2,
            editing: initial_editing,
            inline_edit: None,
            history_open: false,
            settings_open: false,
            active_replay: None,
            lock_card_idx: None,
            hover_card_idx: None,
            last_layout_us,
            focus_handle: cx.focus_handle(),
        }
    }

    fn recompute_layout(&mut self) {
        let t0 = start_timer();
        self.replay_index = RmoReplayIndex::build(&self.state);
        self.layout = BoardLayout::compute(&self.state, &self.replay_index, &self.config);
        self.last_layout_us = finish_timer_us(t0);
        self.clamp_scroll();
    }

    fn clamp_scroll(&mut self) {
        let max_x = (self.layout.board_w - self.viewport_w + 120.0).max(0.0);
        let max_y = (self.layout.board_h - self.viewport_h + 120.0).max(0.0);
        self.scroll_x = self.scroll_x.clamp(0.0, max_x);
        self.scroll_y = self.scroll_y.clamp(0.0, max_y);
    }

    fn append_events(&mut self, events: Vec<BoardEvent>, cx: &mut Context<Self>) {
        if events.is_empty() {
            return;
        }
        // If user scrubbed backward and edits, fork/truncate in-memory head or keep appending
        if self.cursor < self.log.len() {
            let prefix = self.log.events()[..self.cursor].to_vec();
            self.log = EventLog::from_events(prefix);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(store) = &mut self.store {
            let _ = store.append_batch(&events);
        }
        for ev in events {
            self.log.push(ev);
        }
        self.cursor = self.log.len();
        self.state = self.log.current_state().clone();
        self.inline_edit = None;
        self.active_replay = None;
        self.lock_card_idx = None;
        self.recompute_layout();
        cx.notify();
    }

    fn scrub_to(&mut self, next_cursor: usize, cx: &mut Context<Self>) {
        let clamped = next_cursor.min(self.log.len());
        if clamped == self.cursor {
            return;
        }
        self.cursor = clamped;
        self.state = self.log.state_at(self.cursor);
        self.inline_edit = None;
        self.active_replay = None;
        self.lock_card_idx = None;
        self.recompute_layout();
        cx.notify();
    }

    fn inline_draft_for(&self, target: &EditTarget) -> Option<&str> {
        self.inline_edit
            .as_ref()
            .filter(|e| &e.target == target)
            .map(|e| e.draft.as_str())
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
            draft: initial,
        });
        cx.notify();
    }

    fn commit_inline_edit(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.inline_edit.take() else {
            return;
        };
        let val = edit.draft.trim().to_string();
        if val.is_empty() {
            cx.notify();
            return;
        }
        let ev = match edit.target {
            EditTarget::Workflow(wfl_index) => {
                if self
                    .state
                    .wfls
                    .get(wfl_index)
                    .is_some_and(|w| w.goal == val)
                {
                    None
                } else {
                    Some(BoardEvent::WorkflowRenamed {
                        wfl_index,
                        goal: val,
                    })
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
                if same {
                    None
                } else {
                    Some(BoardEvent::LaneRenamed {
                        band: band.to_string(),
                        lane,
                        name: val,
                    })
                }
            }
            EditTarget::CardTitle(card_id) => {
                if self.state.card(&card_id).is_some_and(|c| c.title == val) {
                    None
                } else {
                    Some(BoardEvent::CardRenamed {
                        card_id,
                        title: val,
                    })
                }
            }
        };
        if let Some(ev) = ev {
            self.append_events(vec![ev], cx);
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
            "com" | "err" | "pro" => {
                let svc_lane = if let Some(s) = self.state.svcs.first() {
                    s.lane.clone()
                } else {
                    evs.push(BoardEvent::ServiceAdded {
                        name: "Service".to_string(),
                        lane: None,
                    });
                    "service".to_string()
                };
                let uba_kind = if slice_type == "pro" { "pro" } else { "scr" };
                let uba_title = if slice_type == "pro" {
                    "Processor"
                } else {
                    "Screen"
                };
                let uba_id = self.unique_card_id_with(uba_kind, uba_title, &mut reserved);
                evs.push(BoardEvent::CardAdded {
                    id: Some(uba_id),
                    slc: Some(slc),
                    band: Some("uba".to_string()),
                    lane: Some(usr_lane),
                    kind: Some(uba_kind.to_string()),
                    title: uba_title.to_string(),
                    props: Vec::new(),
                    collections: Vec::new(),
                    wire: if uba_kind == "scr" {
                        heading_wire
                    } else {
                        None
                    },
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
        let insert_at = at.unwrap_or(self.state.slices + 1);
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
        });
        cx.notify();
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
        ar.scroll_y = tape.step_offsets.get(next).copied().unwrap_or(0.0);
        cx.notify();
    }

    fn scroll_replay_tape(&mut self, delta_y: f32, cx: &mut Context<Self>) {
        let Some(ar) = &mut self.active_replay else {
            return;
        };
        let Some(tape) = self.layout.rmo_tapes.get(&ar.rmo_card_idx) else {
            return;
        };
        let max_y = tape.max_y();
        ar.scroll_y = (ar.scroll_y + delta_y).clamp(0.0, max_y);
        ar.step_idx = tape.step_at_y(ar.scroll_y);
        cx.notify();
    }

    /// Computes active highlight bitsets for O(1) repaint:
    /// 1. Floating RMO scrubber active step takes priority (precomputed bitset!)
    /// 2. Locked or hovered card highlights direct connected joins & endpoints.
    fn current_highlight(&self) -> HighlightFilter {
        if let Some(ar) = &self.active_replay
            && let Some(fam) = self.replay_index.get(ar.rmo_card_idx)
            && let Some(st) = fam.steps.get(ar.step_idx)
        {
            return HighlightFilter {
                active: true,
                focus_fade: self.focus_fade,
                active_joins: st.active_joins.clone(),
                active_cards: st.active_cards.clone(),
            };
        }

        if let Some(target_idx) = self.lock_card_idx.or(self.hover_card_idx)
            && let Some(target) = self.state.cards.get(target_idx)
        {
            let mut active_cards = BitSet::with_capacity(self.state.cards.len());
            let mut active_joins = BitSet::with_capacity(self.state.joins.len());
            active_cards.set(target_idx);
            for (j_idx, j) in self.state.joins.iter().enumerate() {
                if j.from_id == target.id || j.to_id == target.id {
                    active_joins.set(j_idx);
                    if let Some(&fi) = self.state.card_by_id.get(&j.from_id) {
                        active_cards.set(fi);
                    }
                    if let Some(&ti) = self.state.card_by_id.get(&j.to_id) {
                        active_cards.set(ti);
                    }
                }
            }
            return HighlightFilter {
                active: true,
                focus_fade: self.focus_fade,
                active_joins,
                active_cards,
            };
        }

        HighlightFilter {
            active: false,
            focus_fade: self.focus_fade,
            active_joins: BitSet::default(),
            active_cards: BitSet::default(),
        }
    }

    fn render_card(&self, card_idx: usize, filter: &HighlightFilter, cx: &mut Context<Self>) -> AnyElement {
        let card: &Card = &self.state.cards[card_idx];
        let rect = self.layout.card_rects[card_idx];
        let s_scale = self.config.scale;
        let has_replay = card.kind == "rmo" && self.replay_index.get(card_idx).is_some();
        let is_replaying = self
            .active_replay
            .as_ref()
            .is_some_and(|r| r.rmo_card_idx == card_idx);
        let is_locked = self.lock_card_idx == Some(card_idx);

        let opacity = if filter.active && !filter.active_cards.contains(card_idx) {
            self.focus_fade
        } else {
            1.0
        };

        let (hdr_bg, body_bg) = card_colors(&card.kind);
        let title_sz = (13.0 * s_scale).clamp(9.0, 20.0);
        let prop_sz = (11.5 * s_scale).clamp(8.5, 17.0);

        let mut card_div = div()
            .id(("emd-card", card_idx))
            .w(px(rect.w))
            .rounded(px(7.0))
            .bg(body_bg)
            .border_1()
            .border_color(if is_locked || is_replaying {
                rgb(0x0055ff)
            } else {
                border_subtle().into()
            })
            .shadow_sm()
            .opacity(opacity)
            .overflow_hidden()
            .on_hover(cx.listener(move |this, hovered, _window, cx| {
                if *hovered {
                    this.hover_card_idx = Some(card_idx);
                } else if this.hover_card_idx == Some(card_idx) {
                    this.hover_card_idx = None;
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _window, cx| {
                    cx.stop_propagation();
                    if this.lock_card_idx == Some(card_idx) {
                        this.lock_card_idx = None;
                    } else {
                        this.lock_card_idx = Some(card_idx);
                    }
                    cx.notify();
                }),
            );

        // Card Header
        let cid_for_edit = card.id.clone();
        let title_target = EditTarget::CardTitle(cid_for_edit.clone());
        let title_draft = self
            .inline_draft_for(&title_target)
            .map(|d| format!("{d}|"));
        let cur_title = card.title.clone();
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
                    .when(title_draft.is_some(), |d| {
                        d.px(px(4.0))
                            .py(px(1.0))
                            .rounded(px(3.0))
                            .bg(rgb(0xffffff))
                            .border_1()
                            .border_color(rgb(0x2563eb))
                    })
                    .when(self.editing, |d| {
                        let tgt = title_target.clone();
                        let val = cur_title.clone();
                        d.cursor_text().on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.focus_handle.focus(window, cx);
                                this.start_inline_edit(tgt.clone(), val.clone(), cx);
                            }),
                        )
                    })
                    .child(title_draft.unwrap_or_else(|| {
                        if cur_title.is_empty() {
                            "(untitled)".to_string()
                        } else {
                            cur_title
                        }
                    })),
            )
            .when(has_replay, |d| {
                d.child(
                    div()
                        .id(("rmo-replay-btn", card_idx))
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded(px(4.0))
                        .bg(if is_replaying {
                            rgb(0x0055ff)
                        } else {
                            rgb(0xffffff)
                        })
                        .border_1()
                        .border_color(hsla(0.0, 0.0, 0.0, 0.16))
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(if is_replaying {
                            rgb(0xffffff)
                        } else {
                            text_primary().into()
                        })
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _window, cx| {
                                cx.stop_propagation();
                                this.open_rmo_replay(card_idx, cx);
                            }),
                        )
                        .child("⟲ Replay"),
                )
            })
            .when(self.editing && card.kind != "scr", |d| {
                let cid = card.id.clone();
                d.child(
                    div()
                        .id(("del-card-btn", card_idx))
                        .px(px(5.0))
                        .rounded(px(99.0))
                        .bg(hsla(0.0, 0.0, 1.0, 0.75))
                        .text_size(px(11.0))
                        .text_color(rgb(0x991b1b))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _window, cx| {
                                cx.stop_propagation();
                                this.append_events(
                                    vec![BoardEvent::CardRemoved {
                                        card_id: cid.clone(),
                                    }],
                                    cx,
                                );
                            }),
                        )
                        .child("×"),
                )
            });

        card_div = card_div.child(header);

        // Card Body
        if card.kind == "pro" {
            card_div = card_div.child(
                div()
                    .p(px(8.0 * s_scale))
                    .flex()
                    .justify_center()
                    .items_center()
                    .text_size(px(22.0 * s_scale))
                    .text_color(text_muted())
                    .child("⚙"),
            );
        } else if card.kind == "scr" {
            if let Some(wire) = &card.wire {
                card_div = card_div.child(
                    div()
                        .p(px(6.0 * s_scale))
                        .child(render_wireframe(wire, s_scale)),
                );
            }
        } else {
            let mut body = div()
                .p(px(7.0 * s_scale))
                .flex()
                .flex_col()
                .gap(px(3.0 * s_scale));

            for p in &card.props {
                body = body.child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .gap(px(8.0))
                        .text_size(px(prop_sz))
                        .child(div().text_color(text_muted()).child(p.name.clone()))
                        .child(
                            div()
                                .font_weight(gpui_kit::FontWeight::BOLD)
                                .text_color(text_primary())
                                .child(p.value.clone()),
                        ),
                );
            }

            for col in &card.collections {
                body = body.child(
                    div()
                        .mt(px(3.0))
                        .p(px(4.0))
                        .rounded(px(4.0))
                        .bg(hsla(0.0, 0.0, 1.0, 0.55))
                        .border_1()
                        .border_color(hsla(0.0, 0.0, 0.0, 0.1))
                        .text_size(px((10.5 * s_scale).clamp(8.0, 15.0)))
                        .text_color(text_primary())
                        .child(format!(
                            "{} [{}] ({} rows)",
                            col.caption,
                            col.headers.join(", "),
                            col.rows.len()
                        )),
                );
            }

            card_div = card_div.child(body);
        }

        card_div.into_any_element()
    }

    fn render_visible_slice_cells(
        &self,
        vis: RangeInclusive<usize>,
        ox: f32,
        oy: f32,
        filter: &HighlightFilter,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let s_scale = self.config.scale;
        let slc_active = |slc: usize| -> bool {
            filter.active
                && self
                    .state
                    .cards
                    .iter()
                    .enumerate()
                    .any(|(i, c)| c.slc == slc && filter.active_cards.contains(i))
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
                            .child(format!("SLC{s}")),
                    )
                    .when(self.editing, |d| {
                        d.child(
                            div()
                                .id(("del-slc", s))
                                .px(px(5.0))
                                .rounded(px(4.0))
                                .bg(rgb(0xfee2e2))
                                .text_size(px(10.5))
                                .text_color(rgb(0x991b1b))
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _window, cx| {
                                        cx.stop_propagation();
                                        this.append_events(
                                            vec![BoardEvent::SliceRemoved { slc: s }],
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

        // UBA rows for visible slices only
        for (u_idx, usr) in self.state.usrs.iter().enumerate() {
            let Some(&uba_y) = self.layout.uba_y.get(u_idx) else {
                continue;
            };
            let Some(&row_h) = self.layout.uba_h.get(u_idx) else {
                continue;
            };
            let row_y = uba_y - oy;
            if row_y + row_h < -40.0 || row_y > self.viewport_h + 40.0 {
                continue;
            }
            for s in vis.clone() {
                let si = s - 1;
                let x = self.layout.col_x[si] - ox;
                let w = self.layout.col_w[si];
                let cards_here = self
                    .layout
                    .cell_cards
                    .get(&(s, 0, usr.lane.clone()))
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let gap_mode = self.layout.corridors.uba_gap_mode(&self.state, s, u_idx);

                let hot_slc = slc_active(s);
                let shaft_alpha = if filter.active && !hot_slc {
                    self.focus_fade
                } else {
                    1.0
                };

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
                    if gap_mode == UbaGapMode::Shaft {
                        cell = cell.child(paint_vertical_gap(row_h, false, false, shaft_alpha, false));
                    }
                } else {
                    cell = cell.pt(px(8.0 * s_scale));
                    for &c_idx in cards_here {
                        cell = cell.child(self.render_card(c_idx, filter, cx));
                    }
                    let used_h: f32 = cards_here
                        .iter()
                        .map(|&ci| self.layout.card_rects[ci].h)
                        .sum::<f32>()
                        + 8.0 * s_scale;
                    let rem_h = (row_h - used_h).max(16.0);
                    match gap_mode {
                        UbaGapMode::ArrowUpShaft => {
                            cell = cell.child(paint_vertical_gap(rem_h, true, false, shaft_alpha, false));
                        }
                        UbaGapMode::Shaft => {
                            cell = cell.child(paint_vertical_gap(rem_h, false, false, shaft_alpha, false));
                        }
                        UbaGapMode::None => {}
                    }
                }
                out.push(cell.into_any_element());
            }
        }

        // MBA row for visible slices only
        let mba_y = self.layout.mba_y - oy;
        let mba_h = self.layout.mba_h;
        if mba_y + mba_h >= -40.0 && mba_y <= self.viewport_h + 40.0 {
            let tile = self.config.tile;
            for s in vis.clone() {
                let si = s - 1;
                let x = self.layout.col_x[si] - ox;
                let w = self.layout.col_w[si];
                let cards_here = self
                    .layout
                    .cell_cards
                    .get(&(s, 1, String::new()))
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let slice_type = self.state.slice_types.get(&s).map(String::as_str);

                if cards_here.is_empty() {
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
                                .bg(rgb(0xf8fafc))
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
                                        .bg(rgb(0xe2e8f0))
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

                let hot_slc = slc_active(s);
                let shaft_alpha = if filter.active && !hot_slc {
                    self.focus_fade
                } else {
                    1.0
                };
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
                cell = cell.child(paint_vertical_gap(tile * 2.0, false, is_com, shaft_alpha, false));
                cell = cell.child(self.render_card(c_idx, filter, cx));

                for m in self.state.maps.iter().filter(|m| m.slc == s) {
                    cell = cell.child(
                        div()
                            .mt(px(3.0))
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(map_bg())
                            .text_size(px((11.0 * s_scale).clamp(8.5, 16.0)))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(map_fg())
                            .child(m.text.clone()),
                    );
                }

                let used_h = tile * 2.0 + self.layout.card_rects[c_idx].h;
                let rem_h = (mba_h - used_h).max(12.0);
                if is_com {
                    cell = cell.child(paint_vertical_gap(rem_h, false, false, shaft_alpha, false));
                }
                out.push(cell.into_any_element());
            }
        }

        // LBA rows for visible slices only
        let tile = self.config.tile;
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
                let x = self.layout.col_x[si] - ox;
                let w = self.layout.col_w[si];
                let cards_here = self
                    .layout
                    .cell_cards
                    .get(&(s, 2, svc.lane.clone()))
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let pass = self.layout.corridors.lba_needs_passthrough(&self.state, s, svc_idx);

                let hot_slc = slc_active(s);
                let shaft_alpha = if filter.active && !hot_slc {
                    self.focus_fade
                } else {
                    1.0
                };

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
                        cell = cell.child(paint_vertical_gap(row_h, false, false, shaft_alpha, false));
                    }
                } else {
                    cell = cell.child(paint_vertical_gap(tile * 2.0, false, true, shaft_alpha, false));
                    for &c_idx in cards_here {
                        cell = cell.child(self.render_card(c_idx, filter, cx));
                    }
                }
                out.push(cell.into_any_element());
            }
        }

        // GWT row (lightweight summary cards for visible slices)
        let gwt_y = self.layout.gwt_y - oy;
        let gwt_h = self.layout.gwt_h;
        if gwt_y + gwt_h >= -40.0 && gwt_y <= self.viewport_h + 40.0 {
            for s in vis {
                let si = s - 1;
                let x = self.layout.col_x[si] - ox;
                let w = self.layout.col_w[si];
                let gwts: Vec<_> = self.state.gwts.iter().filter(|g| g.slc == s).collect();
                if gwts.is_empty() {
                    continue;
                }
                let tl_cards = gwts.into_iter().map(|g| {
                    div()
                        .w(px(w - 16.0))
                        .p(px(6.0))
                        .rounded(px(5.0))
                        .border_1()
                        .border_color(border_subtle())
                        .bg(rgb(0xf8fafc))
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_weight(gpui_kit::FontWeight::BOLD)
                                .text_color(text_muted())
                                .child(if g.is_emd {
                                    format!("EMD GWT ({} cards)", g.cards.len())
                                } else {
                                    format!("GWT ({} cards)", g.cards.len())
                                }),
                        )
                        .children(g.cards.iter().take(3).map(|gc| {
                            let (hdr, _) = card_colors(&gc.kind);
                            div()
                                .px(px(5.0))
                                .py(px(2.0))
                                .rounded(px(3.0))
                                .bg(hdr)
                                .text_size(px(10.5))
                                .text_color(text_primary())
                                .child(format!("{} {}", gc.kind.to_uppercase(), gc.title))
                        }))
                });
                out.push(
                    div()
                        .absolute()
                        .left(px(x + 8.0))
                        .top(px(gwt_y + 6.0))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .children(tl_cards)
                        .into_any_element(),
                );
            }
        }

        out
    }

    fn render_sticky_chrome(
        &self,
        vis: RangeInclusive<usize>,
        ox: f32,
        oy: f32,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let gutter = self.layout.config.lane_gutter;

        // Sticky Top Workflow Bar
        let mut wfl_items: Vec<AnyElement> = Vec::new();
        let mut max_wfl_right = gutter;
        let vis_start = *vis.start();
        let vis_end = *vis.end();
        if !vis.is_empty() {
            for (w_idx, w) in self.state.wfls.iter().enumerate() {
                if w.end < w.start || w.start == 0 || w.end > self.layout.slices {
                    continue;
                }
                if w.end < vis_start || w.start > vis_end {
                    continue;
                }
                let x0 = self.layout.col_x[w.start - 1] - ox;
                let x1 = self.layout.col_x[w.end] - ox;
                let left = x0.max(gutter);
                let width = (x1 - left).max(96.0);
                max_wfl_right = max_wfl_right.max(left + width);
                let w_target = EditTarget::Workflow(w_idx);
                let w_draft = self.inline_draft_for(&w_target).map(|d| format!("{d}|"));
                let w_goal = w.goal.clone();
                let insert_at = w.end + 1;

                wfl_items.push(
                    div()
                        .absolute()
                        .left(px(left))
                        .top(px(16.0))
                        .w(px(width))
                        .h(px(26.0))
                        .border_b_2()
                        .border_color(wfl_blue())
                        .px(px(6.0))
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id(("wfl-goal", w_idx))
                                .text_size(px(12.5))
                                .font_weight(gpui_kit::FontWeight::BOLD)
                                .text_color(text_primary())
                                .when(w_draft.is_some(), |d| {
                                    d.px(px(5.0))
                                        .py(px(1.0))
                                        .rounded(px(4.0))
                                        .bg(rgb(0xffffff))
                                        .border_1()
                                        .border_color(rgb(0x2563eb))
                                })
                                .when(self.editing, |d| {
                                    let tgt = w_target.clone();
                                    let goal_val = w_goal.clone();
                                    d.cursor_text().on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.focus_handle.focus(window, cx);
                                            this.start_inline_edit(
                                                tgt.clone(),
                                                goal_val.clone(),
                                                cx,
                                            );
                                        }),
                                    )
                                })
                                .child(w_draft.unwrap_or(w_goal)),
                        )
                        .when(self.editing, |d| {
                            d.child(
                                div()
                                    .id(("wfl-add-slc", w_idx))
                                    .px(px(6.0))
                                    .py(px(1.0))
                                    .rounded(px(4.0))
                                    .bg(rgb(0xeff6ff))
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
                        })
                        .into_any_element(),
                );
            }
        }

        if self.editing {
            let add_wfl_left = (max_wfl_right + 12.0).max(gutter + 8.0);
            wfl_items.push(
                div()
                    .id("wfl-bar-add")
                    .absolute()
                    .left(px(add_wfl_left))
                    .top(px(15.0))
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .bg(rgb(0x2563eb))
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
                .bg(hsla(0.0, 0.0, 1.0, 0.94))
                .border_b_1()
                .border_color(hsla(0.0, 0.0, 0.0, 0.06))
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
                .bg(hsla(0.0, 0.0, 1.0, 0.94))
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
                let draft = self.inline_draft_for(&target).map(|d| format!("{d}|"));
                let name = u.name.clone();
                let mut chip = div()
                    .id(("usr-chip", i))
                    .absolute()
                    .left(px(10.0))
                    .top(px(y - oy + 10.0))
                    .max_w(px(gutter - 16.0))
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(if draft.is_some() {
                        rgb(0x2563eb).into()
                    } else {
                        border_subtle()
                    })
                    .bg(hsla(0.0, 0.0, 1.0, 0.94))
                    .shadow_sm()
                    .text_size(px(11.5))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(text_primary())
                    .child(draft.unwrap_or_else(|| name.clone()));
                if self.editing {
                    chip = chip.cursor_text().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.focus_handle.focus(window, cx);
                            this.start_inline_edit(target.clone(), name.clone(), cx);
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
                let draft = self.inline_draft_for(&target).map(|d| format!("{d}|"));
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
                    .border_color(if draft.is_some() {
                        rgb(0x2563eb).into()
                    } else {
                        border_subtle()
                    })
                    .bg(hsla(0.0, 0.0, 1.0, 0.94))
                    .shadow_sm()
                    .text_size(px(11.5))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(text_primary())
                    .child(draft.unwrap_or_else(|| name.clone()));
                if self.editing {
                    chip = chip.cursor_text().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.focus_handle.focus(window, cx);
                            this.start_inline_edit(target.clone(), name.clone(), cx);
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

    fn render_hud(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();

        // Top-left toolbar (Settings / History / Edit / Add)
        let btn = |id: (&'static str, usize), label: String, active: bool| {
            div()
                .id(id)
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(if active {
                    rgb(0x0055ff)
                } else {
                    border_subtle().into()
                })
                .bg(if active {
                    rgb(0xe8f0ff)
                } else {
                    rgb(0xffffff)
                })
                .shadow_sm()
                .text_size(px(12.0))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(if active {
                    rgb(0x0055ff)
                } else {
                    text_primary().into()
                })
                .cursor_pointer()
                .child(label)
        };

        let toolbar = div()
            .absolute()
            .left(px(8.0))
            .top(px(10.0))
            .flex()
            .flex_row()
            .gap(px(4.0))
            .child(
                btn(("hud-settings", 1), "⚙".to_string(), self.settings_open)
                    .px(px(7.0))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.settings_open = !this.settings_open;
                            this.history_open = false;
                            cx.notify();
                        }),
                    ),
            )
            .child(
                btn(("hud-history", 2), format!("🕒 {}/{}", self.cursor, self.log.len()), self.history_open)
                    .px(px(7.0))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.history_open = !this.history_open;
                            this.settings_open = false;
                            cx.notify();
                        }),
                    ),
            )
            .child(
                btn(
                    ("hud-edit", 3),
                    if self.editing { "✎".to_string() } else { "✎ Edit".to_string() },
                    self.editing,
                )
                .px(px(7.0))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.focus_handle.focus(window, cx);
                        this.editing = !this.editing;
                        if !this.editing {
                            this.commit_inline_edit(cx);
                        }
                        cx.notify();
                    }),
                ),
            );
        out.push(toolbar.into_any_element());

        if self.editing {
            let authoring_bar = div()
                .absolute()
                .right(px(12.0))
                .bottom(px(10.0))
                .p(px(5.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(border_subtle())
                .bg(hsla(0.0, 0.0, 1.0, 0.96))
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
                        .bg(rgb(0x2563eb))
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
                    .bg(hsla(0.0, 0.0, 1.0, 0.96))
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

        // Event-log scrubber popover (uses EventLog 64-event checkpoints!)
        if self.history_open {
            let max_c = self.log.len();
            let ev_desc = if self.cursor == 0 {
                "Initial empty board".to_string()
            } else {
                describe_event(&self.log.events()[self.cursor - 1])
            };
            let pop = deferred(
                div()
                    .absolute()
                    .left(px(10.0))
                    .top(px(42.0))
                    .w(px(300.0))
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(rgb(0x94a3b8))
                    .bg(rgb(0xffffff))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .child("Event-Sourced History"),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(text_muted())
                            .child(format!("Step {} of {} · {}", self.cursor, max_c, ev_desc)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .child(
                                btn(("hist-start", 1), "|◀ Start".into(), false).on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.scrub_to(0, cx);
                                    }),
                                ),
                            )
                            .child(
                                btn(("hist-prev", 2), "◀ -1".into(), false).on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.scrub_to(this.cursor.saturating_sub(1), cx);
                                    }),
                                ),
                            )
                            .child(
                                btn(("hist-next", 3), "+1 ▶".into(), false).on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.scrub_to(this.cursor + 1, cx);
                                    }),
                                ),
                            )
                            .child(
                                btn(("hist-end", 4), "End ▶|".into(), false).on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.scrub_to(max_c, cx);
                                    }),
                                ),
                            ),
                    ),
            )
            .with_priority(15);
            out.push(pop.into_any_element());
        }

        // Settings popover (Scale zoom & focus fade)
        if self.settings_open {
            let pop = deferred(
                div()
                    .absolute()
                    .left(px(10.0))
                    .top(px(42.0))
                    .w(px(260.0))
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(rgb(0x94a3b8))
                    .bg(rgb(0xffffff))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .child("Board Display"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .child(format!("Scale: {:.0}%", self.config.scale * 100.0)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(4.0))
                                    .child(
                                        btn(("scale-down", 1), "−".into(), false).on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.config.scale = (this.config.scale - 0.1).max(0.3);
                                                this.recompute_layout();
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        btn(("scale-reset", 2), "100%".into(), false).on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.config.scale = 1.0;
                                                this.recompute_layout();
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        btn(("scale-up", 3), "+".into(), false).on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.config.scale = (this.config.scale + 0.1).min(2.5);
                                                this.recompute_layout();
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            ),
                    ),
            )
            .with_priority(15);
            out.push(pop.into_any_element());
        }

        // Bottom-left flat-file store & telemetry badge
        let vis = self.layout.visible_slices(self.scroll_x, self.viewport_w);
        let vis_count = if vis.is_empty() {
            0
        } else {
            *vis.end() - *vis.start() + 1
        };
        let status = div()
            .absolute()
            .left(px(10.0))
            .bottom(px(10.0))
            .px(px(10.0))
            .py(px(5.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(border_subtle())
            .bg(hsla(0.0, 0.0, 1.0, 0.92))
            .shadow_sm()
            .text_size(px(11.0))
            .text_color(text_muted())
            .child(format!(
                "{} · {}/{} slices culled · {} events · layout {}µs · store: {}",
                self.state.title,
                vis_count,
                self.state.slices,
                self.log.len(),
                self.last_layout_us,
                self.store_label,
            ));
        out.push(status.into_any_element());

        out
    }
}

impl Focusable for EmdBoardView {
    fn focus_handle(&self, _cx: &gpui_kit::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for EmdBoardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vp = window.viewport_size();
        self.viewport_w = f32::from(vp.width).max(320.0);
        self.viewport_h = f32::from(vp.height).max(240.0);
        self.clamp_scroll();

        let vis = self.layout.visible_slices(self.scroll_x, self.viewport_w);
        let filter = self.current_highlight();
        let ox = self.scroll_x;
        let oy = self.scroll_y;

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

        let mut slice_elements =
            self.render_visible_slice_cells(vis.clone(), ox, oy, &filter, cx);

        // Dual-band connector GPU canvases (strictly clipped to [vis_x0, vis_x1])
        let band_w = (vis_x1 - vis_x0).max(1.0);
        if self.layout.slices > 0 {
            let upper_el = div()
                .absolute()
                .left(px(vis_x0 - ox))
                .top(px(self.layout.upper_conn_y - oy))
                .child(paint_band_canvas(
                    self.layout.upper_band.clone(),
                    vis_x0,
                    vis_x0,
                    vis_x1,
                    band_w,
                    filter.clone(),
                ))
                .into_any_element();
            let lower_el = div()
                .absolute()
                .left(px(vis_x0 - ox))
                .top(px(self.layout.lower_conn_y - oy))
                .child(paint_band_canvas(
                    self.layout.lower_band.clone(),
                    vis_x0,
                    vis_x0,
                    vis_x1,
                    band_w,
                    filter.clone(),
                ))
                .into_any_element();
            slice_elements.push(upper_el);
            slice_elements.push(lower_el);
        }

        let sticky = self.render_sticky_chrome(vis, ox, oy, cx);
        let hud = self.render_hud(cx);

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
                |this, step_idx, _w, cx| this.seek_replay_step(step_idx, cx),
                |this, dy, _w, cx| this.scroll_replay_tape(dy, cx),
                |this, _w, cx| {
                    this.active_replay = None;
                    cx.notify();
                },
            ))
        });

        div()
            .id("emd-root-viewport")
            .track_focus(&self.focus_handle)
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(board_bg())
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _window, cx| {
                let (dx, dy) = match ev.delta {
                    ScrollDelta::Pixels(p) => (-f32::from(p.x), -f32::from(p.y)),
                    ScrollDelta::Lines(l) => (-l.x * 48.0, -l.y * 48.0),
                };
                if ev.modifiers.control {
                    let zoom = if dy < 0.0 { 0.08 } else { -0.08 };
                    this.config.scale = (this.config.scale + zoom).clamp(0.3, 2.5);
                    this.recompute_layout();
                } else if ev.modifiers.shift {
                    this.scroll_x += dy;
                    this.clamp_scroll();
                } else {
                    this.scroll_x += dx;
                    this.scroll_y += dy;
                    this.clamp_scroll();
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.focus_handle.focus(window, cx);
                    if this.inline_edit.is_some() {
                        this.commit_inline_edit(cx);
                    }
                    this.lock_card_idx = None;
                    this.active_replay = None;
                    this.history_open = false;
                    this.settings_open = false;
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| {
                let key = ev.keystroke.key.as_str();
                if this.inline_edit.is_some() {
                    match key {
                        "enter" | "tab" => this.commit_inline_edit(cx),
                        "escape" => this.cancel_inline_edit(cx),
                        "backspace" => {
                            if let Some(edit) = &mut this.inline_edit {
                                edit.draft.pop();
                                cx.notify();
                            }
                        }
                        "space" => {
                            if !ev.keystroke.modifiers.control && !ev.keystroke.modifiers.alt
                                && let Some(edit) = &mut this.inline_edit
                            {
                                edit.draft.push(' ');
                                cx.notify();
                            }
                        }
                        _ => {
                            if !ev.keystroke.modifiers.control
                                && !ev.keystroke.modifiers.alt
                                && let Some(ch) = &ev.keystroke.key_char
                                && ch.chars().all(|c| !c.is_control())
                                && let Some(edit) = &mut this.inline_edit
                            {
                                edit.draft.push_str(ch);
                                cx.notify();
                            }
                        }
                    }
                    return;
                }
                match key {
                    "escape" => {
                        this.active_replay = None;
                        this.lock_card_idx = None;
                        this.history_open = false;
                        this.settings_open = false;
                        cx.notify();
                    }
                    "up" => {
                        if let Some(ar) = &this.active_replay {
                            let next = ar.step_idx.saturating_sub(1);
                            this.seek_replay_step(next, cx);
                        }
                    }
                    "down" => {
                        if let Some(ar) = &this.active_replay {
                            let next = ar.step_idx + 1;
                            this.seek_replay_step(next, cx);
                        }
                    }
                    "z" if ev.keystroke.modifiers.control && !ev.keystroke.modifiers.shift => {
                        this.scrub_to(this.cursor.saturating_sub(1), cx);
                    }
                    "z" if ev.keystroke.modifiers.control && ev.keystroke.modifiers.shift => {
                        this.scrub_to(this.cursor + 1, cx);
                    }
                    "y" if ev.keystroke.modifiers.control => {
                        this.scrub_to(this.cursor + 1, cx);
                    }
                    "e" if !ev.keystroke.modifiers.control => {
                        this.editing = !this.editing;
                        cx.notify();
                    }
                    _ => {}
                }
            }))
            .children(slice_elements)
            .children(sticky)
            .children(hud)
            .when_some(replay_overlay, |d, el| d.child(el))
    }
}
