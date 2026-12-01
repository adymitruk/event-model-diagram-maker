use emd_core::{BoardEvent, BoardState, GwtCard, Prop, RmoReplayIndex, WireNode};
use emd_layout::{BoardLayout, LayoutConfig};
use std::time::Instant;

fn synthetic_500_slice_events() -> Vec<BoardEvent> {
    let mut evs = Vec::with_capacity(2600);
    evs.push(BoardEvent::BoardTitleSet {
        title: "500-Slice Scale Benchmark".to_string(),
    });
    for u in ["Alex (Admin)", "Pat (Member)", "Riley (Reviewer)", "Jordan (Guest)"] {
        evs.push(BoardEvent::UserAdded {
            name: u.to_string(),
            lane: None,
        });
    }
    for s in ["Identity", "Catalog", "Billing"] {
        evs.push(BoardEvent::ServiceAdded {
            name: s.to_string(),
            lane: None,
        });
    }
    evs.push(BoardEvent::WorkflowAdded {
        goal: "High-Scale Benchmark".to_string(),
    });

    let users = ["alex", "pat", "riley", "jordan"];
    let svcs = ["identity", "catalog", "billing"];
    let mut evt_ids: Vec<String> = Vec::new();
    let mut rmo_ids: Vec<String> = Vec::new();

    for slc in 1..=500usize {
        let u_lane = users[slc % users.len()].to_string();
        let s_lane = svcs[slc % svcs.len()].to_string();
        if slc % 5 == 0 {
            evs.push(BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("rmo".to_string()),
                at: Some(slc),
                auto_placeholder: None,
            });
            let scr_id = format!("scr-{slc}");
            let rmo_id = format!("rmo-{slc}");
            let gwt_id = format!("emd-gwt-{rmo_id}");
            evs.push(BoardEvent::CardAdded {
                id: Some(scr_id.clone()),
                slc: Some(slc),
                band: Some("uba".to_string()),
                lane: Some(u_lane),
                kind: Some("scr".to_string()),
                title: format!("View {slc}"),
                props: Vec::new(),
                collections: Vec::new(),
                wire: Some(WireNode::Col {
                    children: vec![WireNode::Heading {
                        text: format!("Screen {slc}"),
                    }],
                }),
                emd_gwt_id: None,
            });
            evs.push(BoardEvent::CardAdded {
                id: Some(rmo_id.clone()),
                slc: Some(slc),
                band: Some("mba".to_string()),
                lane: None,
                kind: Some("rmo".to_string()),
                title: "Catalog Projection".to_string(),
                props: vec![Prop {
                    name: "itemId".to_string(),
                    value: format!("I-{slc}"),
                }],
                collections: Vec::new(),
                wire: None,
                emd_gwt_id: Some(gwt_id.clone()),
            });
            if let Some(prev_evt) = evt_ids.last() {
                evs.push(BoardEvent::JoinAdded {
                    from_id: prev_evt.clone(),
                    to_id: rmo_id.clone(),
                });
                evs.push(BoardEvent::GwtTimelineAdded {
                    slc: Some(slc),
                    id: Some(gwt_id),
                    is_emd: true,
                    rmo_id: Some(rmo_id.clone()),
                    cards: vec![
                        GwtCard {
                            kind: "rmo".to_string(),
                            title: "Catalog Projection".to_string(),
                            props: vec![],
                            collections: vec![],
                        },
                        GwtCard {
                            kind: "evt".to_string(),
                            title: format!("Updated {}", slc - 1),
                            props: vec![Prop {
                                name: "itemId".to_string(),
                                value: format!("I-{}", slc - 1),
                            }],
                            collections: vec![],
                        },
                        GwtCard {
                            kind: "rmo".to_string(),
                            title: "Catalog Projection".to_string(),
                            props: vec![Prop {
                                name: "itemId".to_string(),
                                value: format!("I-{}", slc - 1),
                            }],
                            collections: vec![],
                        },
                    ],
                });
            }
            rmo_ids.push(rmo_id);
        } else if slc % 7 == 0 {
            evs.push(BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("nav".to_string()),
                at: Some(slc),
                auto_placeholder: None,
            });
            let scr_id = format!("scr-{slc}");
            evs.push(BoardEvent::CardAdded {
                id: Some(scr_id.clone()),
                slc: Some(slc),
                band: Some("uba".to_string()),
                lane: Some(u_lane),
                kind: Some("scr".to_string()),
                title: format!("Title View {slc}"),
                props: Vec::new(),
                collections: Vec::new(),
                wire: Some(WireNode::Col {
                    children: vec![WireNode::Heading {
                        text: format!("NAV {slc}"),
                    }],
                }),
                emd_gwt_id: None,
            });
            if let Some(prev_rmo) = rmo_ids.last() {
                evs.push(BoardEvent::JoinAdded {
                    from_id: prev_rmo.clone(),
                    to_id: scr_id,
                });
            }
        } else {
            evs.push(BoardEvent::SliceAdded {
                wfl_index: Some(0),
                slice_type: Some("com".to_string()),
                at: Some(slc),
                auto_placeholder: None,
            });
            let evt_id = format!("evt-{slc}");
            evs.push(BoardEvent::CardAdded {
                id: Some(format!("scr-{slc}")),
                slc: Some(slc),
                band: Some("uba".to_string()),
                lane: Some(u_lane),
                kind: Some("scr".to_string()),
                title: format!("Form {slc}"),
                props: Vec::new(),
                collections: Vec::new(),
                wire: Some(WireNode::Col {
                    children: vec![WireNode::Heading {
                        text: format!("Form {slc}"),
                    }],
                }),
                emd_gwt_id: None,
            });
            evs.push(BoardEvent::CardAdded {
                id: Some(format!("com-{slc}")),
                slc: Some(slc),
                band: Some("mba".to_string()),
                lane: None,
                kind: Some("com".to_string()),
                title: format!("Update {slc}"),
                props: vec![Prop {
                    name: "itemId".to_string(),
                    value: format!("I-{slc}"),
                }],
                collections: Vec::new(),
                wire: None,
                emd_gwt_id: None,
            });
            evs.push(BoardEvent::CardAdded {
                id: Some(evt_id.clone()),
                slc: Some(slc),
                band: Some("lba".to_string()),
                lane: Some(s_lane),
                kind: Some("evt".to_string()),
                title: format!("Updated {slc}"),
                props: vec![Prop {
                    name: "itemId".to_string(),
                    value: format!("I-{slc}"),
                }],
                collections: Vec::new(),
                wire: None,
                emd_gwt_id: None,
            });
            evt_ids.push(evt_id);
        }
    }
    evs
}

#[test]
fn layout_router_and_500_slice_performance_budget() {
    let evs = synthetic_500_slice_events();

    let t0 = Instant::now();
    let state = BoardState::project_events(&evs);
    let project_us = t0.elapsed().as_micros();

    let t1 = Instant::now();
    let replay_idx = RmoReplayIndex::build(&state);
    let replay_us = t1.elapsed().as_micros();

    let t2 = Instant::now();
    let layout = BoardLayout::compute(&state, &replay_idx, &LayoutConfig::default());
    let layout_us = t2.elapsed().as_micros();

    assert_eq!(layout.slices, 500);
    assert!(!layout.rmo_tapes.is_empty());

    // Measure 10,000 viewport slice culls + 10,000 O(log N) tape seeks
    let t3 = Instant::now();
    let mut sum = 0usize;
    for i in 0..10_000usize {
        let sx = (i % 500) as f32 * 260.0;
        let vis = layout.visible_slices(sx, 1400.0);
        sum += *vis.end() - *vis.start() + 1;
    }
    let cull_ns_per_op = t3.elapsed().as_nanos() / 10_000;
    assert!(sum > 0);

    let some_tape = layout.rmo_tapes.values().next().unwrap();
    let t4 = Instant::now();
    let mut step_sum = 0usize;
    for i in 0..10_000usize {
        let sy = (i % 100) as f32 * 5.0;
        step_sum += some_tape.step_at_y(sy);
    }
    let scrub_ns_per_op = t4.elapsed().as_nanos() / 10_000;
    assert!(step_sum > 0);

    // Regression: 0-slice board with added User & Service lanes must populate uba_y / lba_y safely
    let blank_with_lanes = BoardState::project_events(&[
        BoardEvent::UserAdded {
            name: "Alex (User)".to_string(),
            lane: None,
        },
        BoardEvent::ServiceAdded {
            name: "Service 1".to_string(),
            lane: None,
        },
        BoardEvent::WorkflowAdded {
            goal: "Empty WFL".to_string(),
        },
    ]);
    let blank_replay = RmoReplayIndex::build(&blank_with_lanes);
    let blank_layout = BoardLayout::compute(&blank_with_lanes, &blank_replay, &LayoutConfig::default());
    assert_eq!(blank_layout.slices, 0);
    assert_eq!(blank_layout.uba_y.len(), 1);
    assert_eq!(blank_layout.lba_y.len(), 1);
    assert!(blank_layout.visible_slices(0.0, 1280.0).is_empty());

    println!(
        "[500-slice bench] events={} cards={} joins={} | project={}us replay_idx={}us layout+route={}us | cull={}ns/op | rmo_scrub={}ns/op",
        evs.len(),
        state.cards.len(),
        state.joins.len(),
        project_us,
        replay_us,
        layout_us,
        cull_ns_per_op,
        scrub_ns_per_op,
    );
}

#[test]
fn cross_slice_join_ports_and_live_replay_fallback() {
    let evs = vec![
        BoardEvent::UserAdded {
            name: "User (Role)".to_string(),
            lane: None,
        },
        BoardEvent::ServiceAdded {
            name: "Service 1".to_string(),
            lane: None,
        },
        BoardEvent::WorkflowAdded {
            goal: "Set Up Conference".to_string(),
        },
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("com".to_string()),
            at: Some(1),
            auto_placeholder: Some(true),
        },
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("rmo".to_string()),
            at: Some(2),
            auto_placeholder: Some(true),
        },
        BoardEvent::JoinAdded {
            from_id: "evt-event".to_string(),
            to_id: "rmo-read-model".to_string(),
        },
    ];
    let st = BoardState::project_events(&evs);
    let rmo_idx = *st.card_by_id.get("rmo-read-model").expect("rmo exists");
    let replay = RmoReplayIndex::build(&st);
    let fam = replay.get(rmo_idx).expect("synthesized replay family for linked RMO");
    assert_eq!(fam.steps.len(), 2);
    assert!(fam.steps[0].is_blank);
    assert!(!fam.steps[1].is_blank);

    let layout = BoardLayout::compute(&st, &replay, &LayoutConfig::default());
    assert_eq!(layout.lower_band.outbound_ports.len(), 1);
    assert_eq!(layout.lower_band.outbound_ports[0].si, 0);
    assert_eq!(layout.lower_band.inbound_ports.len(), 1);
    assert_eq!(layout.lower_band.inbound_ports[0].si, 1);
}
