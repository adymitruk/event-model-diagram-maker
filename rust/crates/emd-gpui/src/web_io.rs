#![cfg(target_arch = "wasm32")]

use js_sys::{Array, Uint8Array};
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobPropertyBag, Headers, HtmlAnchorElement, Request, RequestInit, RequestMode,
    Response, Url,
};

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
