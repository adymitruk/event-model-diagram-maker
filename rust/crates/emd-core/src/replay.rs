use crate::events::GwtCard;
use crate::state::{BitSet, BoardState, Card};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct ReplayStep {
    pub is_blank: bool,
    pub evt_card: Option<GwtCard>,
    pub rmo_snapshot: GwtCard,
    pub board_evt_idx: Option<usize>,
    pub progress: bool,
    pub active_cards: BitSet,
    pub active_joins: BitSet,
}

#[derive(Debug, Clone)]
pub struct RmoFamilyReplay {
    pub rmo_card_idx: usize,
    pub title: String,
    pub open_index: usize,
    pub family_card_idxs: Vec<usize>,
    pub steps: Vec<ReplayStep>,
    pub end_snapshot: GwtCard,
}

#[derive(Debug, Default, Clone)]
pub struct RmoReplayIndex {
    pub by_rmo_card_idx: HashMap<usize, RmoFamilyReplay>,
}

fn match_board_evt_idx(state: &BoardState, replay_evt: &GwtCard, rmo_id: &str) -> Option<usize> {
    let mut best_idx: Option<usize> = None;
    let mut best_score: i32 = -1;

    for j in &state.joins {
        if j.to_id != rmo_id {
            continue;
        }
        let Some(&from_idx) = state.card_by_id.get(&j.from_id) else {
            continue;
        };
        let from_card = &state.cards[from_idx];
        if from_card.kind != "evt" || from_card.title != replay_evt.title {
            continue;
        }
        let all_match = replay_evt.props.iter().all(|want| {
            from_card
                .props
                .iter()
                .any(|have| have.name == want.name && have.value == want.value)
        });
        if !all_match {
            continue;
        }
        let want_len = replay_evt.props.len() as i32;
        let have_len = from_card.props.len() as i32;
        let score = want_len * 100 - (have_len - want_len).abs();
        if score > best_score {
            best_score = score;
            best_idx = Some(from_idx);
        }
    }

    best_idx
}

fn parse_emd_gwt_pairs(cards: &[GwtCard]) -> Option<(&GwtCard, Vec<(&GwtCard, &GwtCard)>)> {
    let filtered: Vec<&GwtCard> = cards
        .iter()
        .filter(|c| c.kind == "rmo" || c.kind == "evt")
        .collect();
    if filtered.is_empty() || filtered[0].kind != "rmo" {
        return None;
    }
    let start_rmo = filtered[0];
    let mut pairs = Vec::new();
    let mut i = 1usize;
    while i + 1 < filtered.len() {
        let evt = filtered[i];
        let rmo = filtered[i + 1];
        if evt.kind != "evt" || rmo.kind != "rmo" {
            break;
        }
        pairs.push((evt, rmo));
        i += 2;
    }
    Some((start_rmo, pairs))
}

impl RmoReplayIndex {
    pub fn build(state: &BoardState) -> Self {
        let mut by_rmo_card_idx = HashMap::new();

        // Group MBA RMO cards with data-emd-gwt by title in slice order.
        let mut by_title: HashMap<String, Vec<usize>> = HashMap::new();
        for (idx, card) in state.cards.iter().enumerate() {
            if card.band == "mba" && card.kind == "rmo" && !card.emd_gwt_id.is_empty() {
                by_title.entry(card.title.clone()).or_default().push(idx);
            }
        }
        for family in by_title.values_mut() {
            family.sort_by_key(|&idx| (state.cards[idx].slc, idx));
        }

        let card_cap = state.cards.len();
        let join_cap = state.joins.len();

        for (title, family_idxs) in by_title {
            let family_id_set: HashSet<&str> = family_idxs
                .iter()
                .map(|&idx| state.cards[idx].id.as_str())
                .collect();

            struct Hit<'a> {
                board_evt_idx: usize,
                rmo_snap: &'a GwtCard,
                replay_evt: &'a GwtCard,
            }

            let mut start_rmo: Option<&GwtCard> = None;
            let mut hits: Vec<Hit<'_>> = Vec::new();
            let mut seen_board_evt_idxs = HashSet::new();
            let mut seen_timelines = HashSet::new();

            for &member_idx in &family_idxs {
                let gwt_id = &state.cards[member_idx].emd_gwt_id;
                let Some(tl) = state.gwts.iter().find(|g| !g.id.is_empty() && g.id == *gwt_id)
                else {
                    continue;
                };
                if !seen_timelines.insert(tl.id.as_str()) {
                    continue;
                }
                let Some((s_rmo, pairs)) = parse_emd_gwt_pairs(&tl.cards) else {
                    continue;
                };
                if start_rmo.is_none() {
                    start_rmo = Some(s_rmo);
                }
                for (rep_evt, rep_rmo) in pairs {
                    let mut matched_idx = None;
                    for &m_idx in &family_idxs {
                        if let Some(ev_idx) =
                            match_board_evt_idx(state, rep_evt, &state.cards[m_idx].id)
                        {
                            matched_idx = Some(ev_idx);
                            break;
                        }
                    }
                    let Some(board_evt_idx) = matched_idx else {
                        continue;
                    };
                    if !seen_board_evt_idxs.insert(board_evt_idx) {
                        continue;
                    }
                    hits.push(Hit {
                        board_evt_idx,
                        rmo_snap: rep_rmo,
                        replay_evt: rep_evt,
                    });
                }
            }

            let Some(start_card) = start_rmo else {
                continue;
            };
            let end_snapshot = hits
                .last()
                .map(|h| h.rmo_snap.clone())
                .unwrap_or_else(|| start_card.clone());

            // Precompute per-card family replay with exact progress & BitSet masks
            for &rmo_idx in &family_idxs {
                let rmo_card: &Card = &state.cards[rmo_idx];
                let this_slc = rmo_card.slc;

                let mut steps = Vec::with_capacity(hits.len() + 1);
                let mut cum_cards = BitSet::with_capacity(card_cap);
                let mut cum_joins = BitSet::with_capacity(join_cap);
                cum_cards.set(rmo_idx);

                steps.push(ReplayStep {
                    is_blank: true,
                    evt_card: None,
                    rmo_snapshot: start_card.clone(),
                    board_evt_idx: None,
                    progress: false,
                    active_cards: cum_cards.clone(),
                    active_joins: cum_joins.clone(),
                });

                let mut open_index = 0usize;
                for hit in &hits {
                    let evt_card_ref = &state.cards[hit.board_evt_idx];
                    let own_feed =
                        match_board_evt_idx(state, hit.replay_evt, &rmo_card.id).is_some();

                    cum_cards.set(hit.board_evt_idx);
                    for (j_idx, j) in state.joins.iter().enumerate() {
                        if j.from_id == evt_card_ref.id && family_id_set.contains(j.to_id.as_str())
                        {
                            cum_joins.set(j_idx);
                            if let Some(&to_idx) = state.card_by_id.get(&j.to_id) {
                                cum_cards.set(to_idx);
                            }
                        }
                    }

                    steps.push(ReplayStep {
                        is_blank: false,
                        evt_card: Some(hit.replay_evt.clone()),
                        rmo_snapshot: hit.rmo_snap.clone(),
                        board_evt_idx: Some(hit.board_evt_idx),
                        progress: own_feed,
                        active_cards: cum_cards.clone(),
                        active_joins: cum_joins.clone(),
                    });

                    if own_feed && evt_card_ref.slc <= this_slc {
                        open_index = steps.len() - 1;
                    }
                }

                if open_index == 0 {
                    for (idx, st) in steps.iter().enumerate().rev() {
                        if st.progress {
                            open_index = idx;
                            break;
                        }
                    }
                }

                by_rmo_card_idx.insert(
                    rmo_idx,
                    RmoFamilyReplay {
                        rmo_card_idx: rmo_idx,
                        title: title.clone(),
                        open_index,
                        family_card_idxs: family_idxs.clone(),
                        steps,
                        end_snapshot: end_snapshot.clone(),
                    },
                );
            }
        }

        Self { by_rmo_card_idx }
    }

    #[inline]
    pub fn get(&self, rmo_card_idx: usize) -> Option<&RmoFamilyReplay> {
        self.by_rmo_card_idx.get(&rmo_card_idx)
    }
}
