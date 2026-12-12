#![cfg(target_arch = "wasm32")]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{CloseEvent, ErrorEvent, MessageEvent, WebSocket};

pub struct PendingMcpCall {
    pub id: serde_json::Value,
    pub method: String,
    pub params: serde_json::Value,
    ws: Rc<RefCell<Option<WebSocket>>>,
}

impl PendingMcpCall {
    pub fn reply(self, res: Result<serde_json::Value, String>) {
        let payload = match res {
            Ok(result) => serde_json::json!({ "id": self.id, "result": result }).to_string(),
            Err(message) => {
                serde_json::json!({ "id": self.id, "error": { "message": message } }).to_string()
            }
        };
        if let Some(ws) = self.ws.borrow().as_ref()
            && ws.ready_state() == WebSocket::OPEN
        {
            let _ = ws.send_with_str(&payload);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McpCapabilities {
    pub edit: bool,
    pub analyzer: bool,
    pub ai: bool,
}

impl Default for McpCapabilities {
    fn default() -> Self {
        Self {
            edit: true,
            analyzer: true,
            ai: true,
        }
    }
}

struct WasmBridgeInner {
    url: String,
    stopped: bool,
    connected: bool,
    delay_ms: i32,
    reconnect_scheduled: bool,
    title: String,
    capabilities: McpCapabilities,
    ws: Rc<RefCell<Option<WebSocket>>>,
    queue: VecDeque<PendingMcpCall>,
}

pub struct McpBridgeHandle {
    inner: Rc<RefCell<WasmBridgeInner>>,
}

impl McpBridgeHandle {
    pub fn configured_url() -> String {
        crate::web_io::storage_get("emd-mcp-url")
            .map(|s| s.trim().to_string())
            .filter(|s| s.starts_with("ws://") || s.starts_with("wss://"))
            .unwrap_or_default()
    }

    pub fn start_with_url_and_caps(
        url: String,
        initial_title: String,
        initial_caps: McpCapabilities,
    ) -> Self {
        let inner = Rc::new(RefCell::new(WasmBridgeInner {
            url,
            stopped: false,
            connected: false,
            delay_ms: 1500,
            reconnect_scheduled: false,
            title: initial_title,
            capabilities: initial_caps,
            ws: Rc::new(RefCell::new(None)),
            queue: VecDeque::new(),
        }));
        connect_ws(Rc::clone(&inner));
        Self { inner }
    }

    pub fn is_connected(&self) -> bool {
        self.inner.borrow().connected
    }

    pub fn update_title(&self, next: String) {
        let mut st = self.inner.borrow_mut();
        if st.title == next {
            return;
        }
        st.title = next;
        send_hello_locked(&st);
    }

    pub fn update_capabilities(&self, caps: McpCapabilities) {
        let mut st = self.inner.borrow_mut();
        if st.capabilities == caps {
            return;
        }
        st.capabilities = caps;
        if let Some(ws) = st.ws.borrow().as_ref()
            && ws.ready_state() == WebSocket::OPEN
        {
            let msg = serde_json::json!({
                "type": "capabilities",
                "capabilities": {
                    "edit": caps.edit,
                    "analyzer": caps.analyzer,
                    "ai": caps.ai,
                }
            })
            .to_string();
            let _ = ws.send_with_str(&msg);
        }
    }

    pub fn try_recv(&self) -> Option<PendingMcpCall> {
        self.inner.borrow_mut().queue.pop_front()
    }

    pub fn stop(&mut self) {
        let mut st = self.inner.borrow_mut();
        st.stopped = true;
        st.connected = false;
        if let Some(ws) = st.ws.borrow_mut().take() {
            let _ = ws.close();
        }
    }
}

impl Drop for McpBridgeHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn send_hello_locked(st: &WasmBridgeInner) {
    if let Some(ws) = st.ws.borrow().as_ref()
        && ws.ready_state() == WebSocket::OPEN
    {
        let msg = serde_json::json!({
            "type": "hello",
            "title": st.title,
            "url": crate::web_io::current_href(),
            "client": "rust-wasm",
            "capabilities": {
                "edit": st.capabilities.edit,
                "analyzer": st.capabilities.analyzer,
                "ai": st.capabilities.ai,
            }
        })
        .to_string();
        let _ = ws.send_with_str(&msg);
    }
}

fn schedule_reconnect(inner: Rc<RefCell<WasmBridgeInner>>) {
    let wait = {
        let mut st = inner.borrow_mut();
        if st.stopped || st.reconnect_scheduled || st.url.is_empty() {
            return;
        }
        st.reconnect_scheduled = true;
        let d = st.delay_ms;
        st.delay_ms = ((d as f64) * 1.6).min(15_000.0) as i32;
        d
    };
    let Some(win) = web_sys::window() else {
        return;
    };
    let cb = Closure::once(move || {
        let should_connect = {
            let mut st = inner.borrow_mut();
            st.reconnect_scheduled = false;
            !st.stopped && !st.url.is_empty()
        };
        if should_connect {
            connect_ws(inner);
        }
    });
    let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
        cb.as_ref().unchecked_ref(),
        wait,
    );
    cb.forget();
}

fn connect_ws(inner: Rc<RefCell<WasmBridgeInner>>) {
    let (url, ws_slot) = {
        let st = inner.borrow();
        if st.stopped || st.url.is_empty() {
            return;
        }
        (st.url.clone(), Rc::clone(&st.ws))
    };

    let ws = match WebSocket::new(&url) {
        Ok(ws) => ws,
        Err(_) => {
            schedule_reconnect(inner);
            return;
        }
    };
    *ws_slot.borrow_mut() = Some(ws.clone());

    {
        let inner_open = Rc::clone(&inner);
        let ws_open = ws.clone();
        let onopen = Closure::<dyn FnMut()>::new(move || {
            let mut st = inner_open.borrow_mut();
            if st.stopped {
                let _ = ws_open.close();
                return;
            }
            st.connected = true;
            st.delay_ms = 1500;
            send_hello_locked(&st);
            crate::web_io::notify_board_activity("mcp-connect");
        });
        ws.set_onopen(Some(onopen.as_ref().unchecked_ref()));
        onopen.forget();
    }

    {
        let inner_msg = Rc::clone(&inner);
        let ws_slot_msg = Rc::clone(&ws_slot);
        let onmessage = Closure::<dyn FnMut(MessageEvent)>::new(move |ev: MessageEvent| {
            let Some(raw) = ev.data().as_string() else {
                return;
            };
            let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
                return;
            };
            let Some(id) = val.get("id").cloned() else {
                return;
            };
            if id.is_null() {
                return;
            }
            let Some(method) = val.get("method").and_then(|v| v.as_str()).map(String::from) else {
                return;
            };
            let params = val
                .get("params")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({}));
            inner_msg.borrow_mut().queue.push_back(PendingMcpCall {
                id,
                method,
                params,
                ws: Rc::clone(&ws_slot_msg),
            });
            crate::web_io::notify_board_activity("mcp-rpc");
        });
        ws.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
        onmessage.forget();
    }

    {
        let inner_close = Rc::clone(&inner);
        let onclose = Closure::<dyn FnMut(CloseEvent)>::new(move |_ev: CloseEvent| {
            {
                let mut st = inner_close.borrow_mut();
                st.connected = false;
                *st.ws.borrow_mut() = None;
            }
            schedule_reconnect(Rc::clone(&inner_close));
        });
        ws.set_onclose(Some(onclose.as_ref().unchecked_ref()));
        onclose.forget();
    }

    {
        let onerror = Closure::<dyn FnMut(ErrorEvent)>::new(move |_ev: ErrorEvent| {
            // Quietly let onclose handle backoff reconnect.
        });
        ws.set_onerror(Some(onerror.as_ref().unchecked_ref()));
        onerror.forget();
    }
}
