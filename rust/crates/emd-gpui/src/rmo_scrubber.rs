use crate::theme::{border_subtle, evt_bg, evt_hdr, rmo_bg, rmo_hdr, text_muted, text_primary};
use emd_core::{Collection, GwtCard, RmoFamilyReplay};
use emd_layout::{Rect, RmoTapeLayout};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    ScrollDelta, ScrollEvent, Styled, Window, deferred, div, hsla, px, rgb,
};

#[derive(Debug, Clone)]
pub struct ActiveReplay {
    pub rmo_card_idx: usize,
    pub step_idx: usize,
    pub scroll_y: f32,
}

fn render_gwt_card_body(card: &GwtCard, scale: f32) -> Vec<AnyElement> {
    let mut nodes: Vec<AnyElement> = Vec::new();
    let txt_sz = (12.0 * scale).clamp(9.0, 18.0);

    if !card.props.is_empty() {
        let props_col = div().flex().flex_col().gap(px(2.0)).children(card.props.iter().map(|p| {
            div()
                .flex()
                .flex_row()
                .justify_between()
                .gap(px(8.0))
                .text_size(px(txt_sz))
                .child(div().text_color(text_muted()).child(p.name.clone()))
                .child(
                    div()
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(text_primary())
                        .child(p.value.clone()),
                )
        }));
        nodes.push(props_col.into_any_element());
    }

    for col in &card.collections {
        nodes.push(render_collection_mini(col, scale, card.collections.len() > 1));
    }
    nodes
}

fn render_collection_mini(col: &Collection, scale: f32, multi: bool) -> AnyElement {
    let sm = (11.0 * scale).clamp(8.0, 16.0);
    let mut wrap = div()
        .flex()
        .flex_col()
        .border_1()
        .border_color(hsla(0.0, 0.0, 0.0, 0.12))
        .rounded(px(4.0))
        .bg(hsla(0.0, 0.0, 1.0, 0.55))
        .overflow_hidden();

    if !col.caption.is_empty() && (multi || col.show_caption != Some(false)) {
        wrap = wrap.child(
            div()
                .px(px(5.0))
                .py(px(2.0))
                .text_size(px(sm))
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(text_primary())
                .child(col.caption.clone()),
        );
    }

    if !col.headers.is_empty() {
        wrap = wrap.child(
            div()
                .flex()
                .flex_row()
                .bg(hsla(0.0, 0.0, 0.0, 0.05))
                .border_b_1()
                .border_color(hsla(0.0, 0.0, 0.0, 0.1))
                .children(col.headers.iter().map(|h| {
                    div()
                        .flex_1()
                        .px(px(4.0))
                        .py(px(2.0))
                        .text_size(px(sm))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(text_muted())
                        .child(h.clone())
                })),
        );
    }

    for row in col.rows.iter().take(12) {
        wrap = wrap.child(
            div()
                .flex()
                .flex_row()
                .border_b_1()
                .border_color(hsla(0.0, 0.0, 0.0, 0.05))
                .children(row.iter().map(|cell| {
                    div()
                        .flex_1()
                        .px(px(4.0))
                        .py(px(1.5))
                        .text_size(px(sm))
                        .text_color(text_primary())
                        .child(cell.value_str().to_string())
                })),
        );
    }

    if col.rows.len() > 12 {
        wrap = wrap.child(
            div()
                .px(px(5.0))
                .py(px(2.0))
                .text_size(px(sm))
                .text_color(text_muted())
                .child(format!("+ {} more rows", col.rows.len() - 12)),
        );
    }

    wrap.into_any_element()
}

/// Zero-reflow floating RMO history scrubber rendered inside `deferred()`.
/// Anchored to `card_screen_rect` so the board layout never shifts or retiles.
pub fn render_rmo_scrubber<V: Render + 'static>(
    replay: &ActiveReplay,
    family: &RmoFamilyReplay,
    tape: &RmoTapeLayout,
    card_screen_rect: Rect,
    viewport_w: f32,
    viewport_h: f32,
    scale: f32,
    cx: &mut Context<V>,
    on_seek_step: impl Fn(&mut V, usize, &mut Window, &mut Context<V>) + Copy + 'static,
    on_scroll_tape: impl Fn(&mut V, f32, &mut Window, &mut Context<V>) + Copy + 'static,
    on_close: impl Fn(&mut V, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let tape_w = tape.tape_w.clamp(210.0, 320.0);
    let preview_w = tape.preview_w.clamp(240.0, 440.0);
    let pin_w = 24.0f32;
    let total_w = tape_w + pin_w + preview_w;
    let overlay_h = (viewport_h - 48.0).clamp(260.0, 560.0);
    let pin_y = 76.0f32;

    // Prefer left of the RMO card; flip right if not enough room.
    let space_left = card_screen_rect.x;
    let flipped = space_left < (tape_w + pin_w + 12.0) && (card_screen_rect.right() + total_w < viewport_w);

    let anchor_x = if flipped {
        card_screen_rect.x.max(12.0)
    } else {
        (card_screen_rect.x - tape_w - pin_w)
            .max(12.0)
            .min((viewport_w - total_w - 12.0).max(12.0))
    };
    let anchor_y = (card_screen_rect.y - 28.0)
        .max(16.0)
        .min((viewport_h - overlay_h - 16.0).max(16.0));

    let cur_step = family
        .steps
        .get(replay.step_idx)
        .unwrap_or(&family.steps[0]);

    let visible_steps = family.steps.iter().enumerate().map(|(idx, step)| {
        let is_selected = idx == replay.step_idx;
        let is_past_or_cur = idx <= replay.step_idx;
        let title = if step.is_blank {
            "Start (Empty)".to_string()
        } else if let Some(ev) = &step.evt_card {
            format!("{idx}. {}", ev.title)
        } else {
            format!("Step {idx}")
        };
        let subtitle = step
            .evt_card
            .as_ref()
            .and_then(|e| e.props.first())
            .map(|p| format!("{} = {}", p.name, p.value))
            .unwrap_or_default();

        let bg: Hsla = if is_selected {
            rgb(0xe7f1ff).into()
        } else if step.progress {
            evt_bg()
        } else {
            rgb(0xf6f7f9).into()
        };
        let border: Hsla = if is_selected {
            rgb(0x0055ff).into()
        } else if step.progress {
            evt_hdr()
        } else {
            border_subtle()
        };
        let opacity = if is_past_or_cur { 1.0 } else { 0.45 };

        div()
            .id(("rmo-step", idx))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .px(px(8.0))
            .py(px(6.0))
            .rounded(px(5.0))
            .border_1()
            .border_color(border)
            .bg(bg)
            .opacity(opacity)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    on_seek_step(this, idx, window, cx);
                }),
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
                            .font_weight(if is_selected {
                                gpui_kit::FontWeight::BOLD
                            } else {
                                gpui_kit::FontWeight::SEMIBOLD
                            })
                            .text_color(text_primary())
                            .child(title),
                    )
                    .when(step.progress, |d| {
                        d.child(
                            div()
                                .text_size(px(10.0))
                                .text_color(rgb(0x9a4d00))
                                .child("own"),
                        )
                    }),
            )
            .when(!subtitle.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(10.5))
                        .text_color(text_muted())
                        .child(subtitle),
                )
            })
    });

    // Position the tape rows using -scroll_y offset + pin_y alignment
    let tape_offset_y = pin_y - replay.scroll_y;
    let tape_pane = div()
        .id("emd-rmo-tape-pane")
        .relative()
        .w(px(tape_w))
        .h(px(overlay_h))
        .bg(rgb(0xffffff))
        .border_1()
        .border_color(rgb(0x94a3b8))
        .rounded(px(8.0))
        .shadow_lg()
        .overflow_hidden()
        .on_scroll(cx.listener(move |this, ev: &ScrollEvent, window, cx| {
            cx.stop_propagation();
            let dy = match ev.delta {
                ScrollDelta::Pixels(p) => -f32::from(p.y),
                ScrollDelta::Lines(l) => -l.y * 36.0,
            };
            on_scroll_tape(this, dy, window, cx);
        }))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(tape_offset_y))
                .px(px(8.0))
                .flex()
                .flex_col()
                .gap(px(5.0))
                .children(visible_steps),
        )
        // Pin indicator bar
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(pin_y))
                .h(px(2.0))
                .bg(rgb(0x0055ff)),
        )
        // Header pill at top of tape
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .px(px(8.0))
                .py(px(5.0))
                .bg(hsla(0.0, 0.0, 0.98, 0.95))
                .border_b_1()
                .border_color(border_subtle())
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(text_primary())
                        .child(format!(
                            "RMO History ({}/{})",
                            replay.step_idx,
                            family.steps.len().saturating_sub(1)
                        )),
                )
                .child(
                    div()
                        .id("emd-rmo-close-btn")
                        .px(px(6.0))
                        .py(px(1.0))
                        .rounded(px(4.0))
                        .bg(rgb(0xf1f5f9))
                        .text_size(px(12.0))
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
        );

    let pin_connector = div()
        .w(px(pin_w))
        .h(px(overlay_h))
        .flex()
        .flex_col()
        .pt(px(pin_y - 8.0))
        .items_center()
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(rgb(0x0055ff))
                .child(if flipped { "◀━" } else { "━▶" }),
        );

    let preview_card = div()
        .id("emd-rmo-preview-card")
        .w(px(preview_w))
        .max_h(px(overlay_h))
        .rounded(px(8.0))
        .border_2()
        .border_color(rmo_hdr())
        .bg(rmo_bg())
        .shadow_lg()
        .overflow_hidden()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .px(px(10.0))
                .py(px(6.0))
                .bg(rmo_hdr())
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(text_primary())
                        .child(cur_step.rmo_snapshot.title.clone()),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(text_primary())
                        .child(if cur_step.is_blank {
                            "Initial".to_string()
                        } else {
                            format!("Step {}", replay.step_idx)
                        }),
                ),
        )
        .child(
            div()
                .p(px(8.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .children(render_gwt_card_body(&cur_step.rmo_snapshot, scale)),
        );

    let row = if flipped {
        div()
            .flex()
            .flex_row()
            .items_start()
            .child(preview_card)
            .child(pin_connector)
            .child(tape_pane)
    } else {
        div()
            .flex()
            .flex_row()
            .items_start()
            .child(tape_pane)
            .child(pin_connector)
            .child(preview_card)
    };

    deferred(
        div()
            .absolute()
            .left(px(anchor_x))
            .top(px(anchor_y))
            .child(row),
    )
    .with_priority(10)
    .into_any_element()
}
