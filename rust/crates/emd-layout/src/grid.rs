use crate::router::{route_band, ConnectorBand, LocalVertical, RoutedJoin};
use emd_core::{
    BoardState, Collection, CorridorPlan, GwtCard, ProPair, Prop, RmoReplayIndex, UbaGapMode,
    WireNode,
};
use std::collections::HashMap;
use std::ops::RangeInclusive;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WireMetrics {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub struct LayoutConfig {
    pub scale: f32,
    pub tile: f32,
    pub col_min_w: f32,
    pub col_gap: f32,
    pub lane_gutter: f32,
    pub wfl_h: f32,
    pub gap_shaft_h: f32,
    pub uba_row_h: f32,
    pub merged_connectors: bool,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            scale: 1.0,
            tile: 6.0,
            col_min_w: 256.0,
            col_gap: 16.0,
            lane_gutter: 136.0,
            wfl_h: 44.0,
            gap_shaft_h: 36.0,
            uba_row_h: 72.0,
            merged_connectors: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    #[inline]
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    #[inline]
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    #[inline]
    pub fn cx(&self) -> f32 {
        self.x + self.w * 0.5
    }
}

#[derive(Debug, Clone)]
pub struct RmoTapeLayout {
    pub rmo_card_idx: usize,
    pub step_offsets: Vec<f32>, // cumulative Y offset for each replay step
    pub row_heights: Vec<f32>,
    pub total_h: f32,
    pub tape_w: f32,
    pub preview_w: f32,
    pub preview_h: f32,
}

impl RmoTapeLayout {
    /// $O(\log N)$ lookup of active step index under the pin for `scroll_y`.
    #[inline]
    pub fn step_at_y(&self, scroll_y: f32) -> usize {
        if self.step_offsets.is_empty() {
            return 0;
        }
        let pos = self
            .step_offsets
            .partition_point(|&top| top <= scroll_y + 0.5);
        pos.saturating_sub(1).min(self.step_offsets.len() - 1)
    }

    #[inline]
    pub fn max_y(&self) -> f32 {
        self.step_offsets.last().copied().unwrap_or(0.0)
    }
}

#[derive(Debug, Clone)]
pub struct BoardLayout {
    pub config: LayoutConfig,
    pub slices: usize,
    pub col_w: Vec<f32>,
    pub col_x: Vec<f32>, // len = slices + 1, starts at lane_gutter
    pub wfl_y: f32,
    pub uba_y: Vec<f32>,
    pub uba_h: Vec<f32>,
    pub upper_conn_y: f32,
    pub upper_band: ConnectorBand,
    pub mba_y: f32,
    pub mba_h: f32,
    pub lower_conn_y: f32,
    pub lower_band: ConnectorBand,
    pub lba_y: Vec<f32>,
    pub lba_h: Vec<f32>,
    pub gwt_y: f32,
    pub gwt_h: f32,
    pub board_w: f32,
    pub board_h: f32,
    pub card_rects: Vec<Rect>,
    pub cell_cards: HashMap<(usize, usize, String), Vec<usize>>, // (slc, band_tag, lane)
    pub rmo_tapes: HashMap<usize, RmoTapeLayout>,
    pub corridors: CorridorPlan,
    pub pro_pairs: Vec<ProPair>,
}

fn estimate_wire_size(node: &WireNode, scale: f32) -> (f32, f32) {
    match node {
        WireNode::Heading { text } => ((text.len() as f32 * 8.5 + 32.0) * scale, 26.0 * scale),
        WireNode::Label { caption, text, .. } => {
            let chars = caption.len() + text.len() + 2;
            ((chars as f32 * 7.5 + 24.0) * scale, 22.0 * scale)
        }
        WireNode::Text { caption, value, .. } | WireNode::Date { caption, value, .. } => {
            let chars = caption.len().max(value.len()).max(12);
            ((chars as f32 * 8.0 + 36.0) * scale, 40.0 * scale)
        }
        WireNode::Dropdown { caption, selected, .. } => {
            let chars = caption.len().max(selected.len()).max(10);
            ((chars as f32 * 8.0 + 44.0) * scale, 40.0 * scale)
        }
        WireNode::Radio { .. } => (80.0 * scale, 24.0 * scale),
        WireNode::Button { text, .. } => ((text.len() as f32 * 8.5 + 28.0) * scale, 28.0 * scale),
        WireNode::Span { text, .. } => ((text.len() as f32 * 7.5 + 12.0) * scale, 20.0 * scale),
        WireNode::Row { children, .. } => {
            let mut w = 0.0f32;
            let mut h = 24.0 * scale;
            for ch in children {
                let (cw, ch_h) = estimate_wire_size(ch, scale);
                w += cw + 8.0 * scale;
                h = h.max(ch_h);
            }
            (w, h)
        }
        WireNode::Col { children } => {
            let mut w = 120.0 * scale;
            let mut h = 12.0 * scale;
            for ch in children {
                let (cw, ch_h) = estimate_wire_size(ch, scale);
                w = w.max(cw);
                h += ch_h + 6.0 * scale;
            }
            (w + 16.0 * scale, h)
        }
        WireNode::Area { legend, children } | WireNode::Group { legend, children, .. } => {
            let mut w = (legend.len() as f32 * 8.0 + 40.0) * scale;
            let mut h = 24.0 * scale;
            for ch in children {
                let (cw, ch_h) = estimate_wire_size(ch, scale);
                w = w.max(cw + 16.0 * scale);
                h += ch_h + 6.0 * scale;
            }
            (w, h + 10.0 * scale)
        }
        WireNode::GameScene { .. } => (264.0 * scale, 168.0 * scale),
        WireNode::Table { headers, rows } => {
            let cols = headers.len().max(1);
            let w = (cols as f32 * 76.0 + 16.0) * scale;
            let h = ((rows.len().max(1) + 1) as f32 * 28.0 + 10.0) * scale;
            (w, h)
        }
    }
}

/// Shared per-column pixel widths for a `Collection` table, keeping layout sizing
/// and GPUI cell widths 100% identical.
pub fn collection_col_widths(col: &Collection, scale: f32) -> Vec<f32> {
    let n_cols = col
        .headers
        .len()
        .max(col.rows.iter().map(Vec::len).max().unwrap_or(0));
    if n_cols == 0 {
        return Vec::new();
    }
    let mut chars = vec![4usize; n_cols];
    let mut min_word_chars = vec![3usize; n_cols];
    for (ci, h) in col.headers.iter().enumerate() {
        chars[ci] = chars[ci].max(h.chars().count());
        let longest_word = h
            .split_whitespace()
            .map(|w| w.chars().count())
            .max()
            .unwrap_or(0);
        min_word_chars[ci] = min_word_chars[ci].max(longest_word);
    }
    for row in &col.rows {
        for (ci, cell) in row.iter().enumerate() {
            if ci < n_cols {
                let s = cell.value_str();
                chars[ci] = chars[ci].max(s.chars().count());
                let longest_word = s
                    .split_whitespace()
                    .map(|w| w.chars().count())
                    .max()
                    .unwrap_or(0);
                min_word_chars[ci] = min_word_chars[ci].max(longest_word);
            }
        }
    }
    let mut widths: Vec<f32> = chars
        .into_iter()
        .map(|len| ((len.clamp(3, 28) as f32) * 8.2 + 16.0) * scale)
        .collect();
    let min_widths: Vec<f32> = min_word_chars
        .into_iter()
        .map(|len| (((len.clamp(3, 18) as f32) * 8.2 + 16.0) * scale).max(36.0 * scale))
        .collect();
    let total: f32 = widths.iter().sum();
    let max_table_w = 760.0 * scale;
    if total > max_table_w && total > 1.0 {
        let min_total: f32 = min_widths.iter().sum();
        if min_total < max_table_w {
            let excess_sum: f32 = widths
                .iter()
                .zip(min_widths.iter())
                .map(|(w, m)| (*w - *m).max(0.0))
                .sum();
            let avail_excess = (max_table_w - min_total).max(0.0);
            if excess_sum > 1.0 {
                let ratio = (avail_excess / excess_sum).clamp(0.0, 1.0);
                for (w, m) in widths.iter_mut().zip(min_widths.iter()) {
                    *w = *m + (*w - *m).max(0.0) * ratio;
                }
            } else {
                widths = min_widths;
            }
        } else {
            let ratio = max_table_w / total;
            for w in &mut widths {
                *w = (*w * ratio).max(36.0 * scale);
            }
        }
    }
    widths
}

fn estimate_card_box(
    title: &str,
    props: &[Prop],
    collections: &[Collection],
    scale: f32,
) -> (f32, f32) {
    let min_w = 200.0 * scale;
    let title_w = (title.chars().count() as f32 * 9.2 + 48.0) * scale;
    let max_prop_chars = props
        .iter()
        .map(|p| p.name.chars().count() + p.value.chars().count() + 4)
        .max()
        .unwrap_or(14);
    let prop_w = (max_prop_chars as f32 * 8.2 + 42.0) * scale;

    let multi = collections.len() > 1;
    let mut max_table_w = 0.0f32;
    let mut collections_h = 0.0f32;
    for col in collections {
        let col_widths = collection_col_widths(col, scale);
        let tbl_w: f32 = col_widths.iter().sum::<f32>() + 18.0 * scale;
        max_table_w = max_table_w.max(tbl_w);

        if !col.caption.is_empty() && (multi || col.show_caption != Some(false)) {
            collections_h += 18.0 * scale;
        }
        if !col.headers.is_empty() {
            collections_h += 22.0 * scale;
        }
        for row in &col.rows {
            let mut row_lines = 1usize;
            for (ci, cell) in row.iter().enumerate() {
                let col_w = col_widths.get(ci).copied().unwrap_or(64.0 * scale);
                let cap = ((col_w - 10.0 * scale) / (7.6 * scale)).max(4.0);
                let lines = (cell.value_str().chars().count() as f32 / cap).ceil() as usize;
                row_lines = row_lines.max(lines.max(1));
            }
            collections_h += (row_lines as f32 * 16.0 + 6.0) * scale;
        }
        collections_h += 10.0 * scale;
    }

    let max_w_cap = if collections.is_empty() {
        340.0 * scale
    } else {
        820.0 * scale
    };
    let w = min_w
        .max(title_w)
        .max(prop_w)
        .max(max_table_w)
        .min(max_w_cap);
    let props_h: f32 = props
        .iter()
        .map(|p| {
            let name_w = (p.name.chars().count() as f32 * 7.2 + 16.0) * scale;
            let avail_val_w = (w - 22.0 * scale - name_w).max(60.0 * scale);
            let val_chars = p.value.chars().count().max(1) as f32;
            let lines = ((val_chars * 7.4 * scale) / avail_val_w).ceil().max(1.0);
            (lines * 16.0 + 4.0) * scale
        })
        .sum();
    let h = (38.0 * scale + props_h + collections_h + 16.0 * scale).max(60.0 * scale);
    (w, h)
}

pub fn estimate_gwt_card_size(c: &GwtCard, scale: f32) -> (f32, f32) {
    estimate_card_box(&c.title, &c.props, &c.collections, scale)
}

impl BoardLayout {
    pub fn compute(state: &BoardState, replay_index: &RmoReplayIndex, config: &LayoutConfig) -> Self {
        let s_scale = config.scale.max(0.2);
        let tile = config.tile.round().max(4.0);
        let lane_gutter = config.lane_gutter.round();
        let wfl_h = config.wfl_h.round();
        let slices = state.slices;
        let corridors = CorridorPlan::compute(state);
        let pro_pairs = state.pro_pairs();

        if slices == 0 {
            let uba_row_h = (52.0 * s_scale).max(40.0).ceil();
            let lba_row_h = (100.0 * s_scale).max(64.0).ceil();
            let mut cur_y = wfl_h;
            let mut uba_y = Vec::with_capacity(state.usrs.len());
            let mut uba_h = Vec::with_capacity(state.usrs.len());
            for _ in &state.usrs {
                uba_y.push(cur_y);
                uba_h.push(uba_row_h);
                cur_y += uba_row_h;
            }
            let upper_conn_y = cur_y;
            let upper_band_h = tile * 3.0;
            cur_y += upper_band_h;
            let mba_y = cur_y;
            let mba_h = (120.0 * s_scale).max(80.0).ceil();
            cur_y += mba_h;
            let lower_conn_y = cur_y;
            let lower_band_h = tile * 3.0;
            cur_y += lower_band_h;
            let mut lba_y = Vec::with_capacity(state.svcs.len());
            let mut lba_h = Vec::with_capacity(state.svcs.len());
            for _ in &state.svcs {
                lba_y.push(cur_y);
                lba_h.push(lba_row_h);
                cur_y += lba_row_h;
            }
            let gwt_y = cur_y;
            let gwt_h = (40.0 * s_scale).ceil();
            let board_h = (cur_y + gwt_h + 80.0).max(400.0);

            return Self {
                config: config.clone(),
                slices: 0,
                col_w: Vec::new(),
                col_x: vec![lane_gutter],
                wfl_y: 0.0,
                uba_y,
                uba_h,
                upper_conn_y,
                upper_band: ConnectorBand {
                    band_height: upper_band_h,
                    y_top: upper_conn_y,
                    ..ConnectorBand::default()
                },
                mba_y,
                mba_h,
                lower_conn_y,
                lower_band: ConnectorBand {
                    band_height: lower_band_h,
                    y_top: lower_conn_y,
                    ..ConnectorBand::default()
                },
                lba_y,
                lba_h,
                gwt_y,
                gwt_h,
                board_w: lane_gutter + 400.0,
                board_h,
                card_rects: Vec::new(),
                cell_cards: HashMap::new(),
                rmo_tapes: HashMap::new(),
                corridors,
                pro_pairs,
            };
        }

        let min_col_w = config.col_min_w * s_scale;
        let mut col_w = vec![min_col_w; slices];
        let mut est_sizes = vec![(0.0f32, 0.0f32); state.cards.len()];
        let mut cell_cards: HashMap<(usize, usize, String), Vec<usize>> = HashMap::new();

        for (idx, c) in state.cards.iter().enumerate() {
            let (cw, ch) = if c.kind == "pro" {
                let pair_opt = pro_pairs
                    .iter()
                    .find(|p| p.left_pro_id == c.id || p.right_pro_id == c.id);
                if let Some(pair) = pair_opt {
                    let has_props = state
                        .card(&pair.left_pro_id)
                        .is_some_and(|lc| !lc.props.is_empty())
                        || state
                            .card(&pair.right_pro_id)
                            .is_some_and(|rc| !rc.props.is_empty());
                    if has_props {
                        let ref_props = state
                            .card(&pair.left_pro_id)
                            .filter(|lc| !lc.props.is_empty())
                            .or_else(|| state.card(&pair.right_pro_id))
                            .map(|rc| rc.props.as_slice())
                            .unwrap_or(&[]);
                        let (ew, _) = estimate_card_box(&c.title, ref_props, &[], s_scale);
                        let compact_h = (30.0 * s_scale + ref_props.len() as f32 * 21.0 * s_scale + 8.0 * s_scale)
                            .max(54.0 * s_scale);
                        (ew.max(216.0 * s_scale), compact_h)
                    } else {
                        (130.0 * s_scale, 74.0 * s_scale)
                    }
                } else if !c.props.is_empty() {
                    let (ew, eh) = estimate_card_box(&c.title, &c.props, &[], s_scale);
                    (ew.max(216.0 * s_scale), eh.max(66.0 * s_scale))
                } else {
                    (160.0 * s_scale, 76.0 * s_scale)
                }
            } else if c.kind == "scr" {
                let (ww, wh) = c
                    .wire
                    .as_ref()
                    .map(|w| estimate_wire_size(w, s_scale))
                    .unwrap_or((180.0 * s_scale, 80.0 * s_scale));
                (ww + 24.0 * s_scale, wh + 44.0 * s_scale)
            } else {
                estimate_card_box(&c.title, &c.props, &c.collections, s_scale)
            };
            est_sizes[idx] = (cw, ch);
            if c.slc >= 1 && c.slc <= slices {
                let target_w = cw + config.col_gap * s_scale;
                if target_w > col_w[c.slc - 1] {
                    col_w[c.slc - 1] = target_w;
                }
                let band_tag = match c.band.as_str() {
                    "uba" => 0,
                    "mba" => 1,
                    _ => 2,
                };
                cell_cards
                    .entry((c.slc, band_tag, c.lane.clone()))
                    .or_default()
                    .push(idx);
            }
        }

        // Prevent inbound/outbound connector arrows from overflowing cards or columns at any tile size.
        let mut lower_in = vec![0usize; slices];
        let mut lower_out = vec![0usize; slices];
        let mut upper_in = vec![0usize; slices];
        let mut upper_out = vec![0usize; slices];
        let mut lower_in_targets: Vec<std::collections::HashSet<usize>> = vec![Default::default(); slices];
        let mut upper_in_targets: Vec<std::collections::HashSet<usize>> = vec![Default::default(); slices];
        for j in &state.joins {
            let Some(&fi) = state.card_by_id.get(&j.from_id) else {
                continue;
            };
            let Some(&ti) = state.card_by_id.get(&j.to_id) else {
                continue;
            };
            let fc = &state.cards[fi];
            let tc = &state.cards[ti];
            if fc.slc == 0 || tc.slc == 0 || fc.slc > slices || tc.slc > slices || fc.slc >= tc.slc
            {
                continue;
            }
            if fc.kind == "rmo" && (tc.kind == "scr" || tc.kind == "pro") {
                upper_out[fc.slc - 1] += 1;
                if config.merged_connectors {
                    upper_in_targets[tc.slc - 1].insert(ti);
                } else {
                    upper_in[tc.slc - 1] += 1;
                }
            } else {
                lower_out[fc.slc - 1] += 1;
                if config.merged_connectors {
                    lower_in_targets[tc.slc - 1].insert(ti);
                } else {
                    lower_in[tc.slc - 1] += 1;
                }
            }
        }
        if config.merged_connectors {
            for si in 0..slices {
                lower_in[si] = lower_in_targets[si].len();
                upper_in[si] = upper_in_targets[si].len();
            }
        }
        let mut has_lower_vert = vec![false; slices];
        let mut has_upper_vert = vec![false; slices];
        for s in 1..=slices {
            let has_mba_com = state
                .cards
                .iter()
                .any(|c| c.slc == s && c.band == "mba" && c.kind == "com");
            let has_lba_card = state.cards.iter().any(|c| c.slc == s && c.band == "lba");
            has_lower_vert[s - 1] = has_mba_com && has_lba_card;
            let has_mba = state
                .cards
                .iter()
                .any(|c| c.slc == s && c.band == "mba" && (c.kind == "com" || c.kind == "rmo"));
            let has_uba = state
                .cards
                .iter()
                .any(|c| c.slc == s && c.band == "uba" && (c.kind == "scr" || c.kind == "pro"));
            has_upper_vert[s - 1] = has_mba && has_uba;
        }
        for (idx, c) in state.cards.iter().enumerate() {
            if c.slc == 0 || c.slc > slices {
                continue;
            }
            let si = c.slc - 1;
            if c.band == "mba" && lower_in[si] > 0 {
                let min_in_w = lower_in[si] as f32 * tile + 16.0;
                est_sizes[idx].0 = est_sizes[idx].0.max(min_in_w);
            }
            if c.band == "uba" && upper_in[si] > 0 {
                let min_in_w = upper_in[si] as f32 * tile + 16.0;
                est_sizes[idx].0 = est_sizes[idx].0.max(min_in_w);
            }
            if c.band == "lba" && lower_out[si] > 0 {
                let base_offset = if has_lower_vert[si] { 0.5 } else { -0.5 };
                let half_span = (lower_out[si] as f32 + base_offset) * tile + 6.0;
                est_sizes[idx].0 = est_sizes[idx].0.max(half_span * 2.0);
            }
            if c.band == "mba" && upper_out[si] > 0 {
                let base_offset = if has_upper_vert[si] { 0.5 } else { -0.5 };
                let half_span = (upper_out[si] as f32 + base_offset) * tile + 6.0;
                est_sizes[idx].0 = est_sizes[idx].0.max(half_span * 2.0);
            }
            col_w[si] = col_w[si].max(est_sizes[idx].0 + config.col_gap * s_scale);
        }
        for si in 0..slices {
            let max_in = lower_in[si].max(upper_in[si]);
            if max_in > 0 {
                col_w[si] = col_w[si].max(max_in as f32 * tile + 28.0);
            }
            for (out_c, has_v) in [
                (lower_out[si], has_lower_vert[si]),
                (upper_out[si], has_upper_vert[si]),
            ] {
                if out_c > 0 {
                    let base_offset = if has_v { 0.5 } else { -0.5 };
                    let needed = 2.0 * ((out_c as f32 + base_offset) * tile + tile * 0.5) + 16.0;
                    col_w[si] = col_w[si].max(needed);
                }
            }
        }

        for g in &state.gwts {
            if g.slc >= 1 && g.slc <= slices {
                for gc in &g.cards {
                    let (gw, _) = estimate_gwt_card_size(gc, s_scale);
                    col_w[g.slc - 1] = col_w[g.slc - 1].max(gw + config.col_gap * s_scale);
                }
            }
        }

        for w in &mut col_w {
            *w = (*w * 0.5).ceil() * 2.0;
        }

        let mut col_x = Vec::with_capacity(slices + 1);
        let mut cur_x = lane_gutter;
        col_x.push(cur_x);
        for &w in &col_w {
            cur_x += w;
            col_x.push(cur_x);
        }
        let board_w = cur_x + 80.0;

        // Measure row heights: USR rows stay a constant compact height while UIs extend downward
        // past empty lanes; upper_conn_y sits below the bottom-most UI element across the board.
        let uba_step = (config.uba_row_h * s_scale).max(40.0).ceil();
        let uba_y: Vec<f32> = (0..state.usrs.len())
            .map(|u| (wfl_h + (u as f32) * uba_step).ceil())
            .collect();
        let uba_h = vec![uba_step; state.usrs.len()];
        let gear_sz = (44.0 * s_scale).round();
        let gear_r = (gear_sz * 0.5).round();
        let mut max_uba_card_bottom = wfl_h + (state.usrs.len() as f32) * uba_step;
        for (idx, c) in state.cards.iter().enumerate() {
            if c.band == "uba"
                && let Some(u_idx) = state.usrs.iter().position(|u| u.lane == c.lane)
            {
                let pair_opt = if c.kind == "pro" {
                    pro_pairs
                        .iter()
                        .find(|p| p.left_pro_id == c.id || p.right_pro_id == c.id)
                } else {
                    None
                };
                let in_pair = pair_opt.is_some();
                let has_pro_card = pair_opt.is_some_and(|pair| {
                    state
                        .card(&pair.left_pro_id)
                        .is_some_and(|lc| !lc.props.is_empty())
                        || state
                            .card(&pair.right_pro_id)
                            .is_some_and(|rc| !rc.props.is_empty())
                });
                let top_off = if in_pair && !has_pro_card {
                    (28.0 * s_scale).round()
                } else {
                    (8.0 * s_scale).round()
                };
                let card_h = if in_pair && !has_pro_card {
                    gear_sz
                } else if in_pair && has_pro_card {
                    est_sizes[idx].1 + (6.0 * s_scale).round() + gear_sz
                } else {
                    est_sizes[idx].1
                };
                let mode = corridors.uba_gap_mode(state, c.slc, u_idx);
                let extra_gap = if in_pair || mode != UbaGapMode::None {
                    config.gap_shaft_h * s_scale
                } else {
                    12.0 * s_scale
                };
                max_uba_card_bottom =
                    max_uba_card_bottom.max(uba_y[u_idx] + top_off + card_h + extra_gap);
            }
        }

        let mut mba_h = (120.0 * s_scale).max(80.0);
        for (idx, c) in state.cards.iter().enumerate() {
            if c.band == "mba" {
                let map_h = state
                    .maps
                    .iter()
                    .filter(|m| m.slc == c.slc)
                    .count() as f32
                    * 24.0
                    * s_scale;
                mba_h = mba_h.max(est_sizes[idx].1 + tile * 4.0 + map_h + 16.0 * s_scale);
            }
        }

        let mut lba_h = vec![(100.0 * s_scale).max(64.0); state.svcs.len()];
        for (idx, c) in state.cards.iter().enumerate() {
            if c.band == "lba"
                && let Some(svc_idx) = state.svcs.iter().position(|s| s.lane == c.lane)
            {
                lba_h[svc_idx] =
                    lba_h[svc_idx].max(est_sizes[idx].1 + tile * 2.0 + 24.0 * s_scale);
            }
        }

        let mut gwt_h = 40.0 * s_scale;
        for s in 1..=slices {
            let mut slc_h = 0.0f32;
            for g in state.gwts.iter().filter(|g| g.slc == s) {
                let mut tl_h = if g.is_emd { 26.0 * s_scale } else { 12.0 * s_scale };
                for (ci, gc) in g.cards.iter().enumerate() {
                    let (_, ch) = estimate_gwt_card_size(gc, s_scale);
                    tl_h += ch;
                    if ci > 0 {
                        tl_h += tile * 2.0;
                    }
                }
                slc_h += tl_h + 12.0 * s_scale;
            }
            gwt_h = gwt_h.max(slc_h + 16.0 * s_scale);
        }

        for h in &mut lba_h {
            *h = h.ceil();
        }
        mba_h = mba_h.ceil();
        gwt_h = gwt_h.ceil();

        // Route connectors first so band heights determine MBA / LBA / GWT Y coordinates!
        let mut cross_upper = Vec::new();
        let mut cross_lower = Vec::new();
        for (j_idx, j) in state.joins.iter().enumerate() {
            let Some(&from_idx) = state.card_by_id.get(&j.from_id) else {
                continue;
            };
            let Some(&to_idx) = state.card_by_id.get(&j.to_id) else {
                continue;
            };
            let from_c = &state.cards[from_idx];
            let to_c = &state.cards[to_idx];
            if from_c.slc == 0
                || to_c.slc == 0
                || from_c.slc > slices
                || to_c.slc > slices
                || from_c.slc >= to_c.slc
            {
                continue;
            }
            let rj = RoutedJoin {
                join_idx: Some(j_idx),
                from_si: from_c.slc - 1,
                to_si: to_c.slc - 1,
                from_id: j.from_id.clone(),
                to_id: j.to_id.clone(),
                from_card_idx: Some(from_idx),
                to_card_idx: Some(to_idx),
                band: 0,
            };
            if from_c.kind == "rmo" && (to_c.kind == "scr" || to_c.kind == "pro") {
                cross_upper.push(rj);
            } else {
                cross_lower.push(rj);
            }
        }

        let mut local_upper = Vec::new();
        let mut local_lower = Vec::new();
        for s in 1..=slices {
            if let Some(com_idx) = state
                .cards
                .iter()
                .position(|c| c.slc == s && c.band == "mba" && c.kind == "com")
                && let Some(lba_idx) = state
                    .cards
                    .iter()
                    .position(|c| c.slc == s && c.band == "lba")
            {
                local_lower.push(LocalVertical {
                    si: s - 1,
                    from_card_idx: Some(com_idx),
                    to_card_idx: Some(lba_idx),
                    dir_up: false,
                    join_idx: None,
                });
            }
            if let Some(mba_idx) = state
                .cards
                .iter()
                .position(|c| c.slc == s && c.band == "mba" && (c.kind == "com" || c.kind == "rmo"))
                && let Some(uba_idx) = state
                    .cards
                    .iter()
                    .position(|c| c.slc == s && c.band == "uba" && (c.kind == "scr" || c.kind == "pro"))
            {
                let is_rmo = state.cards[mba_idx].kind == "rmo";
                local_upper.push(LocalVertical {
                    si: s - 1,
                    from_card_idx: Some(if is_rmo { mba_idx } else { uba_idx }),
                    to_card_idx: Some(if is_rmo { uba_idx } else { mba_idx }),
                    dir_up: is_rmo,
                    join_idx: None,
                });
            }
        }
        // Bridge lower-band joins targeting UBA cards (e.g. ERR -> SCR with empty MBA) through upper_band.
        for (j_idx, j) in state.joins.iter().enumerate() {
            let Some(&fi) = state.card_by_id.get(&j.from_id) else {
                continue;
            };
            let Some(&ti) = state.card_by_id.get(&j.to_id) else {
                continue;
            };
            let fc = &state.cards[fi];
            let tc = &state.cards[ti];
            if fc.slc == 0 || tc.slc == 0 || fc.slc >= tc.slc || tc.slc > slices {
                continue;
            }
            if fc.kind != "rmo" && tc.band == "uba" {
                let si = tc.slc - 1;
                if !local_upper.iter().any(|lv| lv.si == si) {
                    local_upper.push(LocalVertical {
                        si,
                        from_card_idx: None,
                        to_card_idx: Some(ti),
                        dir_up: true,
                        join_idx: Some(j_idx),
                    });
                }
            }
        }

        // Prefix-sum Y positions.
        let wfl_y = 0.0;
        let upper_conn_y = max_uba_card_bottom.ceil();
        let upper_band = route_band(
            slices,
            tile,
            &col_x,
            upper_conn_y,
            cross_upper,
            &local_upper,
            config.merged_connectors,
        );
        let mut cur_y = upper_conn_y + upper_band.band_height;

        let mba_y = cur_y;
        cur_y += mba_h;

        let lower_conn_y = cur_y;
        let lower_band = route_band(
            slices,
            tile,
            &col_x,
            lower_conn_y,
            cross_lower,
            &local_lower,
            config.merged_connectors,
        );
        cur_y += lower_band.band_height;

        let mut lba_y = Vec::with_capacity(state.svcs.len());
        for &h in &lba_h {
            lba_y.push(cur_y);
            cur_y += h;
        }

        let gwt_y = cur_y;
        cur_y += gwt_h;
        let board_h = cur_y + 80.0;

        // Compute concrete Rect for every card.
        let mut card_rects = vec![Rect::default(); state.cards.len()];
        for (idx, c) in state.cards.iter().enumerate() {
            if c.slc < 1 || c.slc > slices {
                continue;
            }
            let si = c.slc - 1;
            if c.kind == "pro"
                && let Some(pair) = pro_pairs
                    .iter()
                    .find(|p| p.left_pro_id == c.id || p.right_pro_id == c.id)
                && let Some(u) = state.usrs.iter().position(|u| u.lane == c.lane)
            {
                let has_pro_card = state
                    .card(&pair.left_pro_id)
                    .is_some_and(|lc| !lc.props.is_empty())
                    || state
                        .card(&pair.right_pro_id)
                        .is_some_and(|rc| !rc.props.is_empty());
                if has_pro_card {
                    let card_w = est_sizes[idx].0;
                    let half_w = card_w * 0.5;
                    let x = if pair.left_pro_id == c.id {
                        col_x[si + 1] - half_w
                    } else {
                        col_x[si]
                    };
                    let y = uba_y[u] + (8.0 * s_scale).round();
                    card_rects[idx] = Rect {
                        x,
                        y,
                        w: half_w,
                        h: est_sizes[idx].1,
                    };
                } else {
                    let x = if pair.left_pro_id == c.id {
                        col_x[si + 1] - gear_r
                    } else {
                        col_x[si]
                    };
                    let y = uba_y[u] + (28.0 * s_scale).round();
                    card_rects[idx] = Rect {
                        x,
                        y,
                        w: gear_r,
                        h: gear_sz,
                    };
                }
                continue;
            }
            let cw = est_sizes[idx].0.min(col_w[si] - 12.0 * s_scale);
            let ch = est_sizes[idx].1;
            let x = col_x[si] + (col_w[si] - cw) * 0.5;
            let y = match c.band.as_str() {
                "uba" => state
                    .usrs
                    .iter()
                    .position(|u| u.lane == c.lane)
                    .map(|u| uba_y[u] + (8.0 * s_scale).round())
                    .unwrap_or(0.0),
                "mba" => mba_y + tile * 2.0,
                _ => state
                    .svcs
                    .iter()
                    .position(|s| s.lane == c.lane)
                    .map(|s| lba_y[s] + tile * 2.0)
                    .unwrap_or(lower_conn_y),
            };
            card_rects[idx] = Rect { x, y, w: cw, h: ch };
        }

        // Precompute O(log N) tape offsets and footprints for every RMO replay family!
        let mut rmo_tapes = HashMap::new();
        for (&rmo_idx, family) in &replay_index.by_rmo_card_idx {
            let mut max_w = card_rects[rmo_idx].w.max(240.0 * s_scale);
            let mut max_h = card_rects[rmo_idx].h.max(96.0 * s_scale);
            let mut evt_max_w = 200.0 * s_scale;
            for st in &family.steps {
                let (sw, sh) = estimate_gwt_card_size(&st.rmo_snapshot, s_scale);
                max_w = max_w.max(sw);
                max_h = max_h.max(sh);
                if let Some(ev) = &st.evt_card {
                    let (ew, _) = estimate_gwt_card_size(ev, s_scale);
                    evt_max_w = evt_max_w.max(ew);
                }
            }

            let mut step_offsets = Vec::with_capacity(family.steps.len());
            let mut row_heights = Vec::with_capacity(family.steps.len());
            let pad = 5.0 * s_scale;
            let row_pad = 4.0 * s_scale;
            let gap = 6.0 * s_scale;
            let bar_h = 22.0 * s_scale;
            let mut acc_y = pad;
            for st in &family.steps {
                if st.wfl_header.is_some() {
                    acc_y += bar_h + gap;
                }
                step_offsets.push(acc_y - pad);
                let row_h = if st.is_blank {
                    34.0 * s_scale
                } else if let Some(ev) = &st.evt_card {
                    let (_, eh) = estimate_gwt_card_size(ev, s_scale);
                    eh.max(36.0 * s_scale)
                } else {
                    36.0 * s_scale
                };
                let full_row_h = row_h + row_pad;
                row_heights.push(full_row_h);
                acc_y += full_row_h + gap;
            }
            // Match HTML `.emd-rmo-replay` (`width: max-content; max-width: min(18rem * scale, 44vw)`):
            // size the tape from its event cards (not the wide RMO snapshot table) and cap at 288px * scale.
            let tape_w = (evt_max_w + 14.0 * s_scale).clamp(214.0 * s_scale, 288.0 * s_scale);
            rmo_tapes.insert(
                rmo_idx,
                RmoTapeLayout {
                    rmo_card_idx: rmo_idx,
                    step_offsets,
                    row_heights,
                    total_h: acc_y,
                    tape_w,
                    preview_w: max_w.min(460.0 * s_scale),
                    preview_h: max_h.min(520.0 * s_scale),
                },
            );
        }

        Self {
            config: config.clone(),
            slices,
            col_w,
            col_x,
            wfl_y,
            uba_y,
            uba_h,
            upper_conn_y,
            upper_band,
            mba_y,
            mba_h,
            lower_conn_y,
            lower_band,
            lba_y,
            lba_h,
            gwt_y,
            gwt_h,
            board_w,
            board_h,
            card_rects,
            cell_cards,
            rmo_tapes,
            corridors,
            pro_pairs,
        }
    }

    /// Exact integer horizontal center of 0-based slice `si`.
    #[inline]
    pub fn col_cx(&self, si: usize) -> f32 {
        (self.col_x[si] + self.col_x[si + 1]) * 0.5
    }

    /// $O(\log S)$ binary search returning 1-based inclusive slice range intersecting `[scroll_x, scroll_x + viewport_w]`.
    #[inline]
    pub fn visible_slices(&self, scroll_x: f32, viewport_w: f32) -> RangeInclusive<usize> {
        if self.slices == 0 {
            return 1..=0;
        }
        let vx0 = scroll_x;
        let vx1 = scroll_x + viewport_w.max(1.0);
        // col_x[s] is the RIGHT edge of 1-based slice s (0-based s-1).
        let first_idx = self.col_x[1..].partition_point(|&right_edge| right_edge < vx0);
        let first_slc = (first_idx + 1).clamp(1, self.slices);
        let last_idx = self.col_x[..self.slices].partition_point(|&left_edge| left_edge <= vx1);
        let last_slc = last_idx.clamp(first_slc, self.slices);
        first_slc..=last_slc
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use emd_core::events::CollectionCell;

    #[test]
    fn collection_col_widths_fit_pending_payments_and_scale_linearly() {
        let col = Collection {
            caption: "Pending Payments".to_string(),
            show_caption: Some(true),
            headers: vec![
                "poNumber".to_string(),
                "amount".to_string(),
                "cardLast4".to_string(),
                "result".to_string(),
            ],
            rows: vec![vec![
                CollectionCell::Text("PO-1".to_string()),
                CollectionCell::Text("$5".to_string()),
                CollectionCell::Text("4242".to_string()),
                CollectionCell::Text("CONF-8421".to_string()),
            ]],
        };

        let w1 = collection_col_widths(&col, 1.0);
        let w_half = collection_col_widths(&col, 0.5);

        assert_eq!(w1.len(), 4);
        // Each column must comfortably fit its longest header/cell token plus padding
        // without mid-word wrapping: len * 8.2 + 16.0
        assert!(w1[0] >= 8.0 * 8.2 + 16.0, "poNumber col too narrow: {}", w1[0]);
        assert!(w1[1] >= 6.0 * 8.2 + 16.0, "amount col too narrow: {}", w1[1]);
        assert!(w1[2] >= 9.0 * 8.2 + 16.0, "cardLast4 col too narrow: {}", w1[2]);
        assert!(w1[3] >= 9.0 * 8.2 + 16.0, "CONF-8421 col too narrow: {}", w1[3]);

        // Linear scaling with zoom factor
        for (a, b) in w1.iter().zip(w_half.iter()) {
            assert!((b - a * 0.5).abs() < 1e-3, "expected linear scale: {b} vs {}", a * 0.5);
        }
    }
}
