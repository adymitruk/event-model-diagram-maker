use emd_core::{
    BoardEvent, BoardState, FlatFileEventStore, extract_embedded_events_from_html,
    parse_events_json, render_standalone_html, state_to_emd_markdown,
};
use emd_gpui::{BoardLaunchOptions, EmdBoardView, register_fonts};
use gpui_kit::{AppContext as _, Bounds, Size, WindowBounds, WindowOptions, px};
use std::path::PathBuf;

struct CliArgs {
    events_dir: Option<PathBuf>,
    seed_json: Option<PathBuf>,
    seed_html: Option<PathBuf>,
    export_html: Option<PathBuf>,
    export_md: Option<PathBuf>,
}

fn parse_cli() -> CliArgs {
    let mut args = std::env::args().skip(1);
    let mut out = CliArgs {
        events_dir: None,
        seed_json: None,
        seed_html: None,
        export_html: None,
        export_md: None,
    };
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--events-dir" => out.events_dir = args.next().map(PathBuf::from),
            "--seed-json" => out.seed_json = args.next().map(PathBuf::from),
            "--seed-html" => out.seed_html = args.next().map(PathBuf::from),
            "--export-html" => out.export_html = args.next().map(PathBuf::from),
            "--export-md" => out.export_md = args.next().map(PathBuf::from),
            _ => {}
        }
    }
    out
}

fn load_seed_events(cli: &CliArgs) -> Vec<BoardEvent> {
    if let Some(p) = &cli.seed_json {
        let raw = std::fs::read_to_string(p).unwrap_or_else(|e| {
            panic!("Failed to read --seed-json {}: {e}", p.display());
        });
        return parse_events_json(&raw).unwrap_or_else(|e| {
            panic!("Failed to parse --seed-json {}: {e}", p.display());
        });
    }
    if let Some(p) = &cli.seed_html {
        let raw = std::fs::read_to_string(p).unwrap_or_else(|e| {
            panic!("Failed to read --seed-html {}: {e}", p.display());
        });
        return extract_embedded_events_from_html(&raw).unwrap_or_else(|| {
            panic!("No #emd-events script found in {}", p.display());
        });
    }
    Vec::new()
}

fn main() {
    let cli = parse_cli();
    let seed_events = load_seed_events(&cli);

    // Headless export path if --export-html or --export-md was given
    if cli.export_html.is_some() || cli.export_md.is_some() {
        let events: Vec<BoardEvent> = if let Some(dir) = &cli.events_dir {
            let mut store = FlatFileEventStore::open(dir).expect("open flat-file event store");
            let mut loaded: Vec<BoardEvent> = store
                .read_all()
                .expect("read flat event files")
                .into_iter()
                .map(|s| s.event)
                .collect();
            if loaded.is_empty() && !seed_events.is_empty() {
                store
                    .append_batch(&seed_events)
                    .expect("seed flat-file event store");
                loaded = seed_events.clone();
            }
            loaded
        } else {
            seed_events.clone()
        };

        let state = BoardState::project_events(&events);
        if let Some(html_path) = &cli.export_html {
            let html = render_standalone_html(&state, Some(&events), "../../diagram/");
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
        initial_events: seed_events,
        store_dir,
        store_label: None,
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
