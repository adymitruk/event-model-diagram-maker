use crate::modules::ModuleMeta;
use crate::theme::{
    ThemeMode, accent_bg, accent_bg_soft, accent_border, accent_border_soft, accent_fg,
    border_subtle, card_colors, divider_color, err_bg, err_hdr, map_bg, map_fg, popover_border,
    rmo_bg, rmo_hdr, selection_bg, surface_bg, surface_elevated, text_muted, text_primary,
    wfl_blue,
};
use emd_core::{AnalysisIssue, BoardState};
use emd_layout::BoardLayout;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Bounds, Context, Font, FontWeight, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Pixels, Point, Render, ScrollDelta, ScrollEvent, ShapedLine,
    StatefulInteractiveElement, Styled, TextAlign, TextRun, Window, canvas, deferred, div, fill,
    px, size,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const CLIPPED_CUE_PREVIEW_SCALE: f32 = 0.9;

#[derive(Clone)]
pub struct ClippedCueItem {
    pub kind: String,
    pub title: String,
    pub slc_label: String,
    pub props: Vec<emd_core::Prop>,
    pub collections: Vec<emd_core::Collection>,
    pub wireframe: Option<emd_core::WireNode>,
    pub fixed_size: Option<(f32, f32)>,
    pub on_left: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn collect_clipped_cues(
    state: &BoardState,
    layout: &BoardLayout,
    replay_index: &emd_core::RmoReplayIndex,
    join_idxs: &[usize],
    pointer_x: f32,
    scroll_x: f32,
    scroll_y: f32,
    viewport_w: f32,
    viewport_h: f32,
    gutter: f32,
    wfl_h: f32,
) -> Vec<ClippedCueItem> {
    let mut seen_cards = Vec::new();
    for &jid in join_idxs {
        if let Some(j) = state.joins.get(jid) {
            if let Some(&f) = state.card_by_id.get(&j.from_id)
                && !seen_cards.contains(&f)
            {
                seen_cards.push(f);
            }
            if let Some(&t) = state.card_by_id.get(&j.to_id)
                && !seen_cards.contains(&t)
            {
                seen_cards.push(t);
            }
        }
    }

    // For a single EVT -> RMO join, show the RMO snapshot matching that EVT.
    let single_evt_rmo = if join_idxs.len() == 1 {
        state.joins.get(join_idxs[0]).and_then(|j| {
            let f = *state.card_by_id.get(&j.from_id)?;
            let t = *state.card_by_id.get(&j.to_id)?;
            if state.cards.get(f)?.kind == "evt" && state.cards.get(t)?.kind == "rmo" {
                Some((f, t))
            } else {
                None
            }
        })
    } else {
        None
    };

    let mut cues = Vec::new();
    for card_idx in seen_cards {
        let Some(card) = state.cards.get(card_idx) else {
            continue;
        };
        let Some(rect) = layout.card_rects.get(card_idx).copied() else {
            continue;
        };
        let sx0 = rect.x - scroll_x;
        let sx1 = rect.right() - scroll_x;
        let sy0 = rect.y - scroll_y;
        let sy1 = rect.bottom() - scroll_y;

        let fully_visible =
            sx0 >= gutter - 1.0 && sx1 <= viewport_w + 1.0 && sy0 >= wfl_h - 1.0 && sy1 <= viewport_h + 1.0;
        if fully_visible {
            continue;
        }
        let on_left = if sx1 < gutter + 1.0 {
            true
        } else if sx0 > viewport_w - 1.0 {
            false
        } else {
            (sx0 + sx1) * 0.5 < pointer_x
        };
        let title = if card.title.trim().is_empty() {
            card.kind.to_uppercase()
        } else {
            card.title.clone()
        };
        let (props, collections, fixed_size) = if let Some((evt_idx, rmo_idx)) = single_evt_rmo
            && card_idx == rmo_idx
        {
            let full_gwt = emd_core::GwtCard {
                kind: card.kind.clone(),
                title: title.clone(),
                props: card.props.clone(),
                collections: card.collections.clone(),
            };
            let (mut max_w, mut max_h) =
                emd_layout::estimate_gwt_card_size(&full_gwt, CLIPPED_CUE_PREVIEW_SCALE);
            if let Some(fam) = replay_index.get(rmo_idx) {
                for step in &fam.steps {
                    let (sw, sh) = emd_layout::estimate_gwt_card_size(
                        &step.rmo_snapshot,
                        CLIPPED_CUE_PREVIEW_SCALE,
                    );
                    if sw > max_w {
                        max_w = sw;
                    }
                    if sh > max_h {
                        max_h = sh;
                    }
                }
            }
            let (p, c) = if let Some(snap) = replay_index.snapshot_for_evt(rmo_idx, evt_idx, state)
            {
                (snap.props.clone(), snap.collections.clone())
            } else {
                (card.props.clone(), card.collections.clone())
            };
            (p, c, Some((max_w, max_h)))
        } else {
            (card.props.clone(), card.collections.clone(), None)
        };
        cues.push(ClippedCueItem {
            kind: card.kind.clone(),
            title,
            slc_label: state.slice_label(card.slc),
            props,
            collections,
            wireframe: card.wire.clone(),
            fixed_size,
            on_left,
        });
    }
    cues
}

/// Computes the shared top Y for clipped-end preview card stacks so both sides
/// remain top-aligned with the connector while shifting up together when near
/// the bottom of the viewport so tall cards stay on-screen whenever possible.
pub fn clipped_cues_common_top(connector_y: f32, tallest_side_h: f32, viewport_h: f32) -> f32 {
    const MIN_TOP: f32 = 48.0;
    const BOTTOM_PAD: f32 = 12.0;
    let max_top = (viewport_h - BOTTOM_PAD - tallest_side_h).max(MIN_TOP);
    connector_y.clamp(MIN_TOP, max_top)
}

fn estimate_cue_card_size(item: &ClippedCueItem, scale: f32) -> (f32, f32) {
    if let Some((fw, fh)) = item.fixed_size {
        (fw, fh)
    } else if item.kind == "scr" && item.wireframe.is_some() {
        (240.0, 180.0)
    } else {
        let gwt = emd_core::GwtCard {
            kind: item.kind.clone(),
            title: item.title.clone(),
            props: item.props.clone(),
            collections: item.collections.clone(),
        };
        emd_layout::estimate_gwt_card_size(&gwt, scale)
    }
}

pub fn render_clipped_end_cues(
    cues: &[ClippedCueItem],
    pointer_x: f32,
    connector_y: f32,
    avoid_x_range: Option<(f32, f32)>,
    video_games_on: bool,
    viewport_w: f32,
    viewport_h: f32,
) -> Option<AnyElement> {
    if cues.is_empty() {
        return None;
    }
    let left: Vec<&ClippedCueItem> = cues.iter().filter(|c| c.on_left).collect();
    let right: Vec<&ClippedCueItem> = cues.iter().filter(|c| !c.on_left).collect();

    let mut cards: Vec<AnyElement> = Vec::new();
    let stack = 8.0f32;
    let preview_scale = CLIPPED_CUE_PREVIEW_SCALE;

    let left_sizes: Vec<(f32, f32)> = left
        .iter()
        .map(|it| estimate_cue_card_size(it, preview_scale))
        .collect();
    let right_sizes: Vec<(f32, f32)> = right
        .iter()
        .map(|it| estimate_cue_card_size(it, preview_scale))
        .collect();
    let stack_height = |sizes: &[(f32, f32)]| -> f32 {
        if sizes.is_empty() {
            0.0
        } else {
            sizes.iter().map(|&(_, h)| h).sum::<f32>() + stack * (sizes.len() - 1) as f32
        }
    };
    let tallest_side_h = stack_height(&left_sizes).max(stack_height(&right_sizes));
    let base_top = clipped_cues_common_top(connector_y, tallest_side_h, viewport_h);

    for (side_is_left, list, sizes) in [(true, left, left_sizes), (false, right, right_sizes)] {
        if list.is_empty() {
            continue;
        }
        let avail_w = match (side_is_left, avoid_x_range) {
            (true, Some((pop_left, _))) => (pop_left - 18.0).max(160.0),
            (false, Some((_, pop_right))) => (viewport_w - pop_right - 18.0).max(160.0),
            (true, None) => (pointer_x - 24.0).max(160.0),
            (false, None) => (viewport_w - pointer_x - 24.0).max(160.0),
        };
        let mut top = base_top;
        for (item, (nat_w, est_h)) in list.into_iter().zip(sizes.into_iter()) {
            let max_w = avail_w.min(460.0);
            let min_w = 190.0f32.min(max_w);
            let card_w = nat_w.clamp(min_w, max_w);
            let left_px = match (side_is_left, avoid_x_range) {
                (true, Some((pop_left, _))) => (pop_left - 10.0 - card_w).max(8.0),
                (false, Some((_, pop_right))) => (pop_right + 10.0)
                    .min((viewport_w - card_w - 8.0).max(8.0)),
                (true, None) => (pointer_x - 16.0 - card_w).max(8.0),
                (false, None) => (pointer_x + 16.0)
                    .min((viewport_w - card_w - 8.0).max(8.0)),
            };
            let max_card_h = (viewport_h - top - 12.0).max(120.0);
            let (hdr_bg, body_bg) = card_colors(&item.kind);
            let is_light_hdr = matches!(item.kind.as_str(), "scr" | "pro");
            let hdr_fg: gpui_kit::Hsla = if is_light_hdr {
                gpui_kit::rgb(0x1f242d).into()
            } else {
                gpui_kit::rgb(0xffffff).into()
            };
            let hdr_badge_bg: gpui_kit::Hsla = if is_light_hdr {
                gpui_kit::hsla(0.0, 0.0, 0.0, 0.08)
            } else {
                gpui_kit::hsla(0.0, 0.0, 1.0, 0.18)
            };
            let title_text = if side_is_left {
                format!("‹ {}", item.title)
            } else {
                format!("{} ›", item.title)
            };
            let has_body = (item.kind == "scr" && (video_games_on || item.wireframe.is_some()))
                || !item.props.is_empty()
                || !item.collections.is_empty();

            let mut card_div = div()
                .absolute()
                .left(px(left_px))
                .top(px(top))
                .w(px(card_w))
                .when_some(item.fixed_size, |d, (_, fh)| d.h(px(fh.min(max_card_h))))
                .max_h(px(max_card_h))
                .rounded(px(6.0))
                .border_1()
                .border_color(hdr_bg)
                .bg(body_bg)
                .text_color(text_primary())
                .shadow_lg()
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(
                    div()
                        .w_full()
                        .px(px(8.0))
                        .py(px(4.0))
                        .bg(hdr_bg)
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_size(px(11.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(hdr_fg)
                                .truncate()
                                .child(title_text),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .px(px(4.0))
                                .py(px(0.5))
                                .rounded(px(3.0))
                                .bg(hdr_badge_bg)
                                .text_size(px(9.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(hdr_fg)
                                .child(format!("SLC{}", item.slc_label)),
                        ),
                );

            if has_body {
                if item.kind == "scr" && video_games_on {
                    let scene = match &item.wireframe {
                        Some(emd_core::WireNode::GameScene { title, elements }) => {
                            crate::game_scene::render_game_scene_canvas(
                                if title.trim().is_empty() {
                                    &item.title
                                } else {
                                    title
                                },
                                elements,
                                preview_scale,
                            )
                        }
                        _ => crate::game_scene::render_game_scene_canvas(
                            &item.title,
                            &crate::game_scene::default_game_scene_for_title(&item.title),
                            preview_scale,
                        ),
                    };
                    card_div = card_div.child(
                        div()
                            .w_full()
                            .p(px(4.0))
                            .overflow_hidden()
                            .child(scene),
                    );
                } else if item.kind == "scr"
                    && let Some(wf) = &item.wireframe
                {
                    card_div = card_div.child(
                        div()
                            .w_full()
                            .p(px(4.0))
                            .overflow_hidden()
                            .child(crate::wireframe::render_wireframe(wf, preview_scale)),
                    );
                } else {
                    card_div = card_div.child(
                        div()
                            .w_full()
                            .when(item.fixed_size.is_some(), |d| d.flex_1().min_h(px(0.0)))
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .children(crate::rmo_scrubber::render_card_data_body(
                                &item.props,
                                &item.collections,
                                preview_scale,
                            )),
                    );
                }
            }

            cards.push(card_div.into_any_element());
            top = (top + est_h.min(max_card_h) + stack).min((viewport_h - 80.0).max(8.0));
        }
    }

    Some(
        deferred(
            div()
                .absolute()
                .inset_0()
                .text_color(text_primary())
                .children(cards),
        )
        .with_priority(21)
        .into_any_element(),
    )
}

pub fn render_unlock_bar<V: Render + 'static>(
    label: String,
    instance_idx: usize,
    total_instances: usize,
    cx: &mut Context<V>,
    on_step: impl Fn(&mut V, isize, &mut Window, &mut Context<V>) + Copy + 'static,
    on_unlock: impl Fn(&mut V, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let multi = total_instances > 1;
    let display = if multi {
        format!("🔒 {label} ({}/{})", instance_idx + 1, total_instances)
    } else {
        format!("🔒 {label}")
    };

    let bar = div()
        .id("emd-unlock-focus-bar")
        .flex()
        .flex_row()
        .items_center()
        .rounded(px(6.0))
        .border_1()
        .border_color(accent_border_soft())
        .bg(accent_bg())
        .text_color(text_primary())
        .shadow_sm()
        .overflow_hidden()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .when(multi, |d| {
            d.child(
                div()
                    .id("unlock-prev")
                    .px(px(7.0))
                    .py(px(4.0))
                    .border_r_1()
                    .border_color(accent_border_soft())
                    .text_size(px(13.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(wfl_blue())
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            on_step(this, -1, window, cx);
                        }),
                    )
                    .child("‹"),
            )
        })
        .child(
            div()
                .id("unlock-main")
                .px(px(8.0))
                .py(px(4.0))
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(accent_fg())
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        on_unlock(this, window, cx);
                    }),
                )
                .child(display),
        )
        .when(multi, |d| {
            d.child(
                div()
                    .id("unlock-next")
                    .px(px(7.0))
                    .py(px(4.0))
                    .border_l_1()
                    .border_color(accent_border_soft())
                    .text_size(px(13.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(wfl_blue())
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            on_step(this, 1, window, cx);
                        }),
                    )
                    .child("›"),
            )
        });

    bar.into_any_element()
}

pub fn render_help_popover<V: Render + 'static>(
    state: &BoardState,
    event_count: usize,
    viewport_w: f32,
    cx: &mut Context<V>,
    on_close: impl Fn(&mut V, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let swatch = |kind: &'static str, code: &'static str, desc: &'static str| {
        let (hdr, bg) = card_colors(kind);
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .w(px(36.0))
                    .py(px(2.0))
                    .rounded(px(3.0))
                    .border_1()
                    .border_color(hdr)
                    .bg(bg)
                    .flex()
                    .justify_center()
                    .text_size(px(10.0))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(text_primary())
                    .child(code),
            )
            .child(div().text_size(px(11.0)).text_color(text_primary()).child(desc))
    };

    let pop_w = (viewport_w - 16.0).clamp(240.0, 360.0);
    deferred(
        div()
            .id("help-popover")
            .absolute()
            .left(px(if viewport_w < 520.0 { 8.0 } else { 10.0 }))
            .top(px(42.0))
            .w(px(pop_w))
            .p(px(12.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(popover_border())
            .bg(surface_bg())
            .text_color(text_primary())
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .child("About This Board"),
                    )
                    .child(
                        div()
                            .id("help-close")
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(border_subtle())
                            .text_size(px(11.5))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    on_close(this, window, cx);
                                }),
                            )
                            .child("×"),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(text_muted())
                    .child(format!(
                        "{} · {} workflows · {} slices · {} cards · {} joins · {} events",
                        state.title,
                        state.wfls.len(),
                        state.slices,
                        state.cards.len(),
                        state.joins.len(),
                        event_count
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(swatch("com", "COM", "Command — user or processor intent"))
                    .child(swatch("rmo", "RMO", "Read Model — projected query state (clock replays history)"))
                    .child(swatch("evt", "EVT", "Event — immutable fact stored in service lane"))
                    .child(swatch("err", "ERR", "Error — rejected command outcome"))
                    .child(swatch("pro", "PRO", "Processor — automated policy working from a TODO: * RMO"))
                    .child(swatch("scr", "SCR", "Screen — UI wireframe in a user lane"))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .w(px(36.0))
                                    .py(px(2.0))
                                    .rounded(px(3.0))
                                    .border_1()
                                    .border_color(map_fg())
                                    .bg(map_bg())
                                    .flex()
                                    .justify_center()
                                    .text_size(px(10.0))
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .text_color(map_fg())
                                    .child("MAP"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(text_primary())
                                    .child("Mapping note — property translation across joins"),
                            ),
                    ),
            )
            .child(
                div()
                    .border_t_1()
                    .border_color(border_subtle())
                    .pt(px(6.0))
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .text_size(px(11.0))
                    .text_color(text_primary())
                    .child("• Hover or click cards, property rows, table cells, or MAP notes to trace values across slices.")
                    .child("• Locked highlights show a top-right padlock bar with ‹ › to step across matching instances.")
                    .child("• Hover a connector to reveal off-screen endpoints; click a connector to pan its clipped end into view.")
                    .child("• Click the clock icon on an RMO to scrub its projection step-by-step.")
                    .child("• Optional capabilities live in Settings → Modules; click ? beside any module to see what it does.")
                    .child("• Drag canvas, use scrollbars, arrow keys, or Scroll / Shift+Scroll to pan · Ctrl+Scroll to zoom · Esc closes."),
            ),
    )
    .with_priority(22)
    .into_any_element()
}

pub const AST_GUTTER_W: f32 = 42.0;
pub const AST_PAD_X: f32 = 8.0;
pub const AST_PAD_Y: f32 = 6.0;
pub const AST_LINE_H: f32 = 18.0;
pub const AST_FONT_SIZE: f32 = 11.5;

#[derive(Clone)]
pub struct AstViewerState {
    pub scroll_y: f32,
    pub scroll_x: f32,
    pub sel_anchor: Option<(usize, usize)>,
    pub sel_head: Option<(usize, usize)>,
    pub selecting: bool,
    pub max_line_px: Rc<Cell<f32>>,
    pub viewport_rect: Rc<Cell<(f32, f32, f32, f32)>>,
    pub shaped_lines: Rc<RefCell<Vec<(usize, ShapedLine)>>>,
}

impl Default for AstViewerState {
    fn default() -> Self {
        Self {
            scroll_y: 0.0,
            scroll_x: 0.0,
            sel_anchor: None,
            sel_head: None,
            selecting: false,
            max_line_px: Rc::new(Cell::new(0.0)),
            viewport_rect: Rc::new(Cell::new((0.0, 0.0, 560.0, 360.0))),
            shaped_lines: Rc::new(RefCell::new(Vec::new())),
        }
    }
}

fn clamp_char_boundary(s: &str, idx: usize) -> usize {
    let mut b = idx.min(s.len());
    while b > 0 && !s.is_char_boundary(b) {
        b -= 1;
    }
    b
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

pub fn word_bounds_at(line: &str, byte: usize) -> (usize, usize) {
    let len = line.len();
    if len == 0 {
        return (0, 0);
    }
    let bytes = line.as_bytes();
    let mut idx = clamp_char_boundary(line, byte);
    if idx == len {
        idx = idx.saturating_sub(1);
    }
    if !is_word_byte(bytes[idx]) {
        return (idx, (idx + 1).min(len));
    }
    let mut start = idx;
    while start > 0 && is_word_byte(bytes[start - 1]) {
        start -= 1;
    }
    let mut end = idx + 1;
    while end < len && is_word_byte(bytes[end]) {
        end += 1;
    }
    (clamp_char_boundary(line, start), clamp_char_boundary(line, end))
}

impl AstViewerState {
    pub fn clamp_scroll(&mut self, line_count: usize) {
        let (_, _, vw, vh) = self.viewport_rect.get();
        let content_h = (line_count as f32) * AST_LINE_H + AST_PAD_Y * 2.0;
        let max_y = (content_h - vh).max(0.0);
        self.scroll_y = self.scroll_y.clamp(0.0, max_y);

        let content_w = self.max_line_px.get() + AST_GUTTER_W + AST_PAD_X * 2.0 + 16.0;
        let max_x = (content_w - vw).max(0.0);
        self.scroll_x = self.scroll_x.clamp(0.0, max_x);
    }

    pub fn ordered_selection(&self) -> Option<((usize, usize), (usize, usize))> {
        let a = self.sel_anchor?;
        let b = self.sel_head?;
        if a <= b { Some((a, b)) } else { Some((b, a)) }
    }

    pub fn has_non_empty_selection(&self) -> bool {
        matches!(self.ordered_selection(), Some((a, b)) if a != b)
    }

    pub fn select_all(&mut self, markdown: &str) {
        let lines: Vec<&str> = markdown.split('\n').collect();
        if lines.is_empty() {
            self.sel_anchor = None;
            self.sel_head = None;
            return;
        }
        let last_row = lines.len() - 1;
        let last_col = lines[last_row].len();
        self.sel_anchor = Some((0, 0));
        self.sel_head = Some((last_row, last_col));
    }

    pub fn extract_selected_text(&self, markdown: &str) -> Option<String> {
        let ((s_row, s_col), (e_row, e_col)) = self.ordered_selection()?;
        if (s_row, s_col) == (e_row, e_col) {
            return None;
        }
        let lines: Vec<&str> = markdown.split('\n').collect();
        if s_row >= lines.len() {
            return None;
        }
        let e_row = e_row.min(lines.len() - 1);
        if s_row == e_row {
            let line = lines[s_row];
            let a = clamp_char_boundary(line, s_col);
            let b = clamp_char_boundary(line, e_col);
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            return Some(line[lo..hi].to_string());
        }
        let mut out = String::new();
        let first = lines[s_row];
        out.push_str(&first[clamp_char_boundary(first, s_col)..]);
        for row in (s_row + 1)..e_row {
            out.push('\n');
            out.push_str(lines[row]);
        }
        out.push('\n');
        let last = lines[e_row];
        out.push_str(&last[..clamp_char_boundary(last, e_col)]);
        Some(out)
    }

    pub fn hit_test(&self, win_x: f32, win_y: f32, markdown: &str) -> (usize, usize) {
        let (vx, vy, _vw, _vh) = self.viewport_rect.get();
        let lines: Vec<&str> = markdown.split('\n').collect();
        if lines.is_empty() {
            return (0, 0);
        }
        let row_f = (win_y - vy - AST_PAD_Y + self.scroll_y) / AST_LINE_H;
        let row = (row_f.floor() as isize).clamp(0, lines.len() as isize - 1) as usize;
        let local_x = (win_x - (vx + AST_GUTTER_W + AST_PAD_X - self.scroll_x)).max(0.0);
        let shaped_ref = self.shaped_lines.borrow();
        let col = if let Some((_, shaped)) = shaped_ref.iter().find(|(idx, _)| *idx == row) {
            clamp_char_boundary(lines[row], shaped.closest_index_for_x(px(local_x)))
        } else {
            let char_approx = (local_x / 6.9).round().max(0.0) as usize;
            let byte = lines[row]
                .char_indices()
                .nth(char_approx)
                .map(|(i, _)| i)
                .unwrap_or(lines[row].len());
            clamp_char_boundary(lines[row], byte)
        };
        (row, col)
    }
}

pub enum AstAction {
    Scroll { dx: f32, dy: f32 },
    StartSelect { win_x: f32, win_y: f32, click_count: usize, shift: bool },
    CopySelection,
    CopyAll,
    ExportMarkdown,
    Close,
}

pub fn render_ast_popover<V: Render + 'static>(
    markdown: String,
    ast: &AstViewerState,
    viewport_w: f32,
    viewport_h: f32,
    native_export_enabled: bool,
    cx: &mut Context<V>,
    on_action: impl Fn(&mut V, AstAction, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let lines: Vec<String> = markdown.split('\n').map(ToOwned::to_owned).collect();
    let line_count = lines.len();
    let has_sel = ast.has_non_empty_selection();
    let vp_h = (viewport_h - 150.0).clamp(240.0, 540.0);
    let scroll_y = ast.scroll_y;
    let scroll_x = ast.scroll_x;
    let selection = ast.ordered_selection();
    let viewport_rect_cell = ast.viewport_rect.clone();
    let shaped_cache = ast.shaped_lines.clone();
    let max_line_cell = ast.max_line_px.clone();

    let fg_text = text_primary();
    let fg_muted = text_muted();
    let gutter_bg = surface_elevated();
    let rule_col = border_subtle();
    let sel_bg = selection_bg();
    let thumb_col = popover_border();

    let code_canvas = canvas(
        move |bounds: Bounds<Pixels>, window: &mut Window, _cx| {
            let vx = f32::from(bounds.origin.x);
            let vy = f32::from(bounds.origin.y);
            let vw = f32::from(bounds.size.width).max(1.0);
            let vh = f32::from(bounds.size.height).max(1.0);
            viewport_rect_cell.set((vx, vy, vw, vh));

            let base_font = window.text_style().font();
            let mono_font = Font {
                family: "monospace".into(),
                ..base_font
            };

            let first = ((scroll_y - AST_PAD_Y) / AST_LINE_H).floor().max(0.0) as usize;
            let last = (((scroll_y + vh - AST_PAD_Y) / AST_LINE_H).ceil().max(0.0) as usize)
                .min(lines.len().saturating_sub(1));

            let mut max_w = max_line_cell.get();
            let mut shaped_vis = Vec::with_capacity(last.saturating_sub(first) + 1);
            let mut shaped_nums = Vec::with_capacity(last.saturating_sub(first) + 1);

            if !lines.is_empty() && first <= last {
                for row in first..=last {
                    let line_str = &lines[row];
                    let run = TextRun {
                        len: line_str.len(),
                        font: mono_font.clone(),
                        color: fg_text,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let shaped = window.text_system().shape_line(
                        line_str.clone().into(),
                        px(AST_FONT_SIZE),
                        &[run],
                        None,
                    );
                    max_w = max_w.max(f32::from(shaped.width));
                    shaped_vis.push((row, shaped));

                    let num_s = format!("{:>4}", row + 1);
                    let num_run = TextRun {
                        len: num_s.len(),
                        font: mono_font.clone(),
                        color: fg_muted,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let num_shaped = window.text_system().shape_line(
                        num_s.into(),
                        px(10.5),
                        &[num_run],
                        None,
                    );
                    shaped_nums.push((row, num_shaped));
                }
            }
            max_line_cell.set(max_w);
            *shaped_cache.borrow_mut() = shaped_vis.clone();
            (shaped_vis, shaped_nums)
        },
        move |bounds: Bounds<Pixels>, (shaped_vis, shaped_nums), window: &mut Window, cx| {
            let vx = f32::from(bounds.origin.x);
            let vy = f32::from(bounds.origin.y);
            let vw = f32::from(bounds.size.width);
            let vh = f32::from(bounds.size.height);

            let code_x = vx + AST_GUTTER_W + AST_PAD_X - scroll_x;

            // Selection highlights behind text
            if let Some(((s_row, s_col), (e_row, e_col))) = selection
                && (s_row, s_col) != (e_row, e_col)
            {
                for (row, shaped) in &shaped_vis {
                    if *row < s_row || *row > e_row {
                        continue;
                    }
                    let y = vy + AST_PAD_Y + (*row as f32) * AST_LINE_H - scroll_y;
                    let start_x = if *row == s_row {
                        code_x + f32::from(shaped.x_for_index(s_col))
                    } else {
                        code_x
                    };
                    let end_x = if *row == e_row {
                        code_x + f32::from(shaped.x_for_index(e_col))
                    } else {
                        code_x + f32::from(shaped.width).max(6.0) + 6.0
                    };
                    let clamped_x0 = start_x.max(vx + AST_GUTTER_W + 1.0);
                    let clamped_x1 = end_x.min(vx + vw - 6.0);
                    if clamped_x1 > clamped_x0 {
                        window.paint_quad(fill(
                            Bounds {
                                origin: Point::new(px(clamped_x0), px(y)),
                                size: size(px(clamped_x1 - clamped_x0), px(AST_LINE_H)),
                            },
                            sel_bg,
                        ));
                    }
                }
            }

            // Code lines first so any horizontally-scrolled overflow gets covered by the opaque gutter
            for (row, shaped) in &shaped_vis {
                let y = vy + AST_PAD_Y + (*row as f32) * AST_LINE_H - scroll_y;
                if y + AST_LINE_H < vy || y > vy + vh {
                    continue;
                }
                let _ = shaped.paint(
                    Point::new(px(code_x), px(y)),
                    px(AST_LINE_H),
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }

            // Opaque gutter background + separator + line numbers on top
            window.paint_quad(fill(
                Bounds {
                    origin: Point::new(px(vx), px(vy)),
                    size: size(px(AST_GUTTER_W), px(vh)),
                },
                gutter_bg,
            ));
            window.paint_quad(fill(
                Bounds {
                    origin: Point::new(px(vx + AST_GUTTER_W), px(vy)),
                    size: size(px(1.0), px(vh)),
                },
                rule_col,
            ));
            for (row, num_shaped) in &shaped_nums {
                let y = vy + AST_PAD_Y + (*row as f32) * AST_LINE_H - scroll_y;
                if y + AST_LINE_H < vy || y > vy + vh {
                    continue;
                }
                let _ = num_shaped.paint(
                    Point::new(px(vx + 4.0), px(y + 1.0)),
                    px(AST_LINE_H),
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }

            // Vertical scrollbar thumb
            let total_h = (line_count as f32) * AST_LINE_H + AST_PAD_Y * 2.0;
            if total_h > vh + 1.0 {
                let track_h = (vh - 8.0).max(20.0);
                let thumb_h = ((vh / total_h) * track_h).clamp(24.0, track_h);
                let frac = (scroll_y / (total_h - vh)).clamp(0.0, 1.0);
                let thumb_y = vy + 4.0 + frac * (track_h - thumb_h);
                window.paint_quad(fill(
                    Bounds {
                        origin: Point::new(px(vx + vw - 6.0), px(thumb_y)),
                        size: size(px(4.0), px(thumb_h)),
                    },
                    thumb_col,
                ));
            }
        },
    )
    .size_full();

    let ast_pop_w = (viewport_w - 16.0).clamp(260.0, 620.0);
    deferred(
        div()
            .id("ast-popover")
            .absolute()
            .left(px(if viewport_w < 520.0 { 8.0 } else { 10.0 }))
            .top(px(42.0))
            .w(px(ast_pop_w))
            .p(px(12.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(popover_border())
            .bg(surface_bg())
            .text_color(text_primary())
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::BOLD)
                                    .child(format!("EMD AST Markdown ({line_count} lines)")),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(text_muted())
                                    .child("Scroll · Drag or double-click to select · Ctrl+C copies · Read-only"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(4.0))
                            .when(has_sel, |d| {
                                d.child(
                                    div()
                                        .id("ast-copy-sel")
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(4.0))
                                        .border_1()
                                        .border_color(accent_border())
                                        .bg(accent_bg())
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(accent_fg())
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                on_action(this, AstAction::CopySelection, window, cx);
                                            }),
                                        )
                                        .child("Copy Selection"),
                                )
                            })
                            .child(
                                div()
                                    .id("ast-copy")
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(accent_border())
                                    .bg(accent_bg())
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(accent_fg())
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            on_action(this, AstAction::CopyAll, window, cx);
                                        }),
                                    )
                                    .child("Copy All"),
                            )
                            .when(native_export_enabled, |d| {
                                d.child(
                                    div()
                                        .id("ast-save-file")
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(4.0))
                                        .border_1()
                                        .border_color(border_subtle())
                                        .bg(surface_bg())
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                on_action(this, AstAction::ExportMarkdown, window, cx);
                                            }),
                                        )
                                        .child("Save EMD.md"),
                                )
                            })
                            .child(
                                div()
                                    .id("ast-close")
                                    .px(px(6.0))
                                    .py(px(3.0))
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(border_subtle())
                                    .bg(surface_bg())
                                    .text_size(px(11.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            on_action(this, AstAction::Close, window, cx);
                                        }),
                                    )
                                    .child("×"),
                            ),
                    ),
            )
            .child(
                div()
                    .id("ast-code-viewport")
                    .relative()
                    .w_full()
                    .h(px(vp_h))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(border_subtle())
                    .bg(surface_bg())
                    .overflow_hidden()
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            on_action(
                                this,
                                AstAction::StartSelect {
                                    win_x: f32::from(ev.position.x),
                                    win_y: f32::from(ev.position.y),
                                    click_count: ev.click_count,
                                    shift: ev.modifiers.shift,
                                },
                                window,
                                cx,
                            );
                        }),
                    )
                    .on_scroll(cx.listener(move |this, ev: &ScrollEvent, window, cx| {
                        cx.stop_propagation();
                        let (mut dx, mut dy) = match ev.delta {
                            ScrollDelta::Pixels(p) => (-f32::from(p.x), -f32::from(p.y)),
                            ScrollDelta::Lines(l) => (-l.x * 28.0, -l.y * 54.0),
                        };
                        if ev.modifiers.shift && dx.abs() < 0.01 {
                            dx = dy;
                            dy = 0.0;
                        }
                        on_action(this, AstAction::Scroll { dx, dy }, window, cx);
                    }))
                    .child(code_canvas),
            ),
    )
    .with_priority(22)
    .into_any_element()
}

pub struct SettingsViewData {
    pub title: String,
    pub store_label: String,
    pub theme_mode: ThemeMode,
    pub scale: f32,
    pub tile: f32,
    pub uba_row_h: f32,
    pub merged_connectors: bool,
    pub focus_fade: f32,
    pub hover_connectors: bool,
    pub hover_values: bool,
    pub hover_cards: bool,
    pub clipped_ends_cue: bool,
    pub hover_delay_ms: u32,
    pub native_export_enabled: bool,
    pub web_studio_enabled: bool,
    pub edit_enabled: bool,
    pub export_enabled: bool,
    pub viewport_w: f32,
    pub viewport_h: f32,
    pub mcp_connected: bool,
    pub modules: Vec<ModuleMeta>,
}

#[derive(Clone, Copy)]
pub enum SettingsAction {
    EditBoardTitle,
    ThemeSet(ThemeMode),
    ScaleDelta(f32),
    ScaleSet(f32),
    TileDelta(f32),
    TileSet(f32),
    UbaRowHDelta(f32),
    UbaRowHSet(f32),
    ToggleMergedConnectors,
    FadeDelta(f32),
    ToggleHoverConnectors,
    ToggleHoverValues,
    ToggleHoverCards,
    ToggleClippedEnds,
    DelayDelta(i32),
    DelaySet(u32),
    ToggleModule(usize),
    ShowModuleHelp(usize),
    ExportMarkdown,
    ExportHtml,
    ExportEventsJson,
    OpenWebSplash,
    ResetBlankBoard,
}

pub fn render_settings_popover<V: Render + 'static>(
    data: SettingsViewData,
    cx: &mut Context<V>,
    on_action: impl Fn(&mut V, SettingsAction, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let small_btn = |id: (&'static str, usize),
                     label: String,
                     active: bool,
                     act: SettingsAction,
                     cx: &mut Context<V>| {
        div()
            .id(id)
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
            .font_weight(FontWeight::SEMIBOLD)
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
                    on_action(this, act, window, cx);
                }),
            )
            .child(label)
    };

    let check_row = |id: (&'static str, usize),
                     label: &'static str,
                     on: bool,
                     act: SettingsAction,
                     cx: &mut Context<V>| {
        div()
            .id(id)
            .px(px(6.0))
            .py(px(3.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(if on {
                accent_border_soft()
            } else {
                border_subtle()
            })
            .bg(if on {
                accent_bg_soft()
            } else {
                surface_bg()
            })
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .text_size(px(11.0))
            .text_color(text_primary())
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    on_action(this, act, window, cx);
                }),
            )
            .child(if on { "☑" } else { "☐" })
            .child(label)
    };

    let b_rename = small_btn(
        ("set-rename-title", 1),
        "Rename".into(),
        false,
        SettingsAction::EditBoardTitle,
        cx,
    );
    let theme_btns: Vec<AnyElement> = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark]
        .into_iter()
        .enumerate()
        .map(|(i, mode)| {
            small_btn(
                ("set-theme", i),
                mode.label().into(),
                data.theme_mode == mode,
                SettingsAction::ThemeSet(mode),
                cx,
            )
            .into_any_element()
        })
        .collect();
    let b_s_dn = small_btn(("scale-dn", 1), "−".into(), false, SettingsAction::ScaleDelta(-0.1), cx);
    let b_s_100 = small_btn(("scale-100", 1), "100%".into(), (data.scale - 1.0).abs() < 0.04, SettingsAction::ScaleSet(1.0), cx);
    let b_s_up = small_btn(("scale-up", 1), "+".into(), false, SettingsAction::ScaleDelta(0.1), cx);

    let b_t_dn = small_btn(("tile-dn", 1), "−".into(), false, SettingsAction::TileDelta(-2.0), cx);
    let b_t_up = small_btn(("tile-up", 1), "+".into(), false, SettingsAction::TileDelta(2.0), cx);
    let t_presets: Vec<AnyElement> = [6u8, 8, 12, 16, 24, 32]
        .into_iter()
        .enumerate()
        .map(|(i, sz)| {
            small_btn(
                ("tile-p", i),
                format!("{sz}px"),
                (data.tile - sz as f32).abs() < 0.6,
                SettingsAction::TileSet(sz as f32),
                cx,
            )
            .into_any_element()
        })
        .collect();

    let b_u_dn = small_btn(("usr-dn", 1), "−".into(), false, SettingsAction::UbaRowHDelta(-4.0), cx);
    let b_u_up = small_btn(("usr-up", 1), "+".into(), false, SettingsAction::UbaRowHDelta(4.0), cx);
    let u_presets: Vec<AnyElement> = [52u16, 72, 96, 120]
        .into_iter()
        .enumerate()
        .map(|(i, sz)| {
            small_btn(
                ("usr-p", i),
                format!("{sz}px"),
                (data.uba_row_h - sz as f32).abs() < 1.5,
                SettingsAction::UbaRowHSet(sz as f32),
                cx,
            )
            .into_any_element()
        })
        .collect();

    let b_f_dn = small_btn(("fade-dn", 1), "−".into(), false, SettingsAction::FadeDelta(-0.05), cx);
    let b_f_up = small_btn(("fade-up", 1), "+".into(), false, SettingsAction::FadeDelta(0.05), cx);

    let chk_merged = check_row(("chk-merged", 5), "Merge connectors", data.merged_connectors, SettingsAction::ToggleMergedConnectors, cx);
    let chk_conn = check_row(("chk-conn", 1), "Connectors", data.hover_connectors, SettingsAction::ToggleHoverConnectors, cx);
    let chk_vals = check_row(("chk-vals", 2), "Values", data.hover_values, SettingsAction::ToggleHoverValues, cx);
    let chk_cards = check_row(("chk-cards", 3), "Cards", data.hover_cards, SettingsAction::ToggleHoverCards, cx);
    let chk_ends = check_row(("chk-ends", 4), "Off-screen ends", data.clipped_ends_cue, SettingsAction::ToggleClippedEnds, cx);

    let b_d_dn = small_btn(("delay-dn", 1), "−".into(), false, SettingsAction::DelayDelta(-250), cx);
    let b_d_up = small_btn(("delay-up", 1), "+".into(), false, SettingsAction::DelayDelta(250), cx);
    let d_presets: Vec<AnyElement> = [(0u32, "0s"), (250, "0.25s"), (500, "0.5s"), (1000, "1s")]
        .into_iter()
        .enumerate()
        .map(|(i, (ms, lbl))| {
            small_btn(
                ("delay-p", i),
                lbl.into(),
                data.hover_delay_ms == ms,
                SettingsAction::DelaySet(ms),
                cx,
            )
            .into_any_element()
        })
        .collect();

    let exp_md = small_btn(("exp-md", 1), "EMD.md".into(), false, SettingsAction::ExportMarkdown, cx);
    let exp_html = small_btn(("exp-html", 2), ".emd.html".into(), false, SettingsAction::ExportHtml, cx);
    let exp_json = small_btn(("exp-json", 3), "events.json".into(), false, SettingsAction::ExportEventsJson, cx);
    let btn_splash = small_btn(("web-splash", 1), "Examples & Tutorial".into(), false, SettingsAction::OpenWebSplash, cx);
    let btn_blank = small_btn(("web-blank", 2), "Blank Board".into(), false, SettingsAction::ResetBlankBoard, cx);

    let name_lookup = |id: &str| -> String {
        data.modules
            .iter()
            .find(|mod_m| mod_m.id == id)
            .map(|mod_m| mod_m.name.clone())
            .unwrap_or_else(|| id.to_string())
    };
    let enabled_lookup = |id: &str| -> bool {
        data.modules
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.enabled)
            .unwrap_or(false)
    };
    let mcp_connected = data.mcp_connected;
    let module_rows: Vec<AnyElement> = data
        .modules
        .iter()
        .enumerate()
        .map(|(idx, m)| {
            let dep_label: Option<String> = if m.dependencies.is_empty() {
                None
            } else {
                let names: Vec<String> = m.dependencies.iter().map(|d| name_lookup(d)).collect();
                Some(format!("Requires {}", names.join(", ")))
            };
            let opt_badges: Vec<(String, bool)> = m
                .optional_dependencies
                .iter()
                .map(|opt_id| (format!("+{}", name_lookup(opt_id)), enabled_lookup(opt_id)))
                .collect();
            div()
                .id(("chk-mod", idx))
                .w_full()
                .px(px(6.0))
                .py(px(4.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(if m.enabled {
                    accent_border_soft()
                } else {
                    border_subtle()
                })
                .bg(if m.enabled {
                    accent_bg_soft()
                } else {
                    surface_bg()
                })
                .flex()
                .flex_col()
                .gap(px(2.0))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        on_action(this, SettingsAction::ToggleModule(idx), window, cx);
                    }),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_row()
                                .items_center()
                                .flex_wrap()
                                .gap(px(4.0))
                                .text_size(px(11.0))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(text_primary())
                                .child(if m.enabled { "☑" } else { "☐" })
                                .child(m.name.clone())
                                .when_some(dep_label, |d, lbl| {
                                    d.child(
                                        div()
                                            .px(px(4.0))
                                            .py(px(0.5))
                                            .rounded(px(3.0))
                                            .bg(surface_elevated())
                                            .border_1()
                                            .border_color(border_subtle())
                                            .text_size(px(9.0))
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .text_color(text_muted())
                                            .child(lbl),
                                    )
                                })
                                .children(opt_badges.into_iter().map(|(lbl, on)| {
                                    div()
                                        .px(px(4.0))
                                        .py(px(0.5))
                                        .rounded(px(3.0))
                                        .border_1()
                                        .border_color(if on { rmo_hdr() } else { border_subtle() })
                                        .bg(if on { rmo_bg() } else { surface_elevated() })
                                        .text_size(px(9.0))
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(if on { text_primary() } else { text_muted() })
                                        .child(lbl)
                                        .into_any_element()
                                }))
                                .when(m.id == "mcp" && m.enabled && mcp_connected, |d| {
                                    d.child(
                                        div()
                                            .px(px(4.0))
                                            .py(px(0.5))
                                            .rounded(px(3.0))
                                            .bg(rmo_bg())
                                            .border_1()
                                            .border_color(rmo_hdr())
                                            .text_size(px(9.0))
                                            .font_weight(gpui_kit::FontWeight::BOLD)
                                            .text_color(text_primary())
                                            .child("Live ●"),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .id(("mod-help", idx))
                                .flex_shrink_0()
                                .w(px(18.0))
                                .h(px(18.0))
                                .rounded(px(9.0))
                                .border_1()
                                .border_color(border_subtle())
                                .bg(surface_bg())
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(10.0))
                                .font_weight(gpui_kit::FontWeight::BOLD)
                                .text_color(text_primary())
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        on_action(
                                            this,
                                            SettingsAction::ShowModuleHelp(idx),
                                            window,
                                            cx,
                                        );
                                    }),
                                )
                                .child("?"),
                        ),
                )
                .when(!m.description.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(9.5))
                            .text_color(text_muted())
                            .child(m.description.clone()),
                    )
                })
                .into_any_element()
        })
        .collect();

    let max_pop_h = (data.viewport_h - 60.0).max(260.0);
    let pop_w = (data.viewport_w - 16.0).clamp(240.0, 320.0);

    deferred(
        div()
            .id("settings-popover")
            .absolute()
            .left(px(if data.viewport_w < 520.0 { 8.0 } else { 10.0 }))
            .top(px(42.0))
            .w(px(pop_w))
            .max_h(px(max_pop_h))
            .overflow_y_scroll()
            .p(px(10.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(popover_border())
            .bg(surface_bg())
            .text_color(text_primary())
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .child(data.title.clone()),
                    )
                    .when(data.edit_enabled, |d| d.child(b_rename)),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(text_muted())
                    .child(format!("Store: {}", data.store_label)),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(div().text_size(px(11.5)).child("Theme"))
                    .child(div().flex().flex_row().gap(px(4.0)).children(theme_btns)),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(div().text_size(px(11.5)).child(format!("Scale: {:.0}%", data.scale * 100.0)))
                    .child(div().flex().flex_row().gap(px(4.0)).child(b_s_dn).child(b_s_100).child(b_s_up)),
            )
            .child(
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
                            .child(div().text_size(px(11.5)).child(format!("Connector tiles: {:.0}px", data.tile)))
                            .child(div().flex().flex_row().gap(px(4.0)).child(b_t_dn).child(b_t_up)),
                    )
                    .child(div().flex().flex_row().flex_wrap().gap(px(4.0)).children(t_presets)),
            )
            .child(div().flex().flex_row().child(chk_merged))
            .child(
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
                            .child(div().text_size(px(11.5)).child(format!("USR lane space: {:.0}px", data.uba_row_h)))
                            .child(div().flex().flex_row().gap(px(4.0)).child(b_u_dn).child(b_u_up)),
                    )
                    .child(div().flex().flex_row().flex_wrap().gap(px(4.0)).children(u_presets)),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(div().text_size(px(11.5)).child(format!("Focus fade: {:.0}%", data.focus_fade * 100.0)))
                    .child(div().flex().flex_row().gap(px(4.0)).child(b_f_dn).child(b_f_up)),
            )
            .child(
                div()
                    .border_t_1()
                    .border_color(divider_color())
                    .pt(px(6.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).child("Hover highlights"))
                    .child(div().flex().flex_row().flex_wrap().gap(px(4.0)).child(chk_conn).child(chk_vals).child(chk_cards).child(chk_ends)),
            )
            .child(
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
                            .child(div().text_size(px(11.5)).child(format!("Hover delay: {:.2}s", data.hover_delay_ms as f32 / 1000.0)))
                            .child(div().flex().flex_row().gap(px(4.0)).child(b_d_dn).child(b_d_up)),
                    )
                    .child(div().flex().flex_row().flex_wrap().gap(px(4.0)).children(d_presets)),
            )
            .when(!module_rows.is_empty(), |d| {
                d.child(
                    div()
                        .border_t_1()
                        .border_color(divider_color())
                        .pt(px(6.0))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).child("Modules"))
                        .child(div().flex().flex_col().gap(px(4.0)).children(module_rows)),
                )
            })
            .when(data.native_export_enabled && data.export_enabled, |d| {
                d.child(
                    div()
                        .border_t_1()
                        .border_color(divider_color())
                        .pt(px(6.0))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).child("Export files"))
                        .child(div().flex().flex_row().flex_wrap().gap(px(4.0)).child(exp_md).child(exp_html).child(exp_json)),
                )
            })
            .when(data.web_studio_enabled, |d| {
                d.child(
                    div()
                        .border_t_1()
                        .border_color(divider_color())
                        .pt(px(6.0))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).child("Workspace"))
                        .child(div().flex().flex_row().flex_wrap().gap(px(4.0)).child(btn_splash).child(btn_blank)),
                )
            }),
    )
    .with_priority(22)
    .into_any_element()
}

#[derive(Clone, Copy)]
pub enum ExportAction {
    CopyLucid,
    SaveLucidZip,
    CopyDrawio,
    SaveDrawio,
    CopyExcalidraw,
    CopyMiroStickies,
    SaveMiroCsv,
    CopyMermaid,
    SaveMermaid,
    CopySvg,
    SaveSvg,
    SavePptx,
    Close,
}

pub fn render_export_popover<V: Render + 'static>(
    native_export_enabled: bool,
    viewport_w: f32,
    cx: &mut Context<V>,
    on_action: impl Fn(&mut V, ExportAction, &mut gpui_kit::Window, &mut Context<V>) + Clone + 'static,
) -> AnyElement {
    let mk_btn = |id: (&'static str, usize), label: &str, primary: bool, act: ExportAction| {
        let cb = on_action.clone();
        div()
            .id(id)
            .px(px(8.0))
            .py(px(3.5))
            .rounded(px(4.0))
            .border_1()
            .border_color(if primary { wfl_blue() } else { border_subtle() })
            .bg(if primary { wfl_blue() } else { surface_bg() })
            .text_size(px(10.5))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(if primary {
                gpui_kit::rgb(0xffffff).into()
            } else {
                text_primary()
            })
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    cb(this, act, window, cx);
                }),
            )
            .child(label.to_string())
    };

    let target_card =
        |title: &str, hint: &str, buttons: Vec<gpui_kit::Stateful<gpui_kit::Div>>| {
            div()
                .p(px(8.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(divider_color())
                .bg(surface_elevated())
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_baseline()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui_kit::FontWeight::BOLD)
                                .text_color(text_primary())
                                .child(title.to_string()),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(text_muted())
                                .child(hint.to_string()),
                        ),
                )
                .child(div().flex().flex_row().flex_wrap().gap(px(5.0)).children(buttons))
        };

    let close_cb = on_action.clone();
    let mut lucid_btns = vec![mk_btn(
        ("exp-act", 1),
        "Copy for Lucidchart",
        true,
        ExportAction::CopyLucid,
    )];
    let mut drawio_btns = vec![mk_btn(("exp-act", 3), "Copy XML", true, ExportAction::CopyDrawio)];
    let mut miro_btns = vec![mk_btn(
        ("exp-act", 6),
        "Copy Stickies TSV",
        true,
        ExportAction::CopyMiroStickies,
    )];
    let mut mmd_btns = vec![
        mk_btn(("exp-act", 8), "Copy Mermaid", true, ExportAction::CopyMermaid),
        mk_btn(("exp-act", 10), "Copy SVG", false, ExportAction::CopySvg),
    ];
    let mut gslides_btns = Vec::new();
    if native_export_enabled {
        lucid_btns.push(mk_btn(("exp-act", 2), "Save .lucid", false, ExportAction::SaveLucidZip));
        lucid_btns.push(mk_btn(("exp-act", 12), "Save .drawio", false, ExportAction::SaveDrawio));
        gslides_btns.push(mk_btn(
            ("exp-act", 13),
            "Google Drawings / Slides (.pptx)",
            true,
            ExportAction::SavePptx,
        ));
        drawio_btns.push(mk_btn(("exp-act", 4), "Save .drawio", false, ExportAction::SaveDrawio));
        miro_btns.push(mk_btn(("exp-act", 7), "Save .csv", false, ExportAction::SaveMiroCsv));
        mmd_btns.push(mk_btn(("exp-act", 9), "Save .mmd", false, ExportAction::SaveMermaid));
        mmd_btns.push(mk_btn(("exp-act", 11), "Save .svg", false, ExportAction::SaveSvg));
    }

    let excalidraw_btns = vec![mk_btn(
        ("exp-act", 5),
        "Copy Excalidraw JSON",
        true,
        ExportAction::CopyExcalidraw,
    )];

    let pop_w = (viewport_w - 16.0).clamp(240.0, 360.0);
    deferred(
        div()
            .id("export-popover")
            .absolute()
            .left(px(if viewport_w < 520.0 { 8.0 } else { 10.0 }))
            .top(px(42.0))
            .w(px(pop_w))
            .p(px(12.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(popover_border())
            .bg(surface_bg())
            .text_color(text_primary())
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .child("Export & Clipboard Formats"),
                    )
                    .child(
                        div()
                            .id("exp-close")
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(border_subtle())
                            .bg(surface_elevated())
                            .text_size(px(10.5))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    close_cb(this, ExportAction::Close, window, cx);
                                }),
                            )
                            .child("×"),
                    ),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(text_muted())
                    .child("Copy native objects directly to clipboard (Ctrl+V onto target canvas) or save files."),
            )
            .child(target_card(
                "Lucidchart",
                "HTML objects / .lucid ZIP",
                lucid_btns,
            ))
            .child(target_card(
                "Google Drawings / Slides",
                "Slides → copy/paste to Drawings",
                gslides_btns,
            ))
            .child(target_card(
                "Miro",
                "Sticky grid TSV / CSV",
                miro_btns,
            ))
            .child(target_card(
                "draw.io / diagrams.net",
                "mxGraph XML / .drawio",
                drawio_btns,
            ))
            .child(target_card(
                "Excalidraw",
                "Clipboard JSON",
                excalidraw_btns,
            ))
            .child(target_card(
                "Mermaid & Vector SVG",
                "Flowchart / SVG",
                mmd_btns,
            )),
    )
    .with_priority(22)
    .into_any_element()
}

pub const MERGE_POPOUT_ROW_H: f32 = 28.0;
pub const MERGE_POPOUT_LIST_PAD: f32 = 4.0;
pub const MERGE_POPOUT_LIST_MAX_H: f32 = 252.0;

/// Compute edge-proximity auto-scroll velocity in px/sec for the merge popout list.
/// Returns negative values near the top edge (scroll up), positive near the bottom
/// edge (scroll down), and `0.0` in the neutral middle zone or outside the list.
pub fn merge_popout_edge_velocity(rel_y: f32, list_h: f32) -> f32 {
    if list_h <= 1.0 {
        return 0.0;
    }
    let edge_zone = (list_h * 0.28).clamp(32.0, 68.0).min(list_h * 0.45);
    const MIN_SPEED: f32 = 45.0;
    const MAX_SPEED: f32 = 460.0;
    if rel_y >= 0.0 && rel_y < edge_zone {
        let t = ((edge_zone - rel_y) / edge_zone).clamp(0.0, 1.0);
        -(MIN_SPEED + (MAX_SPEED - MIN_SPEED) * t * t)
    } else if rel_y > list_h - edge_zone && rel_y <= list_h {
        let t = ((rel_y - (list_h - edge_zone)) / edge_zone).clamp(0.0, 1.0);
        MIN_SPEED + (MAX_SPEED - MIN_SPEED) * t * t
    } else {
        0.0
    }
}

#[derive(Clone)]
pub struct MergePopoutItem {
    pub join_idx: usize,
    pub from_slc: usize,
    pub from_slc_label: String,
    pub from_kind: String,
    pub from_title: String,
    pub to_title: String,
}

pub fn merge_popout_rect(
    anchor: (f32, f32),
    est_h: f32,
    viewport_w: f32,
    viewport_h: f32,
) -> (f32, f32, f32) {
    let pop_w = 320.0f32.min((viewport_w - 24.0).max(200.0));
    const OFFSET_X: f32 = 12.0;
    const ABOVE_LINE_Y: f32 = 12.0;
    let right_space = viewport_w - (anchor.0 + OFFSET_X) - 8.0;
    let left_space = (anchor.0 - OFFSET_X) - 8.0;
    let max_left = (viewport_w - pop_w - 8.0).max(8.0);
    let left_px = if right_space >= pop_w || right_space >= left_space {
        (anchor.0 + OFFSET_X).clamp(8.0, max_left)
    } else {
        (anchor.0 - OFFSET_X - pop_w).clamp(8.0, max_left)
    };
    let top_px = (anchor.1 - ABOVE_LINE_Y).clamp(48.0, (viewport_h - est_h - 12.0).max(48.0));
    (left_px, top_px, pop_w)
}

#[allow(clippy::too_many_arguments)]
pub fn render_merge_popout<V: Render + 'static>(
    items: &[MergePopoutItem],
    hovered_join: Option<usize>,
    anchor: (f32, f32),
    scroll_y: f32,
    popout_rect_out: Rc<Cell<(f32, f32, f32, f32)>>,
    list_bounds_out: (Rc<Cell<f32>>, Rc<Cell<f32>>),
    viewport_w: f32,
    viewport_h: f32,
    cx: &mut Context<V>,
    on_popout_hover: impl Fn(&mut V, bool, &mut Window, &mut Context<V>) + Copy + 'static,
    on_row_hover: impl Fn(&mut V, usize, bool, &mut Window, &mut Context<V>) + Copy + 'static,
    on_row_click: impl Fn(&mut V, usize, &mut Window, &mut Context<V>) + Copy + 'static,
    on_scroll: impl Fn(&mut V, &ScrollEvent, &mut Window, &mut Context<V>) + Copy + 'static,
) -> Option<AnyElement> {
    if items.is_empty() {
        return None;
    }
    let content_h = (items.len() as f32) * MERGE_POPOUT_ROW_H + MERGE_POPOUT_LIST_PAD * 2.0;
    let list_h = content_h.min(MERGE_POPOUT_LIST_MAX_H);
    let max_scroll = (content_h - list_h).max(0.0);
    let clamped_scroll = scroll_y.clamp(0.0, max_scroll);
    let has_scrollbar = max_scroll > 0.5;
    let est_h = list_h + 30.0;
    let (left_px, top_px, pop_w) = merge_popout_rect(anchor, est_h, viewport_w, viewport_h);
    let dest_title = items
        .first()
        .map(|i| i.to_title.clone())
        .unwrap_or_default();
    let count = items.len();
    let (list_bounds_y, list_bounds_h) = list_bounds_out;

    let rows: Vec<AnyElement> = items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let jid = item.join_idx;
            let active = hovered_join == Some(jid);
            let (hdr_bg, _body_bg) = card_colors(&item.from_kind);
            div()
                .id(("merge-pop-row", idx))
                .w_full()
                .h(px(MERGE_POPOUT_ROW_H))
                .px(px(7.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(if active {
                    accent_border()
                } else {
                    gpui_kit::hsla(0.0, 0.0, 0.0, 0.0)
                })
                .bg(if active {
                    accent_bg_soft()
                } else {
                    gpui_kit::hsla(0.0, 0.0, 0.0, 0.0)
                })
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .cursor_pointer()
                .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                    on_row_hover(this, jid, *hovered, window, cx);
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        on_row_click(this, jid, window, cx);
                    }),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(hdr_bg)
                        .child("━━▶"),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .px(px(4.0))
                        .py(px(1.0))
                        .rounded(px(3.0))
                        .bg(surface_elevated())
                        .border_1()
                        .border_color(border_subtle())
                        .text_size(px(9.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(text_muted())
                        .child(format!("SLC{}", item.from_slc_label)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(text_primary())
                        .truncate()
                        .child(item.from_title.clone()),
                )
                .into_any_element()
        })
        .collect();

    let scrollbar_thumb = has_scrollbar.then(|| {
        let track_pad = 4.0f32;
        let track_h = (list_h - track_pad * 2.0).max(16.0);
        let thumb_h = ((list_h / content_h) * track_h).clamp(24.0, track_h);
        let thumb_top = track_pad + (clamped_scroll / max_scroll) * (track_h - thumb_h);
        div()
            .absolute()
            .right(px(3.0))
            .top(px(thumb_top))
            .w(px(4.0))
            .h(px(thumb_h))
            .rounded(px(2.0))
            .bg(popover_border())
    });

    Some(
        deferred(
            div()
                .id("emd-merge-popout")
                .absolute()
                .left(px(left_px))
                .top(px(top_px))
                .w(px(pop_w))
                .rounded(px(7.0))
                .border_1()
                .border_color(popover_border())
                .bg(surface_bg())
                .text_color(text_primary())
                .shadow_lg()
                .overflow_hidden()
                .flex()
                .flex_col()
                .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                    on_popout_hover(this, *hovered, window, cx);
                }))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_scroll(cx.listener(move |this, ev: &ScrollEvent, window, cx| {
                    cx.stop_propagation();
                    on_scroll(this, ev, window, cx);
                }))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .child(
                            canvas(
                                move |bounds: Bounds<Pixels>, _window: &mut Window, _cx| {
                                    popout_rect_out.set((
                                        f32::from(bounds.origin.x),
                                        f32::from(bounds.origin.y),
                                        f32::from(bounds.size.width),
                                        f32::from(bounds.size.height),
                                    ));
                                },
                                |_, _, _, _| {},
                            )
                            .size_full(),
                        ),
                )
                .child(
                    div()
                        .px(px(9.0))
                        .py(px(6.0))
                        .bg(surface_elevated())
                        .border_b_1()
                        .border_color(divider_color())
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_size(px(11.5))
                                .font_weight(FontWeight::BOLD)
                                .truncate()
                                .child(format!("→ {dest_title}")),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(10.0))
                                .text_color(text_muted())
                                .child(format!("{count} lines")),
                        ),
                )
                .child(
                    div()
                        .id("emd-merge-popout-list")
                        .relative()
                        .w_full()
                        .h(px(list_h))
                        .overflow_hidden()
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .child(
                                    canvas(
                                        move |bounds: Bounds<Pixels>, _window: &mut Window, _cx| {
                                            list_bounds_y.set(f32::from(bounds.origin.y));
                                            list_bounds_h.set(f32::from(bounds.size.height));
                                        },
                                        |_, _, _, _| {},
                                    )
                                    .size_full(),
                                ),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(px(4.0))
                                .right(px(if has_scrollbar { 10.0 } else { 4.0 }))
                                .top(px(MERGE_POPOUT_LIST_PAD - clamped_scroll))
                                .flex()
                                .flex_col()
                                .children(rows),
                        )
                        .when_some(scrollbar_thumb, |d, thumb| d.child(thumb)),
                ),
        )
        .with_priority(22)
        .into_any_element(),
    )
}

#[derive(Clone)]
pub struct OptionalIntegrationHelp {
    pub name: String,
    pub enabled: bool,
    pub effect: String,
}

pub fn render_module_help_popover<V: Render + 'static>(
    meta: &ModuleMeta,
    dep_names: &[String],
    dependent_names: &[String],
    optional_integrations: &[OptionalIntegrationHelp],
    viewport_w: f32,
    viewport_h: f32,
    cx: &mut Context<V>,
    on_close: impl Fn(&mut V, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let pop_w = 340.0f32.min((viewport_w - 20.0).max(220.0));
    let left_px = if 340.0 + pop_w + 10.0 <= viewport_w {
        340.0
    } else {
        10.0
    };
    let max_h = (viewport_h - 60.0).max(220.0);

    let summary = if !meta.help_summary.is_empty() {
        meta.help_summary.clone()
    } else {
        meta.description.clone()
    };

    deferred(
        div()
            .id("module-help-popover")
            .absolute()
            .left(px(left_px))
            .top(px(42.0))
            .w(px(pop_w))
            .max_h(px(max_h))
            .overflow_y_scroll()
            .p(px(12.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(popover_border())
            .bg(surface_bg())
            .text_color(text_primary())
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::BOLD)
                            .child(meta.name.clone()),
                    )
                    .child(
                        div()
                            .id("mod-help-close")
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(border_subtle())
                            .text_size(px(11.5))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    on_close(this, window, cx);
                                }),
                            )
                            .child("×"),
                    ),
            )
            .when(!summary.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(11.0))
                        .text_color(text_muted())
                        .child(summary),
                )
            })
            .when(!dep_names.is_empty() || !dependent_names.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(4.0))
                        .when(!dep_names.is_empty(), |row| {
                            row.child(
                                div()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(accent_border())
                                    .bg(accent_bg_soft())
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(text_primary())
                                    .child(format!("Requires: {}", dep_names.join(", "))),
                            )
                        })
                        .when(!dependent_names.is_empty(), |row| {
                            row.child(
                                div()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(border_subtle())
                                    .bg(surface_elevated())
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(text_muted())
                                    .child(format!("Required by: {}", dependent_names.join(", "))),
                            )
                        }),
                )
            })
            .when(!optional_integrations.is_empty(), |d| {
                d.child(
                    div()
                        .border_t_1()
                        .border_color(border_subtle())
                        .pt(px(6.0))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(text_muted())
                                .child("Optional integrations"),
                        )
                        .children(optional_integrations.iter().map(|opt| {
                            div()
                                .p(px(6.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(if opt.enabled {
                                    rmo_hdr()
                                } else {
                                    border_subtle()
                                })
                                .bg(if opt.enabled {
                                    rmo_bg()
                                } else {
                                    surface_elevated()
                                })
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .justify_between()
                                        .items_center()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(text_primary())
                                        .child(format!("+{}", opt.name))
                                        .child(
                                            div()
                                                .px(px(4.0))
                                                .py(px(0.5))
                                                .rounded(px(3.0))
                                                .bg(surface_bg())
                                                .border_1()
                                                .border_color(if opt.enabled {
                                                    rmo_hdr()
                                                } else {
                                                    border_subtle()
                                                })
                                                .text_size(px(9.0))
                                                .child(if opt.enabled { "ON" } else { "OFF" }),
                                        ),
                                )
                                .when(!opt.effect.is_empty(), |box_div| {
                                    box_div.child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(text_muted())
                                            .child(opt.effect.clone()),
                                    )
                                })
                                .into_any_element()
                        })),
                )
            })
            .when(!meta.help_details.is_empty(), |d| {
                d.child(
                    div()
                        .border_t_1()
                        .border_color(border_subtle())
                        .pt(px(6.0))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .text_size(px(11.0))
                        .text_color(text_primary())
                        .children(
                            meta.help_details
                                .iter()
                                .map(|line| div().child(format!("• {line}")).into_any_element()),
                        ),
                )
            }),
    )
    .with_priority(23)
    .into_any_element()
}

pub fn render_analyzer_popover<V: Render + 'static>(
    issues: &[AnalysisIssue],
    viewport_w: f32,
    viewport_h: f32,
    cx: &mut Context<V>,
    on_jump: impl Fn(&mut V, Option<usize>, usize, &mut Window, &mut Context<V>) + Copy + 'static,
    on_close: impl Fn(&mut V, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let pop_w = 400.0f32.min((viewport_w - 20.0).max(240.0));
    let left_px = (viewport_w - pop_w - 10.0).max(10.0);
    let max_h = (viewport_h - 60.0).max(220.0);

    let rows: Vec<AnyElement> = issues
        .iter()
        .enumerate()
        .map(|(idx, issue)| {
            let c_idx = issue.card_idx;
            let slc = issue.slc;
            let lbl = if issue.slc_label.is_empty() {
                slc.to_string()
            } else {
                issue.slc_label.clone()
            };
            let tag = if slc > 0 {
                format!("SLC{lbl} · {}", issue.kind)
            } else {
                issue.kind.clone()
            };
            div()
                .id(("analyzer-row", idx))
                .w_full()
                .px(px(8.0))
                .py(px(6.0))
                .rounded(px(5.0))
                .border_1()
                .border_color(err_hdr())
                .bg(err_bg())
                .flex()
                .flex_col()
                .gap(px(2.0))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        on_jump(this, c_idx, slc, window, cx);
                    }),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(gpui_kit::hsla(0.0, 0.78, 0.52, 1.0))
                        .child(tag),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(text_primary())
                        .child(issue.message.clone()),
                )
                .into_any_element()
        })
        .collect();

    deferred(
        div()
            .id("analyzer-popover")
            .absolute()
            .left(px(left_px))
            .top(px(42.0))
            .w(px(pop_w))
            .max_h(px(max_h))
            .p(px(12.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(popover_border())
            .bg(surface_bg())
            .text_color(text_primary())
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::BOLD)
                            .child(format!("Information Correctness ({})", issues.len())),
                    )
                    .child(
                        div()
                            .id("analyzer-close")
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(border_subtle())
                            .text_size(px(11.5))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    on_close(this, window, cx);
                                }),
                            )
                            .child("×"),
                    ),
            )
            .when(issues.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(11.0))
                        .text_color(text_muted())
                        .child("All values and connectors trace to a valid upstream source in the EMD."),
                )
            })
            .when(!issues.is_empty(), |d| {
                d.child(
                    div()
                        .id("analyzer-list")
                        .max_h(px((max_h - 64.0).max(120.0)))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .children(rows),
                )
            }),
    )
    .with_priority(22)
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{clipped_cues_common_top, collect_clipped_cues};
    use emd_core::{BoardEvent, EventLog, GwtCard, Prop, RmoReplayIndex};
    use emd_layout::{BoardLayout, LayoutConfig};

    #[test]
    fn clipped_cues_common_top_keeps_tall_cards_on_screen() {
        // Plenty of room below: stay top-aligned to connector.
        assert_eq!(clipped_cues_common_top(300.0, 200.0, 900.0), 300.0);
        // Near bottom: shift up so card bottom lands 12px above viewport bottom.
        assert_eq!(clipped_cues_common_top(700.0, 500.0, 900.0), 388.0);
        // Taller than viewport: clamp to top bar clearance (48px).
        assert_eq!(clipped_cues_common_top(600.0, 1200.0, 900.0), 48.0);
        // Very close to top: clamp to 48px.
        assert_eq!(clipped_cues_common_top(10.0, 200.0, 900.0), 48.0);
    }

    #[test]
    fn clipped_cue_rmo_fixed_size_stays_constant_across_snapshots() {
        let log = EventLog::from_events(vec![
            BoardEvent::BoardTitleSet {
                title: "Fixed Cue Test".into(),
            },
            BoardEvent::ServiceAdded {
                name: "Core".into(),
                lane: None,
            },
            BoardEvent::WorkflowAdded {
                goal: "Flow".into(),
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: None,
                at: None,
                auto_placeholder: None,
            },
            BoardEvent::CardAdded {
                id: Some("evt-1".into()),
                slc: Some(1),
                band: Some("lba".into()),
                lane: Some("Core".into()),
                kind: Some("evt".into()),
                title: "Early".into(),
                props: vec![Prop {
                    name: "a".into(),
                    value: "1".into(),
                }],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: None,
                at: None,
                auto_placeholder: None,
            },
            BoardEvent::CardAdded {
                id: Some("evt-2".into()),
                slc: Some(2),
                band: Some("lba".into()),
                lane: Some("Core".into()),
                kind: Some("evt".into()),
                title: "Late".into(),
                props: vec![
                    Prop {
                        name: "longPropertyName".into(),
                        value: "a much longer value string".into(),
                    },
                    Prop {
                        name: "extra".into(),
                        value: "more data".into(),
                    },
                ],
                collections: vec![],
                wire: None,
                emd_gwt_id: None,
            },
            BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: None,
                at: None,
                auto_placeholder: None,
            },
            BoardEvent::CardAdded {
                id: Some("rmo-1".into()),
                slc: Some(3),
                band: Some("mba".into()),
                lane: Some("Core".into()),
                kind: Some("rmo".into()),
                title: "Summary".into(),
                props: vec![
                    Prop {
                        name: "a".into(),
                        value: "1".into(),
                    },
                    Prop {
                        name: "longPropertyName".into(),
                        value: "a much longer value string".into(),
                    },
                    Prop {
                        name: "extra".into(),
                        value: "more data".into(),
                    },
                ],
                collections: vec![],
                wire: None,
                emd_gwt_id: Some("gwt-1".into()),
            },
            BoardEvent::JoinAdded {
                from_id: "evt-1".into(),
                to_id: "rmo-1".into(),
            },
            BoardEvent::JoinAdded {
                from_id: "evt-2".into(),
                to_id: "rmo-1".into(),
            },
            BoardEvent::GwtTimelineAdded {
                slc: Some(3),
                id: Some("gwt-1".into()),
                is_emd: true,
                rmo_id: Some("rmo-1".into()),
                cards: vec![
                    GwtCard {
                        kind: "rmo".into(),
                        title: "Summary".into(),
                        props: vec![],
                        collections: vec![],
                    },
                    GwtCard {
                        kind: "evt".into(),
                        title: "Early".into(),
                        props: vec![Prop {
                            name: "a".into(),
                            value: "1".into(),
                        }],
                        collections: vec![],
                    },
                    GwtCard {
                        kind: "rmo".into(),
                        title: "Summary".into(),
                        props: vec![Prop {
                            name: "a".into(),
                            value: "1".into(),
                        }],
                        collections: vec![],
                    },
                    GwtCard {
                        kind: "evt".into(),
                        title: "Late".into(),
                        props: vec![
                            Prop {
                                name: "longPropertyName".into(),
                                value: "a much longer value string".into(),
                            },
                            Prop {
                                name: "extra".into(),
                                value: "more data".into(),
                            },
                        ],
                        collections: vec![],
                    },
                    GwtCard {
                        kind: "rmo".into(),
                        title: "Summary".into(),
                        props: vec![
                            Prop {
                                name: "a".into(),
                                value: "1".into(),
                            },
                            Prop {
                                name: "longPropertyName".into(),
                                value: "a much longer value string".into(),
                            },
                            Prop {
                                name: "extra".into(),
                                value: "more data".into(),
                            },
                        ],
                        collections: vec![],
                    },
                ],
            },
        ]);
        let state = log.current_state();
        let cfg = LayoutConfig::default();
        let replay_index = RmoReplayIndex::build(state);
        let layout = BoardLayout::compute(state, &replay_index, &cfg);

        // Force all cards off-screen by using a tiny viewport far below.
        let cues_early = collect_clipped_cues(
            state,
            &layout,
            &replay_index,
            &[0],
            50.0,
            10000.0,
            10000.0,
            100.0,
            100.0,
            cfg.lane_gutter,
            cfg.wfl_h,
        );
        let cues_late = collect_clipped_cues(
            state,
            &layout,
            &replay_index,
            &[1],
            50.0,
            10000.0,
            10000.0,
            100.0,
            100.0,
            cfg.lane_gutter,
            cfg.wfl_h,
        );

        let rmo_early = cues_early
            .iter()
            .find(|c| c.kind == "rmo")
            .expect("early rmo cue");
        let rmo_late = cues_late
            .iter()
            .find(|c| c.kind == "rmo")
            .expect("late rmo cue");

        assert!(rmo_early.fixed_size.is_some());
        assert_eq!(rmo_early.fixed_size, rmo_late.fixed_size);
        assert_eq!(rmo_early.props.len(), 1);
        assert_eq!(rmo_late.props.len(), 3);
    }
}


