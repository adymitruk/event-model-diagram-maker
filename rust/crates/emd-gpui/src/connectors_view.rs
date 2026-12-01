use crate::theme::{connector_hot, connector_ink};
use emd_core::BitSet;
use emd_layout::{ConnectorBand, ConnectorPrimitive, ElbowKind};
use gpui_kit::{
    App, AnyElement, Bounds, IntoElement, ParentElement, PathBuilder, Pixels, Point, Styled,
    Window, canvas, fill, px, size,
};

#[derive(Clone)]
pub struct PortShaft {
    pub rel_x: Option<f32>,
    pub arrow_up: bool,
    pub arrow_down: bool,
    pub alpha: f32,
    pub hot: bool,
}

#[derive(Clone)]
pub struct HighlightFilter {
    pub active: bool,
    pub focus_fade: f32,
    pub active_joins: BitSet,
    pub active_cards: BitSet,
}

impl HighlightFilter {
    fn alpha_and_color_for_joins(&self, join_idxs: &[usize], local_cards: &[usize]) -> (f32, bool) {
        if !self.active {
            return (1.0, false);
        }
        let lit = join_idxs.iter().any(|&j| self.active_joins.contains(j))
            || local_cards.iter().any(|&c| self.active_cards.contains(c));
        if lit {
            (1.0, true)
        } else {
            (self.focus_fade, false)
        }
    }
}

/// Renders one dual-band horizontal/vertical connector row (upper or lower)
/// in a single GPU `canvas()` call, culled strictly to `[vis_x0, vis_x1]`.
pub fn paint_band_canvas(
    band: ConnectorBand,
    origin_x: f32,
    vis_x0: f32,
    vis_x1: f32,
    band_width: f32,
    filter: HighlightFilter,
) -> AnyElement {
    let h = band.band_height.max(16.0);
    let band_y_top = band.y_top;

    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let bx = f32::from(bounds.origin.x) - origin_x;
            let by = f32::from(bounds.origin.y) - band_y_top;

            for prim in band.visible_primitives(vis_x0, vis_x1) {
                match prim {
                    ConnectorPrimitive::HRun {
                        y,
                        x0,
                        x1,
                        join_idxs,
                    } => {
                        let (alpha, hot) = filter.alpha_and_color_for_joins(join_idxs, &[]);
                        let col = if hot { connector_hot() } else { connector_ink(alpha) };
                        let stroke_w = if hot { 2.2 } else { 1.6 };
                        window.paint_quad(fill(
                            Bounds {
                                origin: Point::new(px(bx + *x0), px(by + *y - stroke_w * 0.5)),
                                size: size(px((*x1 - *x0).max(1.0)), px(stroke_w)),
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
                        let (alpha, hot) =
                            filter.alpha_and_color_for_joins(join_idxs, local_cards);
                        let col = if hot { connector_hot() } else { connector_ink(alpha) };
                        let stroke_w = if hot { 2.2 } else { 1.6 };
                        window.paint_quad(fill(
                            Bounds {
                                origin: Point::new(px(bx + *x - stroke_w * 0.5), px(by + *y0)),
                                size: size(px(stroke_w), px((*y1 - *y0).max(1.0))),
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
                        let (alpha, hot) = filter.alpha_and_color_for_joins(join_idxs, &[]);
                        let col = if hot { connector_hot() } else { connector_ink(alpha) };
                        let stroke_w = if hot { 2.2 } else { 1.6 };
                        let half = *sz * 0.5;
                        let r = (half * 0.45).min(6.0);
                        let cx = bx + *x + half;
                        let cy = by + *y + half;
                        let mut pb = PathBuilder::stroke(px(stroke_w));
                        match kind {
                            ElbowKind::BottomRight => {
                                // Down from top? Wait: bottom-right means line enters from bottom (cx, y+sz) and exits right (x+sz, cy)
                                pb.move_to(Point::new(px(cx), px(by + *y + *sz)));
                                pb.line_to(Point::new(px(cx), px(cy + r)));
                                pb.curve_to(
                                    Point::new(px(cx + r), px(cy)),
                                    Point::new(px(cx), px(cy)),
                                );
                                pb.line_to(Point::new(px(bx + *x + *sz), px(cy)));
                            }
                            ElbowKind::TopLeft => {
                                // Enters from left (x, cy) and exits top (cx, y)
                                pb.move_to(Point::new(px(bx + *x), px(cy)));
                                pb.line_to(Point::new(px(cx - r), px(cy)));
                                pb.curve_to(
                                    Point::new(px(cx), px(cy - r)),
                                    Point::new(px(cx), px(cy)),
                                );
                                pb.line_to(Point::new(px(cx), px(by + *y)));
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
                    } => {
                        let half = *sz * 0.5;
                        let vx = bx + *x + half;
                        let hy = by + *y + half;

                        // Vertical pass-through underneath hop
                        let (va, vhot) = filter.alpha_and_color_for_joins(v_join_idxs, &[]);
                        let vcol = if vhot { connector_hot() } else { connector_ink(va) };
                        let vw = if vhot { 2.2 } else { 1.6 };
                        window.paint_quad(fill(
                            Bounds {
                                origin: Point::new(px(vx - vw * 0.5), px(by + *y)),
                                size: size(px(vw), px(*sz)),
                            },
                            vcol,
                        ));

                        // Horizontal hop arc over the vertical
                        let (ha, hhot) = filter.alpha_and_color_for_joins(h_join_idxs, &[]);
                        let hcol = if hhot { connector_hot() } else { connector_ink(ha) };
                        let hw = if hhot { 2.2 } else { 1.6 };
                        let r = half * 0.65;
                        let mut pb = PathBuilder::stroke(px(hw));
                        pb.move_to(Point::new(px(bx + *x), px(hy)));
                        pb.line_to(Point::new(px(vx - r), px(hy)));
                        pb.curve_to(
                            Point::new(px(vx + r), px(hy)),
                            Point::new(px(vx), px(hy - r * 1.35)),
                        );
                        pb.line_to(Point::new(px(bx + *x + *sz), px(hy)));
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, hcol);
                        }
                    }
                    ConnectorPrimitive::ArrowHead {
                        up,
                        x,
                        y,
                        size: sz,
                        join_idxs,
                    } => {
                        let (alpha, hot) = filter.alpha_and_color_for_joins(join_idxs, &[]);
                        let col = if hot { connector_hot() } else { connector_ink(alpha) };
                        let cx = bx + *x + *sz * 0.5;
                        let tip_y = if *up { by + *y + 2.0 } else { by + *y + *sz - 2.0 };
                        let base_y = if *up { tip_y + 7.0 } else { tip_y - 7.0 };
                        let mut pb = PathBuilder::fill();
                        pb.add_polygon(
                            &[
                                Point::new(px(cx), px(tip_y)),
                                Point::new(px(cx - 4.5), px(base_y)),
                                Point::new(px(cx + 4.5), px(base_y)),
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

fn paint_port_shafts_canvas(shafts: Vec<PortShaft>) -> gpui_kit::Canvas<()> {
    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let y0 = f32::from(bounds.origin.y);
            let h = f32::from(bounds.size.height);
            let y1 = y0 + h;
            let origin_x = f32::from(bounds.origin.x);
            let half_w = f32::from(bounds.size.width) * 0.5;

            for sh in &shafts {
                let col = if sh.hot {
                    connector_hot()
                } else {
                    connector_ink(sh.alpha)
                };
                let cx = origin_x + sh.rel_x.unwrap_or(half_w);
                let stroke_w = if sh.hot { 2.2 } else { 1.6 };

                window.paint_quad(fill(
                    Bounds {
                        origin: Point::new(px(cx - stroke_w * 0.5), px(y0)),
                        size: size(px(stroke_w), px(h.max(1.0))),
                    },
                    col,
                ));

                if sh.arrow_up {
                    let mut pb = PathBuilder::fill();
                    pb.add_polygon(
                        &[
                            Point::new(px(cx), px(y0 + 1.0)),
                            Point::new(px(cx - 4.5), px(y0 + 8.0)),
                            Point::new(px(cx + 4.5), px(y0 + 8.0)),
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
                            Point::new(px(cx), px(y1 - 1.0)),
                            Point::new(px(cx - 4.5), px(y1 - 8.0)),
                            Point::new(px(cx + 4.5), px(y1 - 8.0)),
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

pub fn paint_ports_gap_fixed(height: f32, shafts: Vec<PortShaft>) -> AnyElement {
    paint_port_shafts_canvas(shafts)
        .w_full()
        .h(px(height.max(8.0)))
        .into_any_element()
}

pub fn paint_ports_gap_flex(min_h: f32, shafts: Vec<PortShaft>) -> AnyElement {
    paint_port_shafts_canvas(shafts)
        .w_full()
        .flex_1()
        .min_h(px(min_h.max(8.0)))
        .into_any_element()
}

/// Paints a vertical corridor segment inside a UBA, MBA, or LBA cell gap.
pub fn paint_vertical_gap(
    height: f32,
    arrow_up: bool,
    arrow_down: bool,
    alpha: f32,
    hot: bool,
) -> AnyElement {
    paint_ports_gap_fixed(
        height,
        vec![PortShaft {
            rel_x: None,
            arrow_up,
            arrow_down,
            alpha,
            hot,
        }],
    )
}

/// Paints a pixel-exact vertical riser span inside the LBA grid for cross-join outbound ports.
pub fn paint_vertical_riser(x: f32, y0: f32, y1: f32, alpha: f32, hot: bool) -> AnyElement {
    let h = (y1 - y0).max(1.0);
    let col = if hot {
        connector_hot()
    } else {
        connector_ink(alpha)
    };
    let stroke_w = if hot { 2.2 } else { 1.6 };
    gpui_kit::div()
        .absolute()
        .left(px(x - 3.0))
        .top(px(y0))
        .w(px(6.0))
        .h(px(h))
        .child(
            canvas(
                move |_bounds, _window, _cx| (),
                move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
                    let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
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
