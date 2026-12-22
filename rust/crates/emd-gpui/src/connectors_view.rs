use crate::theme::{
    connector_ink, divider_color, surface_bg, surface_muted, text_muted, wfl_blue,
};
use emd_core::BitSet;
use emd_layout::{ConnectorBand, ConnectorPrimitive, ElbowKind};
use gpui_kit::{
    App, AnyElement, Bounds, Hsla, IntoElement, ParentElement, PathBuilder, Pixels, Point,
    Styled, Window, canvas, fill, hsla, px, size,
};
use std::collections::HashSet;

#[inline]
fn error_connector_ink(alpha: f32) -> Hsla {
    hsla(0.0, 0.78, 0.52, alpha.clamp(0.15, 1.0))
}

#[inline]
fn snap_px(v: f32) -> f32 {
    v.round()
}

#[inline]
fn stroke_w_for_tile(tile: f32) -> f32 {
    (tile * 0.085).clamp(1.0, 2.0)
}

#[derive(Clone)]
pub struct PortShaft {
    pub rel_x: Option<f32>,
    pub arrow_up: bool,
    pub arrow_down: bool,
    pub alpha: f32,
    pub hot: bool,
    pub is_error: bool,
}

#[derive(Clone)]
pub struct HighlightFilter {
    pub active: bool,
    pub focus_fade: f32,
    pub active_joins: BitSet,
    pub active_cards: BitSet,
    pub error_joins: BitSet,
    pub error_local_edges: HashSet<(usize, usize)>,
}

impl HighlightFilter {
    fn alpha_for(&self, join_idxs: &[usize], local_cards: &[usize]) -> f32 {
        if !self.active {
            return 1.0;
        }
        let lit = join_idxs.iter().any(|&j| self.active_joins.contains(j))
            || (!local_cards.is_empty()
                && local_cards.iter().all(|&c| self.active_cards.contains(c)));
        if lit { 1.0 } else { self.focus_fade }
    }

    fn is_error(&self, join_idxs: &[usize], local_cards: &[usize]) -> bool {
        if join_idxs.iter().any(|&j| self.error_joins.contains(j)) {
            return true;
        }
        if local_cards.len() >= 2 && !self.error_local_edges.is_empty() {
            for i in 0..local_cards.len() {
                for j in (i + 1)..local_cards.len() {
                    if self.error_local_edges.contains(&(local_cards[i], local_cards[j])) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn color_for(&self, join_idxs: &[usize], local_cards: &[usize]) -> Hsla {
        let alpha = self.alpha_for(join_idxs, local_cards);
        if self.is_error(join_idxs, local_cards) {
            error_connector_ink(alpha)
        } else {
            connector_ink(alpha)
        }
    }
}

/// Renders one dual-band horizontal/vertical connector row (upper or lower)
/// in a single GPU `canvas()` call, scaling stroke width cleanly with `tile`.
pub fn paint_band_canvas(
    band: ConnectorBand,
    origin_x: f32,
    vis_x0: f32,
    vis_x1: f32,
    band_width: f32,
    tile: f32,
    filter: HighlightFilter,
) -> AnyElement {
    let h = band.band_height.max(12.0);
    let band_y_top = band.y_top;
    let stroke_w = stroke_w_for_tile(tile);
    let arrow_hw = (tile * 0.24).clamp(2.2, 6.0);
    let arrow_h = (tile * 0.44).clamp(4.0, 11.0);

    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let bx = snap_px(f32::from(bounds.origin.x) - origin_x);
            let by = snap_px(f32::from(bounds.origin.y) - band_y_top);

            for prim in band.visible_primitives(vis_x0, vis_x1) {
                match prim {
                    ConnectorPrimitive::HRun {
                        y,
                        x0,
                        x1,
                        join_idxs,
                    } => {
                        let col = filter.color_for(join_idxs, &[]);
                        let px0 = snap_px(bx + *x0);
                        let px1 = snap_px(bx + *x1);
                        let py = snap_px(by + *y);
                        window.paint_quad(fill(
                            Bounds {
                                origin: Point::new(px(px0), px(py - stroke_w * 0.5)),
                                size: size(px((px1 - px0).max(1.0)), px(stroke_w)),
                            },
                            col,
                        ));
                    }
                    ConnectorPrimitive::VShaft {
                        x,
                        y0,
                        y1,
                        join_idxs,
                        local_cards,
                    } => {
                        let col = filter.color_for(join_idxs, local_cards);
                        let px_c = snap_px(bx + *x);
                        let py0 = snap_px(by + *y0);
                        let py1 = snap_px(by + *y1);
                        window.paint_quad(fill(
                            Bounds {
                                origin: Point::new(px(px_c - stroke_w * 0.5), px(py0)),
                                size: size(px(stroke_w), px((py1 - py0).max(1.0))),
                            },
                            col,
                        ));
                    }
                    ConnectorPrimitive::Elbow {
                        kind,
                        x,
                        y,
                        size: sz,
                        join_idxs,
                    } => {
                        let col = filter.color_for(join_idxs, &[]);
                        let half = *sz * 0.5;
                        let r = (*sz * 0.25).min(half);
                        let x_l = snap_px(bx + *x);
                        let x_r = snap_px(bx + *x + *sz);
                        let y_t = snap_px(by + *y);
                        let y_b = snap_px(by + *y + *sz);
                        let cx = snap_px(bx + *x + half);
                        let cy = snap_px(by + *y + half);
                        let mut pb = PathBuilder::stroke(px(stroke_w));
                        match kind {
                            ElbowKind::BottomRight => {
                                pb.move_to(Point::new(px(cx), px(y_b)));
                                pb.line_to(Point::new(px(cx), px(cy + r)));
                                pb.curve_to(
                                    Point::new(px(cx + r), px(cy)),
                                    Point::new(px(cx), px(cy)),
                                );
                                pb.line_to(Point::new(px(x_r), px(cy)));
                            }
                            ElbowKind::TopLeft => {
                                pb.move_to(Point::new(px(x_l), px(cy)));
                                pb.line_to(Point::new(px(cx - r), px(cy)));
                                pb.curve_to(
                                    Point::new(px(cx), px(cy - r)),
                                    Point::new(px(cx), px(cy)),
                                );
                                pb.line_to(Point::new(px(cx), px(y_t)));
                            }
                        }
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, col);
                        }
                    }
                    ConnectorPrimitive::Hop {
                        x,
                        y,
                        size: sz,
                        h_join_idxs,
                        v_join_idxs,
                        v_local_cards,
                    } => {
                        let half = *sz * 0.5;
                        let x_l = snap_px(bx + *x);
                        let x_r = snap_px(bx + *x + *sz);
                        let y_t = snap_px(by + *y);
                        let y_b = snap_px(by + *y + *sz);
                        let vx = snap_px(bx + *x + half);
                        let hy = snap_px(by + *y + half);

                        let vcol = filter.color_for(v_join_idxs, v_local_cards);
                        window.paint_quad(fill(
                            Bounds {
                                origin: Point::new(px(vx - stroke_w * 0.5), px(y_t)),
                                size: size(px(stroke_w), px((y_b - y_t).max(1.0))),
                            },
                            vcol,
                        ));

                        let hcol = filter.color_for(h_join_idxs, &[]);
                        let r = *sz * 0.3;
                        let mut pb = PathBuilder::stroke(px(stroke_w));
                        pb.move_to(Point::new(px(x_l), px(hy)));
                        pb.line_to(Point::new(px(vx - r), px(hy)));
                        let arc_segs = 12usize;
                        for step in 1..=arc_segs {
                            let t = (step as f32 / arc_segs as f32) * std::f32::consts::PI;
                            pb.line_to(Point::new(px(vx - r * t.cos()), px(hy - r * t.sin())));
                        }
                        pb.line_to(Point::new(px(x_r), px(hy)));
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, hcol);
                        }
                    }
                    ConnectorPrimitive::Merge {
                        x,
                        y,
                        size: sz,
                        h_join_idxs,
                        branch_join_idxs,
                    } => {
                        let mut union_joins = h_join_idxs.clone();
                        for &jid in branch_join_idxs {
                            if !union_joins.contains(&jid) {
                                union_joins.push(jid);
                            }
                        }
                        let half = *sz * 0.5;
                        let r = (*sz * 0.25).min(half);
                        let x_l = snap_px(bx + *x);
                        let x_r = snap_px(bx + *x + *sz);
                        let y_b = snap_px(by + *y + *sz);
                        let cx = snap_px(bx + *x + half);
                        let cy = snap_px(by + *y + half);

                        let h_col_left = filter.color_for(h_join_idxs, &[]);
                        window.paint_quad(fill(
                            Bounds {
                                origin: Point::new(px(x_l), px(cy - stroke_w * 0.5)),
                                size: size(px((cx - x_l).max(1.0)), px(stroke_w)),
                            },
                            h_col_left,
                        ));

                        let h_col_right = filter.color_for(&union_joins, &[]);
                        window.paint_quad(fill(
                            Bounds {
                                origin: Point::new(px(cx), px(cy - stroke_w * 0.5)),
                                size: size(px((x_r - cx).max(1.0)), px(stroke_w)),
                            },
                            h_col_right,
                        ));

                        let b_col = filter.color_for(branch_join_idxs, &[]);
                        let mut pb = PathBuilder::stroke(px(stroke_w));
                        pb.move_to(Point::new(px(cx), px(y_b)));
                        pb.line_to(Point::new(px(cx), px(cy + r)));
                        pb.curve_to(
                            Point::new(px(cx + r), px(cy)),
                            Point::new(px(cx), px(cy)),
                        );
                        pb.line_to(Point::new(px(x_r), px(cy)));
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, b_col);
                        }
                    }
                    ConnectorPrimitive::ArrowHead {
                        up,
                        x,
                        y,
                        size: sz,
                        join_idxs,
                    } => {
                        let col = filter.color_for(join_idxs, &[]);
                        let cx = snap_px(bx + *x + *sz * 0.5);
                        let y_t = snap_px(by + *y);
                        let y_b = snap_px(by + *y + *sz);
                        let tip_y = if *up { y_t + 0.5 } else { y_b - 0.5 };
                        let base_y = if *up { tip_y + arrow_h } else { tip_y - arrow_h };
                        let mut pb = PathBuilder::fill();
                        pb.add_polygon(
                            &[
                                Point::new(px(cx), px(tip_y)),
                                Point::new(px(cx - arrow_hw), px(base_y)),
                                Point::new(px(cx + arrow_hw), px(base_y)),
                            ],
                            true,
                        );
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, col);
                        }
                    }
                }
            }
        },
    )
    .w(px(band_width))
    .h(px(h))
    .into_any_element()
}

fn paint_port_shafts_canvas(shafts: Vec<PortShaft>, tile: f32) -> gpui_kit::Canvas<()> {
    let stroke_w = stroke_w_for_tile(tile);
    let arrow_hw = (tile * 0.24).clamp(2.2, 6.0);
    let arrow_h = (tile * 0.44).clamp(4.0, 11.0);
    let trim = arrow_h * 0.72;

    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let y0 = snap_px(f32::from(bounds.origin.y));
            let y1 = snap_px(f32::from(bounds.origin.y) + f32::from(bounds.size.height));
            let origin_x = snap_px(f32::from(bounds.origin.x));
            let half_w = f32::from(bounds.size.width) * 0.5;

            for sh in &shafts {
                let _ = sh.hot;
                let col = if sh.is_error {
                    error_connector_ink(sh.alpha)
                } else {
                    connector_ink(sh.alpha)
                };
                let cx = snap_px(origin_x + sh.rel_x.unwrap_or(half_w));
                let line_y0 = if sh.arrow_up { (y0 + trim).min(y1) } else { y0 };
                let line_y1 = if sh.arrow_down { (y1 - trim).max(line_y0) } else { y1 };

                if line_y1 > line_y0 {
                    window.paint_quad(fill(
                        Bounds {
                            origin: Point::new(px(cx - stroke_w * 0.5), px(line_y0)),
                            size: size(px(stroke_w), px((line_y1 - line_y0).max(1.0))),
                        },
                        col,
                    ));
                }

                if sh.arrow_up {
                    let mut pb = PathBuilder::fill();
                    pb.add_polygon(
                        &[
                            Point::new(px(cx), px(y0 + 0.5)),
                            Point::new(px(cx - arrow_hw), px(y0 + arrow_h)),
                            Point::new(px(cx + arrow_hw), px(y0 + arrow_h)),
                        ],
                        true,
                    );
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, col);
                    }
                }
                if sh.arrow_down {
                    let mut pb = PathBuilder::fill();
                    pb.add_polygon(
                        &[
                            Point::new(px(cx), px(y1 - 0.5)),
                            Point::new(px(cx - arrow_hw), px(y1 - arrow_h)),
                            Point::new(px(cx + arrow_hw), px(y1 - arrow_h)),
                        ],
                        true,
                    );
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, col);
                    }
                }
            }
        },
    )
}

pub fn paint_ports_gap_fixed(height: f32, tile: f32, shafts: Vec<PortShaft>) -> AnyElement {
    paint_port_shafts_canvas(shafts, tile)
        .w_full()
        .h(px(height.max(8.0)))
        .into_any_element()
}

pub fn paint_ports_gap_flex(min_h: f32, tile: f32, shafts: Vec<PortShaft>) -> AnyElement {
    paint_port_shafts_canvas(shafts, tile)
        .w_full()
        .flex_1()
        .min_h(px(min_h.max(8.0)))
        .into_any_element()
}

/// Paints a pixel-exact vertical riser span inside the LBA grid for cross-join outbound ports.
pub fn paint_vertical_riser(
    x: f32,
    y0: f32,
    y1: f32,
    tile: f32,
    alpha: f32,
    is_error: bool,
) -> AnyElement {
    let snapped_x = snap_px(x);
    let sy0 = snap_px(y0);
    let sy1 = snap_px(y1);
    let h = (sy1 - sy0).max(1.0);
    let col = if is_error {
        error_connector_ink(alpha)
    } else {
        connector_ink(alpha)
    };
    let stroke_w = stroke_w_for_tile(tile);
    gpui_kit::div()
        .absolute()
        .left(px(snapped_x - 3.0))
        .top(px(sy0))
        .w(px(6.0))
        .h(px(h))
        .child(
            canvas(
                move |_bounds, _window, _cx| (),
                move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
                    let cx = snap_px(f32::from(bounds.origin.x) + 3.0);
                    window.paint_quad(fill(
                        Bounds {
                            origin: Point::new(px(cx - stroke_w * 0.5), bounds.origin.y),
                            size: size(px(stroke_w), bounds.size.height),
                        },
                        col,
                    ));
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// Paints the Web-faithful horizontal blue workflow arrow (`.wfl::before` / `.wfl.continues::before`).
pub fn paint_wfl_arrow(
    width: f32,
    pad_left: f32,
    continues_right: bool,
    color: Hsla,
) -> AnyElement {
    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let x_start = f32::from(bounds.origin.x) + pad_left;
            let x_end = f32::from(bounds.origin.x) + f32::from(bounds.size.width);
            let mid_y =
                (f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5).round();
            if x_end <= x_start + 1.0 {
                return;
            }

            if continues_right || (x_end - x_start) <= 16.0 {
                window.paint_quad(fill(
                    Bounds {
                        origin: Point::new(px(x_start), px(mid_y - 2.0)),
                        size: size(px((x_end - x_start).max(1.0)), px(4.0)),
                    },
                    color,
                ));
                return;
            }

            let tip_x = (x_end - 6.0).max(x_start + 14.0);
            let neck_x = (tip_x - 14.0).max(x_start);
            if neck_x > x_start {
                window.paint_quad(fill(
                    Bounds {
                        origin: Point::new(px(x_start), px(mid_y - 2.0)),
                        size: size(px(neck_x - x_start), px(4.0)),
                    },
                    color,
                ));
            }
            let mut pb = PathBuilder::fill();
            pb.add_polygon(
                &[
                    Point::new(px(neck_x), px(mid_y - 8.0)),
                    Point::new(px(tip_x), px(mid_y)),
                    Point::new(px(neck_x), px(mid_y + 8.0)),
                ],
                true,
            );
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w(px(width))
    .h(px(24.0))
    .into_any_element()
}

/// Paints a crisp 3-bar hamburger menu icon inside a 16x14 canvas.
pub fn paint_burger_icon(color: Hsla) -> AnyElement {
    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let x = (cx - 6.5).round();
            let mid_y = cy.round();
            for dy in [-4.0f32, 0.0, 4.0] {
                window.paint_quad(fill(
                    Bounds {
                        origin: Point::new(px(x), px(mid_y + dy - 1.0)),
                        size: size(px(13.0), px(2.0)),
                    },
                    color,
                ));
            }
        },
    )
    .w(px(16.0))
    .h(px(14.0))
    .into_any_element()
}

/// Paints a crisp pushpin icon (upright when `pinned`, tilted when unpinned).
pub fn paint_pin_icon(pinned: bool, color: Hsla) -> AnyElement {
    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let angle: f32 = if pinned { 0.0 } else { 0.68 };
            let (sin_a, cos_a) = angle.sin_cos();
            let pt = |dx: f32, dy: f32| -> Point<Pixels> {
                Point::new(
                    px(cx + dx * cos_a - dy * sin_a),
                    px(cy + dx * sin_a + dy * cos_a),
                )
            };

            // Cap + tapered body + collar (outline when unpinned, solid when pinned).
            let mut cap = PathBuilder::fill();
            cap.add_polygon(
                &[
                    pt(-3.6, -6.0),
                    pt(3.6, -6.0),
                    pt(3.6, -4.3),
                    pt(-3.6, -4.3),
                ],
                true,
            );
            if let Ok(path) = cap.build() {
                window.paint_path(path, color);
            }

            let mut body = PathBuilder::fill();
            body.add_polygon(
                &[
                    pt(-2.3, -4.4),
                    pt(2.3, -4.4),
                    pt(3.1, 0.4),
                    pt(5.0, 0.4),
                    pt(5.0, 2.0),
                    pt(-5.0, 2.0),
                    pt(-5.0, 0.4),
                    pt(-3.1, 0.4),
                ],
                true,
            );
            if let Ok(path) = body.build() {
                window.paint_path(path, color);
            }

            let mut needle = PathBuilder::stroke(px(1.8));
            needle.move_to(pt(0.0, 1.8));
            needle.line_to(pt(0.0, 6.4));
            if let Ok(path) = needle.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w(px(16.0))
    .h(px(16.0))
    .into_any_element()
}

/// Paints a 16×16 export/share tray with an upward-right arrow.
pub fn paint_export_icon(color: Hsla) -> AnyElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let x0 = f32::from(bounds.origin.x);
            let y0 = f32::from(bounds.origin.y);
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let cx = x0 + w * 0.5;
            let cy = y0 + h * 0.5;

            // Open box / tray on left-bottom
            let mut tray = PathBuilder::stroke(px(1.6));
            tray.move_to(Point::new(px(cx - 1.5), px(cy - 4.5)));
            tray.line_to(Point::new(px(cx - 5.5), px(cy - 4.5)));
            tray.line_to(Point::new(px(cx - 5.5), px(cy + 5.5)));
            tray.line_to(Point::new(px(cx + 4.5), px(cy + 5.5)));
            tray.line_to(Point::new(px(cx + 4.5), px(cy + 1.5)));
            if let Ok(path) = tray.build() {
                window.paint_path(path, color);
            }

            // Diagonal share arrow up-right
            let mut arrow = PathBuilder::stroke(px(1.7));
            arrow.move_to(Point::new(px(cx - 1.0), px(cy + 1.0)));
            arrow.line_to(Point::new(px(cx + 5.5), px(cy - 5.5)));
            arrow.move_to(Point::new(px(cx + 1.5), px(cy - 5.5)));
            arrow.line_to(Point::new(px(cx + 5.5), px(cy - 5.5)));
            arrow.line_to(Point::new(px(cx + 5.5), px(cy - 1.5)));
            if let Ok(path) = arrow.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w(px(16.0))
    .h(px(16.0))
    .into_any_element()
}

/// Paints a 16×16 magnifying glass search icon.
pub fn paint_search_icon(color: Hsla) -> AnyElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let lc = cx - 1.5;
            let rc = cy - 1.5;
            let r = 4.6_f32;

            let mut ring = PathBuilder::stroke(px(1.65));
            let steps = 16;
            for i in 0..=steps {
                let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                let pt = Point::new(px(lc + r * a.cos()), px(rc + r * a.sin()));
                if i == 0 {
                    ring.move_to(pt);
                } else {
                    ring.line_to(pt);
                }
            }
            if let Ok(path) = ring.build() {
                window.paint_path(path, color);
            }

            let mut handle = PathBuilder::stroke(px(1.85));
            handle.move_to(Point::new(px(lc + 3.2), px(rc + 3.2)));
            handle.line_to(Point::new(px(cx + 5.8), px(cy + 5.8)));
            if let Ok(path) = handle.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w(px(16.0))
    .h(px(16.0))
    .into_any_element()
}

fn build_gear_half_polygon(seam_x: f32, cy: f32, gear_size: f32, is_left: bool) -> Vec<Point<Pixels>> {
    let sc = gear_size / 48.0;
    let ro = 21.0 * sc;
    let ri = 15.5 * sc;
    let rb = 7.0 * sc;
    let sign = if is_left { -1.0f32 } else { 1.0f32 };

    // Right-hemisphere profile (mirrored by `sign` for left half), starting at top seam -> bottom seam,
    // then returning upward along the inner bore semicircle to form one simple closed polygon.
    let outer_angles_r: &[(f32, f32)] = &[
        (-90.0, ro),
        (-81.0, ro),
        (-77.0, ri),
        (-58.0, ri),
        (-54.0, ro),
        (-36.0, ro),
        (-32.0, ri),
        (-13.0, ri),
        (-9.0, ro),
        (9.0, ro),
        (13.0, ri),
        (32.0, ri),
        (36.0, ro),
        (54.0, ro),
        (58.0, ri),
        (77.0, ri),
        (81.0, ro),
        (90.0, ro),
    ];

    let mut pts = Vec::with_capacity(outer_angles_r.len() + 15);
    for &(deg, r) in outer_angles_r {
        let rad = deg.to_radians();
        let dx = rad.cos() * r * sign;
        let dy = rad.sin() * r;
        pts.push(Point::new(px(seam_x + dx), px(cy + dy)));
    }
    let bore_steps = 12usize;
    for step in 0..=bore_steps {
        let deg = 90.0 - (step as f32 / bore_steps as f32) * 180.0;
        let rad = deg.to_radians();
        let dx = rad.cos() * rb * sign;
        let dy = rad.sin() * rb;
        pts.push(Point::new(px(seam_x + dx), px(cy + dy)));
    }
    pts
}

/// Paints a flush split-gear half PRO + horizontal dock elbow for a 2-slice PRO unit.
#[allow(clippy::too_many_arguments)]
pub fn paint_pro_gear_half_dock(
    is_left: bool,
    gear_size: f32,
    gear_top_offset: f32,
    col_cx_rel: f32,
    tile: f32,
    gear_fill: Hsla,
    shaft_alpha: f32,
    shaft_error: bool,
) -> AnyElement {
    paint_pro_dock_impl(
        is_left,
        gear_size,
        gear_top_offset + gear_size * 0.5,
        col_cx_rel,
        None,
        tile,
        gear_fill,
        shaft_alpha,
        shaft_error,
    )
}

#[allow(clippy::too_many_arguments)]
fn paint_pro_dock_impl(
    is_left: bool,
    gear_size: f32,
    center_y_rel: f32,
    col_cx_rel: f32,
    card_half_w: Option<f32>,
    tile: f32,
    gear_fill: Hsla,
    shaft_alpha: f32,
    shaft_error: bool,
) -> AnyElement {
    let stroke_w = stroke_w_for_tile(tile);
    let arrow_hw = (tile * 0.24).clamp(2.2, 6.0);
    let arrow_h = (tile * 0.44).clamp(4.0, 11.0);
    let r = (tile * 0.25).min(tile * 0.5).clamp(2.5, 6.0);

    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let x0 = snap_px(f32::from(bounds.origin.x));
            let y0 = snap_px(f32::from(bounds.origin.y));
            let w = f32::from(bounds.size.width);
            let y1 = snap_px(f32::from(bounds.origin.y) + f32::from(bounds.size.height));
            let cy = snap_px(y0 + center_y_rel);
            let col_cx = snap_px(x0 + col_cx_rel);
            let line_col = if shaft_error {
                error_connector_ink(shaft_alpha)
            } else {
                connector_ink(shaft_alpha)
            };
            let gear_col = hsla(gear_fill.h, gear_fill.s, gear_fill.l, gear_fill.a * shaft_alpha);
            let seam_x = if is_left { f32::from(bounds.origin.x) + w } else { f32::from(bounds.origin.x) };
            let edge_offset = card_half_w.unwrap_or_else(|| gear_size * (21.0 / 48.0));
            let target_edge_x = if is_left {
                seam_x - edge_offset
            } else {
                seam_x + edge_offset
            };

            if is_left {
                let stem_top = snap_px((cy + r).min(y1));
                if y1 > stem_top {
                    window.paint_quad(fill(
                        Bounds {
                            origin: Point::new(px(col_cx - stroke_w * 0.5), px(stem_top)),
                            size: size(px(stroke_w), px((y1 - stem_top).max(1.0))),
                        },
                        line_col,
                    ));
                }
                let mut pb = PathBuilder::stroke(px(stroke_w));
                pb.move_to(Point::new(px(col_cx), px(stem_top)));
                pb.curve_to(Point::new(px(col_cx + r), px(cy)), Point::new(px(col_cx), px(cy)));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, line_col);
                }

                let arrow_tip_x = (target_edge_x - 1.0).max(col_cx + r + 2.0);
                let horiz_start = col_cx + r;
                let horiz_end = (arrow_tip_x - arrow_h * 0.72).max(horiz_start);
                if horiz_end > horiz_start {
                    window.paint_quad(fill(
                        Bounds {
                            origin: Point::new(px(horiz_start), px(cy - stroke_w * 0.5)),
                            size: size(px((horiz_end - horiz_start).max(1.0)), px(stroke_w)),
                        },
                        line_col,
                    ));
                }

                let mut apb = PathBuilder::fill();
                apb.add_polygon(
                    &[
                        Point::new(px(arrow_tip_x), px(cy)),
                        Point::new(px(arrow_tip_x - arrow_h), px(cy - arrow_hw)),
                        Point::new(px(arrow_tip_x - arrow_h), px(cy + arrow_hw)),
                    ],
                    true,
                );
                if let Ok(apath) = apb.build() {
                    window.paint_path(apath, line_col);
                }
            } else {
                let start_x = (target_edge_x - 1.0).min(col_cx - r);
                let horiz_end = (col_cx - r).max(start_x);
                if horiz_end > start_x {
                    window.paint_quad(fill(
                        Bounds {
                            origin: Point::new(px(start_x), px(cy - stroke_w * 0.5)),
                            size: size(px((horiz_end - start_x).max(1.0)), px(stroke_w)),
                        },
                        line_col,
                    ));
                }

                let stem_top = snap_px((cy + r).min(y1));
                let mut pb = PathBuilder::stroke(px(stroke_w));
                pb.move_to(Point::new(px(horiz_end), px(cy)));
                pb.curve_to(Point::new(px(col_cx), px(stem_top)), Point::new(px(col_cx), px(cy)));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, line_col);
                }

                if y1 > stem_top {
                    window.paint_quad(fill(
                        Bounds {
                            origin: Point::new(px(col_cx - stroke_w * 0.5), px(stem_top)),
                            size: size(px(stroke_w), px((y1 - stem_top).max(1.0))),
                        },
                        line_col,
                    ));
                }
            }

            if card_half_w.is_none() {
                let poly = build_gear_half_polygon(seam_x, cy, gear_size, is_left);
                let mut gpb = PathBuilder::fill();
                gpb.add_polygon(&poly, true);
                if let Ok(gpath) = gpb.build() {
                    window.paint_path(gpath, gear_col);
                }
            }
        },
    )
    .size_full()
    .into_any_element()
}

/// Paints a crisp 20×20 8-tooth gear icon for the Settings toolbar button.
pub fn paint_settings_gear_icon(color: Hsla) -> AnyElement {
    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            for is_left in [true, false] {
                let poly = build_gear_half_polygon(cx, cy, 21.0, is_left);
                let mut pb = PathBuilder::fill();
                pb.add_polygon(&poly, true);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .w(px(20.0))
    .h(px(20.0))
    .into_any_element()
}

/// Paints a crisp 14×14 Git-branch / history-head fork icon.
pub fn paint_branch_icon(color: Hsla) -> AnyElement {
    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let lx = cx - 3.2;
            let rx = cx + 3.0;

            let mut trunk = PathBuilder::stroke(px(1.6));
            trunk.move_to(Point::new(px(lx), px(cy - 3.5)));
            trunk.line_to(Point::new(px(lx), px(cy + 3.5)));
            if let Ok(path) = trunk.build() {
                window.paint_path(path, color);
            }

            let mut branch = PathBuilder::stroke(px(1.6));
            branch.move_to(Point::new(px(lx), px(cy + 1.5)));
            branch.curve_to(Point::new(px(rx), px(cy - 3.2)), Point::new(px(rx), px(cy + 1.5)));
            if let Ok(path) = branch.build() {
                window.paint_path(path, color);
            }

            paint_circle(window, lx, cy - 4.0, 2.0, color);
            paint_circle(window, lx, cy + 4.0, 2.0, color);
            paint_circle(window, rx, cy - 3.6, 2.0, color);
        },
    )
    .w(px(14.0))
    .h(px(14.0))
    .into_any_element()
}

/// Paints a full 8-tooth vector gear for standalone legacy PRO cards.
pub fn paint_pro_gear_full(gear_size: f32, gear_fill: Hsla) -> AnyElement {
    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let seam_x = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            for is_left in [true, false] {
                let poly = build_gear_half_polygon(seam_x, cy, gear_size, is_left);
                let mut pb = PathBuilder::fill();
                pb.add_polygon(&poly, true);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, gear_fill);
                }
            }
        },
    )
    .w(px(gear_size))
    .h(px(gear_size))
    .into_any_element()
}

fn paint_circle(
    window: &mut Window,
    cx: f32,
    cy: f32,
    radius: f32,
    color: Hsla,
) {
    let segs = 20usize;
    let mut pts = Vec::with_capacity(segs);
    for i in 0..segs {
        let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
        pts.push(Point::new(px(cx + radius * a.cos()), px(cy + radius * a.sin())));
    }
    let mut pb = PathBuilder::fill();
    pb.add_polygon(&pts, true);
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

/// Paints a responsive horizontal history scrubber track filling all available width.
pub fn paint_flex_scrub_canvas(
    frac: f32,
    cursor: usize,
    max_c: usize,
    show_ticks: bool,
    bounds_cell: std::rc::Rc<std::cell::Cell<(f32, f32)>>,
) -> AnyElement {
    let track_bg: Hsla = surface_muted();
    let fill_bg: Hsla = wfl_blue();
    let tick_done: Hsla = hsla(213.0 / 360.0, 0.85, 0.72, 1.0);
    let tick_todo: Hsla = text_muted();
    let ring_col = divider_color();
    let thumb_ring: Hsla = surface_bg();

    canvas(
        move |bounds: Bounds<Pixels>, _window, _cx| {
            bounds_cell.set((f32::from(bounds.origin.x), f32::from(bounds.size.width)));
        },
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let x0 = f32::from(bounds.origin.x);
            let w = f32::from(bounds.size.width);
            let cy = (f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5).round();
            let pad = 6.0f32;
            let usable = (w - pad * 2.0).max(1.0);
            let start_x = x0 + pad;
            let knob_x = start_x + usable * frac.clamp(0.0, 1.0);

            window.paint_quad(fill(
                Bounds {
                    origin: Point::new(px(start_x), px(cy - 3.0)),
                    size: size(px(usable), px(6.0)),
                },
                track_bg,
            ));
            paint_circle(window, start_x, cy, 3.0, track_bg);
            paint_circle(window, start_x + usable, cy, 3.0, track_bg);

            let fill_w = (knob_x - start_x).max(0.0);
            if fill_w > 0.5 {
                window.paint_quad(fill(
                    Bounds {
                        origin: Point::new(px(start_x), px(cy - 3.0)),
                        size: size(px(fill_w), px(6.0)),
                    },
                    fill_bg,
                ));
                paint_circle(window, start_x, cy, 3.0, fill_bg);
            }

            if show_ticks && max_c > 1 && max_c <= 40 {
                for step in 0..=max_c {
                    let tx = start_x + usable * (step as f32 / max_c as f32);
                    window.paint_quad(fill(
                        Bounds {
                            origin: Point::new(px(tx - 0.5), px(cy + 5.0)),
                            size: size(px(1.0), px(4.0)),
                        },
                        if step <= cursor { tick_done } else { tick_todo },
                    ));
                }
            }

            paint_circle(window, knob_x, cy, 6.8, ring_col);
            paint_circle(window, knob_x, cy, 6.0, thumb_ring);
            paint_circle(window, knob_x, cy, 4.2, fill_bg);
        },
    )
    .size_full()
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_vertical_requires_both_endpoints_active() {
        let mut active_cards = BitSet::with_capacity(8);
        // Only the LBA EVT (card 2) is active (e.g., during RMO history replay); COM (card 1) is NOT.
        active_cards.set(2);
        let filter = HighlightFilter {
            active: true,
            focus_fade: 0.2,
            active_joins: BitSet::with_capacity(8),
            active_cards,
            error_joins: BitSet::default(),
            error_local_edges: HashSet::new(),
        };
        assert!(
            (filter.alpha_for(&[], &[1, 2]) - 0.2).abs() < 1e-6,
            "COM->EVT local vertical must stay faded when only EVT is active"
        );

        let mut both = filter.clone();
        both.active_cards.set(1);
        assert!(
            (both.alpha_for(&[], &[1, 2]) - 1.0).abs() < 1e-6,
            "COM->EVT local vertical must light up when both COM and EVT are active"
        );
    }
}
