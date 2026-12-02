use crate::theme::{border_subtle, card_colors, map_bg, map_fg, text_muted, text_primary};
use emd_core::BoardState;
use emd_layout::BoardLayout;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    Styled, Window, deferred, div, hsla, px, rgb,
};

#[derive(Clone)]
pub struct ClippedCueItem {
    pub kind: String,
    pub title: String,
    pub on_left: bool,
}

pub fn collect_clipped_cues(
    state: &BoardState,
    layout: &BoardLayout,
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
        cues.push(ClippedCueItem {
            kind: card.kind.clone(),
            title,
            on_left,
        });
    }
    cues
}

pub fn render_clipped_end_cues(
    cues: &[ClippedCueItem],
    pointer: (f32, f32),
    viewport_w: f32,
    viewport_h: f32,
) -> Option<AnyElement> {
    if cues.is_empty() {
        return None;
    }
    let left: Vec<&ClippedCueItem> = cues.iter().filter(|c| c.on_left).collect();
    let right: Vec<&ClippedCueItem> = cues.iter().filter(|c| !c.on_left).collect();

    let mut chips: Vec<AnyElement> = Vec::new();
    let gap = 14.0f32;
    let stack = 6.0f32;
    let chip_h = 26.0f32;

    for (side_is_left, list) in [(true, left), (false, right)] {
        if list.is_empty() {
            continue;
        }
        let total_h = (list.len() as f32) * chip_h + ((list.len().saturating_sub(1)) as f32) * stack;
        let mut top = (pointer.1 - total_h * 0.5).clamp(8.0, (viewport_h - chip_h - 8.0).max(8.0));
        for item in list {
            let text = if side_is_left {
                format!("‹ {}", item.title)
            } else {
                format!("{} ›", item.title)
            };
            let approx_w = (text.chars().count() as f32 * 6.8 + 18.0).clamp(72.0, 260.0);
            let left_px = if side_is_left {
                (pointer.0 - gap - approx_w).clamp(8.0, (viewport_w - approx_w - 8.0).max(8.0))
            } else {
                (pointer.0 + gap).clamp(8.0, (viewport_w - approx_w - 8.0).max(8.0))
            };
            let (hdr_bg, body_bg) = card_colors(&item.kind);
            chips.push(
                div()
                    .absolute()
                    .left(px(left_px))
                    .top(px(top))
                    .h(px(chip_h))
                    .px(px(8.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(hdr_bg)
                    .bg(body_bg)
                    .shadow_md()
                    .flex()
                    .items_center()
                    .text_size(px(11.5))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(text_primary())
                    .child(text)
                    .into_any_element(),
            );
            top = (top + chip_h + stack).min((viewport_h - chip_h - 8.0).max(8.0));
        }
    }

    Some(
        deferred(div().absolute().inset_0().children(chips))
            .with_priority(24)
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
        .border_color(rgb(0x8ab4f8))
        .bg(rgb(0xe8f0ff))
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
                    .border_color(rgb(0xbcd3fa))
                    .text_size(px(13.0))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(rgb(0x0055ff))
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
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(rgb(0x0044cc))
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
                    .border_color(rgb(0xbcd3fa))
                    .text_size(px(13.0))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(rgb(0x0055ff))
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

    deferred(
        div()
            .id("help-popover")
            .absolute()
            .left(px(10.0))
            .top(px(42.0))
            .w(px(360.0))
            .p(px(12.0))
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
                    .child(swatch("pro", "PRO", "Processor — automated translation/policy"))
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
                                    .border_color(rgb(0xe8d56a))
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
                    .child("• Switch to ✎ Edit to add WFLs/slices, link arrows (🔗), edit card data/screens (✎), or rename labels.")
                    .child("• Scroll to pan · Shift+Scroll for horizontal · Middle-drag to pan · Ctrl+Scroll to zoom · Esc closes."),
            ),
    )
    .with_priority(22)
    .into_any_element()
}

pub fn render_ast_popover<V: Render + 'static>(
    markdown: String,
    native_export_enabled: bool,
    cx: &mut Context<V>,
    on_copy: impl Fn(&mut V, &mut Window, &mut Context<V>) + Copy + 'static,
    on_export_md: impl Fn(&mut V, &mut Window, &mut Context<V>) + Copy + 'static,
    on_close: impl Fn(&mut V, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let preview: String = markdown.lines().take(28).collect::<Vec<_>>().join("\n");
    let line_count = markdown.lines().count();

    deferred(
        div()
            .id("ast-popover")
            .absolute()
            .left(px(10.0))
            .top(px(42.0))
            .w(px(520.0))
            .p(px(12.0))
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
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .child(format!("EMD AST Markdown ({line_count} lines)")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .id("ast-copy")
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(rgb(0x2563eb))
                                    .bg(rgb(0xe8f0ff))
                                    .text_size(px(11.0))
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x1d4ed8))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            on_copy(this, window, cx);
                                        }),
                                    )
                                    .child("Copy EMD.md"),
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
                                        .bg(rgb(0xffffff))
                                        .text_size(px(11.0))
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                on_export_md(this, window, cx);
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
                                    .text_size(px(11.0))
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
                    ),
            )
            .child(
                div()
                    .p(px(8.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(border_subtle())
                    .bg(rgb(0xf8fafc))
                    .text_size(px(10.5))
                    .text_color(text_primary())
                    .child(preview),
            ),
    )
    .with_priority(22)
    .into_any_element()
}

pub struct SettingsViewData {
    pub title: String,
    pub store_label: String,
    pub scale: f32,
    pub tile: f32,
    pub focus_fade: f32,
    pub hover_connectors: bool,
    pub hover_values: bool,
    pub hover_cards: bool,
    pub clipped_ends_cue: bool,
    pub hover_delay_ms: u32,
    pub native_export_enabled: bool,
}

#[derive(Clone, Copy)]
pub enum SettingsAction {
    EditBoardTitle,
    ScaleDelta(f32),
    ScaleSet(f32),
    TileDelta(f32),
    TileSet(f32),
    FadeDelta(f32),
    ToggleHoverConnectors,
    ToggleHoverValues,
    ToggleHoverCards,
    ToggleClippedEnds,
    DelayDelta(i32),
    DelaySet(u32),
    ExportMarkdown,
    ExportHtml,
    ExportEventsJson,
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
                rgb(0x2563eb)
            } else {
                border_subtle().into()
            })
            .bg(if active {
                rgb(0xe8f0ff)
            } else {
                rgb(0xffffff)
            })
            .text_size(px(10.5))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(if active {
                rgb(0x1d4ed8)
            } else {
                text_primary().into()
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
                rgb(0x8ab4f8)
            } else {
                border_subtle().into()
            })
            .bg(if on {
                rgb(0xf0f6ff)
            } else {
                rgb(0xffffff)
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

    let b_f_dn = small_btn(("fade-dn", 1), "−".into(), false, SettingsAction::FadeDelta(-0.05), cx);
    let b_f_up = small_btn(("fade-up", 1), "+".into(), false, SettingsAction::FadeDelta(0.05), cx);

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

    deferred(
        div()
            .id("settings-popover")
            .absolute()
            .left(px(10.0))
            .top(px(42.0))
            .w(px(320.0))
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
                    .child(b_rename),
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
                    .border_color(hsla(0.0, 0.0, 0.0, 0.08))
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
            .when(data.native_export_enabled, |d| {
                d.child(
                    div()
                        .border_t_1()
                        .border_color(hsla(0.0, 0.0, 0.0, 0.08))
                        .pt(px(6.0))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).child("Export files"))
                        .child(div().flex().flex_row().flex_wrap().gap(px(4.0)).child(exp_md).child(exp_html).child(exp_json)),
                )
            }),
    )
    .with_priority(22)
    .into_any_element()
}
