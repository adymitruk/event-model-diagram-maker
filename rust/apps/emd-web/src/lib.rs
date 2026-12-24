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

    /// Mounts the GPUI WebGL2/WebGPU EMD editor onto the page canvas from a
    /// v2 event stream JSON string (`[...]` or `{ "events": [...] }` or v2 history).
    ///
    /// Defaults to WebGL2 (`WebBackendPreference::WebGl`) to avoid WebGPU swapchain
    /// horizontal-shearing corruption observed on Linux/Wayland Intel GPUs at tall
    /// HiDPI backing heights (>1024 px). Pass `renderer = "webgpu"` or `"auto"` to
    /// override for testing.
    #[wasm_bindgen]
    pub fn mount_emd_editor(
        events_json: &str,
        label: Option<String>,
        storage_key: Option<String>,
        mcp_url: Option<String>,
        emd_only: Option<bool>,
        renderer: Option<String>,
    ) -> Result<(), JsValue> {
        console_error_panic_hook::set_once();
        gpui_kit::web::init_logging();

        let initial_history = parse_history_json(events_json)
            .map_err(|e| JsValue::from_str(&format!("Invalid events JSON: {e}")))?;

        let emd_only = emd_only.unwrap_or(false);
        let backend_pref = match renderer.as_deref().map(str::trim).map(str::to_ascii_lowercase).as_deref() {
            Some("webgpu") => gpui_kit::web::WebBackendPreference::WebGpu,
            Some("auto") => gpui_kit::web::WebBackendPreference::Auto,
            _ => gpui_kit::web::WebBackendPreference::WebGl,
        };
        let platform = gpui_kit::web::WebPlatform::new_with_backend(false, backend_pref);
        let opts = BoardLaunchOptions {
            initial_events: Vec::new(),
            initial_history: Some(initial_history),
            store_dir: None,
            modules_dir: None,
            store_label: label.or_else(|| Some("browser storage".to_string())),
            mcp_url: if emd_only {
                None
            } else {
                mcp_url.filter(|s| !s.trim().is_empty())
            },
            web_storage_key: if emd_only {
                None
            } else {
                storage_key.filter(|s| !s.trim().is_empty())
            },
            emd_only,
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

    /// Replace the active board's history stream live from JSON without reloading WASM.
    #[wasm_bindgen]
    pub fn load_board_json(events_json: &str) {
        emd_gpui::web_io::enqueue_command(emd_gpui::web_io::WebCommand::LoadHistoryJson(
            events_json.to_string(),
        ));
    }

    /// Toggle Edit vs View mode live from the host HTML page (e.g. interactive tutorial).
    #[wasm_bindgen]
    pub fn set_editing_mode(editing: bool) {
        emd_gpui::web_io::enqueue_command(emd_gpui::web_io::WebCommand::SetEditing(editing));
    }

    /// Open or close the AI Chat drawer live from the host HTML page.
    #[wasm_bindgen]
    pub fn set_ai_chat_open(open: bool) {
        emd_gpui::web_io::enqueue_command(emd_gpui::web_io::WebCommand::SetAiChatOpen(open));
    }

    /// Apply a two-finger pinch-to-zoom gesture anchored at `(center_x, center_y)`.
    #[wasm_bindgen]
    pub fn pinch_zoom(factor: f32, center_x: f32, center_y: f32, pan_dx: f32, pan_dy: f32) {
        emd_gpui::web_io::enqueue_command(emd_gpui::web_io::WebCommand::PinchZoom {
            factor,
            center_x,
            center_y,
            pan_dx,
            pan_dy,
        });
    }
}
