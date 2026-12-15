use emd_core::{
    BoardEvent, BoardState, EventLog, FlatFileEventStore, RmoReplayIndex, parse_events_json,
    render_standalone_html, render_state_to_board_html, state_to_emd_markdown,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn compile_unconference_events_via_node() -> Vec<BoardEvent> {
    let root = repo_root();
    let out = Command::new("node")
        .current_dir(&root)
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
    parse_events_json(&json).expect("parse events json in Rust")
}

#[derive(Debug, PartialEq, Eq)]
struct CellCorridor {
    has_art: bool,
    has_map: bool,
    gaps: Vec<&'static str>,
    order: Vec<&'static str>,
}

fn extract_cell_corridors(html: &str) -> HashMap<String, CellCorridor> {
    let mut map = HashMap::new();
    let mut pos = 0usize;
    while let Some(rel) = html[pos..].find(r#"<div class="cell "#) {
        let start = pos + rel;
        let tag_end = html[start..].find('>').map(|i| start + i + 1).unwrap_or(html.len());
        let tag = &html[start..tag_end];
        let band = if tag.contains("class=\"cell uba") {
            "uba"
        } else if tag.contains("class=\"cell mba") {
            "mba"
        } else if tag.contains("class=\"cell lba") {
            "lba"
        } else {
            pos = tag_end;
            continue;
        };

        let next_cell = html[tag_end..]
            .find(r#"<div class="cell "#)
            .map(|i| tag_end + i)
            .unwrap_or_else(|| {
                html[tag_end..]
                    .find("</div>\n</div>")
                    .map(|i| tag_end + i)
                    .unwrap_or(html.len())
            });
        let chunk = &html[start..next_cell];

        let slc = attr_val(tag, "data-slc").unwrap_or("0");
        let lane = attr_val(tag, "data-lane").unwrap_or("-");

        let has_art = chunk.contains("<article ");
        let has_map = chunk.contains(r#"<p class="map""#);

        let mut gaps = Vec::new();
        let mut gpos = 0usize;
        while let Some(gi) = chunk[gpos..].find(r#"<div class="gap">"#) {
            let gstart = gpos + gi + r#"<div class="gap">"#.len();
            let gend = find_next_sibling_boundary(&chunk[gstart..]).unwrap_or(chunk.len() - gstart) + gstart;
            let gbody = chunk[gstart..gend].trim();
            if gbody.is_empty() || gbody == "</div>" {
                gaps.push("EMPTY_GAP");
            } else {
                let up = gbody.contains("arrow-up");
                let down = gbody.contains("arrow-down");
                let shaft = gbody.contains("shaft");
                let tok = match (up, down, shaft) {
                    (true, false, true) => "UP+SHAFT",
                    (false, true, true) => "DOWN+SHAFT",
                    (false, false, true) => "SHAFT",
                    _ => "EMPTY_GAP",
                };
                gaps.push(tok);
            }
            gpos = gend;
        }

        let mut order = Vec::new();
        let mut idx = 0usize;
        while idx < chunk.len() {
            let rest = &chunk[idx..];
            if rest.starts_with("<article ") {
                order.push("article");
                idx += 9;
            } else if rest.starts_with(r#"<p class="map""#) {
                order.push("p class=\"map\"");
                idx += 14;
            } else if rest.starts_with(r#"<div class="gap""#) {
                order.push("div class=\"gap\"");
                idx += 16;
            } else {
                idx += rest.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            }
        }

        map.insert(
            format!("SLC{slc}:{band}:{lane}"),
            CellCorridor {
                has_art,
                has_map,
                gaps,
                order,
            },
        );
        pos = next_cell;
    }
    map
}

fn find_next_sibling_boundary(s: &str) -> Option<usize> {
    let mut min_pos: Option<usize> = None;
    for pat in ["<article ", r#"<p class="map""#, r#"<div class="gap">"#] {
        if let Some(p) = s.find(pat) {
            min_pos = Some(min_pos.map_or(p, |m| m.min(p)));
        }
    }
    min_pos
}

fn attr_val<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("{key}=\"");
    let start = tag.find(&pat)? + pat.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

#[test]
fn flat_file_store_round_trip_and_unconference_corridor_parity() {
    let events = compile_unconference_events_via_node();
    assert!(events.len() > 200, "expected full unconference event stream");

    // Flat-file event store round-trip
    let tmp = std::env::temp_dir().join(format!("emd-flat-store-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let mut store = FlatFileEventStore::open(&tmp).expect("open store");
    store.append_batch(&events).expect("append batch");

    assert_eq!(store.len_on_disk().unwrap(), events.len());
    let loaded = store.read_all().expect("read_all flat files");
    assert_eq!(loaded.len(), events.len());
    assert_eq!(loaded[0].seq, 1);
    assert_eq!(loaded.last().unwrap().seq as usize, events.len());

    let mid = (events.len() / 2) as u64;
    let delta = store.read_from(mid).expect("read_from");
    assert_eq!(delta.len(), events.len() - mid as usize);

    // EventLog checkpoint equivalence
    let raw_events: Vec<BoardEvent> = loaded.into_iter().map(|s| s.event).collect();
    let log = EventLog::from_events(raw_events.clone());
    for cursor in [0usize, 15, 64, 65, 128, 200, raw_events.len()] {
        let s_cp = log.state_at(cursor);
        let s_full = BoardState::project_events(&raw_events[..cursor]);
        assert_eq!(s_cp.slices, s_full.slices);
        assert_eq!(s_cp.cards.len(), s_full.cards.len());
        assert_eq!(s_cp.joins.len(), s_full.joins.len());
    }

    // 504/504 corridor parity against reference unconference HTML
    let state = log.current_state();
    assert_eq!(state.slices, 72);
    assert_eq!(state.joins.len(), 98);
    assert_eq!(state.pro_pairs().len(), 4);
    assert!(state.rmo_svc_violations().is_empty());
    assert!(
        emd_core::analyze_board(state).issues.is_empty(),
        "expected 0 IC issues on unconference-organizer"
    );
    let pending_rows: Vec<(usize, Vec<(String, String)>)> = state
        .cards
        .iter()
        .filter(|c| c.title == "Pending Payments")
        .map(|c| {
            let rows = c
                .collections
                .first()
                .map(|col| {
                    col.rows
                        .iter()
                        .map(|r| {
                            let po = r.first().map(|cell| cell.value_str().to_string()).unwrap_or_default();
                            let result = r.last().map(|cell| cell.value_str().to_string()).unwrap_or_default();
                            (po, result)
                        })
                        .collect()
                })
                .unwrap_or_default();
            (c.slc, rows)
        })
        .collect();
    assert_eq!(
        pending_rows,
        vec![
            (14, vec![("PO-1".to_string(), "Pending".to_string())]),
            (16, vec![("PO-1".to_string(), "CONF-8421".to_string())]),
            (
                21,
                vec![
                    ("PO-1".to_string(), "CONF-8421".to_string()),
                    ("PO-2".to_string(), "Pending".to_string()),
                ],
            ),
            (
                23,
                vec![
                    ("PO-1".to_string(), "CONF-8421".to_string()),
                    ("PO-2".to_string(), "CONF-9104".to_string()),
                ],
            ),
            (
                30,
                vec![
                    ("PO-1".to_string(), "CONF-8421".to_string()),
                    ("PO-2".to_string(), "CONF-9104".to_string()),
                    ("PO-3".to_string(), "Pending".to_string()),
                ],
            ),
            (
                32,
                vec![
                    ("PO-1".to_string(), "CONF-8421".to_string()),
                    ("PO-2".to_string(), "CONF-9104".to_string()),
                    ("PO-3".to_string(), "Insufficient funds".to_string()),
                ],
            ),
            (
                35,
                vec![
                    ("PO-1".to_string(), "CONF-8421".to_string()),
                    ("PO-2".to_string(), "CONF-9104".to_string()),
                    ("PO-3".to_string(), "Insufficient funds".to_string()),
                    ("PO-4".to_string(), "Pending".to_string()),
                ],
            ),
            (
                37,
                vec![
                    ("PO-1".to_string(), "CONF-8421".to_string()),
                    ("PO-2".to_string(), "CONF-9104".to_string()),
                    ("PO-3".to_string(), "Insufficient funds".to_string()),
                    ("PO-4".to_string(), "CONF-9512".to_string()),
                ],
            ),
        ],
        "Pending Payments TODO list should track PO-1..PO-4 through Pending -> confirmation / failure across all 8 slices"
    );
    let rust_html = render_state_to_board_html(state);
    assert!(rust_html.contains("has-pro-card"));
    assert!(rust_html.contains("pro-gear-row"));
    let ref_html = std::fs::read_to_string(
        repo_root().join("projects/unconference-organizer/unconference-organizer.emd.html"),
    )
    .expect("read reference HTML");

    let ref_corridors = extract_cell_corridors(&ref_html);
    let rust_corridors = extract_cell_corridors(&rust_html);
    assert_eq!(ref_corridors.len(), 504);
    for (k, expected) in &ref_corridors {
        assert_eq!(
            rust_corridors.get(k),
            Some(expected),
            "Corridor parity mismatch at {k}"
        );
    }

    // RMO Replay Index finds all 19 MBA RMOs
    let replay_idx = RmoReplayIndex::build(state);
    assert_eq!(replay_idx.by_rmo_card_idx.len(), 19);
    for fam in replay_idx.by_rmo_card_idx.values() {
        assert!(fam.steps.len() >= 2, "expected replay steps for {}", fam.title);
        let last_step = fam.steps.last().unwrap();
        assert!(!last_step.active_cards.is_empty());
    }

    // Standalone .emd.html + AST markdown serialization round-trip
    let standalone = render_standalone_html(state, Some(&raw_events), "../../diagram/");
    assert!(standalone.contains(r#"id="emd-events""#));
    let extracted = emd_core::extract_embedded_events_from_html(&standalone).unwrap();
    assert_eq!(extracted.len(), raw_events.len());

    let md = state_to_emd_markdown(state);
    assert!(md.starts_with("# EMD: Unconference organizer"));
    assert!(md.contains("**USRs:**"));
    assert!(md.contains("**Diagram:**"));
    assert!(md.contains("**Arrows between SLCs:**"));
    assert!(md.contains("**Properties:**"));

    // Property value & MAP trace graph parity on full unconference-organizer board
    let graph = emd_core::PropGraph::build(state);
    let (sample_idx, sample_prop, sample_val) = state
        .cards
        .iter()
        .enumerate()
        .find_map(|(i, c)| {
            if c.kind == "com" {
                c.props
                    .iter()
                    .find(|p| p.name == "startDate")
                    .map(|p| (i, p.name.clone(), p.value.clone()))
            } else {
                None
            }
        })
        .expect("find com card with startDate");
    let trace = graph.trace_site(state, sample_idx, &sample_prop, &sample_val);
    assert!(trace.ordered_cards.len() >= 3);
    assert!(!trace.active_joins.is_empty());
    assert!(trace
        .ordered_cards
        .windows(2)
        .all(|w| state.cards[w[0]].slc <= state.cards[w[1]].slc));
    if let Some(m) = state.maps.first() {
        let map_trace = graph.trace_map(state, m.slc);
        assert!(map_trace.hot_maps.contains(&m.slc));
        assert!(!map_trace.ordered_cards.is_empty());
    }
    let ic_report = emd_core::analyzer::analyze_board(state);
    assert!(
        ic_report.issues.is_empty(),
        "Expected 0 Information Correctness issues on unconference-organizer, got: {:?}",
        ic_report.issues
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn history_forking_nested_branches_store_and_v2_json_roundtrip() {
    use emd_core::{EventHistory, history_to_v2_json, parse_history_json};

    let mut hist = EventHistory::from_events(vec![
        BoardEvent::BoardTitleSet {
            title: "Original".into(),
        },
        BoardEvent::WorkflowAdded {
            goal: "W1".into(),
        },
        BoardEvent::UserAdded {
            lane: Some("usr-1".into()),
            name: "Alice".into(),
        },
    ]);
    assert_eq!(hist.active_head_id(), "main");
    assert_eq!(hist.active_log().len(), 3);

    // Appending at tip (cursor == len) stays on main
    let (forked_tip, head_after_tip) = hist.append_at(
        3,
        vec![BoardEvent::ServiceAdded {
            lane: Some("svc-1".into()),
            name: "Billing".into(),
        }],
    );
    assert!(!forked_tip);
    assert_eq!(head_after_tip, "main");
    assert_eq!(hist.active_log().len(), 4);

    // Editing while scrubbed back to step #2 automatically forks into fork-1
    let (forked_1, head_1) = hist.append_at(
        2,
        vec![BoardEvent::WorkflowRenamed {
            wfl_index: 0,
            goal: "Forked W1".into(),
        }],
    );
    assert!(forked_1);
    assert_eq!(head_1, "fork-1");
    assert_eq!(hist.heads().len(), 2);
    assert_eq!(hist.head("main").unwrap().log.len(), 4);
    assert_eq!(hist.active_log().len(), 3);
    assert_eq!(hist.active_head().parent_id.as_deref(), Some("main"));
    assert_eq!(hist.active_head().fork_step, 2);

    // Rename fork-1 and create a nested fork-2 from fork-1 at step #2
    assert!(hist.rename_head("fork-1", "Experiment A".into()));
    let (forked_2, head_2) = hist.append_at(
        2,
        vec![BoardEvent::BoardTitleSet {
            title: "Nested Branch".into(),
        }],
    );
    assert!(forked_2);
    assert_eq!(head_2, "fork-2");
    assert_eq!(hist.heads().len(), 3);
    assert_eq!(hist.active_head().parent_id.as_deref(), Some("fork-1"));
    assert_eq!(hist.active_head().fork_step, 2);
    assert_eq!(hist.active_log().len(), 3);

    // FlatFileEventStore persistence + appending new event to main after forks exist
    let tmp = std::env::temp_dir().join(format!("emd-history-fork-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    {
        let mut store = FlatFileEventStore::open(&tmp).expect("open store");
        store.persist_history_seed(&hist).expect("seed multi-head store");

        // Switch back to main and append a new event on main after fork-1/fork-2 already exist
        assert!(hist.switch_head("main"));
        let extra = BoardEvent::BoardTitleSet {
            title: "Main Tip Extended".into(),
        };
        let (forked_main, main_id) = hist.append_at(hist.active_log().len(), vec![extra.clone()]);
        assert!(!forked_main);
        assert_eq!(main_id, "main");
        store
            .append_to_head(&main_id, &[extra])
            .expect("append to main");
        store.save_heads_manifest(&hist).expect("save manifest");
    }

    // Reopen fresh store and verify all 3 heads + active head + states match
    let reopened = FlatFileEventStore::open(&tmp)
        .expect("reopen store")
        .load_history()
        .expect("load multi-head history");
    assert_eq!(reopened.active_head_id(), "main");
    assert_eq!(reopened.heads().len(), 3);
    assert_eq!(reopened.head("main").unwrap().log.len(), 5);
    assert_eq!(
        reopened.head("main").unwrap().log.current_state().title,
        "Main Tip Extended"
    );
    assert_eq!(reopened.head("fork-1").unwrap().name, "Experiment A");
    assert_eq!(reopened.head("fork-1").unwrap().log.len(), 3);
    assert_eq!(
        reopened.head("fork-1").unwrap().log.current_state().wfls[0].goal,
        "Forked W1"
    );
    assert_eq!(reopened.head("fork-2").unwrap().log.len(), 3);
    assert_eq!(
        reopened.head("fork-2").unwrap().log.current_state().title,
        "Nested Branch"
    );

    // v2 JSON round-trip preserves all heads and active head id
    let v2 = history_to_v2_json(&reopened);
    let parsed = parse_history_json(&v2).expect("parse v2 json");
    assert_eq!(parsed.active_head_id(), "main");
    assert_eq!(parsed.heads().len(), 3);
    assert_eq!(parsed.head("fork-1").unwrap().name, "Experiment A");
    assert_eq!(parsed.head("fork-2").unwrap().log.len(), 3);

    // Verify all multi-format exporters on active board state
    let st = parsed.active_log().current_state();
    assert!(
        emd_core::export_lucid_clipboard_html(st)
            .starts_with(r#"<span data-lucid-type="application/vnd.lucid.chart.objects""#)
    );
    let zip = emd_core::export_lucid_zip(st);
    assert!(zip.starts_with(b"PK"));
    assert!(emd_core::export_drawio_xml(st).contains("<mxGraphModel"));
    assert!(emd_core::export_excalidraw_clipboard_json(st).contains("excalidraw/clipboard"));
    assert!(emd_core::export_miro_tsv(st).contains("SLC 1"));
    assert!(emd_core::export_miro_csv(st).starts_with("Slice,Band,Lane,Type,Title,Fields"));
    assert!(emd_core::export_mermaid(st).starts_with("flowchart LR"));
    assert!(emd_core::export_svg(st).starts_with("<svg "));
    let pptx = emd_core::export_pptx(&emd_core::build_export_model(st));
    assert!(pptx.starts_with(b"PK"));
    assert!(pptx.len() > 2000);

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn pro_unit_split_gear_and_single_svc_rmo_rules() {
    let mut state = BoardState::default();
    for ev in [
        BoardEvent::BoardTitleSet {
            title: "Cross-Service PRO".into(),
        },
        BoardEvent::ServiceAdded {
            name: "Orders".into(),
            lane: Some("orders".into()),
        },
        BoardEvent::ServiceAdded {
            name: "Billing".into(),
            lane: Some("billing".into()),
        },
        BoardEvent::WorkflowAdded {
            goal: "Bill orders".into(),
        },
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("com".into()),
            at: Some(1),
            auto_placeholder: Some(true),
        },
        BoardEvent::SliceAdded {
            wfl_index: Some(0),
            slice_type: Some("pro".into()),
            at: Some(2),
            auto_placeholder: Some(true),
        },
    ] {
        state.apply_event(&ev);
    }

    assert_eq!(state.slices, 3);
    assert!(state.usrs.iter().any(|u| u.lane == "system"));
    let pairs = state.pro_pairs();
    assert_eq!(pairs.len(), 1);
    let pair = &pairs[0];
    assert_eq!((pair.left_slc, pair.right_slc), (2, 3));
    assert!(state.is_pro_seam(3));

    // Seam insertion guard prevents inserting between SLC2 and SLC3
    state.apply_event(&BoardEvent::SliceAdded {
        wfl_index: Some(0),
        slice_type: Some("nav".into()),
        at: Some(3),
        auto_placeholder: Some(false),
    });
    assert_eq!(state.slices, 4);
    assert_eq!(state.pro_pairs()[0].right_slc, 3);

    // Move SLC3 EVT into Billing service and wire SLC1 Orders EVT -> SLC2 TODO RMO
    let evt1_id = state
        .cards
        .iter()
        .find(|c| c.slc == 1 && c.kind == "evt")
        .unwrap()
        .id
        .clone();
    let rmo2_id = state.pro_pairs()[0].rmo_id.clone();
    let evt3_id = state
        .cards
        .iter()
        .find(|c| c.slc == 3 && c.kind == "evt")
        .unwrap()
        .id
        .clone();
    state.apply_event(&BoardEvent::CardMovedLane {
        card_id: evt3_id.clone(),
        lane: "billing".into(),
    });
    state.apply_event(&BoardEvent::JoinAdded {
        from_id: evt1_id.clone(),
        to_id: rmo2_id.clone(),
    });
    // Hard single-SVC check allows Orders EVT and rejects Billing EVT on the Orders RMO
    assert!(state.can_join_evt_to_rmo(&evt1_id, &rmo2_id).is_ok());
    assert!(state.can_join_evt_to_rmo(&evt3_id, &rmo2_id).is_err());

    // Synchronized rename & UBA lane move across both PRO halves
    let lp_id = state.pro_pairs()[0].left_pro_id.clone();
    let rp_id = state.pro_pairs()[0].right_pro_id.clone();
    state.apply_event(&BoardEvent::CardRenamed {
        card_id: lp_id.clone(),
        title: "Order Biller".into(),
    });
    assert_eq!(state.card(&rp_id).unwrap().title, "Order Biller");
    state.apply_event(&BoardEvent::CardMovedLane {
        card_id: lp_id.clone(),
        lane: "user".into(),
    });
    assert_eq!(state.card(&rp_id).unwrap().lane, "user");

    // Property trace crosses TODO RMO -> PRO -> COM -> EVT
    let graph = emd_core::PropGraph::build(&state);
    let rmo_idx = *state.card_by_id.get(&rmo2_id).unwrap();
    let com_idx = *state.card_by_id.get(&state.pro_pairs()[0].com_id).unwrap();
    let lp_idx = *state.card_by_id.get(&lp_id).unwrap();
    let rp_idx = *state.card_by_id.get(&rp_id).unwrap();
    let trace = graph.trace_site(&state, rmo_idx, "taskId", "T-1");
    assert!(trace.active_cards.contains(com_idx));
    assert!(trace.active_cards.contains(lp_idx));
    assert!(trace.active_cards.contains(rp_idx));

    // HTML output contains flush split-gear docks, and SVG export renders vector gear path
    let html = emd_core::render_state_to_board_html(&state);
    assert!(html.contains("pro-dock-left"));
    assert!(html.contains("pro-dock-right"));
    assert!(html.contains("pro-half-left"));
    assert!(html.contains("pro-half-right"));
    let svg = emd_core::export_svg(&state);
    assert!(svg.contains("fill-rule=\"evenodd\""));
    assert!(svg.contains("Order Biller"));
}
