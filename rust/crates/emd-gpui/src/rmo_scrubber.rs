use crate::theme::{
    border_subtle, evt_bg, evt_hdr, popover_border, prop_hot_bg, surface_bg, surface_elevated,
    table_hdr_fill, table_row_alt, table_rule_color, text_muted, text_primary,
};
use emd_core::{Collection, GwtCard, Prop, RmoFamilyReplay};
use emd_layout::{Rect, RmoTapeLayout, collection_col_widths};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, Context, Hsla, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, PathBuilder, Pixels, Point, Render, ScrollDelta, ScrollEvent,
    StatefulInteractiveElement, Styled, Window, canvas, deferred, div, px, rgb,
};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

#[derive(Debug, Clone)]
pub struct ActiveReplay {
    pub rmo_card_idx: usize,
    pub step_idx: usize,
    pub scroll_y: f32,
    pub dragging: bool,
    pub drag_moved: bool,
    pub drag_last_y: f32,
    pub tape_origin_y: Rc<Cell<f32>>,
    pub measured_rows: Rc<RefCell<Vec<(f32, f32)>>>,
    pub snap_pending: bool,
}

impl ActiveReplay {
    pub fn has_measured_rows(&self) -> bool {
        let rows = self.measured_rows.borrow();
        !rows.is_empty() && rows.iter().any(|&(_, h)| h > 1.0)
    }

    pub fn step_top(&self, step_idx: usize, tape: &RmoTapeLayout) -> f32 {
        let rows = self.measured_rows.borrow();
        if let Some(&(rel_y, h)) = rows.get(step_idx)
            && h > 1.0
        {
            return (rel_y - rows.first().map(|r| r.0).unwrap_or(0.0)).max(0.0);
        }
        tape.step_offsets.get(step_idx).copied().unwrap_or(0.0)
    }

    pub fn max_scroll(&self, tape: &RmoTapeLayout) -> f32 {
        let rows = self.measured_rows.borrow();
        if let Some(&(first_y, fh)) = rows.first()
            && let Some(&(last_y, lh)) = rows.last()
            && fh > 1.0
            && lh > 1.0
        {
            return (last_y - first_y).max(0.0);
        }
        tape.max_y()
    }

    pub fn step_at_y(&self, scroll_y: f32, tape: &RmoTapeLayout) -> usize {
        let rows = self.measured_rows.borrow();
        if let Some(&(first_y, fh)) = rows.first()
            && fh > 1.0
        {
            let target_y = first_y + scroll_y + 12.0;
            let mut best = 0usize;
            for (i, &(ry, rh)) in rows.iter().enumerate() {
                if rh <= 1.0 {
                    continue;
                }
                if ry <= target_y {
                    best = i;
                } else {
                    break;
                }
            }
            return best;
        }
        tape.step_at_y(scroll_y)
    }
}

/// Draws the web clock SVG icon (`circle r=9 + hands 12 7v5l3 2`) as crisp GPU vector paths.
pub fn paint_clock_icon(size_px: f32, color: Hsla) -> AnyElement {
    let stroke = (size_px / 11.5).max(1.3);
    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let r = f32::from(bounds.size.width).min(f32::from(bounds.size.height)) * 0.375;

            let mut circle = PathBuilder::stroke(px(stroke));
            let segs = 24usize;
            for i in 0..=segs {
                let ang = (i as f32 / segs as f32) * std::f32::consts::TAU;
                let p = Point::new(px(cx + r * ang.cos()), px(cy + r * ang.sin()));
                if i == 0 {
                    circle.move_to(p);
                } else {
                    circle.line_to(p);
                }
            }
            if let Ok(path) = circle.build() {
                window.paint_path(path, color);
            }

            let mut hands = PathBuilder::stroke(px(stroke));
            hands.move_to(Point::new(px(cx), px(cy - r * 0.55)));
            hands.line_to(Point::new(px(cx), px(cy)));
            hands.line_to(Point::new(px(cx + r * 0.34), px(cy + r * 0.22)));
            if let Ok(path) = hands.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w(px(size_px))
    .h(px(size_px))
    .into_any_element()
}

type NoopHover = fn(
    &mut crate::board_view::EmdBoardView,
    bool,
    usize,
    String,
    String,
    &mut Window,
    &mut Context<crate::board_view::EmdBoardView>,
);
type NoopClick = fn(
    &mut crate::board_view::EmdBoardView,
    usize,
    String,
    String,
    &mut Window,
    &mut Context<crate::board_view::EmdBoardView>,
);

pub fn render_card_data_body(
    props: &[Prop],
    collections: &[Collection],
    scale: f32,
) -> Vec<AnyElement> {
    render_card_data_body_inner::<crate::board_view::EmdBoardView, NoopHover, NoopClick>(
        0,
        props,
        collections,
        scale,
        false,
        None,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_card_data_body_interactive<V: Render + 'static>(
    card_idx: usize,
    props: &[Prop],
    collections: &[Collection],
    scale: f32,
    interactive: bool,
    hot_sites: Option<&HashSet<(usize, String, String)>>,
    error_sites: Option<&HashSet<(usize, String, String)>>,
    cx: &mut Context<V>,
    on_hover_prop: impl Fn(&mut V, bool, usize, String, String, &mut Window, &mut Context<V>) + Copy + 'static,
    on_click_prop: impl Fn(&mut V, usize, String, String, &mut Window, &mut Context<V>) + Copy + 'static,
) -> Vec<AnyElement> {
    let mut cbs = PropCallbacks {
        cx,
        on_hover: on_hover_prop,
        on_click: on_click_prop,
    };
    render_card_data_body_inner(
        card_idx,
        props,
        collections,
        scale,
        interactive,
        hot_sites,
        error_sites,
        Some(&mut cbs),
    )
}

struct PropCallbacks<'a, 'b, V, H, C> {
    cx: &'a mut Context<'b, V>,
    on_hover: H,
    on_click: C,
}

#[allow(clippy::too_many_arguments)]
fn render_card_data_body_inner<V: Render + 'static, H, C>(
    card_idx: usize,
    props: &[Prop],
    collections: &[Collection],
    scale: f32,
    interactive: bool,
    hot_sites: Option<&HashSet<(usize, String, String)>>,
    error_sites: Option<&HashSet<(usize, String, String)>>,
    mut callbacks: Option<&mut PropCallbacks<'_, '_, V, H, C>>,
) -> Vec<AnyElement>
where
    H: Fn(&mut V, bool, usize, String, String, &mut Window, &mut Context<V>) + Copy + 'static,
    C: Fn(&mut V, usize, String, String, &mut Window, &mut Context<V>) + Copy + 'static,
{
    let mut nodes: Vec<AnyElement> = Vec::new();
    let txt_sz = (11.5 * scale).clamp(3.0, 28.0);
    let trace_active = hot_sites.is_some();

    if !props.is_empty() {
        let row_elems: Vec<AnyElement> = props
            .iter()
            .enumerate()
            .map(|(pi, p)| {
                let p_name = p.name.trim().to_string();
                let p_val = p.value.trim().to_string();
                let is_hot = hot_sites
                    .is_some_and(|set| set.contains(&(card_idx, p_name.clone(), p_val.clone())));
                let is_err = error_sites
                    .is_some_and(|set| set.contains(&(card_idx, p_name.clone(), p_val.clone())));
                let mut row = div()
                    .id(("prop-row", card_idx * 4096 + pi))
                    .w_full()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .gap(px(10.0 * scale))
                    .px(px(3.0 * scale))
                    .py(px(1.0 * scale))
                    .rounded(px(3.0))
                    .text_size(px(txt_sz))
                    .when(is_err, |d| {
                        d.bg(gpui_kit::hsla(0.0, 0.85, 0.55, 0.16))
                            .border_1()
                            .border_color(gpui_kit::hsla(0.0, 0.78, 0.52, 0.9))
                    })
                    .when(is_hot && !is_err, |d| d.bg(prop_hot_bg()))
                    .when(trace_active && !is_hot, |d| d.opacity(0.35))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_color(if is_err {
                                gpui_kit::hsla(0.0, 0.78, 0.52, 1.0)
                            } else {
                                text_muted()
                            })
                            .child(p.name.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .text_right()
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(if is_err {
                                gpui_kit::hsla(0.0, 0.78, 0.52, 1.0)
                            } else {
                                text_primary()
                            })
                            .child(p.value.clone()),
                    );

                if interactive && !p_name.is_empty() && let Some(cb) = callbacks.as_mut() {
                    let hn = p_name.clone();
                    let hv = p_val.clone();
                    let cn = p_name;
                    let cv = p_val;
                    let on_hover = cb.on_hover;
                    let on_click = cb.on_click;
                    row = row
                        .cursor_pointer()
                        .on_hover(cb.cx.listener(move |this, hovered, window, cx| {
                            on_hover(this, *hovered, card_idx, hn.clone(), hv.clone(), window, cx);
                        }))
                        .on_mouse_down(
                            MouseButton::Left,
                            cb.cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_click(this, card_idx, cn.clone(), cv.clone(), window, cx);
                            }),
                        );
                }

                row.into_any_element()
            })
            .collect();
        let props_col = div()
            .w_full()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(2.0 * scale))
            .children(row_elems);
        nodes.push(props_col.into_any_element());
    }

    let multi = collections.len() > 1;
    for (col_idx, col) in collections.iter().enumerate() {
        nodes.push(render_collection_table_inner(
            card_idx,
            col_idx,
            col,
            scale,
            multi,
            interactive,
            hot_sites,
            error_sites,
            callbacks.as_deref_mut(),
        ));
    }
    nodes
}

pub fn render_rmo_snapshot_body(card: &GwtCard, scale: f32) -> Vec<AnyElement> {
    render_card_data_body(&card.props, &card.collections, scale)
}

/// Renders an entire `Collection` as a web-faithful bordered table (caption,
/// column headers, and every row — zero truncation).
pub fn render_collection_table(col: &Collection, scale: f32, multi: bool) -> AnyElement {
    render_collection_table_inner::<crate::board_view::EmdBoardView, NoopHover, NoopClick>(
        0,
        0,
        col,
        scale,
        multi,
        false,
        None,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn render_collection_table_inner<V: Render + 'static, H, C>(
    card_idx: usize,
    col_idx: usize,
    col: &Collection,
    scale: f32,
    multi: bool,
    interactive: bool,
    hot_sites: Option<&HashSet<(usize, String, String)>>,
    error_sites: Option<&HashSet<(usize, String, String)>>,
    mut callbacks: Option<&mut PropCallbacks<'_, '_, V, H, C>>,
) -> AnyElement
where
    H: Fn(&mut V, bool, usize, String, String, &mut Window, &mut Context<V>) + Copy + 'static,
    C: Fn(&mut V, usize, String, String, &mut Window, &mut Context<V>) + Copy + 'static,
{
    let sm = (10.5 * scale).clamp(3.0, 24.0);
    let cap_sz = (11.0 * scale).clamp(3.0, 26.0);
    let rule = table_rule_color();
    let col_widths = collection_col_widths(col, scale);
    let n_cols = col_widths.len();
    let trace_active = hot_sites.is_some();

    let mut outer = div().flex().flex_col().gap(px(2.0 * scale));
    if !col.caption.is_empty() && (multi || col.show_caption != Some(false)) {
        outer = outer.child(
            div()
                .text_size(px(cap_sz))
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(text_primary())
                .child(col.caption.clone()),
        );
    }

    let mut table = div()
        .flex()
        .flex_col()
        .border_1()
        .border_color(rule)
        .rounded(px(2.0))
        .bg(table_row_alt())
        .overflow_hidden();

    if !col.headers.is_empty() && n_cols > 0 {
        table = table.child(
            div()
                .flex()
                .flex_row()
                .bg(table_hdr_fill())
                .children((0..n_cols).map(|ci| {
                    let h = col.headers.get(ci).cloned().unwrap_or_default();
                    let w = col_widths[ci];
                    div()
                        .w(px(w))
                        .flex_shrink_0()
                        .overflow_hidden()
                        .px(px(4.5 * scale))
                        .py(px(2.0 * scale))
                        .when(ci + 1 < n_cols, |d| d.border_r_1().border_color(rule))
                        .text_size(px(sm))
                        .font_weight(gpui_kit::FontWeight::NORMAL)
                        .text_color(text_primary())
                        .child(h)
                })),
        );
    }

    for (ri, row) in col.rows.iter().enumerate() {
        let has_top_rule = ri > 0 || !col.headers.is_empty();
        let cells: Vec<AnyElement> = (0..n_cols)
            .map(|ci| {
                let cell_opt = row.get(ci);
                let val_raw = cell_opt
                    .map(|c| c.value_str().to_string())
                    .unwrap_or_default();
                let prop_name = cell_opt
                    .map(|c| {
                        c.prop_name(col.headers.get(ci).map(String::as_str))
                            .trim()
                            .to_string()
                    })
                    .unwrap_or_else(|| {
                        col.headers
                            .get(ci)
                            .map(|s| s.trim().to_string())
                            .unwrap_or_default()
                    });
                let val_trimmed = val_raw.trim().to_string();
                let is_hot = !prop_name.is_empty()
                    && hot_sites.is_some_and(|set| {
                        set.contains(&(card_idx, prop_name.clone(), val_trimmed.clone()))
                    });
                let is_err = !prop_name.is_empty()
                    && error_sites.is_some_and(|set| {
                        set.contains(&(card_idx, prop_name.clone(), val_trimmed.clone()))
                    });
                let w = col_widths[ci];
                let mut cell_div = div()
                    .id((
                        "col-cell",
                        card_idx * 1_000_000 + col_idx * 20_000 + ri * 64 + ci,
                    ))
                    .w(px(w))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .px(px(4.5 * scale))
                    .py(px(2.0 * scale))
                    .when(ci + 1 < n_cols, |d| d.border_r_1().border_color(rule))
                    .when(is_err, |d| d.bg(gpui_kit::hsla(0.0, 0.85, 0.55, 0.2)))
                    .when(is_hot && !is_err, |d| d.bg(prop_hot_bg()))
                    .when(trace_active && !is_hot, |d| d.opacity(0.35))
                    .text_size(px(sm))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(if is_err {
                        gpui_kit::hsla(0.0, 0.78, 0.52, 1.0)
                    } else {
                        text_primary()
                    })
                    .child(val_raw);

                if interactive
                    && !prop_name.is_empty()
                    && let Some(cb) = callbacks.as_deref_mut()
                {
                    let hn = prop_name.clone();
                    let hv = val_trimmed.clone();
                    let cn = prop_name;
                    let cv = val_trimmed;
                    let on_hover = cb.on_hover;
                    let on_click = cb.on_click;
                    cell_div = cell_div
                        .cursor_pointer()
                        .on_hover(cb.cx.listener(move |this, hovered, window, cx| {
                            on_hover(this, *hovered, card_idx, hn.clone(), hv.clone(), window, cx);
                        }))
                        .on_mouse_down(
                            MouseButton::Left,
                            cb.cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_click(this, card_idx, cn.clone(), cv.clone(), window, cx);
                            }),
                        );
                }

                cell_div.into_any_element()
            })
            .collect();

        table = table.child(
            div()
                .flex()
                .flex_row()
                .when(has_top_rule, |d| d.border_t_1().border_color(rule))
                .children(cells),
        );
    }

    outer.child(table).into_any_element()
}

/// Floating vertical event-tape scrubber matching the web RMO replayer:
/// positioned beside the real RMO card (`card_screen_rect`), sliding cleanly
/// via `-replay.scroll_y` with a `#6a9e7c` green pin pointing at the active event.
pub fn render_rmo_scrubber<V: Render + 'static>(
    replay: &ActiveReplay,
    family: &RmoFamilyReplay,
    tape: &RmoTapeLayout,
    card_screen_rect: Rect,
    viewport_w: f32,
    _viewport_h: f32,
    scale: f32,
    cx: &mut Context<V>,
    on_drag_start: impl Fn(&mut V, f32, &mut Window, &mut Context<V>) + Copy + 'static,
    on_seek_step: impl Fn(&mut V, usize, &mut Window, &mut Context<V>) + Copy + 'static,
    on_scroll_tape: impl Fn(&mut V, f32, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let s = scale.max(0.4);
    let gap_px = 10.0f32;
    let arrow_w = (12.0 * s).clamp(9.0, 18.0);
    let arrow_h = (15.0 * s).clamp(11.0, 22.0);
    let arrow_gap = (5.0 * s).clamp(3.0, 8.0);
    let arrow_space = arrow_w + arrow_gap;
    let max_tape_w = (288.0 * s).min((viewport_w * 0.44).max(170.0));
    let min_tape_w = (190.0 * s).min(max_tape_w);
    let tape_w = tape.tape_w.clamp(min_tape_w, max_tape_w);

    // Match web positionReplayOverlay(): prefer left of RMO; flip to right if < 8px room.
    let prefer_left = card_screen_rect.x - tape_w - arrow_space - gap_px;
    let flipped = prefer_left < 8.0;
    let outer_x = if flipped {
        (card_screen_rect.right() + gap_px).min((viewport_w - tape_w - arrow_space - 8.0).max(8.0))
    } else {
        prefer_left
    };
    let anchor_y = card_screen_rect.y;
    let tape_x = if flipped { arrow_space } else { 0.0 };
    let arrow_x = if flipped { 0.0 } else { tape_w + arrow_gap };

    let tape_origin_y = replay.tape_origin_y.clone();
    let measured_rows_for_col = replay.measured_rows.clone();
    let mut tape_children: Vec<AnyElement> = Vec::with_capacity(family.steps.len() * 2 + 1);
    let origin_col_ref = replay.tape_origin_y.clone();
    tape_children.push(
        canvas(
            move |bounds, _window, _cx| {
                origin_col_ref.set(f32::from(bounds.origin.y));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .left_0()
        .top_0()
        .w(px(0.0))
        .h(px(0.0))
        .into_any_element(),
    );

    for (idx, step) in family.steps.iter().enumerate() {
        if let Some(wfl_lbl) = &step.wfl_header {
            tape_children.push(
                div()
                    .w_full()
                    .px(px(7.0 * s))
                    .py(px(3.0 * s))
                    .rounded(px(4.0))
                    .bg(crate::theme::wfl_blue())
                    .text_size(px((10.5 * s).clamp(9.0, 14.0)))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(gpui_kit::rgb(0xffffff))
                    .truncate()
                    .child(wfl_lbl.clone())
                    .into_any_element(),
            );
        }
        let is_selected = idx == replay.step_idx;
        let opacity = if step.is_blank {
            if is_selected { 1.0 } else { 0.72 }
        } else if step.progress {
            if is_selected { 1.0 } else { 0.92 }
        } else if is_selected {
            0.55
        } else {
            0.38
        };
        let row_min_h = tape
            .row_heights
            .get(idx)
            .copied()
            .unwrap_or(44.0 * s)
            .sub_clamped(6.0 * s)
            .max(28.0 * s);

        let inner: AnyElement = if step.is_blank {
            div()
                .w_full()
                .min_h(px((34.0 * s).max(26.0)))
                .rounded(px(4.0))
                .bg(surface_elevated())
                .flex()
                .items_center()
                .justify_center()
                .text_size(px((12.0 * s).clamp(9.5, 17.0)))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(text_muted())
                .child("Start")
                .into_any_element()
        } else if let Some(ev) = &step.evt_card {
            div()
                .w_full()
                .min_w(px(0.0))
                .min_h(px(row_min_h))
                .rounded(px(6.0))
                .border_1()
                .border_color(border_subtle())
                .bg(evt_bg())
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(
                    div()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .px(px(8.0 * s))
                        .py(px(4.5 * s))
                        .bg(evt_hdr())
                        .text_size(px((12.0 * s).clamp(9.5, 17.0)))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(text_primary())
                        .child(ev.title.clone()),
                )
                .when(!ev.props.is_empty() || !ev.collections.is_empty(), |d| {
                    d.child(
                        div()
                            .w_full()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .p(px(6.0 * s))
                            .flex()
                            .flex_col()
                            .gap(px(4.0 * s))
                            .children(render_rmo_snapshot_body(ev, s)),
                    )
                })
                .into_any_element()
        } else {
            div()
                .text_color(text_primary())
                .child(format!("Step {idx}"))
                .into_any_element()
        };

        let origin_ref = tape_origin_y.clone();
        let rows_ref = measured_rows_for_col.clone();
        let row_measure = canvas(
            move |bounds, _window, _cx| {
                let mut rows = rows_ref.borrow_mut();
                if idx < rows.len() {
                    rows[idx] = (
                        f32::from(bounds.origin.y) - origin_ref.get(),
                        f32::from(bounds.size.height),
                    );
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .left_0()
        .top_0()
        .w(px(0.0))
        .h_full();

        tape_children.push(
            div()
                .id(("rmo-step", idx))
                .relative()
                .w_full()
                .min_w(px(0.0))
                .overflow_hidden()
                .rounded(px(4.0))
                .p(px(2.0 * s))
                .opacity(opacity)
                .cursor_pointer()
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        on_seek_step(this, idx, window, cx);
                    }),
                )
                .child(row_measure)
                .child(inner)
                .into_any_element(),
        );
    }

    let tape_col = div()
        .id("emd-rmo-replay-col")
        .absolute()
        .left(px(tape_x))
        .top(px(-replay.scroll_y))
        .w(px(tape_w))
        .overflow_hidden()
        .p(px(5.0 * s))
        .bg(surface_bg())
        .text_color(text_primary())
        .border_1()
        .border_color(popover_border())
        .rounded(px(6.0))
        .shadow_lg()
        .flex()
        .flex_col()
        .gap(px(6.0 * s))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                on_drag_start(this, f32::from(ev.position.y), window, cx);
            }),
        )
        .on_scroll(cx.listener(move |this, ev: &ScrollEvent, window, cx| {
            cx.stop_propagation();
            let dy = match ev.delta {
                ScrollDelta::Pixels(p) => -f32::from(p.y) * 0.6,
                ScrollDelta::Lines(l) => -l.y * 28.0,
            };
            on_scroll_tape(this, dy, window, cx);
        }))
        .children(tape_children);

    let pin_color: Hsla = rgb(0x6a9e7c).into();
    let pin_arrow = div()
        .absolute()
        .left(px(arrow_x))
        .top(px(9.0 * s))
        .w(px(arrow_w))
        .h(px(arrow_h))
        .child(
            canvas(
                move |_bounds, _window, _cx| (),
                move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
                    let x0 = f32::from(bounds.origin.x);
                    let y0 = f32::from(bounds.origin.y);
                    let w = f32::from(bounds.size.width);
                    let h = f32::from(bounds.size.height);
                    let mut pb = PathBuilder::fill();
                    if flipped {
                        pb.add_polygon(
                            &[
                                Point::new(px(x0), px(y0)),
                                Point::new(px(x0 + w), px(y0 + h * 0.5)),
                                Point::new(px(x0), px(y0 + h)),
                            ],
                            true,
                        );
                    } else {
                        pb.add_polygon(
                            &[
                                Point::new(px(x0 + w), px(y0)),
                                Point::new(px(x0), px(y0 + h * 0.5)),
                                Point::new(px(x0 + w), px(y0 + h)),
                            ],
                            true,
                        );
                    }
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, pin_color);
                    }
                },
            )
            .size_full(),
        );

    deferred(
        div()
            .absolute()
            .left(px(outer_x))
            .top(px(anchor_y))
            .w(px(tape_w + arrow_space))
            .text_color(text_primary())
            .child(tape_col)
            .child(pin_arrow),
    )
    .with_priority(20)
    .into_any_element()
}

trait SubClamped {
    fn sub_clamped(self, rhs: f32) -> f32;
}

impl SubClamped for f32 {
    #[inline]
    fn sub_clamped(self, rhs: f32) -> f32 {
        (self - rhs).max(0.0)
    }
}
