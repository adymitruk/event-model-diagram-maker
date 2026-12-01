use std::collections::{BTreeMap, HashMap, HashSet};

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
            | ConnectorPrimitive::ArrowHead { x, .. } => *x,
        }
    }

    pub fn x_max(&self) -> f32 {
        match self {
            ConnectorPrimitive::HRun { x0, x1, .. } => x0.max(*x1),
            ConnectorPrimitive::VShaft { x, .. } => *x + 2.0,
            ConnectorPrimitive::Elbow { x, size, .. }
            | ConnectorPrimitive::Hop { x, size, .. }
            | ConnectorPrimitive::ArrowHead { x, size, .. } => *x + *size,
        }
    }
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

pub fn route_band(
    slice_count: usize,
    tile: f32,
    col_x: &[f32], // len = slice_count + 1
    y_top: f32,
    mut cross: Vec<RoutedJoin>,
    locals: &[LocalVertical],
) -> ConnectorBand {
    if slice_count == 0 {
        return ConnectorBand::default();
    }

    // Group cross joins by destination `to_id` so bundles stay on consecutive bands.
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
            Bundle {
                leftness: first.from_si + first.to_si,
                from_si: first.from_si,
                to_si: first.to_si,
                first_id: first.band,
                members,
            }
        })
        .collect();

    bundles.sort_by_key(|b| (b.leftness, b.from_si, b.to_si, b.first_id));

    let mut band_members: Vec<Vec<RoutedJoin>> = Vec::new();
    let mut leftness_floor = 0usize;
    let mut placed_joins = Vec::new();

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
        let has_vert = local_by_si.contains_key(&si);
        let vert_cards: Vec<usize> = local_by_si
            .get(&si)
            .map(|list| {
                list.iter()
                    .flat_map(|lv| lv.from_card_idx.into_iter().chain(lv.to_card_idx))
                    .collect()
            })
            .unwrap_or_default();

        let in_count = in_to[si].len();
        let out_count = out_from[si].len();

        let mut in_xs = Vec::with_capacity(in_count);
        for ii in 0..in_count {
            let offset = (in_count as f32 - 1.0 - ii as f32) * tile + if has_vert { tile } else { 0.0 };
            in_xs.push(cx - offset - tile * 0.5);
        }

        let mut out_xs = Vec::with_capacity(out_count);
        for oi in 0..out_count {
            let offset = (oi as f32 + 1.0) * tile + if has_vert { tile } else { 0.0 };
            out_xs.push(cx + offset - tile * 0.5);
        }

        // Collect all vertical shafts in this slice with their X coordinates & upper Y extent.
        let mut vert_x_list: Vec<(f32, f32, Vec<usize>)> = Vec::new();
        if has_vert {
            vert_x_list.push((cx, y_top, Vec::new()));
        }
        for (oi, &j_idx) in out_from[si].iter().enumerate() {
            let b = placed_joins[j_idx].band;
            let by = y_top + (b as f32 + 1.0) * tile;
            let jid = placed_joins[j_idx].join_idx.into_iter().collect();
            vert_x_list.push((out_xs[oi] + tile * 0.5, by, jid));
        }
        for (ii, &j_idx) in in_to[si].iter().enumerate() {
            let b = placed_joins[j_idx].band;
            let by = y_top + (b as f32 + 1.0) * tile;
            let jid = placed_joins[j_idx].join_idx.into_iter().collect();
            vert_x_list.push((in_xs[ii] + tile * 0.5, by, jid));
        }

        // Local vertical straight through the middle band.
        if has_vert {
            primitives.push(ConnectorPrimitive::VShaft {
                x: cx,
                y0: y_top,
                y1: y_top + band_height,
                join_idxs: Vec::new(),
                local_cards: vert_cards.clone(),
            });
        }

        // Outbound verticals + bottom-right elbow + right HRun to slice right edge.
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
            primitives.push(ConnectorPrimitive::VShaft {
                x: ox_mid,
                y0: by + tile,
                y1: y_top + band_height,
                join_idxs: jids.clone(),
                local_cards: Vec::new(),
            });
            primitives.push(ConnectorPrimitive::Elbow {
                kind: ElbowKind::BottomRight,
                x: ox_left,
                y: by,
                size: tile,
                join_idxs: jids.clone(),
            });
            emit_hopped_hrun(
                &mut primitives,
                by + tile * 0.5,
                ox_left + tile,
                x_right,
                tile,
                &jids,
                &vert_x_list,
            );
        }

        // Pass-through horizontal bands crossing this slice (from_si < si < to_si).
        let mut through_by_band: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for j in &placed_joins {
            if through_slice(j.from_si, j.to_si, si)
                && let Some(ji) = j.join_idx
            {
                through_by_band.entry(j.band).or_default().push(ji);
            }
        }
        for (b, jids) in through_by_band {
            let by = y_top + (b as f32 + 1.0) * tile;
            emit_hopped_hrun(
                &mut primitives,
                by + tile * 0.5,
                x_left,
                x_right,
                tile,
                &jids,
                &vert_x_list,
            );
        }

        // Inbound HRun from slice left edge + top-left elbow + vertical to band top.
        for (ii, &j_idx) in in_to[si].iter().enumerate() {
            let j = &placed_joins[j_idx];
            let by = y_top + (j.band as f32 + 1.0) * tile;
            let ax_left = in_xs[ii];
            let ax_mid = ax_left + tile * 0.5;
            let jids: Vec<usize> = j.join_idx.into_iter().collect();

            inbound_ports.push(BandPort {
                si,
                x: ax_mid,
                card_idx: j.to_card_idx,
                join_idx: j.join_idx,
            });
            emit_hopped_hrun(
                &mut primitives,
                by + tile * 0.5,
                x_left,
                ax_left,
                tile,
                &jids,
                &vert_x_list,
            );
            primitives.push(ConnectorPrimitive::Elbow {
                kind: ElbowKind::TopLeft,
                x: ax_left,
                y: by,
                size: tile,
                join_idxs: jids.clone(),
            });
            primitives.push(ConnectorPrimitive::VShaft {
                x: ax_mid,
                y0: y_top,
                y1: by,
                join_idxs: jids,
                local_cards: Vec::new(),
            });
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

fn emit_hopped_hrun(
    primitives: &mut Vec<ConnectorPrimitive>,
    y_mid: f32,
    x0: f32,
    x1: f32,
    tile: f32,
    h_join_idxs: &[usize],
    verts: &[(f32, f32, Vec<usize>)],
) {
    if x1 <= x0 + 0.5 {
        return;
    }
    let y_band_top = y_mid - tile * 0.5;
    let mut cuts: Vec<(f32, &Vec<usize>)> = verts
        .iter()
        .filter(|(vx, vy_top, _)| *vx > x0 + tile * 0.45 && *vx < x1 - tile * 0.45 && y_band_top >= *vy_top - 0.5)
        .map(|(vx, _, vj)| (*vx, vj))
        .collect();
    cuts.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut cur = x0;
    let half = tile * 0.5;
    let mut seen_x: HashSet<i32> = HashSet::new();
    for (vx, vj) in cuts {
        let key = vx.round() as i32;
        if !seen_x.insert(key) {
            continue;
        }
        let seg_end = (vx - half).max(cur);
        if seg_end > cur + 0.5 {
            primitives.push(ConnectorPrimitive::HRun {
                y: y_mid,
                x0: cur,
                x1: seg_end,
                join_idxs: h_join_idxs.to_vec(),
            });
        }
        primitives.push(ConnectorPrimitive::Hop {
            x: vx - half,
            y: y_band_top,
            size: tile,
            h_join_idxs: h_join_idxs.to_vec(),
            v_join_idxs: vj.clone(),
        });
        cur = (vx + half).min(x1);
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
