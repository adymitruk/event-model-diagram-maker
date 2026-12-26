use crate::events::{GwtCard, Prop};
use crate::state::{BitSet, BoardState, Card};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct ReplayStep {
    pub is_blank: bool,
    pub evt_card: Option<GwtCard>,
    pub rmo_snapshot: GwtCard,
    pub board_evt_idx: Option<usize>,
    pub progress: bool,
    pub wfl_header: Option<String>,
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
                    wfl_header: None,
                    active_cards: cum_cards.clone(),
                    active_joins: cum_joins.clone(),
                });

                let mut open_index = 0usize;
                let mut last_wfl_n: Option<usize> = None;
                for hit in &hits {
                    let evt_card_ref = &state.cards[hit.board_evt_idx];
                    let own_feed =
                        match_board_evt_idx(state, hit.replay_evt, &rmo_card.id).is_some();

                    let wfl_header = state
                        .wfls
                        .iter()
                        .find(|w| {
                            w.end >= w.start
                                && evt_card_ref.slc >= w.start
                                && evt_card_ref.slc <= w.end
                        })
                        .and_then(|w| {
                            if last_wfl_n == Some(w.n) {
                                None
                            } else {
                                last_wfl_n = Some(w.n);
                                Some(format!("WFL{} {}", w.n, w.goal))
                            }
                        });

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
                        wfl_header,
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

        // Synthesize live fallback replay for any MBA RMO without explicit emd_gwt_id
        for (rmo_idx, card) in state.cards.iter().enumerate() {
            if card.band != "mba" || card.kind != "rmo" || by_rmo_card_idx.contains_key(&rmo_idx) {
                continue;
            }
            let mut feeders: Vec<(usize, usize)> = state
                .joins
                .iter()
                .enumerate()
                .filter_map(|(j_idx, j)| {
                    if j.to_id != card.id {
                        return None;
                    }
                    let &from_idx = state.card_by_id.get(&j.from_id)?;
                    if state.cards[from_idx].kind == "evt" {
                        Some((j_idx, from_idx))
                    } else {
                        None
                    }
                })
                .collect();
            if feeders.is_empty() {
                continue;
            }
            feeders.sort_by_key(|&(_, from_idx)| (state.cards[from_idx].slc, from_idx));

            let blank_snap = GwtCard {
                kind: "rmo".to_string(),
                title: card.title.clone(),
                props: card
                    .props
                    .iter()
                    .map(|p| Prop {
                        name: p.name.clone(),
                        value: String::new(),
                    })
                    .collect(),
                collections: Vec::new(),
            };

            let mut steps = Vec::with_capacity(feeders.len() + 1);
            let mut cum_cards = BitSet::with_capacity(card_cap);
            let mut cum_joins = BitSet::with_capacity(join_cap);
            cum_cards.set(rmo_idx);

            steps.push(ReplayStep {
                is_blank: true,
                evt_card: None,
                rmo_snapshot: blank_snap.clone(),
                board_evt_idx: None,
                progress: false,
                wfl_header: None,
                active_cards: cum_cards.clone(),
                active_joins: cum_joins.clone(),
            });

            let mut merged_props = blank_snap.props.clone();
            let mut last_wfl_n: Option<usize> = None;
            for (j_idx, from_idx) in feeders {
                let evt = &state.cards[from_idx];
                cum_cards.set(from_idx);
                cum_joins.set(j_idx);

                let wfl_header = state
                    .wfls
                    .iter()
                    .find(|w| w.end >= w.start && evt.slc >= w.start && evt.slc <= w.end)
                    .and_then(|w| {
                        if last_wfl_n == Some(w.n) {
                            None
                        } else {
                            last_wfl_n = Some(w.n);
                            Some(format!("WFL{} {}", w.n, w.goal))
                        }
                    });

                for ep in &evt.props {
                    if let Some(existing) = merged_props.iter_mut().find(|p| p.name == ep.name) {
                        existing.value = ep.value.clone();
                    } else {
                        merged_props.push(ep.clone());
                    }
                }

                let evt_gwt = GwtCard {
                    kind: "evt".to_string(),
                    title: evt.title.clone(),
                    props: evt.props.clone(),
                    collections: evt.collections.clone(),
                };
                let snap = GwtCard {
                    kind: "rmo".to_string(),
                    title: card.title.clone(),
                    props: merged_props.clone(),
                    collections: card.collections.clone(),
                };

                steps.push(ReplayStep {
                    is_blank: false,
                    evt_card: Some(evt_gwt),
                    rmo_snapshot: snap,
                    board_evt_idx: Some(from_idx),
                    progress: true,
                    wfl_header,
                    active_cards: cum_cards.clone(),
                    active_joins: cum_joins.clone(),
                });
            }

            let open_index = steps.len().saturating_sub(1);
            let end_snapshot = steps
                .last()
                .map(|s| s.rmo_snapshot.clone())
                .unwrap_or(blank_snap);

            by_rmo_card_idx.insert(
                rmo_idx,
                RmoFamilyReplay {
                    rmo_card_idx: rmo_idx,
                    title: card.title.clone(),
                    open_index,
                    family_card_idxs: vec![rmo_idx],
                    steps,
                    end_snapshot,
                },
            );
        }

        Self { by_rmo_card_idx }
    }

    #[inline]
    pub fn get(&self, rmo_card_idx: usize) -> Option<&RmoFamilyReplay> {
        self.by_rmo_card_idx.get(&rmo_card_idx)
    }

    /// Returns the RMO snapshot matching the state after `evt_card_idx` applied.
    /// Prefers an exact `board_evt_idx` step match; otherwise falls back to the
    /// last step whose board event is in a slice `<= evt.slc` (or the initial step).
    pub fn snapshot_for_evt(
        &self,
        rmo_card_idx: usize,
        evt_card_idx: usize,
        state: &BoardState,
    ) -> Option<&GwtCard> {
        let fam = self.by_rmo_card_idx.get(&rmo_card_idx)?;
        if let Some(step) = fam.steps.iter().find(|s| s.board_evt_idx == Some(evt_card_idx)) {
            return Some(&step.rmo_snapshot);
        }
        let evt_slc = state.cards.get(evt_card_idx)?.slc;
        let fallback = fam
            .steps
            .iter()
            .filter(|s| {
                s.board_evt_idx
                    .and_then(|idx| state.cards.get(idx))
                    .is_some_and(|c| c.slc <= evt_slc)
            })
            .last()
            .or_else(|| fam.steps.first());
        fallback.map(|s| &s.rmo_snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::BoardEvent;
    use crate::EventLog;

    #[test]
    fn snapshot_for_evt_returns_progressive_rmo_states() {
        let log = EventLog::from_events(vec![
            BoardEvent::BoardTitleSet {
                title: "Replay Lookup".into(),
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
                title: "First Happened".into(),
                props: vec![Prop {
                    name: "step".into(),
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
                title: "Second Happened".into(),
                props: vec![Prop {
                    name: "step".into(),
                    value: "2".into(),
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
                id: Some("rmo-1".into()),
                slc: Some(3),
                band: Some("mba".into()),
                lane: Some("Core".into()),
                kind: Some("rmo".into()),
                title: "Summary".into(),
                props: vec![],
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
                        title: "First Happened".into(),
                        props: vec![Prop {
                            name: "step".into(),
                            value: "1".into(),
                        }],
                        collections: vec![],
                    },
                    GwtCard {
                        kind: "rmo".into(),
                        title: "Summary".into(),
                        props: vec![Prop {
                            name: "step".into(),
                            value: "1".into(),
                        }],
                        collections: vec![],
                    },
                    GwtCard {
                        kind: "evt".into(),
                        title: "Second Happened".into(),
                        props: vec![Prop {
                            name: "step".into(),
                            value: "2".into(),
                        }],
                        collections: vec![],
                    },
                    GwtCard {
                        kind: "rmo".into(),
                        title: "Summary".into(),
                        props: vec![Prop {
                            name: "step".into(),
                            value: "2".into(),
                        }],
                        collections: vec![],
                    },
                ],
            },
        ]);
        let state = log.current_state();
        let idx = RmoReplayIndex::build(state);
        let evt1 = *state.card_by_id.get("evt-1").unwrap();
        let evt2 = *state.card_by_id.get("evt-2").unwrap();
        let rmo1 = *state.card_by_id.get("rmo-1").unwrap();

        let s1 = idx.snapshot_for_evt(rmo1, evt1, state).expect("snap for evt1");
        let s2 = idx.snapshot_for_evt(rmo1, evt2, state).expect("snap for evt2");
        assert_eq!(s1.props.len(), 1);
        assert_eq!(s1.props[0].value, "1");
        assert_eq!(s2.props.len(), 1);
        assert_eq!(s2.props[0].value, "2");
    }
}
