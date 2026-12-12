use emd_core::{
    BoardState, EventHistory, FlatFileEventStore, extract_embedded_events_from_html,
    parse_history_json, render_standalone_html, state_to_emd_markdown,
};
use emd_gpui::{BoardLaunchOptions, EmdBoardView, register_fonts};
use gpui_kit::{AppContext as _, Bounds, Size, WindowBounds, WindowOptions, px};
use std::path::PathBuf;

struct CliArgs {
    events_dir: Option<PathBuf>,
    modules_dir: Option<PathBuf>,
    seed_json: Option<PathBuf>,
    seed_html: Option<PathBuf>,
    export_html: Option<PathBuf>,
    export_md: Option<PathBuf>,
    mcp_url: Option<String>,
}

fn parse_cli() -> CliArgs {
    let mut args = std::env::args().skip(1);
    let mut out = CliArgs {
        events_dir: None,
        modules_dir: None,
        seed_json: None,
        seed_html: None,
        export_html: None,
        export_md: None,
        mcp_url: None,
    };
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--events-dir" => out.events_dir = args.next().map(PathBuf::from),
            "--modules-dir" => out.modules_dir = args.next().map(PathBuf::from),
            "--seed-json" => out.seed_json = args.next().map(PathBuf::from),
            "--seed-html" => out.seed_html = args.next().map(PathBuf::from),
            "--export-html" => out.export_html = args.next().map(PathBuf::from),
            "--export-md" => out.export_md = args.next().map(PathBuf::from),
            "--mcp-url" => out.mcp_url = args.next(),
            _ => {}
        }
    }
    out
}

fn load_seed_history(cli: &CliArgs) -> EventHistory {
    if let Some(p) = &cli.seed_json {
        let raw = std::fs::read_to_string(p).unwrap_or_else(|e| {
            panic!("Failed to read --seed-json {}: {e}", p.display());
        });
        return parse_history_json(&raw).unwrap_or_else(|e| {
            panic!("Failed to parse --seed-json {}: {e}", p.display());
        });
    }
    if let Some(p) = &cli.seed_html {
        let raw = std::fs::read_to_string(p).unwrap_or_else(|e| {
            panic!("Failed to read --seed-html {}: {e}", p.display());
        });
        let events = extract_embedded_events_from_html(&raw).unwrap_or_else(|| {
            panic!("No #emd-events script found in {}", p.display());
        });
        return EventHistory::from_events(events);
    }
    EventHistory::new()
}

fn main() {
    let cli = parse_cli();
    let seed_history = load_seed_history(&cli);

    // Headless export path if --export-html or --export-md was given
    if cli.export_html.is_some() || cli.export_md.is_some() {
        let history: EventHistory = if let Some(dir) = &cli.events_dir {
            let mut store = FlatFileEventStore::open(dir).expect("open flat-file event store");
            let mut loaded = store.load_history().expect("load flat-file history");
            if loaded.active_log().is_empty() && !seed_history.active_log().is_empty() {
                store
                    .persist_history_seed(&seed_history)
                    .expect("seed flat-file event store");
                loaded = seed_history.clone();
            }
            loaded
        } else {
            seed_history.clone()
        };

        let events = history.active_log().events();
        let state = BoardState::project_events(events);
        if let Some(html_path) = &cli.export_html {
            let html = render_standalone_html(&state, Some(events), "../../diagram/");
            std::fs::write(html_path, html).expect("write --export-html");
            println!("Wrote {}", html_path.display());
        }
        if let Some(md_path) = &cli.export_md {
            let md = state_to_emd_markdown(&state);
            std::fs::write(md_path, md).expect("write --export-md");
            println!("Wrote {}", md_path.display());
        }
        return;
    }

    let store_dir = cli
        .events_dir
        .or_else(|| Some(PathBuf::from(".emd-events")));
    let opts = BoardLaunchOptions {
        initial_events: Vec::new(),
        initial_history: if seed_history.active_log().is_empty() && seed_history.heads().len() <= 1 {
            None
        } else {
            Some(seed_history)
        },
        store_dir,
        modules_dir: cli.modules_dir,
        store_label: None,
        mcp_url: cli.mcp_url,
        web_storage_key: None,
        emd_only: false,
    };

    gpui_kit::application().run(move |cx| {
        register_fonts(cx);
        gpui_kit::init(cx);
        let bounds = Bounds::centered(None, Size::new(px(1400.0), px(900.0)), cx);
        let _ = gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            |_, cx| {
                let launch = opts.clone();
                cx.new(|cx| EmdBoardView::new(launch, cx))
            },
        )
        .expect("open EMD GPUI window");
    });
}
