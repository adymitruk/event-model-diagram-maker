pub use emd_core::{
    BoardEvent, BoardState, EventHistory, EventLog, RmoReplayIndex, parse_events_json,
    parse_history_json,
};
pub use emd_gpui::{BoardLaunchOptions, EmdBoardView, register_fonts};
pub use emd_layout::{BoardLayout, LayoutConfig};

#[cfg(target_family = "wasm")]
mod web_mount {
    use super::*;
    use gpui_kit::{AppContext as _, Application, WindowOptions};
    use std::rc::Rc;
    use wasm_bindgen::prelude::*;

    /// Mounts the GPUI WebGPU/WebGL2 EMD editor onto the page canvas from a
    /// v2 event stream JSON string (`[...]` or `{ "events": [...] }` or v2 history).
    #[wasm_bindgen]
    pub fn mount_emd_editor(
        events_json: &str,
        label: Option<String>,
        storage_key: Option<String>,
        mcp_url: Option<String>,
    ) -> Result<(), JsValue> {
        console_error_panic_hook::set_once();
        gpui_kit::web::init_logging();

        let initial_history = parse_history_json(events_json)
            .map_err(|e| JsValue::from_str(&format!("Invalid events JSON: {e}")))?;

        let platform = gpui_kit::web::WebPlatform::new(false);
        let opts = BoardLaunchOptions {
            initial_events: Vec::new(),
            initial_history: Some(initial_history),
            store_dir: None,
            modules_dir: None,
            store_label: label.or_else(|| Some("browser storage".to_string())),
            mcp_url: mcp_url.filter(|s| !s.trim().is_empty()),
            web_storage_key: storage_key.filter(|s| !s.trim().is_empty()),
        };

        Application::with_platform(Rc::new(platform)).run(move |cx| {
            register_fonts(cx);
            gpui_kit::init(cx);
            let _ = gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
                let launch = opts.clone();
                cx.new(|cx| EmdBoardView::new(launch, cx))
            });
        });

        Ok(())
    }
}
