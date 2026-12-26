use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandKind {
    Upper,
    Lower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElbowKind {
    BottomRight,
    TopLeft,
}

#[derive(Debug, Clone)]
pub struct RoutedJoin {
    pub join_idx: Option<usize>, // Some(idx) into BoardState::joins; None for local vertical
    pub from_si: usize,          // 0-based slice index
    pub to_si: usize,            // 0-based slice index
    pub from_id: String,
    pub to_id: String,
    pub from_card_idx: Option<usize>,
    pub to_card_idx: Option<usize>,
    pub band: usize,
}

#[derive(Debug, Clone)]
pub struct LocalVertical {
    pub si: usize,
    pub from_card_idx: Option<usize>,
    pub to_card_idx: Option<usize>,
    pub dir_up: bool,
    pub join_idx: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct BandPort {
    pub si: usize,
    pub x: f32,
    pub card_idx: Option<usize>,
    pub join_idx: Option<usize>,
}

#[derive(Debug, Clone)]
pub enum ConnectorPrimitive {
    HRun {
        y: f32,
        x0: f32,
        x1: f32,
        join_idxs: Vec<usize>,
    },
    VShaft {
        x: f32,
        y0: f32,
        y1: f32,
        join_idxs: Vec<usize>,
        local_cards: Vec<usize>,
    },
    Elbow {
        kind: ElbowKind,
        x: f32,
        y: f32,
        size: f32,
        join_idxs: Vec<usize>,
    },
    Hop {
        x: f32,
        y: f32,
        size: f32,
        h_join_idxs: Vec<usize>,
        v_join_idxs: Vec<usize>,
        v_local_cards: Vec<usize>,
    },
    Merge {
        x: f32,
        y: f32,
        size: f32,
        h_join_idxs: Vec<usize>,
        branch_join_idxs: Vec<usize>,
    },
    ArrowHead {
        up: bool,
        x: f32,
        y: f32,
        size: f32,
        join_idxs: Vec<usize>,
    },
}

impl ConnectorPrimitive {
    pub fn x_min(&self) -> f32 {
        match self {
            ConnectorPrimitive::HRun { x0, x1, .. } => x0.min(*x1),
            ConnectorPrimitive::VShaft { x, .. } => *x - 2.0,
            ConnectorPrimitive::Elbow { x, .. }
            | ConnectorPrimitive::Hop { x, .. }
            | ConnectorPrimitive::Merge { x, .. }
            | ConnectorPrimitive::ArrowHead { x, .. } => *x,
        }
    }

    pub fn x_max(&self) -> f32 {
        match self {
            ConnectorPrimitive::HRun { x0, x1, .. } => x0.max(*x1),
            ConnectorPrimitive::VShaft { x, .. } => *x + 2.0,
            ConnectorPrimitive::Elbow { x, size, .. }
            | ConnectorPrimitive::Hop { x, size, .. }
            | ConnectorPrimitive::Merge { x, size, .. }
            | ConnectorPrimitive::ArrowHead { x, size, .. } => *x + *size,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConnectorHit {
    pub join_idxs: Vec<usize>,
    pub is_horizontal: bool,
    pub h_y: Option<f32>,
}

#[derive(Debug, Default, Clone)]
pub struct ConnectorBand {
    pub band_count: usize,
    pub band_height: f32,
    pub y_top: f32,
    pub routed_joins: Vec<RoutedJoin>,
    pub primitives: Vec<ConnectorPrimitive>,
    pub outbound_ports: Vec<BandPort>,
    pub inbound_ports: Vec<BandPort>,
}

impl ConnectorBand {
    /// Binary-search / scan primitives overlapping `[vis_x0, vis_x1]`.
    pub fn visible_primitives(&self, vis_x0: f32, vis_x1: f32) -> impl Iterator<Item = &ConnectorPrimitive> {
        // Primitives are ordered roughly left-to-right; scan only overlapping bounds.
        self.primitives
            .iter()
            .filter(move |p| p.x_max() >= vis_x0 - 32.0 && p.x_min() <= vis_x1 + 32.0)
    }

    /// Hit-tests connector primitives in board-absolute `(board_x, board_y)` coordinates.
    pub fn hit_test(&self, board_x: f32, board_y: f32, tol: f32) -> Option<ConnectorHit> {
        for prim in self.visible_primitives(board_x - tol, board_x + tol) {
            if let ConnectorPrimitive::HRun {
                y,
                x0,
                x1,
                join_idxs,
            } = prim
                && !join_idxs.is_empty()
                && (board_y - *y).abs() <= tol
                && board_x >= *x0 - tol
                && board_x <= *x1 + tol
            {
                return Some(ConnectorHit {
                    join_idxs: join_idxs.clone(),
                    is_horizontal: true,
                    h_y: Some(*y),
                });
            }
        }
        for prim in self.visible_primitives(board_x - tol, board_x + tol) {
            if let ConnectorPrimitive::Hop {
                x,
                y,
                size,
                h_join_idxs,
                v_join_idxs,
                ..
            } = prim
                && board_x >= *x - tol * 0.5
                && board_x <= *x + *size + tol * 0.5
                && board_y >= *y - tol * 0.5
                && board_y <= *y + *size + tol * 0.5
            {
                let dy_h = (board_y - (*y + *size * 0.5)).abs();
                let dx_v = (board_x - (*x + *size * 0.5)).abs();
                if dy_h <= dx_v && !h_join_idxs.is_empty() {
                    return Some(ConnectorHit {
                        join_idxs: h_join_idxs.clone(),
                        is_horizontal: true,
                        h_y: Some(*y + *size * 0.5),
                    });
                } else if !v_join_idxs.is_empty() {
                    return Some(ConnectorHit {
                        join_idxs: v_join_idxs.clone(),
                        is_horizontal: false,
                        h_y: None,
                    });
                } else if !h_join_idxs.is_empty() {
                    return Some(ConnectorHit {
                        join_idxs: h_join_idxs.clone(),
                        is_horizontal: true,
                        h_y: Some(*y + *size * 0.5),
                    });
                }
            }
        }
        for prim in self.visible_primitives(board_x - tol, board_x + tol) {
            if let ConnectorPrimitive::Merge {
                x,
                y,
                size,
                h_join_idxs,
                branch_join_idxs,
            } = prim
                && board_x >= *x - tol * 0.5
                && board_x <= *x + *size + tol * 0.5
                && board_y >= *y - tol * 0.5
                && board_y <= *y + *size + tol * 0.5
            {
                let mut join_idxs = h_join_idxs.clone();
                for &jid in branch_join_idxs {
                    if !join_idxs.contains(&jid) {
                        join_idxs.push(jid);
                    }
                }
                if !join_idxs.is_empty() {
                    return Some(ConnectorHit {
                        join_idxs,
                        is_horizontal: true,
                        h_y: Some(*y + *size * 0.5),
                    });
                }
            }
        }
        for prim in self.visible_primitives(board_x - tol, board_x + tol) {
            if let ConnectorPrimitive::Elbow {
                x,
                y,
                size,
                join_idxs,
                ..
            } = prim
                && !join_idxs.is_empty()
                && board_x >= *x - tol * 0.5
                && board_x <= *x + *size + tol * 0.5
                && board_y >= *y - tol * 0.5
                && board_y <= *y + *size + tol * 0.5
            {
                return Some(ConnectorHit {
                    join_idxs: join_idxs.clone(),
                    is_horizontal: true,
                    h_y: Some(*y + *size * 0.5),
                });
            }
        }
        for prim in self.visible_primitives(board_x - tol, board_x + tol) {
            if let ConnectorPrimitive::ArrowHead {
                x,
                y,
                size,
                join_idxs,
                ..
            } = prim
                && !join_idxs.is_empty()
                && board_x >= *x - tol * 0.5
                && board_x <= *x + *size + tol * 0.5
                && board_y >= *y - tol * 0.5
                && board_y <= *y + *size + tol * 0.5
            {
                return Some(ConnectorHit {
                    join_idxs: join_idxs.clone(),
                    is_horizontal: false,
                    h_y: None,
                });
            }
        }
        for prim in self.visible_primitives(board_x - tol, board_x + tol) {
            if let ConnectorPrimitive::VShaft {
                x,
                y0,
                y1,
                join_idxs,
                ..
            } = prim
                && !join_idxs.is_empty()
                && (board_x - *x).abs() <= tol
                && board_y >= *y0 - tol
                && board_y <= *y1 + tol
            {
                return Some(ConnectorHit {
                    join_idxs: join_idxs.clone(),
                    is_horizontal: false,
                    h_y: None,
                });
            }
        }
        None
    }
}

#[inline]
fn through_slice(from_si: usize, to_si: usize, si: usize) -> bool {
    from_si < si && si < to_si
}

#[inline]
fn band_conflicts(a: &RoutedJoin, b: &RoutedJoin) -> bool {
    through_slice(a.from_si, a.to_si, b.to_si)
        || through_slice(b.from_si, b.to_si, a.to_si)
        || through_slice(a.from_si, a.to_si, b.from_si)
        || through_slice(b.from_si, b.to_si, a.from_si)
}

#[inline]
fn bundle_conflicts_disjoint(a_from: usize, a_to: usize, o: &RoutedJoin) -> bool {
    !(a_to < o.from_si || o.to_si < a_from)
}

pub fn route_band(
    slice_count: usize,
    tile: f32,
    col_x: &[f32], // len = slice_count + 1
    y_top: f32,
    mut cross: Vec<RoutedJoin>,
    locals: &[LocalVertical],
    merged: bool,
) -> ConnectorBand {
    if slice_count == 0 {
        return ConnectorBand::default();
    }

    // Group cross joins by destination `to_id` so bundles stay on consecutive bands (unmerged)
    // or share one horizontal bus band (merged).
    let mut by_to: HashMap<String, Vec<RoutedJoin>> = HashMap::new();
    for (idx, mut j) in cross.drain(..).enumerate() {
        j.band = idx; // temporary tiebreaker id
        let key = if j.to_id.is_empty() {
            format!("\0{idx}")
        } else {
            j.to_id.clone()
        };
        by_to.entry(key).or_default().push(j);
    }

    struct Bundle {
        members: Vec<RoutedJoin>,
        leftness: usize,
        from_si: usize,
        to_si: usize,
        first_id: usize,
    }

    let mut bundles: Vec<Bundle> = by_to
        .into_values()
        .map(|mut members| {
            members.sort_by_key(|m| (m.from_si, m.to_si, m.band));
            let first = &members[0];
            let max_to = members.iter().map(|m| m.to_si).max().unwrap_or(first.to_si);
            Bundle {
                leftness: first.from_si + first.to_si,
                from_si: first.from_si,
                to_si: max_to,
                first_id: first.band,
                members,
            }
        })
        .collect();

    bundles.sort_by_key(|b| (b.leftness, b.from_si, b.to_si, b.first_id));

    let mut band_members: Vec<Vec<RoutedJoin>> = Vec::new();
    let mut leftness_floor = 0usize;
    let mut placed_joins = Vec::new();

    if merged {
        for mut bundle in bundles {
            let mut placed_at = None;
            for (b, existing) in band_members.iter().enumerate() {
                if existing
                    .iter()
                    .all(|o| !bundle_conflicts_disjoint(bundle.from_si, bundle.to_si, o))
                {
                    placed_at = Some(b);
                    break;
                }
            }
            let band = placed_at.unwrap_or(band_members.len());
            if band >= band_members.len() {
                band_members.resize_with(band + 1, Vec::new);
            }
            for mut j in bundle.members.drain(..) {
                j.band = band;
                band_members[band].push(j.clone());
                placed_joins.push(j);
            }
        }
    } else {
        for mut bundle in bundles {
            let n = bundle.members.len();
            let search_end = band_members.len() + n + 1;
            let mut placed_at = None;
            for b in leftness_floor..search_end {
                let mut ok = true;
                for k in 0..n {
                    if let Some(existing) = band_members.get(b + k)
                        && !existing.iter().all(|o| !band_conflicts(&bundle.members[k], o))
                    {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    placed_at = Some(b);
                    break;
                }
            }
            let b0 = placed_at.unwrap_or_else(|| leftness_floor.max(band_members.len()));
            for (k, mut j) in bundle.members.drain(..).enumerate() {
                let band = b0 + k;
                j.band = band;
                if band >= band_members.len() {
                    band_members.resize_with(band + 1, Vec::new);
                }
                band_members[band].push(j.clone());
                placed_joins.push(j);
            }
            leftness_floor = b0;
        }
    }

    let n_bands = band_members.len();
    let middle_tiles = (n_bands + 2).max(3);
    let band_height = middle_tiles as f32 * tile;

    // Group out/in per slice and local verticals.
    let mut out_from: Vec<Vec<usize>> = vec![Vec::new(); slice_count];
    let mut in_to: Vec<Vec<usize>> = vec![Vec::new(); slice_count];
    for (idx, j) in placed_joins.iter().enumerate() {
        if j.from_si < slice_count {
            out_from[j.from_si].push(idx);
        }
        if j.to_si < slice_count {
            in_to[j.to_si].push(idx);
        }
    }
    let sort_fn = |a_idx: &usize, b_idx: &usize| {
        let a = &placed_joins[*a_idx];
        let b = &placed_joins[*b_idx];
        (a.from_si + a.to_si)
            .cmp(&(b.from_si + b.to_si))
            .then_with(|| a.from_si.cmp(&b.from_si))
            .then_with(|| a.band.cmp(&b.band))
    };
    for list in &mut out_from {
        list.sort_by(sort_fn);
    }
    for list in &mut in_to {
        list.sort_by(sort_fn);
    }

    let mut local_by_si: HashMap<usize, Vec<&LocalVertical>> = HashMap::new();
    for lv in locals {
        local_by_si.entry(lv.si).or_default().push(lv);
    }

    let mut primitives = Vec::with_capacity(placed_joins.len() * 4 + locals.len() * 2);
    let mut outbound_ports = Vec::with_capacity(placed_joins.len());
    let mut inbound_ports = Vec::with_capacity(placed_joins.len());

    for si in 0..slice_count {
        let x_left = col_x[si];
        let x_right = col_x[si + 1];
        let cx = (x_left + x_right) * 0.5;
        let cx_tile = cx - tile * 0.5;
        let has_vert = local_by_si.contains_key(&si);
        let vert_cards: Vec<usize> = local_by_si
            .get(&si)
            .map(|list| {
                list.iter()
                    .flat_map(|lv| lv.from_card_idx.into_iter().chain(lv.to_card_idx))
                    .collect()
            })
            .unwrap_or_default();
        let vert_joins: Vec<usize> = local_by_si
            .get(&si)
            .map(|list| list.iter().filter_map(|lv| lv.join_idx).collect())
            .unwrap_or_default();

        struct InGroup {
            band: usize,
            to_id: String,
            join_idxs: Vec<usize>,
            member_idxs: Vec<usize>,
        }
        let mut in_groups: Vec<InGroup> = Vec::new();
        for &j_idx in &in_to[si] {
            let j = &placed_joins[j_idx];
            if merged
                && let Some(g) = in_groups
                    .iter_mut()
                    .find(|g| g.band == j.band && g.to_id == j.to_id)
            {
                if let Some(ji) = j.join_idx
                    && !g.join_idxs.contains(&ji)
                {
                    g.join_idxs.push(ji);
                }
                g.member_idxs.push(j_idx);
                continue;
            }
            in_groups.push(InGroup {
                band: j.band,
                to_id: j.to_id.clone(),
                join_idxs: j.join_idx.into_iter().collect(),
                member_idxs: vec![j_idx],
            });
        }

        let in_count = in_groups.len();
        let out_count = out_from[si].len();

        // Exact web tile placement (diagram/connectors.js):
        // Outbound slots sit right of local vertical (`outBase = hasVert ? 1 : 0`);
        // Inbound slots center around `cx_tile`.
        let out_base = if has_vert { 1.0 } else { 0.0 };
        let out_xs: Vec<f32> = (0..out_count)
            .map(|oi| cx_tile + tile * (oi as f32 + out_base))
            .collect();
        let in_start = if in_count > 0 {
            cx_tile - ((in_count as f32 - 1.0) * tile) * 0.5
        } else {
            cx_tile
        };
        let in_xs: Vec<f32> = (0..in_count)
            .map(|ii| in_start + tile * ii as f32)
            .collect();

        // Collect pass-through bands for this slice first (from_si < si < to_si) so
        // `hop_ys_at` can match exact horizontal runs.
        let mut through_by_band: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for j in &placed_joins {
            if through_slice(j.from_si, j.to_si, si)
                && let Some(ji) = j.join_idx
            {
                let entry = through_by_band.entry(j.band).or_default();
                if !entry.contains(&ji) {
                    entry.push(ji);
                }
            }
        }

        let obstacles_on_band =
            |b: usize, skip_out_oi: Option<usize>, skip_in_ii: Option<usize>| -> Vec<VerticalObstacle> {
                let mut obs = Vec::new();
                if has_vert {
                    obs.push(VerticalObstacle {
                        tile_x: cx_tile,
                        v_join_idxs: vert_joins.clone(),
                        v_local_cards: vert_cards.clone(),
                    });
                }
                for (oi, &j_idx) in out_from[si].iter().enumerate() {
                    if Some(oi) == skip_out_oi {
                        continue;
                    }
                    let pj = &placed_joins[j_idx];
                    if pj.band < b {
                        obs.push(VerticalObstacle {
                            tile_x: out_xs[oi],
                            v_join_idxs: pj.join_idx.into_iter().collect(),
                            v_local_cards: Vec::new(),
                        });
                    }
                }
                for (ii, grp) in in_groups.iter().enumerate() {
                    if Some(ii) == skip_in_ii {
                        continue;
                    }
                    if grp.band > b {
                        obs.push(VerticalObstacle {
                            tile_x: in_xs[ii],
                            v_join_idxs: grp.join_idxs.clone(),
                            v_local_cards: Vec::new(),
                        });
                    }
                }
                obs
            };

        let hop_ys_at = |tile_x: f32| -> Vec<f32> {
            let mut ys = Vec::new();
            for b in 0..n_bands {
                let obs = obstacles_on_band(b, None, None);
                if !obs.iter().any(|o| (o.tile_x - tile_x).abs() < 0.5) {
                    continue;
                }
                let mut covers = through_by_band.contains_key(&b);
                for (oi, &j_idx) in out_from[si].iter().enumerate() {
                    if placed_joins[j_idx].band == b
                        && out_xs[oi] + tile <= tile_x + 0.5
                        && tile_x < x_right - 0.5
                    {
                        covers = true;
                        break;
                    }
                }
                if !covers {
                    for (ii, grp) in in_groups.iter().enumerate() {
                        if grp.band == b
                            && tile_x + tile > x_left + 0.5
                            && tile_x < in_xs[ii] - 0.5
                        {
                            covers = true;
                            break;
                        }
                    }
                }
                if covers {
                    ys.push(y_top + (b as f32 + 1.0) * tile);
                }
            }
            ys
        };

        // Local vertical straight through the middle band (hopped so stroke never doubles over hops).
        if has_vert {
            emit_hopped_vshaft(
                &mut primitives,
                cx,
                y_top,
                y_top + band_height,
                &hop_ys_at(cx_tile),
                tile,
                vert_joins.clone(),
                vert_cards.clone(),
            );
        }

        // Outbound verticals + bottom-right elbow / curved merge + HRuns to slice right edge.
        let mut out_by_band: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        for (oi, &j_idx) in out_from[si].iter().enumerate() {
            let j = &placed_joins[j_idx];
            let by = y_top + (j.band as f32 + 1.0) * tile;
            let ox_left = out_xs[oi];
            let ox_mid = ox_left + tile * 0.5;
            let jids: Vec<usize> = j.join_idx.into_iter().collect();

            outbound_ports.push(BandPort {
                si,
                x: ox_mid,
                card_idx: j.from_card_idx,
                join_idx: j.join_idx,
            });
            emit_hopped_vshaft(
                &mut primitives,
                ox_mid,
                by + tile,
                y_top + band_height,
                &hop_ys_at(ox_left),
                tile,
                jids,
                Vec::new(),
            );
            out_by_band.entry(j.band).or_default().push((oi, j_idx));
        }

        let mut merged_out_bands: Vec<usize> = Vec::new();
        for (b, entries) in out_by_band {
            let by = y_top + (b as f32 + 1.0) * tile;
            if !merged {
                for (oi, j_idx) in entries {
                    let j = &placed_joins[j_idx];
                    let ox_left = out_xs[oi];
                    let jids: Vec<usize> = j.join_idx.into_iter().collect();
                    primitives.push(ConnectorPrimitive::Elbow {
                        kind: ElbowKind::BottomRight,
                        x: ox_left,
                        y: by,
                        size: tile,
                        join_idxs: jids.clone(),
                    });
                    let obs = obstacles_on_band(b, Some(oi), None);
                    emit_hopped_hrun(
                        &mut primitives,
                        by + tile * 0.5,
                        ox_left + tile,
                        x_right,
                        tile,
                        &jids,
                        &obs,
                    );
                }
                continue;
            }

            merged_out_bands.push(b);
            let mut running_jids = through_by_band.get(&b).cloned().unwrap_or_default();
            let mut cur_x = x_left;
            let obs = obstacles_on_band(b, None, None);

            for (idx_in_band, (oi, j_idx)) in entries.into_iter().enumerate() {
                let j = &placed_joins[j_idx];
                let ox_left = out_xs[oi];
                let jids: Vec<usize> = j.join_idx.into_iter().collect();

                if idx_in_band == 0 && running_jids.is_empty() {
                    primitives.push(ConnectorPrimitive::Elbow {
                        kind: ElbowKind::BottomRight,
                        x: ox_left,
                        y: by,
                        size: tile,
                        join_idxs: jids.clone(),
                    });
                } else {
                    emit_hopped_hrun(
                        &mut primitives,
                        by + tile * 0.5,
                        cur_x,
                        ox_left,
                        tile,
                        &running_jids,
                        &obs,
                    );
                    primitives.push(ConnectorPrimitive::Merge {
                        x: ox_left,
                        y: by,
                        size: tile,
                        h_join_idxs: running_jids.clone(),
                        branch_join_idxs: jids.clone(),
                    });
                }
                for jid in jids {
                    if !running_jids.contains(&jid) {
                        running_jids.push(jid);
                    }
                }
                cur_x = ox_left + tile;
            }

            emit_hopped_hrun(
                &mut primitives,
                by + tile * 0.5,
                cur_x,
                x_right,
                tile,
                &running_jids,
                &obs,
            );
        }

        // Pass-through horizontal bands crossing this slice (from_si < si < to_si).
        for (&b, jids) in &through_by_band {
            if merged && merged_out_bands.contains(&b) {
                continue;
            }
            let by = y_top + (b as f32 + 1.0) * tile;
            let obs = obstacles_on_band(b, None, None);
            emit_hopped_hrun(
                &mut primitives,
                by + tile * 0.5,
                x_left,
                x_right,
                tile,
                jids,
                &obs,
            );
        }

        // Inbound HRun from slice left edge + top-left elbow + vertical to band top.
        for (ii, grp) in in_groups.iter().enumerate() {
            let by = y_top + (grp.band as f32 + 1.0) * tile;
            let ax_left = in_xs[ii];
            let ax_mid = ax_left + tile * 0.5;
            for &m_idx in &grp.member_idxs {
                let mj = &placed_joins[m_idx];
                inbound_ports.push(BandPort {
                    si,
                    x: ax_mid,
                    card_idx: mj.to_card_idx,
                    join_idx: mj.join_idx,
                });
            }
            let obs = obstacles_on_band(grp.band, None, Some(ii));
            emit_hopped_hrun(
                &mut primitives,
                by + tile * 0.5,
                x_left,
                ax_left,
                tile,
                &grp.join_idxs,
                &obs,
            );
            primitives.push(ConnectorPrimitive::Elbow {
                kind: ElbowKind::TopLeft,
                x: ax_left,
                y: by,
                size: tile,
                join_idxs: grp.join_idxs.clone(),
            });
            emit_hopped_vshaft(
                &mut primitives,
                ax_mid,
                y_top,
                by,
                &hop_ys_at(ax_left),
                tile,
                grp.join_idxs.clone(),
                Vec::new(),
            );
        }
    }

    primitives.sort_by(|a, b| a.x_min().total_cmp(&b.x_min()));

    ConnectorBand {
        band_count: n_bands,
        band_height,
        y_top,
        routed_joins: placed_joins,
        primitives,
        outbound_ports,
        inbound_ports,
    }
}

struct VerticalObstacle {
    tile_x: f32,
    v_join_idxs: Vec<usize>,
    v_local_cards: Vec<usize>,
}

fn emit_hopped_vshaft(
    primitives: &mut Vec<ConnectorPrimitive>,
    x_mid: f32,
    y0: f32,
    y1: f32,
    hop_ys: &[f32],
    tile: f32,
    join_idxs: Vec<usize>,
    local_cards: Vec<usize>,
) {
    if y1 <= y0 + 0.5 {
        return;
    }
    let mut ys: Vec<f32> = hop_ys
        .iter()
        .copied()
        .filter(|&hy| hy + tile > y0 + 0.5 && hy < y1 - 0.5)
        .collect();
    ys.sort_by(|a, b| a.total_cmp(b));
    let mut cur = y0;
    let mut prev_hy: Option<f32> = None;
    for hy in ys {
        if prev_hy.is_some_and(|p| (p - hy).abs() < 0.5) {
            continue;
        }
        prev_hy = Some(hy);
        let seg_end = hy.min(y1);
        if seg_end > cur + 0.5 {
            primitives.push(ConnectorPrimitive::VShaft {
                x: x_mid,
                y0: cur,
                y1: seg_end,
                join_idxs: join_idxs.clone(),
                local_cards: local_cards.clone(),
            });
        }
        cur = cur.max(hy + tile);
    }
    if y1 > cur + 0.5 {
        primitives.push(ConnectorPrimitive::VShaft {
            x: x_mid,
            y0: cur,
            y1,
            join_idxs,
            local_cards,
        });
    }
}

fn emit_hopped_hrun(
    primitives: &mut Vec<ConnectorPrimitive>,
    y_mid: f32,
    x0: f32,
    x1: f32,
    tile: f32,
    h_join_idxs: &[usize],
    obstacles: &[VerticalObstacle],
) {
    if x1 <= x0 + 0.5 {
        return;
    }
    let y_band_top = y_mid - tile * 0.5;
    let mut cuts: Vec<&VerticalObstacle> = obstacles
        .iter()
        .filter(|obs| obs.tile_x + tile > x0 + 0.5 && obs.tile_x < x1 - 0.5)
        .collect();
    cuts.sort_by(|a, b| a.tile_x.total_cmp(&b.tile_x));

    // Group coincident vertical shafts at the same tile_x so one Hop carries all of their IDs
    let mut merged: Vec<(f32, Vec<usize>, Vec<usize>)> = Vec::with_capacity(cuts.len());
    for obs in cuts {
        if let Some(last) = merged.last_mut()
            && (last.0 - obs.tile_x).abs() < 0.5
        {
            for &jid in &obs.v_join_idxs {
                if !last.1.contains(&jid) {
                    last.1.push(jid);
                }
            }
            for &cid in &obs.v_local_cards {
                if !last.2.contains(&cid) {
                    last.2.push(cid);
                }
            }
            continue;
        }
        merged.push((
            obs.tile_x,
            obs.v_join_idxs.clone(),
            obs.v_local_cards.clone(),
        ));
    }

    let mut cur = x0;
    for (tile_x, v_joins, v_locals) in merged {
        let seg_end = tile_x.max(cur);
        if seg_end > cur + 0.5 {
            primitives.push(ConnectorPrimitive::HRun {
                y: y_mid,
                x0: cur,
                x1: seg_end,
                join_idxs: h_join_idxs.to_vec(),
            });
        }
        primitives.push(ConnectorPrimitive::Hop {
            x: tile_x,
            y: y_band_top,
            size: tile,
            h_join_idxs: h_join_idxs.to_vec(),
            v_join_idxs: v_joins,
            v_local_cards: v_locals,
        });
        cur = cur.max(tile_x + tile);
    }

    if x1 > cur + 0.5 {
        primitives.push(ConnectorPrimitive::HRun {
            y: y_mid,
            x0: cur,
            x1,
            join_idxs: h_join_idxs.to_vec(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_test_matches_hrun_and_vshaft_in_board_coords_and_ignores_empty_space() {
        let band = ConnectorBand {
            band_count: 1,
            band_height: 48.0,
            y_top: 400.0,
            primitives: vec![
                ConnectorPrimitive::HRun {
                    y: 424.0,
                    x0: 40.0,
                    x1: 180.0,
                    join_idxs: vec![3],
                },
                ConnectorPrimitive::VShaft {
                    x: 40.0,
                    y0: 424.0,
                    y1: 448.0,
                    join_idxs: vec![7],
                    local_cards: Vec::new(),
                },
            ],
            ..Default::default()
        };

        assert_eq!(
            band.hit_test(100.0, 424.0, 6.0),
            Some(ConnectorHit {
                join_idxs: vec![3],
                is_horizontal: true,
                h_y: Some(424.0),
            })
        );
        assert_eq!(
            band.hit_test(40.0, 440.0, 6.0),
            Some(ConnectorHit {
                join_idxs: vec![7],
                is_horizontal: false,
                h_y: None,
            })
        );
        assert_eq!(band.hit_test(10.0, 410.0, 4.0), None);
    }

    #[test]
    fn merged_routing_shares_one_band_and_emits_curved_merge_tiles() {
        let col_x: Vec<f32> = (0..=6).map(|i| i as f32 * 200.0).collect();
        let make_joins = || {
            (0..5)
                .map(|i| RoutedJoin {
                    join_idx: Some(i),
                    from_si: i,
                    to_si: 5,
                    from_id: format!("evt-{i}"),
                    to_id: "rmo-target".into(),
                    from_card_idx: Some(i),
                    to_card_idx: Some(10),
                    band: 0,
                })
                .collect::<Vec<_>>()
        };

        let unmerged = route_band(6, 16.0, &col_x, 0.0, make_joins(), &[], false);
        assert_eq!(unmerged.band_count, 5);

        let merged = route_band(6, 16.0, &col_x, 0.0, make_joins(), &[], true);
        assert_eq!(merged.band_count, 1, "5 EVTs to 1 RMO must share 1 band");

        let merges: Vec<_> = merged
            .primitives
            .iter()
            .filter_map(|p| match p {
                ConnectorPrimitive::Merge {
                    h_join_idxs,
                    branch_join_idxs,
                    ..
                } => Some((h_join_idxs.clone(), branch_join_idxs.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(merges.len(), 4, "slices 1..=4 each join via Merge tile");
        assert_eq!(merges[0], (vec![0], vec![1]));
        assert_eq!(merges[3], (vec![0, 1, 2, 3], vec![4]));

        let br_elbows = merged
            .primitives
            .iter()
            .filter(|p| matches!(p, ConnectorPrimitive::Elbow { kind: ElbowKind::BottomRight, .. }))
            .count();
        let tl_elbows = merged
            .primitives
            .iter()
            .filter(|p| matches!(p, ConnectorPrimitive::Elbow { kind: ElbowKind::TopLeft, .. }))
            .count();
        assert_eq!(br_elbows, 1, "leftmost EVT uses BottomRight elbow");
        assert_eq!(tl_elbows, 1, "destination RMO uses single TopLeft elbow");

        let hit = merged.hit_test(950.0, 24.0, 6.0).expect("hit merged bus near RMO");
        assert_eq!(hit.join_idxs, vec![0, 1, 2, 3, 4]);
        assert!(hit.is_horizontal);
    }
}
