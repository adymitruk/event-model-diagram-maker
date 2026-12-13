#![cfg(target_arch = "wasm32")]

use js_sys::{Array, Uint8Array};
use std::cell::RefCell;
use std::collections::VecDeque;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobPropertyBag, CustomEvent, CustomEventInit, Headers, HtmlAnchorElement, Request,
    RequestInit, RequestMode, Response, Url,
};

#[derive(Debug, Clone)]
pub enum WebCommand {
    LoadHistoryJson(String),
    SetEditing(bool),
    SetAiChatOpen(bool),
    PinchZoom {
        factor: f32,
        center_x: f32,
        center_y: f32,
        pan_dx: f32,
        pan_dy: f32,
    },
}

thread_local! {
    static PENDING_COMMANDS: RefCell<VecDeque<WebCommand>> = const { RefCell::new(VecDeque::new()) };
}

pub fn enqueue_command(cmd: WebCommand) {
    PENDING_COMMANDS.with(|q| q.borrow_mut().push_back(cmd));
}

pub fn drain_commands() -> Vec<WebCommand> {
    PENDING_COMMANDS.with(|q| q.borrow_mut().drain(..).collect())
}

pub fn dispatch_custom_event(name: &str, detail_json: Option<&str>) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let init = CustomEventInit::new();
    if let Some(raw) = detail_json {
        if let Ok(parsed) = js_sys::JSON::parse(raw) {
            init.set_detail(&parsed);
        } else {
            init.set_detail(&JsValue::from_str(raw));
        }
    }
    if let Ok(ev) = CustomEvent::new_with_event_init_dict(name, &init) {
        let _ = win.dispatch_event(&ev);
    }
}

pub fn notify_board_activity(source: &str) {
    let payload = serde_json::json!({ "source": source }).to_string();
    dispatch_custom_event("emd:board-activity", Some(&payload));
}

pub fn notify_open_splash() {
    dispatch_custom_event("emd:open-splash", None);
}

pub fn notify_open_workbench(action: &str, title: &str, history_json: &str) {
    let payload = serde_json::json!({
        "action": action,
        "title": title,
        "historyJson": history_json,
    })
    .to_string();
    dispatch_custom_event("emd:open-workbench", Some(&payload));
}

pub fn notify_board_state(
    state: &emd_core::BoardState,
    analysis: &emd_core::AnalysisReport,
    editing: bool,
    cursor: usize,
    mcp_connected: bool,
) {
    let coms = state.cards.iter().filter(|c| c.kind == "com").count();
    let evts = state.cards.iter().filter(|c| c.kind == "evt").count();
    let rmos = state.cards.iter().filter(|c| c.kind == "rmo").count();
    let pros = state.cards.iter().filter(|c| c.kind == "pro").count();
    let payload = serde_json::json!({
        "title": state.title,
        "slices": state.slices,
        "wfls": state.wfls.len(),
        "coms": coms,
        "evts": evts,
        "rmos": rmos,
        "pros": pros,
        "joins": state.joins.len(),
        "issues": analysis.issues.len(),
        "editing": editing,
        "cursor": cursor,
        "mcpConnected": mcp_connected,
    })
    .to_string();
    dispatch_custom_event("emd:board-state", Some(&payload));
}

pub fn storage_get(key: &str) -> Option<String> {
    let win = web_sys::window()?;
    let storage = win.local_storage().ok()??;
    storage.get_item(key).ok()?
}

pub fn storage_set(key: &str, value: &str) {
    if let Some(win) = web_sys::window()
        && let Ok(Some(storage)) = win.local_storage()
    {
        let _ = storage.set_item(key, value);
    }
}

pub fn current_href() -> String {
    web_sys::window()
        .and_then(|w| w.location().href().ok())
        .unwrap_or_else(|| "https://eventmodeling.ai/".to_string())
}

pub fn hardware_concurrency() -> usize {
    web_sys::window()
        .map(|w| w.navigator().hardware_concurrency() as usize)
        .filter(|&c| c > 0)
        .unwrap_or(4)
}

pub fn trigger_download(filename: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
    let win = web_sys::window().ok_or("No browser window")?;
    let doc = win.document().ok_or("No document")?;
    let body = doc.body().ok_or("No document body")?;

    let arr = Uint8Array::new_with_length(bytes.len() as u32);
    arr.copy_from(bytes);
    let parts = Array::new();
    parts.push(&arr.buffer());

    let bag = BlobPropertyBag::new();
    bag.set_type(mime);
    let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &bag)
        .map_err(|e| format!("Blob error: {e:?}"))?;
    let url = Url::create_object_url_with_blob(&blob)
        .map_err(|e| format!("Object URL error: {e:?}"))?;

    let el = doc
        .create_element("a")
        .map_err(|e| format!("Create <a> error: {e:?}"))?;
    let anchor: HtmlAnchorElement = el
        .dyn_into()
        .map_err(|_| "Failed to cast <a> element".to_string())?;
    anchor.set_href(&url);
    anchor.set_download(filename);
    let _ = anchor.style().set_property("display", "none");

    let _ = body.append_child(&anchor);
    anchor.click();
    let _ = body.remove_child(&anchor);
    let _ = Url::revoke_object_url(&url);
    Ok(())
}

pub async fn fetch_json(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body_json: Option<&str>,
) -> Result<serde_json::Value, String> {
    let win = web_sys::window().ok_or("No browser window")?;

    let opts = RequestInit::new();
    opts.set_method(method);
    opts.set_mode(RequestMode::Cors);

    let hdrs = Headers::new().map_err(|e| format!("Headers error: {e:?}"))?;
    for (k, v) in headers {
        hdrs.set(k, v)
            .map_err(|e| format!("Header {k} error: {e:?}"))?;
    }
    opts.set_headers(&hdrs);

    if let Some(body) = body_json {
        opts.set_body(&JsValue::from_str(body));
    }

    let request = Request::new_with_str_and_init(url, &opts)
        .map_err(|e| format!("Request init failed: {e:?}"))?;

    let resp_val = JsFuture::from(win.fetch_with_request(&request))
        .await
        .map_err(|e| {
            let msg = e.as_string().unwrap_or_else(|| format!("{e:?}"));
            format!(
                "Browser fetch failed ({msg}). Check CORS / API endpoint (for local Ollama set OLLAMA_ORIGINS=\"*\")."
            )
        })?;

    let resp: Response = resp_val
        .dyn_into()
        .map_err(|_| "Invalid fetch Response object".to_string())?;
    let status = resp.status();
    let text_promise = resp
        .text()
        .map_err(|e| format!("Response.text() error: {e:?}"))?;
    let text_val = JsFuture::from(text_promise)
        .await
        .map_err(|e| format!("Reading response body failed: {e:?}"))?;
    let body_str = text_val.as_string().unwrap_or_default();

    if !(200..300).contains(&status) {
        let preview = if body_str.len() > 280 {
            format!("{}…", &body_str[..280])
        } else {
            body_str
        };
        return Err(format!("HTTP {status}: {preview}"));
    }

    serde_json::from_str::<serde_json::Value>(&body_str)
        .map_err(|e| format!("Invalid JSON response: {e}"))
}
