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

#[test]
fn router_zero_phantom_hops_and_no_vshaft_hop_overlap() {
    use emd_layout::ConnectorPrimitive;

    // 5-slice crossing topology with multi-band inbound, outbound, through, and local verticals:
    // Slc 1 (COM -> EVT1), Slc 2 (COM -> EVT2), Slc 3 (RMO1 fed by EVT1 + EVT2),
    // Slc 4 (COM -> EVT4), Slc 5 (RMO2 fed by EVT1 + EVT4) -> guarantees Slc 3 has both
    // inbound Elbows above lower through-bands and local verticals.
    let evs = vec![
        BoardEvent::UserAdded {
            name: "User (Role)".to_string(),
            lane: None,
        },
        BoardEvent::ServiceAdded {
            name: "Service".to_string(),
            lane: None,
        },
        BoardEvent::WorkflowAdded {
            goal: "Crossing Check".to_string(),
        },
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("com".to_string()),
            at: Some(1),
            auto_placeholder: Some(true),
        },
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("com".to_string()),
            at: Some(2),
            auto_placeholder: Some(true),
        },
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("rmo".to_string()),
            at: Some(3),
            auto_placeholder: Some(true),
        },
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("com".to_string()),
            at: Some(4),
            auto_placeholder: Some(true),
        },
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("rmo".to_string()),
            at: Some(5),
            auto_placeholder: Some(true),
        },
        BoardEvent::JoinAdded {
            from_id: "evt-event".to_string(),
            to_id: "rmo-read-model".to_string(),
        },
        BoardEvent::JoinAdded {
            from_id: "evt-event-2".to_string(),
            to_id: "rmo-read-model".to_string(),
        },
        BoardEvent::JoinAdded {
            from_id: "evt-event".to_string(),
            to_id: "rmo-read-model-2".to_string(),
        },
        BoardEvent::JoinAdded {
            from_id: "evt-event-3".to_string(),
            to_id: "rmo-read-model-2".to_string(),
        },
    ];

    let st = BoardState::project_events(&evs);
    let replay = RmoReplayIndex::build(&st);
    let layout = BoardLayout::compute(&st, &replay, &LayoutConfig::default());
    let prims = &layout.lower_band.primitives;

    let mut hop_count = 0usize;
    let mut hop_rects: Vec<(f32, f32, f32, f32)> = Vec::new();
    for p in prims {
        if let ConnectorPrimitive::Hop { x, y, size, .. } = p {
            hop_count += 1;
            hop_rects.push((*x + *size * 0.5, *y, *y + *size, *size));
        }
    }
    assert!(hop_count > 0, "expected real crossings to emit at least one Hop");

    // 1. No VShaft may overlap the interior [hop.y, hop.y + size] of any Hop at the same X.
    for &(hx, hy0, hy1, _) in &hop_rects {
        for p in prims {
            if let ConnectorPrimitive::VShaft { x, y0, y1, .. } = p
                && (*x - hx).abs() < 0.5
            {
                assert!(
                    *y1 <= hy0 + 0.5 || *y0 >= hy1 - 0.5,
                    "VShaft ({y0}..{y1}) overlaps Hop ({hy0}..{hy1}) at x={x}"
                );
            }
        }
    }

    // 2. Every Hop must have a vertical segment directly above AND directly below it (zero phantom hops).
    for &(hx, hy0, hy1, tile) in &hop_rects {
        let has_above = prims.iter().any(|p| match p {
            ConnectorPrimitive::VShaft { x, y1, .. } => (*x - hx).abs() < 0.5 && (*y1 - hy0).abs() < 0.5,
            ConnectorPrimitive::Hop { x, y, size, .. } => {
                ((*x + *size * 0.5) - hx).abs() < 0.5 && (*y + *size - hy0).abs() < 0.5
            }
            ConnectorPrimitive::Elbow { kind: emd_layout::ElbowKind::BottomRight, x, y, size, .. } => {
                ((*x + *size * 0.5) - hx).abs() < 0.5 && (*y + tile - hy0).abs() < 0.5
            }
            _ => false,
        });
        let has_below = prims.iter().any(|p| match p {
            ConnectorPrimitive::VShaft { x, y0, .. } => (*x - hx).abs() < 0.5 && (*y0 - hy1).abs() < 0.5,
            ConnectorPrimitive::Hop { x, y, size, .. } => {
                ((*x + *size * 0.5) - hx).abs() < 0.5 && (*y - hy1).abs() < 0.5
            }
            ConnectorPrimitive::Elbow { kind: emd_layout::ElbowKind::TopLeft, x, y, size, .. } => {
                ((*x + *size * 0.5) - hx).abs() < 0.5 && (*y - hy1).abs() < 0.5
            }
            _ => false,
        });
        assert!(has_above, "Phantom hop at x={hx}, y={hy0}: nothing above it");
        assert!(has_below, "Phantom hop at x={hx}, y={hy0}: nothing below it");
    }
}

#[test]
fn many_inbound_arrows_never_overflow_rmo_card_at_any_tile_size() {
    let mut evs = vec![
        BoardEvent::UserAdded {
            name: "User (Role)".to_string(),
            lane: None,
        },
        BoardEvent::ServiceAdded {
            name: "Service".to_string(),
            lane: None,
        },
        BoardEvent::WorkflowAdded {
            goal: "Heavy Fan-In".to_string(),
        },
    ];
    let mut evt_ids = Vec::new();
    for s in 1..=24usize {
        let eid = format!("evt-{s}");
        evs.push(BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("com".to_string()),
            at: Some(s),
            auto_placeholder: Some(false),
        });
        evs.push(BoardEvent::CardAdded {
            id: Some(eid.clone()),
            slc: Some(s),
            band: Some("lba".to_string()),
            lane: Some("service".to_string()),
            kind: Some("evt".to_string()),
            title: format!("Event {s}"),
            props: Vec::new(),
            collections: Vec::new(),
            wire: None,
            emd_gwt_id: None,
        });
        evt_ids.push(eid);
    }
    evs.push(BoardEvent::SliceAdded {
        wfl_index: Some(0),
        slice_type: Some("rmo".to_string()),
        at: Some(25),
        auto_placeholder: Some(false),
    });
    evs.push(BoardEvent::CardAdded {
        id: Some("rmo-target".to_string()),
        slc: Some(25),
        band: Some("mba".to_string()),
        lane: None,
        kind: Some("rmo".to_string()),
        title: "Agenda Builder".to_string(),
        props: Vec::new(),
        collections: Vec::new(),
        wire: None,
        emd_gwt_id: None,
    });
    for eid in evt_ids {
        evs.push(BoardEvent::JoinAdded {
            from_id: eid,
            to_id: "rmo-target".to_string(),
        });
    }

    let st = BoardState::project_events(&evs);
    let rmo_idx = *st.card_by_id.get("rmo-target").unwrap();
    let replay = RmoReplayIndex::build(&st);

    for tile in [6.0f32, 8.0, 16.0, 24.0] {
        let cfg = LayoutConfig {
            tile,
            ..LayoutConfig::default()
        };
        let layout = BoardLayout::compute(&st, &replay, &cfg);
        let rmo_rect = layout.card_rects[rmo_idx];
        let rmo_si = 24usize;
        let col_left = layout.col_x[rmo_si];
        let col_right = layout.col_x[rmo_si + 1];
        assert_eq!(layout.lower_band.inbound_ports.len(), 24);
        for port in &layout.lower_band.inbound_ports {
            assert_eq!(port.si, rmo_si);
            assert!(
                port.x >= rmo_rect.x && port.x <= rmo_rect.right(),
                "tile={tile}: port.x={} overflowed RMO card ({}..{})",
                port.x,
                rmo_rect.x,
                rmo_rect.right()
            );
            assert!(
                port.x >= col_left && port.x <= col_right,
                "tile={tile}: port.x={} overflowed column ({}..{})",
                port.x,
                col_left,
                col_right
            );
        }
    }
}

#[test]
fn err_to_scr_bridges_lower_and_upper_bands() {
    use emd_layout::ConnectorPrimitive;

    let evs = vec![
        BoardEvent::UserAdded {
            name: "Jordan".into(),
            lane: None,
        },
        BoardEvent::ServiceAdded {
            name: "Svc".into(),
            lane: None,
        },
        BoardEvent::WorkflowAdded {
            goal: "W1".into(),
        },
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("com".into()),
            at: Some(1),
            auto_placeholder: Some(false),
        },
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("nav".into()),
            at: Some(2),
            auto_placeholder: Some(false),
        },
        BoardEvent::CardAdded {
            id: Some("err-1".into()),
            slc: Some(1),
            band: Some("lba".into()),
            lane: Some("svc".into()),
            kind: Some("err".into()),
            title: "Name Required".into(),
            props: vec![Prop {
                name: "message".into(),
                value: "Name is required".into(),
            }],
            collections: Vec::new(),
            wire: None,
            emd_gwt_id: None,
        },
        BoardEvent::CardAdded {
            id: Some("scr-2".into()),
            slc: Some(2),
            band: Some("uba".into()),
            lane: Some("jordan".into()),
            kind: Some("scr".into()),
            title: "Signup Form".into(),
            props: Vec::new(),
            collections: Vec::new(),
            wire: Some(WireNode::Col {
                children: vec![WireNode::Label {
                    caption: String::new(),
                    text: "Name is required".into(),
                    data_prop: "message".into(),
                    data_class: String::new(),
                }],
            }),
            emd_gwt_id: None,
        },
        BoardEvent::JoinAdded {
            from_id: "err-1".into(),
            to_id: "scr-2".into(),
        },
    ];

    let st = BoardState::project_events(&evs);
    let scr_idx = *st.card_by_id.get("scr-2").unwrap();
    let replay = RmoReplayIndex::build(&st);
    let layout = BoardLayout::compute(&st, &replay, &LayoutConfig::default());

    assert!(
        layout
            .lower_band
            .inbound_ports
            .iter()
            .any(|p| p.si == 1 && p.card_idx == Some(scr_idx)),
        "expected lower_band inbound port targeting UBA scr-2"
    );
    let has_upper_bridge = layout.upper_band.primitives.iter().any(|p| {
        matches!(
            p,
            ConnectorPrimitive::VShaft { join_idxs, local_cards, .. }
                if join_idxs.contains(&0) && local_cards.contains(&scr_idx)
        )
    });
    assert!(
        has_upper_bridge,
        "expected upper_band VShaft bridging ERR -> SCR on SLC2 tagged with join_idx 0"
    );
}

#[test]
fn layout_geometry_is_even_integer_aligned() {
    use emd_core::parse_events_json;
    use emd_layout::ConnectorPrimitive;
    use std::path::PathBuf;
    use std::process::Command;

    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let out = Command::new("node")
        .current_dir(&repo_root)
        .args([
            "-e",
            "const fs=require('fs'),c=require('./diagram/compile.js');process.stdout.write(JSON.stringify(c.emdToEvents(fs.readFileSync('projects/unconference-organizer/EMD.md','utf8'))));",
        ])
        .output()
        .expect("run node to emit unconference events");
    assert!(
        out.status.success(),
        "node failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json = String::from_utf8(out.stdout).expect("utf8 json");
    let evs = parse_events_json(&json).expect("parse unconference events");
    let st = BoardState::project_events(&evs);
    let replay = RmoReplayIndex::build(&st);

    for scale in [0.7f32, 1.0, 1.3] {
        for tile in [6.0f32, 8.0, 12.0, 16.0, 24.0] {
            let cfg = LayoutConfig {
                scale,
                tile,
                ..LayoutConfig::default()
            };
            let layout = BoardLayout::compute(&st, &replay, &cfg);
            assert!(layout.slices > 0);
            for (i, &x) in layout.col_x.iter().enumerate() {
                assert_eq!(
                    x.fract(),
                    0.0,
                    "scale={scale} tile={tile} col_x[{i}]={x} is not integer"
                );
            }
            for (si, &w) in layout.col_w.iter().enumerate() {
                assert_eq!(
                    w % 2.0,
                    0.0,
                    "scale={scale} tile={tile} col_w[{si}]={w} is not an even integer"
                );
                let cx = layout.col_cx(si);
                assert_eq!(
                    cx.fract(),
                    0.0,
                    "scale={scale} tile={tile} col_cx({si})={cx} is not integer"
                );
            }
            for &y in layout
                .uba_y
                .iter()
                .chain(std::iter::once(&layout.upper_conn_y))
                .chain(std::iter::once(&layout.mba_y))
                .chain(std::iter::once(&layout.lower_conn_y))
                .chain(layout.lba_y.iter())
                .chain(std::iter::once(&layout.gwt_y))
                .chain(std::iter::once(&layout.upper_band.band_height))
                .chain(std::iter::once(&layout.lower_band.band_height))
            {
                assert_eq!(
                    y.fract(),
                    0.0,
                    "scale={scale} tile={tile} vertical coordinate/height {y} is not integer"
                );
            }

            // Local VShafts (empty join_idxs) sit at exact col_cx(si), and every
            // outbound/inbound BandPort X matches a VShaft/Elbow/Hop center in the band.
            for (band_name, band) in [
                ("upper", &layout.upper_band),
                ("lower", &layout.lower_band),
            ] {
                for prim in &band.primitives {
                    if let ConnectorPrimitive::VShaft { x, join_idxs, .. } = prim
                        && join_idxs.is_empty()
                    {
                        let on_center = (0..layout.slices)
                            .any(|si| (layout.col_cx(si) - *x).abs() < 1e-4);
                        assert!(
                            on_center,
                            "{band_name} scale={scale} tile={tile} local VShaft x={x} not on any col_cx"
                        );
                    }
                }
                for port in band.outbound_ports.iter().chain(band.inbound_ports.iter()) {
                    let has_matching_prim = band.primitives.iter().any(|p| match p {
                        ConnectorPrimitive::VShaft { x, .. } => (*x - port.x).abs() < 1e-4,
                        ConnectorPrimitive::Elbow { x, size, .. }
                        | ConnectorPrimitive::Hop { x, size, .. }
                        | ConnectorPrimitive::Merge { x, size, .. }
                        | ConnectorPrimitive::ArrowHead { x, size, .. } => {
                            ((*x + *size * 0.5) - port.x).abs() < 1e-4
                        }
                        ConnectorPrimitive::HRun { .. } => false,
                    });
                    assert!(
                        has_matching_prim,
                        "{band_name} scale={scale} tile={tile} BandPort x={} has no aligned primitive",
                        port.x
                    );
                }
            }
        }
    }
}

#[test]
fn adding_command_auto_adds_event_and_explicit_lba_replaces_placeholder() {
    use emd_layout::ConnectorPrimitive;

    let mut evs = vec![
        BoardEvent::UserAdded {
            name: "Customer".into(),
            lane: None,
        },
        BoardEvent::ServiceAdded {
            name: "Orders".into(),
            lane: None,
        },
        BoardEvent::WorkflowAdded {
            goal: "Checkout".into(),
        },
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("blank".into()),
            at: Some(1),
            auto_placeholder: Some(false),
        },
        BoardEvent::CardAdded {
            id: Some("com-place-order".into()),
            slc: Some(1),
            band: Some("mba".into()),
            lane: Some(String::new()),
            kind: Some("com".into()),
            title: "Place Order".into(),
            props: Vec::new(),
            collections: Vec::new(),
            wire: None,
            emd_gwt_id: None,
        },
    ];

    let st_auto = BoardState::project_events(&evs);
    let lba_cards: Vec<_> = st_auto
        .cards
        .iter()
        .filter(|c| c.slc == 1 && c.band == "lba")
        .collect();
    assert_eq!(lba_cards.len(), 1, "COM must auto-create 1 paired EVT");
    assert_eq!(lba_cards[0].kind, "evt");
    assert_eq!(lba_cards[0].title, "Place Order Event");

    let replay = RmoReplayIndex::build(&st_auto);
    let layout = BoardLayout::compute(&st_auto, &replay, &LayoutConfig::default());
    assert!(
        layout
            .lower_band
            .primitives
            .iter()
            .any(|p| matches!(p, ConnectorPrimitive::VShaft { .. })),
        "paired COM -> EVT should connect across lower_band"
    );
    assert!(
        !layout
            .upper_band
            .primitives
            .iter()
            .any(|p| matches!(p, ConnectorPrimitive::VShaft { .. })),
        "missing UBA card must not draw a dangling upper connector"
    );

    // Explicit LBA Event replaces the implicit auto-paired EVT cleanly.
    evs.push(BoardEvent::CardAdded {
        id: Some("evt-order-placed".into()),
        slc: Some(1),
        band: Some("lba".into()),
        lane: Some("orders".into()),
        kind: Some("evt".into()),
        title: "Order Placed".into(),
        props: Vec::new(),
        collections: Vec::new(),
        wire: None,
        emd_gwt_id: None,
    });
    let st_explicit = BoardState::project_events(&evs);
    let lba_after: Vec<_> = st_explicit
        .cards
        .iter()
        .filter(|c| c.slc == 1 && c.band == "lba")
        .collect();
    assert_eq!(lba_after.len(), 1);
    assert_eq!(lba_after[0].id, "evt-order-placed");
    assert_eq!(lba_after[0].title, "Order Placed");
}

#[test]
fn scrubbing_incomplete_slices_produces_zero_dangling_connectors() {
    use emd_core::{CorridorPlan, UbaGapMode};
    use emd_layout::ConnectorPrimitive;

    let evs = vec![
        BoardEvent::UserAdded {
            name: "Customer".into(),
            lane: None,
        },
        BoardEvent::ServiceAdded {
            name: "Orders".into(),
            lane: None,
        },
        BoardEvent::WorkflowAdded {
            goal: "Scrubbing".into(),
        },
        // Slice 1: slice_type says "com", but only SCR is added so far (no COM yet)
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("com".into()),
            at: Some(1),
            auto_placeholder: Some(false),
        },
        BoardEvent::CardAdded {
            id: Some("scr-1".into()),
            slc: Some(1),
            band: Some("uba".into()),
            lane: Some("customer".into()),
            kind: Some("scr".into()),
            title: "Order Form".into(),
            props: Vec::new(),
            collections: Vec::new(),
            wire: None,
            emd_gwt_id: None,
        },
        // Slice 2: only EVT in LBA (no COM in MBA)
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("com".into()),
            at: Some(2),
            auto_placeholder: Some(false),
        },
        BoardEvent::CardAdded {
            id: Some("evt-2".into()),
            slc: Some(2),
            band: Some("lba".into()),
            lane: Some("orders".into()),
            kind: Some("evt".into()),
            title: "Orphan Event".into(),
            props: Vec::new(),
            collections: Vec::new(),
            wire: None,
            emd_gwt_id: None,
        },
        // Slice 3: COM added (auto-pairs EVT), then that paired EVT is explicitly removed
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("com".into()),
            at: Some(3),
            auto_placeholder: Some(false),
        },
        BoardEvent::CardAdded {
            id: Some("com-3".into()),
            slc: Some(3),
            band: Some("mba".into()),
            lane: Some(String::new()),
            kind: Some("com".into()),
            title: "Cancel Order".into(),
            props: Vec::new(),
            collections: Vec::new(),
            wire: None,
            emd_gwt_id: None,
        },
        BoardEvent::CardRemoved {
            card_id: "evt-cancel-order-event".into(),
        },
    ];

    let st = BoardState::project_events(&evs);
    let corridors = CorridorPlan::compute(&st);
    assert_eq!(corridors.uba_gap_mode(&st, 1, 0), UbaGapMode::None);
    assert!(!corridors.lba_needs_passthrough(&st, 2, 0));

    let replay = RmoReplayIndex::build(&st);
    let layout = BoardLayout::compute(&st, &replay, &LayoutConfig::default());
    assert!(
        !layout
            .upper_band
            .primitives
            .iter()
            .any(|p| matches!(p, ConnectorPrimitive::VShaft { .. })),
        "no upper dangling VShafts when MBA cards are absent"
    );
    assert!(
        !layout
            .lower_band
            .primitives
            .iter()
            .any(|p| matches!(p, ConnectorPrimitive::VShaft { .. })),
        "no lower dangling VShafts when either COM or LBA card is absent"
    );
}

#[test]
fn rmo_scrubber_tape_width_tracks_events_not_wide_rmo_tables() {
    use emd_core::{Collection, events::CollectionCell};

    let wide_table = Collection {
        caption: "Agenda".into(),
        show_caption: Some(true),
        headers: vec![
            "date".into(),
            "spanId".into(),
            "room".into(),
            "topicId".into(),
            "title".into(),
            "kind".into(),
        ],
        rows: vec![vec![
            CollectionCell::Text("2026-06-12".into()),
            CollectionCell::Text("morning".into()),
            CollectionCell::Text("Room A".into()),
            CollectionCell::Text("T-1".into()),
            CollectionCell::Text("Event Sourcing In Practice".into()),
            CollectionCell::Text("presentation".into()),
        ]],
    };
    let evs = vec![
        BoardEvent::BoardTitleSet {
            title: "Tape Width Test".into(),
        },
        BoardEvent::UserAdded {
            name: "Alex (Organizer)".into(),
            lane: Some("alex".into()),
        },
        BoardEvent::ServiceAdded {
            name: "Unconference".into(),
            lane: Some("unconference".into()),
        },
        BoardEvent::WorkflowAdded {
            goal: "Schedule".into(),
        },
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("com".into()),
            at: Some(1),
            auto_placeholder: Some(false),
        },
        BoardEvent::CardAdded {
            id: Some("evt-sched".into()),
            slc: Some(1),
            band: Some("lba".into()),
            lane: Some("unconference".into()),
            kind: Some("evt".into()),
            title: "Session Scheduled".into(),
            props: vec![
                Prop {
                    name: "sessionId".into(),
                    value: "S-6".into(),
                },
                Prop {
                    name: "topicId".into(),
                    value: "T-7".into(),
                },
                Prop {
                    name: "date".into(),
                    value: "2026-06-13".into(),
                },
                Prop {
                    name: "spanId".into(),
                    value: "morning".into(),
                },
                Prop {
                    name: "room".into(),
                    value: "Room B".into(),
                },
            ],
            collections: Vec::new(),
            wire: None,
            emd_gwt_id: None,
        },
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("rmo".into()),
            at: Some(2),
            auto_placeholder: Some(false),
        },
        BoardEvent::CardAdded {
            id: Some("rmo-agenda".into()),
            slc: Some(2),
            band: Some("mba".into()),
            lane: Some(String::new()),
            kind: Some("rmo".into()),
            title: "Agenda".into(),
            props: Vec::new(),
            collections: vec![wide_table.clone()],
            wire: None,
            emd_gwt_id: Some("emd-gwt-rmo-agenda".into()),
        },
        BoardEvent::JoinAdded {
            from_id: "evt-sched".into(),
            to_id: "rmo-agenda".into(),
        },
        BoardEvent::GwtTimelineAdded {
            slc: Some(2),
            id: Some("emd-gwt-rmo-agenda".into()),
            is_emd: true,
            rmo_id: Some("rmo-agenda".into()),
            cards: vec![
                GwtCard {
                    kind: "rmo".into(),
                    title: "Agenda".into(),
                    props: Vec::new(),
                    collections: Vec::new(),
                },
                GwtCard {
                    kind: "evt".into(),
                    title: "Session Scheduled".into(),
                    props: vec![
                        Prop {
                            name: "sessionId".into(),
                            value: "S-6".into(),
                        },
                        Prop {
                            name: "room".into(),
                            value: "Room B".into(),
                        },
                    ],
                    collections: Vec::new(),
                },
                GwtCard {
                    kind: "rmo".into(),
                    title: "Agenda".into(),
                    props: Vec::new(),
                    collections: vec![wide_table],
                },
            ],
        },
    ];

    let st = BoardState::project_events(&evs);
    let replay = RmoReplayIndex::build(&st);
    let layout = BoardLayout::compute(&st, &replay, &LayoutConfig::default());
    let rmo_idx = *st.card_by_id.get("rmo-agenda").unwrap();
    let tape = layout.rmo_tapes.get(&rmo_idx).expect("expected RMO tape");
    assert!(
        layout.card_rects[rmo_idx].w > 400.0,
        "RMO Agenda table itself stays wide: got {}",
        layout.card_rects[rmo_idx].w
    );
    assert!(
        tape.tape_w <= 288.0,
        "RMO scrubber tape_w must stay compact (<= 288px at 1x scale), got {}",
        tape.tape_w
    );
    assert!(
        tape.tape_w <= 230.0,
        "Short Session Scheduled events should keep tape compact (~214px), got {}",
        tape.tape_w
    );
}
