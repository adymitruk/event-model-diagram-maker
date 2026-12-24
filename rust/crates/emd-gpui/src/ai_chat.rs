use crate::text_edit::TextEditBuffer;
use crate::theme::{
    accent_bg, accent_bg_soft, accent_border, border_subtle, err_bg, err_hdr, popover_border,
    rmo_bg, rmo_hdr, surface_bg, surface_elevated, surface_muted, text_muted, text_primary,
    wfl_blue,
};
use emd_core::AnalysisReport;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, Context, FontWeight, Hsla, InteractiveElement, IntoElement,
    MouseButton, ParentElement, PathBuilder, Pixels, Point, Render, StatefulInteractiveElement,
    Styled, Window, canvas, div, hsla, px,
};
#[cfg(not(target_arch = "wasm32"))]
use std::io::{Read, Write};
#[cfg(not(target_arch = "wasm32"))]
use std::net::TcpStream;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
#[cfg(not(target_arch = "wasm32"))]
use std::thread;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiProvider {
    #[default]
    Hermes,
    Local,
    OpenAi,
    Ollama,
    Anthropic,
    Gemini,
}

impl AiProvider {
    pub fn from_id(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "local" => AiProvider::Local,
            "openai" => AiProvider::OpenAi,
            "ollama" => AiProvider::Ollama,
            "anthropic" => AiProvider::Anthropic,
            "gemini" => AiProvider::Gemini,
            _ => AiProvider::Hermes,
        }
    }
    pub fn all() -> &'static [AiProvider] {
        &[
            AiProvider::Hermes,
            AiProvider::Local,
            AiProvider::OpenAi,
            AiProvider::Ollama,
            AiProvider::Anthropic,
            AiProvider::Gemini,
        ]
    }

    pub fn id(self) -> &'static str {
        match self {
            AiProvider::Hermes => "hermes",
            AiProvider::Local => "local",
            AiProvider::OpenAi => "openai",
            AiProvider::Ollama => "ollama",
            AiProvider::Anthropic => "anthropic",
            AiProvider::Gemini => "gemini",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AiProvider::Hermes => "Hermes",
            AiProvider::Local => "Local",
            AiProvider::OpenAi => "OpenAI",
            AiProvider::Ollama => "Ollama",
            AiProvider::Anthropic => "Claude",
            AiProvider::Gemini => "Gemini",
        }
    }

    pub fn format(self) -> &'static str {
        match self {
            AiProvider::Anthropic => "anthropic",
            AiProvider::Gemini => "gemini",
            _ => "openai",
        }
    }

    pub fn default_endpoint(self) -> &'static str {
        match self {
            AiProvider::Hermes => "http://127.0.0.1:8642/v1/chat/completions",
            AiProvider::Local | AiProvider::Ollama => "http://127.0.0.1:11434/v1/chat/completions",
            AiProvider::OpenAi => "https://api.openai.com/v1/chat/completions",
            AiProvider::Anthropic => "https://api.anthropic.com/v1/messages",
            AiProvider::Gemini => {
                "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
            }
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            AiProvider::Hermes => "hermes-agent",
            AiProvider::Local => "qwen2.5:7b",
            AiProvider::OpenAi => "gpt-4o-mini",
            AiProvider::Ollama => "llama3.1",
            AiProvider::Anthropic => "claude-sonnet-4-20250514",
            AiProvider::Gemini => "gemini-2.5-flash",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwareTier {
    Phone,
    Tablet,
    OlderLaptop,
    NewerLaptop,
    Workstation,
}

impl HardwareTier {
    pub fn all() -> &'static [HardwareTier] {
        &[
            HardwareTier::Phone,
            HardwareTier::Tablet,
            HardwareTier::OlderLaptop,
            HardwareTier::NewerLaptop,
            HardwareTier::Workstation,
        ]
    }

    pub fn short_label(self) -> &'static str {
        match self {
            HardwareTier::Phone => "Phone",
            HardwareTier::Tablet => "Tablet",
            HardwareTier::OlderLaptop => "Older Laptop",
            HardwareTier::NewerLaptop => "Newer Laptop",
            HardwareTier::Workstation => "GX10 / WS",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            HardwareTier::Phone => "Phone (4-8 GB)",
            HardwareTier::Tablet => "Tablet (6-12 GB)",
            HardwareTier::OlderLaptop => "Older Laptop (8-16 GB)",
            HardwareTier::NewerLaptop => "Newer Laptop (16-64 GB)",
            HardwareTier::Workstation => "AI Workstation (Asus Ascent GX10 · 128 GB)",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            HardwareTier::Phone => "Compact 1B-1.5B models for smartphones and lightweight edge runtimes.",
            HardwareTier::Tablet => "Balanced 3B-class models for tablets and fanless ultrabooks.",
            HardwareTier::OlderLaptop => "Reliable 7B-8B models for older laptops and standard 8-16 GB machines.",
            HardwareTier::NewerLaptop => "12B-32B coding and reasoning models for modern pro laptops and workstations.",
            HardwareTier::Workstation => "Large 70B+ dense & MoE models for AI workstations like Asus Ascent GX10 (128 GB unified memory).",
        }
    }
}

#[derive(Debug, Clone)]
pub struct LocalModelSpec {
    pub tag: &'static str,
    pub label: &'static str,
    pub size: &'static str,
    pub min_ram_gb: u32,
    pub recommended: bool,
    pub note: &'static str,
}

pub fn models_for_tier(tier: HardwareTier) -> Vec<LocalModelSpec> {
    match tier {
        HardwareTier::Phone => vec![
            LocalModelSpec { tag: "qwen2.5:1.5b", label: "Qwen 2.5 1.5B", size: "~1.0 GB", min_ram_gb: 4, recommended: true, note: "Best compact JSON & instruction following" },
            LocalModelSpec { tag: "llama3.2:1b", label: "Llama 3.2 1B", size: "~1.3 GB", min_ram_gb: 4, recommended: false, note: "Ultra-light Meta model for mobile" },
            LocalModelSpec { tag: "gemma3:1b", label: "Gemma 3 1B", size: "~0.8 GB", min_ram_gb: 4, recommended: false, note: "Smallest Google Gemma 3 footprint" },
        ],
        HardwareTier::Tablet => vec![
            LocalModelSpec { tag: "qwen2.5:3b", label: "Qwen 2.5 3B", size: "~1.9 GB", min_ram_gb: 6, recommended: true, note: "Strong 3B schema & EMD Q&A balance" },
            LocalModelSpec { tag: "llama3.2:3b", label: "Llama 3.2 3B", size: "~2.0 GB", min_ram_gb: 6, recommended: false, note: "Fast general reasoning on 8 GB" },
            LocalModelSpec { tag: "phi4-mini", label: "Phi-4 Mini (3.8B)", size: "~2.5 GB", min_ram_gb: 8, recommended: false, note: "Crisp logic & structured analysis" },
        ],
        HardwareTier::OlderLaptop => vec![
            LocalModelSpec { tag: "qwen2.5:7b", label: "Qwen 2.5 7B", size: "~4.7 GB", min_ram_gb: 8, recommended: true, note: "Dependable tool calling, JSON & EMD reasoning" },
            LocalModelSpec { tag: "llama3.1:8b", label: "Llama 3.1 8B", size: "~4.9 GB", min_ram_gb: 8, recommended: false, note: "All-rounder with 128K context window" },
            LocalModelSpec { tag: "gemma3:4b", label: "Gemma 3 4B", size: "~3.3 GB", min_ram_gb: 8, recommended: false, note: "Quick CPU-friendly fallback on 8 GB RAM" },
        ],
        HardwareTier::NewerLaptop => vec![
            LocalModelSpec { tag: "qwen2.5:14b", label: "Qwen 2.5 14B", size: "~9.0 GB", min_ram_gb: 16, recommended: true, note: "Sharp multi-step schema & IC verification" },
            LocalModelSpec { tag: "qwen3:14b", label: "Qwen 3 14B", size: "~9.3 GB", min_ram_gb: 16, recommended: false, note: "Hybrid thinking + fast tool execution" },
            LocalModelSpec { tag: "qwen2.5-coder:14b", label: "Qwen 2.5 Coder 14B", size: "~9.0 GB", min_ram_gb: 16, recommended: false, note: "Tuned for structured EMD & AST edits" },
            LocalModelSpec { tag: "gemma3:12b", label: "Gemma 3 12B", size: "~8.1 GB", min_ram_gb: 16, recommended: false, note: "Google 12B strong general synthesis" },
            LocalModelSpec { tag: "qwen2.5:32b", label: "Qwen 2.5 32B", size: "~20 GB", min_ram_gb: 32, recommended: false, note: "High-accuracy fit on 32-64 GB machines" },
        ],
        HardwareTier::Workstation => vec![
            LocalModelSpec { tag: "qwen2.5:72b", label: "Qwen 2.5 72B", size: "~47 GB", min_ram_gb: 64, recommended: true, note: "Flagship dense accuracy for full-board modeling" },
            LocalModelSpec { tag: "qwen3:32b", label: "Qwen 3 32B", size: "~20 GB", min_ram_gb: 32, recommended: false, note: "Very fast daily driver with high accuracy on GX10" },
            LocalModelSpec { tag: "llama3.3:70b", label: "Llama 3.3 70B", size: "~43 GB", min_ram_gb: 64, recommended: false, note: "Strong tool calling & domain synthesis" },
            LocalModelSpec { tag: "deepseek-r1:70b", label: "DeepSeek-R1 70B", size: "~43 GB", min_ram_gb: 64, recommended: false, note: "Deep architectural & invariant analysis" },
            LocalModelSpec { tag: "qwen3:235b-a22b", label: "Qwen 3 235B-A22B", size: "~142 GB", min_ram_gb: 128, recommended: false, note: "MoE frontier scale (Q3/Q4 fits 128 GB GX10)" },
        ],
    }
}

pub fn recommended_model_for_tier(tier: HardwareTier) -> LocalModelSpec {
    let list = models_for_tier(tier);
    list.iter()
        .find(|m| m.recommended)
        .cloned()
        .unwrap_or_else(|| list[0].clone())
}

#[derive(Debug, Clone, Default)]
pub struct LocalHardwareInfo {
    pub ram_gb: Option<u32>,
    pub vram_gb: Option<u32>,
    pub cores: Option<u32>,
    pub gpu_name: String,
    pub is_mobile: bool,
    pub is_tablet: bool,
}

pub fn classify_hardware_tier(hw: &LocalHardwareInfo) -> HardwareTier {
    let ram = hw.ram_gb.unwrap_or(0);
    let vram = hw.vram_gb.unwrap_or(0);
    let gpu = hw.gpu_name.to_ascii_lowercase();
    if ram >= 96
        || vram >= 64
        || ["gb10", "gx10", "ascent", "grace", "blackwell", "a100", "h100", "m2 ultra", "m3 ultra", "m4 ultra"]
            .iter()
            .any(|k| gpu.contains(k))
    {
        return HardwareTier::Workstation;
    }
    if hw.is_mobile {
        return HardwareTier::Phone;
    }
    if hw.is_tablet {
        return HardwareTier::Tablet;
    }
    if ram > 0 && ram <= 4 {
        return HardwareTier::Phone;
    }
    if ram > 4 && ram <= 6 {
        return HardwareTier::Tablet;
    }
    if ram >= 16
        || vram >= 10
        || ["rtx 30", "rtx 40", "rtx 50", "radeon rx 6", "radeon rx 7", "radeon rx 8", "pro", "max"]
            .iter()
            .any(|k| gpu.contains(k))
    {
        return HardwareTier::NewerLaptop;
    }
    HardwareTier::OlderLaptop
}

#[cfg(not(target_arch = "wasm32"))]
pub fn detect_local_hardware() -> LocalHardwareInfo {
    let mut info = LocalHardwareInfo::default();
    if let Ok(n) = std::thread::available_parallelism() {
        info.cores = Some(n.get() as u32);
    }
    #[cfg(target_os = "linux")]
    if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                let kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                if kb > 0 {
                    info.ram_gb = Some(((kb + 524_288) / 1_048_576).max(1) as u32);
                }
                break;
            }
        }
    }
    #[cfg(target_os = "macos")]
    if let Ok(out) = std::process::Command::new("sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        && out.status.success()
    {
        let bytes = String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<u64>()
            .unwrap_or(0);
        if bytes > 0 {
            info.ram_gb = Some(((bytes + 536_870_912) / 1_073_741_824).max(1) as u32);
        }
    }
    if let Ok(out) = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"])
        .output()
        && out.status.success()
    {
        let line = String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if !line.is_empty() {
            let mut parts = line.splitn(2, ',');
            info.gpu_name = parts.next().unwrap_or("").trim().to_string();
            if let Some(mb_str) = parts.next()
                && let Ok(mb) = mb_str.trim().parse::<u64>()
            {
                info.vram_gb = Some(((mb + 512) / 1024).max(1) as u32);
            }
        }
    }
    info
}

#[cfg(target_arch = "wasm32")]
pub fn detect_local_hardware() -> LocalHardwareInfo {
    let mut info = LocalHardwareInfo::default();
    info.cores = Some(crate::web_io::hardware_concurrency() as u32);
    info.gpu_name = "Browser sandbox (select tier below)".to_string();
    info
}

#[derive(Debug, Clone)]
pub struct AiConfig {
    pub provider: AiProvider,
    pub endpoint: String,
    pub model: String,
    pub api_key: String,
    pub confirm_edits: bool,
    pub use_hermes_mcp: bool,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            provider: AiProvider::Hermes,
            endpoint: AiProvider::Hermes.default_endpoint().to_string(),
            model: AiProvider::Hermes.default_model().to_string(),
            api_key: String::new(),
            confirm_edits: false,
            use_hermes_mcp: false,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn config_file_path() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return Some(PathBuf::from(xdg).join("emd").join("ai-config.json"));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config").join("emd").join("ai-config.json"))
}

impl AiConfig {
    fn from_json_value(v: &serde_json::Value) -> Self {
        let mut cfg = Self::default();
        if let Some(p_str) = v.get("provider").and_then(|x| x.as_str()) {
            cfg.provider = AiProvider::from_id(p_str);
            cfg.endpoint = cfg.provider.default_endpoint().to_string();
            cfg.model = cfg.provider.default_model().to_string();
        }
        if let Some(s) = v.get("endpoint").and_then(|x| x.as_str()) {
            cfg.endpoint = s.to_string();
        }
        if let Some(s) = v.get("model").and_then(|x| x.as_str()) {
            cfg.model = s.to_string();
        }
        if let Some(s) = v.get("api_key").and_then(|x| x.as_str()) {
            cfg.api_key = s.to_string();
        }
        if let Some(b) = v.get("confirm_edits").and_then(|x| x.as_bool()) {
            cfg.confirm_edits = b;
        }
        if let Some(b) = v.get("use_hermes_mcp").and_then(|x| x.as_bool()) {
            cfg.use_hermes_mcp = b;
        }
        cfg
    }

    fn to_json_value(&self) -> serde_json::Value {
        serde_json::json!({
            "provider": self.provider.id(),
            "endpoint": self.endpoint,
            "model": self.model,
            "api_key": self.api_key,
            "confirm_edits": self.confirm_edits,
            "use_hermes_mcp": self.use_hermes_mcp,
        })
    }

    pub fn load() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = config_file_path()
            && let Ok(raw) = std::fs::read_to_string(&p)
            && let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw)
        {
            return Self::from_json_value(&v);
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(raw) = crate::web_io::storage_get("emd:v2:ai_config")
            && let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw)
        {
            return Self::from_json_value(&v);
        }
        Self::default()
    }

    pub fn save(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = config_file_path() {
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(&self.to_json_value()) {
                let _ = std::fs::write(p, json);
            }
        }
        #[cfg(target_arch = "wasm32")]
        if let Ok(json) = serde_json::to_string(&self.to_json_value()) {
            crate::web_io::storage_set("emd:v2:ai_config", &json);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiCapabilities {
    pub edit: bool,
    pub analyzer: bool,
    pub mcp: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiToolCall {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiMsgRole {
    User,
    Assistant,
    Tool,
    Error,
}

#[derive(Debug, Clone)]
pub struct AiChatMsg {
    pub role: AiMsgRole,
    pub content: String,
    pub ui_text: String,
    pub tool_calls: Vec<AiToolCall>,
    pub tool_call_id: Option<String>,
    pub tool_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PendingEditApproval {
    pub call: AiToolCall,
    pub remaining: Vec<AiToolCall>,
    pub steps_left: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiFocusField {
    Composer,
    Endpoint,
    Model,
    ApiKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiSubPanel {
    None,
    Setup,
    Settings,
}

#[derive(Debug, Clone)]
pub struct AiChatState {
    pub open: bool,
    pub subpanel: AiSubPanel,
    pub busy: bool,
    pub config: AiConfig,
    pub messages: Vec<AiChatMsg>,
    pub draft: String,
    pub edit_buf: TextEditBuffer,
    pub focus_field: Option<AiFocusField>,
    pub pending_approval: Option<PendingEditApproval>,
    pub generation: u64,
    pub remaining_steps: usize,
    pub hardware: LocalHardwareInfo,
    pub recommended_tier: HardwareTier,
    pub selected_tier: HardwareTier,
    pub ollama_online: Option<bool>,
    pub ollama_installed: Vec<String>,
    pub local_status: Option<String>,
    pub local_pull_busy: bool,
}

impl Default for AiChatState {
    fn default() -> Self {
        let hardware = detect_local_hardware();
        let recommended_tier = classify_hardware_tier(&hardware);
        Self {
            open: false,
            subpanel: AiSubPanel::None,
            busy: false,
            config: AiConfig::load(),
            messages: Vec::new(),
            draft: String::new(),
            edit_buf: TextEditBuffer::default(),
            focus_field: None,
            pending_approval: None,
            generation: 0,
            remaining_steps: 0,
            hardware,
            recommended_tier,
            selected_tier: recommended_tier,
            ollama_online: None,
            ollama_installed: Vec::new(),
            local_status: None,
            local_pull_busy: false,
        }
    }
}

impl AiChatState {
    pub fn is_text_focused(&self) -> bool {
        self.open && self.focus_field.is_some()
    }

    pub fn focus_on(&mut self, field: AiFocusField) {
        let already = self.focus_field == Some(field);
        self.focus_field = Some(field);
        if !already {
            let txt = match field {
                AiFocusField::Composer => self.draft.clone(),
                AiFocusField::Endpoint => self.config.endpoint.clone(),
                AiFocusField::Model => self.config.model.clone(),
                AiFocusField::ApiKey => self.config.api_key.clone(),
            };
            self.edit_buf.set_text(txt);
        }
    }

    pub fn commit_edit_buf_to_field(&mut self) {
        let Some(field) = self.focus_field else {
            return;
        };
        let next = self.edit_buf.text.clone();
        match field {
            AiFocusField::Composer => self.draft = next,
            AiFocusField::Endpoint => {
                self.config.endpoint = next;
                self.config.save();
            }
            AiFocusField::Model => {
                self.config.model = next;
                self.config.save();
            }
            AiFocusField::ApiKey => {
                self.config.api_key = next;
                self.config.save();
            }
        }
    }

    pub fn handle_focused_key(
        &mut self,
        ev: &gpui_kit::KeyDownEvent,
        clipboard_read: impl FnOnce() -> Option<String>,
        clipboard_write: impl FnOnce(String),
    ) -> bool {
        let Some(field) = self.focus_field else {
            return false;
        };
        let allow_newline = field == AiFocusField::Composer;
        if self
            .edit_buf
            .handle_key_event(ev, clipboard_read, clipboard_write, allow_newline)
        {
            self.commit_edit_buf_to_field();
            true
        } else {
            false
        }
    }

    pub fn clear_chat(&mut self) {
        self.messages.clear();
        self.pending_approval = None;
        self.busy = false;
        self.generation = self.generation.wrapping_add(1);
    }
}

#[derive(Debug, Clone)]
pub enum AiDrawerAction {
    Close,
    ToggleSetup,
    ToggleSettings,
    ClearChat,
    SendOrStop,
    QuickPrompt(String),
    SelectProvider(AiProvider),
    ToggleConfirmEdits,
    ToggleUseHermesMcp,
    FocusField(AiFocusField),
    ApprovePendingEdit,
    SkipPendingEdit,
    CopySnippet(String),
    SelectHardwareTier(HardwareTier),
    RefreshLocalModels,
    SelectLocalModel(String),
    DownloadLocalModel(String),
}

pub fn is_edit_tool_name(name: &str) -> bool {
    name.starts_with("edit_")
}

pub fn build_tool_definitions(can_edit: bool, can_analyze: bool) -> Vec<serde_json::Value> {
    let mut tools = vec![
        serde_json::json!({
            "name": "get_ast",
            "description": "Return full EMD.md AST markdown of the current Event Model diagram.",
            "parameters": { "type": "object", "properties": {} }
        }),
        serde_json::json!({
            "name": "list_workflows",
            "description": "List WFL goals and slice ranges.",
            "parameters": { "type": "object", "properties": {} }
        }),
        serde_json::json!({
            "name": "list_slices",
            "description": "List slices with type (COM/RMO/NAV/ERR) and workflow number.",
            "parameters": { "type": "object", "properties": {} }
        }),
        serde_json::json!({
            "name": "list_cards",
            "description": "List SCR, PRO, COM, RMO, EVT, and ERR cards with optional filters.",
            "parameters": {
                "type": "object",
                "properties": {
                    "kind": { "type": "string" },
                    "slc": { "type": "number" },
                    "title": { "type": "string" }
                }
            }
        }),
        serde_json::json!({
            "name": "list_joins",
            "description": "List directional data-flow join pairs with card titles and slices.",
            "parameters": { "type": "object", "properties": {} }
        }),
        serde_json::json!({
            "name": "get_property_flow",
            "description": "Return the property value travel graph (same-name and MAP paths).",
            "parameters": {
                "type": "object",
                "properties": {
                    "prop": { "type": "string" },
                    "cardId": { "type": "string" }
                }
            }
        }),
    ];

    if can_analyze {
        tools.push(serde_json::json!({
            "name": "analyze_board",
            "description": "Run Information Correctness analysis to detect unsourced values or invalid joins ('No source for this data in the EMD').",
            "parameters": { "type": "object", "properties": {} }
        }));
    }

    if can_edit {
        tools.extend([
            serde_json::json!({
                "name": "edit_set_board_title",
                "description": "Rename the diagram title.",
                "parameters": {
                    "type": "object",
                    "properties": { "title": { "type": "string" } },
                    "required": ["title"]
                }
            }),
            serde_json::json!({
                "name": "edit_add_workflow",
                "description": "Append a new workflow (WFL) to the board.",
                "parameters": {
                    "type": "object",
                    "properties": { "goal": { "type": "string" } },
                    "required": ["goal"]
                }
            }),
            serde_json::json!({
                "name": "edit_rename_workflow",
                "description": "Rename an existing workflow goal by 0-based wflIndex.",
                "parameters": {
                    "type": "object",
                    "properties": { "wflIndex": { "type": "number" }, "goal": { "type": "string" } },
                    "required": ["wflIndex", "goal"]
                }
            }),
            serde_json::json!({
                "name": "edit_add_user",
                "description": "Add a UBA user/actor swim lane.",
                "parameters": {
                    "type": "object",
                    "properties": { "name": { "type": "string" } },
                    "required": ["name"]
                }
            }),
            serde_json::json!({
                "name": "edit_add_service",
                "description": "Add an LBA service swim lane.",
                "parameters": {
                    "type": "object",
                    "properties": { "name": { "type": "string" } },
                    "required": ["name"]
                }
            }),
            serde_json::json!({
                "name": "edit_add_slice",
                "description": "Insert a slice (com, rmo, nav, err, or 2-slice pro gear unit).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "at": { "type": "number" },
                        "wflIndex": { "type": "number" },
                        "type": { "type": "string" }
                    }
                }
            }),
            serde_json::json!({
                "name": "edit_remove_slice",
                "description": "Remove a slice by 1-based slc index.",
                "parameters": {
                    "type": "object",
                    "properties": { "slc": { "type": "number" } },
                    "required": ["slc"]
                }
            }),
            serde_json::json!({
                "name": "edit_add_card",
                "description": "Add a SCR, PRO, COM, RMO, EVT, or ERR card into a slice.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "slc": { "type": "number" },
                        "band": { "type": "string", "enum": ["uba", "mba", "lba"] },
                        "lane": { "type": "string" },
                        "kind": { "type": "string", "enum": ["scr", "pro", "com", "rmo", "evt", "err"] },
                        "title": { "type": "string" }
                    },
                    "required": ["slc", "kind", "title"]
                }
            }),
            serde_json::json!({
                "name": "edit_update_card",
                "description": "Update an existing card's title, lane, props, or collections.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "cardId": { "type": "string" },
                        "title": { "type": "string" },
                        "lane": { "type": "string" },
                        "props": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": { "name": { "type": "string" }, "value": { "type": "string" } },
                                "required": ["name"]
                            }
                        }
                    },
                    "required": ["cardId"]
                }
            }),
            serde_json::json!({
                "name": "edit_remove_card",
                "description": "Remove a card by cardId.",
                "parameters": {
                    "type": "object",
                    "properties": { "cardId": { "type": "string" } },
                    "required": ["cardId"]
                }
            }),
            serde_json::json!({
                "name": "edit_add_join",
                "description": "Connect a card to a later card with a directional data join.",
                "parameters": {
                    "type": "object",
                    "properties": { "fromId": { "type": "string" }, "toId": { "type": "string" } },
                    "required": ["fromId", "toId"]
                }
            }),
            serde_json::json!({
                "name": "edit_set_joins",
                "description": "Replace incoming joins onto targetId (enforces single-SVC EVTs per RMO).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "targetId": { "type": "string" },
                        "sourceIds": { "type": "array", "items": { "type": "string" } }
                    },
                    "required": ["targetId", "sourceIds"]
                }
            }),
            serde_json::json!({
                "name": "edit_add_map",
                "description": "Add a MAP property-translation note to a slice (e.g. 'Item: a -> b').",
                "parameters": {
                    "type": "object",
                    "properties": { "slc": { "type": "number" }, "text": { "type": "string" } },
                    "required": ["slc", "text"]
                }
            }),
            serde_json::json!({
                "name": "edit_rename_event",
                "description": "Rename an EVT card (and propagate across matching EVT instances & GWTs by default).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "cardId": { "type": "string" },
                        "oldTitle": { "type": "string" },
                        "newTitle": { "type": "string" },
                        "propagate": { "type": "boolean" }
                    },
                    "required": ["newTitle"]
                }
            }),
            serde_json::json!({
                "name": "edit_rename_property",
                "description": "Rename a property on a card/event. Automatically propagates across all SCR wireframes, COMs, EVTs, RMOs, collections, MAPs, and GWTs if both oldName and newName are unique in the Event Model.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "cardId": { "type": "string" },
                        "eventTitle": { "type": "string" },
                        "oldName": { "type": "string" },
                        "newName": { "type": "string" }
                    },
                    "required": ["oldName", "newName"]
                }
            }),
        ]);
    }

    tools.push(serde_json::json!({
        "name": "search_board",
        "description": "Search card titles, properties, wireframes, workflows, lanes, MAP notes, and GWTs across the Event Model.",
        "parameters": {
            "type": "object",
            "properties": {
                "query": { "type": "string" },
                "lockFirst": { "type": "boolean" }
            },
            "required": ["query"]
        }
    }));

    tools
}

pub fn build_system_prompt(
    title: &str,
    ast: &str,
    caps: AiCapabilities,
    analysis: Option<&AnalysisReport>,
) -> String {
    let mut lines = vec![
        "You are the Event Modeling Assistant embedded inside Event Model Diagram Maker.".to_string(),
        "Follow strict Event Modeling rules:".to_string(),
        "- Timeline runs left-to-right in slices (SLC). Workflows (WFL) group contiguous slices.".to_string(),
        "- Rows top-to-bottom: USRs (SCR / split-gear PRO) -> MBA (COM commands / RMO read models + MAP notes) -> SVCs (EVT events / ERR failures).".to_string(),
        "- Adding a COM always produces an EVT in an SVC lane (COM -> EVT).".to_string(),
        "- A PRO is a locked 2-slice unit (RMO TODO: <Name> -> PRO -> COM -> EVT) and is the ONLY way data crosses between two different SVC lanes. RMOs used by PROs MUST be named \"TODO: <Name>\" (e.g. \"TODO: Payments\"), never \"Pending ...\", since pending is implied by what PROs do.".to_string(),
        "- Information Correctness: every property value in a later card must have an upstream source (same name or MAP note) or a user input on that slice's SCR.".to_string(),
        String::new(),
        format!("Active Board: {title}"),
        format!(
            "Enabled Capabilities: Edit={}, Analyzer={}, MCP={}.",
            if caps.edit { "ON" } else { "OFF" },
            if caps.analyzer { "ON" } else { "OFF" },
            if caps.mcp { "ON" } else { "OFF" }
        ),
    ];

    if !caps.edit {
        lines.push("Edit module is OFF: answer questions or suggest edits; do NOT claim to have modified the board.".to_string());
    } else {
        lines.push("Edit module is ON: inspect card IDs first and call edit_* tools to update the live Event Model.".to_string());
    }
    if !caps.analyzer {
        lines.push("Analyzer module is OFF: do not call analyze_board.".to_string());
    } else if let Some(rep) = analysis {
        lines.push(format!(
            "Current Analyzer Summary: {} Information Correctness issue(s).",
            rep.issues.len()
        ));
    }
    if !ast.is_empty() {
        let clipped = if ast.len() > 14000 {
            format!("{}...\n[truncated; call get_ast or list_cards]", &ast[..14000])
        } else {
            ast.to_string()
        };
        lines.push(String::new());
        lines.push("Current Board AST (EMD.md):".to_string());
        lines.push("```emd".to_string());
        lines.push(clipped);
        lines.push("```".to_string());
    }

    lines.join("\n")
}

pub fn integration_snippets() -> Vec<(String, String)> {
    #[cfg(not(target_arch = "wasm32"))]
    let mcp_str = std::env::current_dir()
        .ok()
        .map(|cwd| {
            let direct = cwd.join("modules").join("mcp").join("server.mjs");
            if direct.exists() {
                return direct;
            }
            let up = cwd.join("..").join("modules").join("mcp").join("server.mjs");
            if up.exists() {
                return up;
            }
            direct
        })
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "/abs/path/to/modules/mcp/server.mjs".to_string());
    #[cfg(target_arch = "wasm32")]
    let mcp_str = "/abs/path/to/modules/mcp/server.mjs".to_string();

    vec![
        (
            "1. Hermes API (~/.hermes/.env)".to_string(),
            "API_SERVER_ENABLED=true\nAPI_SERVER_KEY=change-me-local-dev\nAPI_SERVER_CORS_ORIGINS=http://127.0.0.1:8123,http://localhost:8123".to_string(),
        ),
        (
            "2. Hermes MCP (~/.hermes/config.yaml)".to_string(),
            format!("mcp_servers:\n  emd:\n    command: \"node\"\n    args:\n      - \"{mcp_str}\""),
        ),
        ("3. Start Hermes Gateway".to_string(), "hermes gateway".to_string()),
        (
            "4. Antigravity (mcp_config.json)".to_string(),
            serde_json::json!({
                "mcpServers": {
                    "emd": {
                        "command": "node",
                        "args": [mcp_str]
                    }
                }
            })
            .to_string(),
        ),
    ]
}

#[derive(Debug, Clone)]
pub struct PreparedProviderRequest {
    pub format: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: serde_json::Value,
}

pub fn build_provider_request(
    cfg: &AiConfig,
    system_prompt: &str,
    history: &[AiChatMsg],
    tools: &[serde_json::Value],
) -> PreparedProviderRequest {
    let model = if cfg.model.trim().is_empty() {
        cfg.provider.default_model().to_string()
    } else {
        cfg.model.trim().to_string()
    };
    let endpoint = if cfg.endpoint.trim().is_empty() {
        cfg.provider.default_endpoint().to_string()
    } else {
        cfg.endpoint.trim().to_string()
    };

    match cfg.provider.format() {
        "anthropic" => {
            let mut body_msgs = Vec::new();
            for m in history {
                match m.role {
                    AiMsgRole::Assistant if !m.tool_calls.is_empty() => {
                        let mut blocks = Vec::new();
                        if !m.content.is_empty() {
                            blocks.push(serde_json::json!({ "type": "text", "text": m.content }));
                        }
                        for tc in &m.tool_calls {
                            blocks.push(serde_json::json!({
                                "type": "tool_use",
                                "id": tc.id,
                                "name": tc.name,
                                "input": tc.arguments,
                            }));
                        }
                        body_msgs.push(serde_json::json!({ "role": "assistant", "content": blocks }));
                    }
                    AiMsgRole::Tool => {
                        body_msgs.push(serde_json::json!({
                            "role": "user",
                            "content": [{
                                "type": "tool_result",
                                "tool_use_id": m.tool_call_id.clone().unwrap_or_default(),
                                "content": m.content,
                            }]
                        }));
                    }
                    AiMsgRole::Error => {}
                    AiMsgRole::Assistant => {
                        body_msgs.push(serde_json::json!({ "role": "assistant", "content": m.content }));
                    }
                    AiMsgRole::User => {
                        body_msgs.push(serde_json::json!({ "role": "user", "content": m.content }));
                    }
                }
            }
            let mut headers = vec![
                ("Content-Type".to_string(), "application/json".to_string()),
                ("anthropic-version".to_string(), "2023-06-01".to_string()),
                (
                    "anthropic-dangerous-direct-browser-access".to_string(),
                    "true".to_string(),
                ),
            ];
            if !cfg.api_key.trim().is_empty() {
                headers.push(("x-api-key".to_string(), cfg.api_key.trim().to_string()));
            }
            let mut body = serde_json::json!({
                "model": model,
                "max_tokens": 2048,
                "system": system_prompt,
                "messages": body_msgs,
            });
            if !tools.is_empty() {
                let mapped: Vec<_> = tools
                    .iter()
                    .map(|t| {
                        serde_json::json!({
                            "name": t["name"],
                            "description": t["description"],
                            "input_schema": t["parameters"],
                        })
                    })
                    .collect();
                body["tools"] = serde_json::Value::Array(mapped);
            }
            PreparedProviderRequest {
                format: "anthropic",
                url: endpoint,
                headers,
                body,
            }
        }
        "gemini" => {
            let mut contents = Vec::new();
            for m in history {
                match m.role {
                    AiMsgRole::Error => {}
                    AiMsgRole::Tool => {
                        let res_val = serde_json::from_str::<serde_json::Value>(&m.content)
                            .unwrap_or_else(|_| serde_json::json!({ "text": m.content }));
                        contents.push(serde_json::json!({
                            "role": "user",
                            "parts": [{
                                "functionResponse": {
                                    "name": m.tool_name.clone().unwrap_or_else(|| "tool".to_string()),
                                    "response": { "result": res_val }
                                }
                            }]
                        }));
                    }
                    AiMsgRole::Assistant if !m.tool_calls.is_empty() => {
                        let mut parts = Vec::new();
                        if !m.content.is_empty() {
                            parts.push(serde_json::json!({ "text": m.content }));
                        }
                        for tc in &m.tool_calls {
                            parts.push(serde_json::json!({
                                "functionCall": { "name": tc.name, "args": tc.arguments }
                            }));
                        }
                        contents.push(serde_json::json!({ "role": "model", "parts": parts }));
                    }
                    AiMsgRole::Assistant => {
                        contents.push(serde_json::json!({
                            "role": "model",
                            "parts": [{ "text": m.content }]
                        }));
                    }
                    AiMsgRole::User => {
                        contents.push(serde_json::json!({
                            "role": "user",
                            "parts": [{ "text": m.content }]
                        }));
                    }
                }
            }
            let base = endpoint.replace("{model}", &model);
            let url = if cfg.api_key.trim().is_empty() {
                base
            } else {
                let sep = if base.contains('?') { '&' } else { '?' };
                format!("{base}{sep}key={}", cfg.api_key.trim())
            };
            let mut body = serde_json::json!({
                "systemInstruction": { "parts": [{ "text": system_prompt }] },
                "contents": contents,
            });
            if !tools.is_empty() {
                body["tools"] = serde_json::json!([{ "functionDeclarations": tools }]);
            }
            PreparedProviderRequest {
                format: "gemini",
                url,
                headers: vec![("Content-Type".to_string(), "application/json".to_string())],
                body,
            }
        }
        _ => {
            let mut oa_msgs = vec![serde_json::json!({ "role": "system", "content": system_prompt })];
            for m in history {
                match m.role {
                    AiMsgRole::Error => {}
                    AiMsgRole::Tool => {
                        oa_msgs.push(serde_json::json!({
                            "role": "tool",
                            "tool_call_id": m.tool_call_id.clone().unwrap_or_default(),
                            "content": m.content,
                        }));
                    }
                    AiMsgRole::Assistant if !m.tool_calls.is_empty() => {
                        let tcs: Vec<_> = m
                            .tool_calls
                            .iter()
                            .map(|tc| {
                                serde_json::json!({
                                    "id": tc.id,
                                    "type": "function",
                                    "function": {
                                        "name": tc.name,
                                        "arguments": tc.arguments.to_string(),
                                    }
                                })
                            })
                            .collect();
                        oa_msgs.push(serde_json::json!({
                            "role": "assistant",
                            "content": if m.content.is_empty() { serde_json::Value::Null } else { serde_json::json!(m.content) },
                            "tool_calls": tcs,
                        }));
                    }
                    AiMsgRole::Assistant => {
                        oa_msgs.push(serde_json::json!({ "role": "assistant", "content": m.content }));
                    }
                    AiMsgRole::User => {
                        oa_msgs.push(serde_json::json!({ "role": "user", "content": m.content }));
                    }
                }
            }
            let mut headers = vec![("Content-Type".to_string(), "application/json".to_string())];
            if !cfg.api_key.trim().is_empty() {
                headers.push(("Authorization".to_string(), format!("Bearer {}", cfg.api_key.trim())));
            }
            let mut body = serde_json::json!({
                "model": model,
                "messages": oa_msgs,
            });
            if !tools.is_empty() && !(cfg.provider == AiProvider::Hermes && cfg.use_hermes_mcp) {
                let mapped: Vec<_> = tools
                    .iter()
                    .map(|t| {
                        serde_json::json!({
                            "type": "function",
                            "function": {
                                "name": t["name"],
                                "description": t["description"],
                                "parameters": t["parameters"],
                            }
                        })
                    })
                    .collect();
                body["tools"] = serde_json::Value::Array(mapped);
            }
            PreparedProviderRequest {
                format: "openai",
                url: endpoint,
                headers,
                body,
            }
        }
    }
}

pub fn parse_provider_response(
    format: &str,
    data: &serde_json::Value,
) -> (String, Vec<AiToolCall>) {
    match format {
        "anthropic" => {
            let mut text_parts = Vec::new();
            let mut calls = Vec::new();
            if let Some(arr) = data.get("content").and_then(|v| v.as_array()) {
                for b in arr {
                    match b.get("type").and_then(|v| v.as_str()) {
                        Some("text") => {
                            if let Some(t) = b.get("text").and_then(|v| v.as_str()) {
                                text_parts.push(t.to_string());
                            }
                        }
                        Some("tool_use") => {
                            let id = b
                                .get("id")
                                .and_then(|v| v.as_str())
                                .unwrap_or("tu-1")
                                .to_string();
                            let name = b
                                .get("name")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string();
                            let arguments = b
                                .get("input")
                                .cloned()
                                .unwrap_or_else(|| serde_json::json!({}));
                            calls.push(AiToolCall { id, name, arguments });
                        }
                        _ => {}
                    }
                }
            }
            (text_parts.join("\n"), calls)
        }
        "gemini" => {
            let mut text_parts = Vec::new();
            let mut calls = Vec::new();
            if let Some(parts) = data
                .get("candidates")
                .and_then(|c| c.get(0))
                .and_then(|c| c.get("content"))
                .and_then(|c| c.get("parts"))
                .and_then(|p| p.as_array())
            {
                for p in parts {
                    if let Some(t) = p.get("text").and_then(|v| v.as_str()) {
                        text_parts.push(t.to_string());
                    }
                    if let Some(fc) = p.get("functionCall") {
                        let name = fc
                            .get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let arguments = fc
                            .get("args")
                            .cloned()
                            .unwrap_or_else(|| serde_json::json!({}));
                        calls.push(AiToolCall {
                            id: format!("gem-{}", calls.len() + 1),
                            name,
                            arguments,
                        });
                    }
                }
            }
            (text_parts.join("\n"), calls)
        }
        _ => {
            let msg = data
                .get("choices")
                .and_then(|c| c.get(0))
                .and_then(|c| c.get("message"))
                .unwrap_or(&serde_json::Value::Null);
            let text = msg
                .get("content")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let mut calls = Vec::new();
            if let Some(arr) = msg.get("tool_calls").and_then(|v| v.as_array()) {
                for tc in arr {
                    let Some(f) = tc.get("function") else {
                        continue;
                    };
                    let id = tc
                        .get("id")
                        .and_then(|v| v.as_str())
                        .map(String::from)
                        .unwrap_or_else(|| format!("tc-{}", calls.len() + 1));
                    let name = f
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let raw_args = f.get("arguments").unwrap_or(&serde_json::Value::Null);
                    let arguments = if let Some(s) = raw_args.as_str() {
                        serde_json::from_str::<serde_json::Value>(s)
                            .unwrap_or_else(|_| serde_json::json!({}))
                    } else if raw_args.is_object() {
                        raw_args.clone()
                    } else {
                        serde_json::json!({})
                    };
                    calls.push(AiToolCall { id, name, arguments });
                }
            }
            (text, calls)
        }
    }
}

pub struct AiWorkerResult {
    pub generation: u64,
    pub format: &'static str,
    pub outcome: Result<(String, Vec<AiToolCall>), String>,
}

#[cfg(target_arch = "wasm32")]
pub fn spawn_ai_request(
    generation: u64,
    req: PreparedProviderRequest,
) -> Receiver<AiWorkerResult> {
    let (tx, rx) = mpsc::channel();
    wasm_bindgen_futures::spawn_local(async move {
        let format = req.format;
        let outcome = match serde_json::to_string(&req.body) {
            Ok(body_str) => crate::web_io::fetch_json("POST", &req.url, &req.headers, Some(&body_str))
                .await
                .map(|val| parse_provider_response(format, &val)),
            Err(e) => Err(format!("JSON encode error: {e}")),
        };
        let _ = tx.send(AiWorkerResult {
            generation,
            format,
            outcome,
        });
    });
    rx
}

#[cfg(not(target_arch = "wasm32"))]
pub fn spawn_ai_request(
    generation: u64,
    req: PreparedProviderRequest,
) -> Receiver<AiWorkerResult> {
    let (tx, rx) = mpsc::channel();
    thread::Builder::new()
        .name("emd-ai-http".to_string())
        .spawn(move || {
            let format = req.format;
            let outcome = execute_provider_http(&req)
                .map(|val| parse_provider_response(format, &val));
            let _ = tx.send(AiWorkerResult {
                generation,
                format,
                outcome,
            });
        })
        .ok();
    rx
}

#[cfg(not(target_arch = "wasm32"))]
fn execute_provider_http(req: &PreparedProviderRequest) -> Result<serde_json::Value, String> {
    let body_bytes = serde_json::to_vec(&req.body).map_err(|e| format!("JSON encode error: {e}"))?;
    if req.url.starts_with("http://") {
        http_post_plain(&req.url, &req.headers, &body_bytes)
    } else if req.url.starts_with("https://") {
        http_post_curl(&req.url, &req.headers, &body_bytes)
    } else {
        Err(format!("Unsupported URL scheme: {}", req.url))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn decode_chunked_body(raw: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < raw.len() {
        let Some(rel_end) = raw[pos..].windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let size_str = String::from_utf8_lossy(&raw[pos..pos + rel_end]);
        let hex_only = size_str.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(hex_only, 16)
            .map_err(|_| format!("Invalid HTTP chunk size: {hex_only}"))?;
        pos += rel_end + 2;
        if size == 0 {
            break;
        }
        if pos + size > raw.len() {
            out.extend_from_slice(&raw[pos..]);
            break;
        }
        out.extend_from_slice(&raw[pos..pos + size]);
        pos += size;
        if raw.get(pos..pos + 2) == Some(b"\r\n") {
            pos += 2;
        }
    }
    Ok(out)
}

#[cfg(not(target_arch = "wasm32"))]
fn http_post_plain(
    url: &str,
    headers: &[(String, String)],
    body: &[u8],
) -> Result<serde_json::Value, String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| "Expected http:// URL".to_string())?;
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().map_err(|_| "Invalid port".to_string())?),
        None => (host_port, 80),
    };
    let addr = format!("{host}:{port}");
    let mut stream = TcpStream::connect(&addr).map_err(|e| {
        format!("Could not connect to {addr} ({e}). Is `hermes gateway` running with API_SERVER_ENABLED=true?")
    })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));

    let mut head = format!(
        "POST {path} HTTP/1.1\r\nHost: {host_port}\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");

    stream
        .write_all(head.as_bytes())
        .and_then(|_| stream.write_all(body))
        .map_err(|e| format!("Write failed to {addr}: {e}"))?;

    let mut raw = Vec::new();
    let mut tmp = [0u8; 4096];
    let mut expected_total: Option<usize> = None;
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                raw.extend_from_slice(&tmp[..n]);
                if expected_total.is_none()
                    && let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n")
                {
                    let hdr = String::from_utf8_lossy(&raw[..pos]);
                    for line in hdr.lines() {
                        if let Some((k, v)) = line.split_once(':')
                            && k.trim().eq_ignore_ascii_case("content-length")
                            && let Ok(cl) = v.trim().parse::<usize>()
                        {
                            expected_total = Some(pos + 4 + cl);
                        }
                    }
                }
                if let Some(tot) = expected_total
                    && raw.len() >= tot
                {
                    break;
                }
            }
            Err(e) if !raw.is_empty() && e.kind() == std::io::ErrorKind::ConnectionReset => break,
            Err(e) => return Err(format!("Read failed from {addr}: {e}")),
        }
    }

    let hdr_end = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "Malformed HTTP response (no header terminator)".to_string())?;
    let hdr_text = String::from_utf8_lossy(&raw[..hdr_end]);
    let status_line = hdr_text.lines().next().unwrap_or("");
    let status_code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let is_chunked = hdr_text
        .lines()
        .any(|l| l.to_ascii_lowercase().contains("transfer-encoding") && l.to_ascii_lowercase().contains("chunked"));
    let body_slice = &raw[hdr_end + 4..];
    let decoded = if is_chunked {
        decode_chunked_body(body_slice)?
    } else {
        body_slice.to_vec()
    };
    let body_str = String::from_utf8_lossy(&decoded);
    if !(200..300).contains(&status_code) {
        return Err(format!("HTTP {status_code}: {body_str}"));
    }
    serde_json::from_str::<serde_json::Value>(&body_str)
        .map_err(|e| format!("Invalid JSON response: {e}"))
}

#[cfg(not(target_arch = "wasm32"))]
fn http_post_curl(
    url: &str,
    headers: &[(String, String)],
    body: &[u8],
) -> Result<serde_json::Value, String> {
    let mut cmd = std::process::Command::new("curl");
    cmd.arg("-sS")
        .arg("--max-time")
        .arg("60")
        .arg("-X")
        .arg("POST")
        .arg("-w")
        .arg("\n%{http_code}");
    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{k}: {v}"));
    }
    cmd.arg("--data-binary").arg("@-").arg(url);
    cmd.stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to spawn curl for HTTPS request: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(body)
            .map_err(|e| format!("Failed writing request body to curl: {e}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("curl wait error: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("HTTPS request failed: {}", stderr.trim()));
    }
    let out_str = String::from_utf8_lossy(&output.stdout);
    let (json_part, code_part) = out_str
        .rsplit_once('\n')
        .unwrap_or((out_str.as_ref(), "200"));
    let code: u16 = code_part.trim().parse().unwrap_or(0);
    if !(200..300).contains(&code) {
        return Err(format!("HTTP {code}: {json_part}"));
    }
    serde_json::from_str::<serde_json::Value>(json_part)
        .map_err(|e| format!("Invalid JSON response: {e}"))
}

#[derive(Debug, Clone)]
pub enum AiLocalWorkerMsg {
    Tags(Result<Vec<String>, String>),
    PullProgress { tag: String, status: String },
    PullDone { tag: String, result: Result<(), String> },
}

pub fn ollama_base_host_port(endpoint: &str) -> (String, u16, String) {
    let trimmed = endpoint.trim();
    if let Some(rest) = trimmed.strip_prefix("http://") {
        let host_port = rest.split('/').next().unwrap_or("127.0.0.1:11434");
        let (host, port) = match host_port.rsplit_once(':') {
            Some((h, p)) => (
                h.to_string(),
                p.parse::<u16>().unwrap_or(11434),
            ),
            None => (host_port.to_string(), 80),
        };
        return (host, port, host_port.to_string());
    }
    (
        "127.0.0.1".to_string(),
        11434,
        "127.0.0.1:11434".to_string(),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn http_get_plain_json(endpoint: &str, path: &str) -> Result<serde_json::Value, String> {
    let (host, port, host_port) = ollama_base_host_port(endpoint);
    let addr = format!("{host}:{port}");
    let sock_addrs: Vec<_> = std::net::ToSocketAddrs::to_socket_addrs(&addr.as_str())
        .map_err(|e| format!("Address {addr}: {e}"))?
        .collect();
    let first = *sock_addrs
        .first()
        .ok_or_else(|| format!("No address for {addr}"))?;
    let mut stream = TcpStream::connect_timeout(&first, Duration::from_secs(2))
        .map_err(|e| format!("Ollama unreachable at {addr}: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host_port}\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("Write failed to {addr}: {e}"))?;

    let mut raw = Vec::new();
    let mut tmp = [0u8; 4096];
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&tmp[..n]),
            Err(e) if !raw.is_empty() && e.kind() == std::io::ErrorKind::ConnectionReset => break,
            Err(e) => return Err(format!("Read failed from {addr}: {e}")),
        }
    }
    let hdr_end = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "Malformed HTTP response".to_string())?;
    let hdr_text = String::from_utf8_lossy(&raw[..hdr_end]);
    let status_code: u16 = hdr_text
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let is_chunked = hdr_text
        .lines()
        .any(|l| l.to_ascii_lowercase().contains("transfer-encoding") && l.to_ascii_lowercase().contains("chunked"));
    let body_slice = &raw[hdr_end + 4..];
    let decoded = if is_chunked {
        decode_chunked_body(body_slice)?
    } else {
        body_slice.to_vec()
    };
    let body_str = String::from_utf8_lossy(&decoded);
    if !(200..300).contains(&status_code) {
        return Err(format!("HTTP {status_code}: {body_str}"));
    }
    serde_json::from_str::<serde_json::Value>(&body_str)
        .map_err(|e| format!("Invalid JSON response: {e}"))
}

#[cfg(target_arch = "wasm32")]
pub fn spawn_ollama_tags(endpoint: String) -> std::sync::mpsc::Receiver<AiLocalWorkerMsg> {
    let (tx, rx) = std::sync::mpsc::channel();
    wasm_bindgen_futures::spawn_local(async move {
        let (_, _, host_port) = ollama_base_host_port(&endpoint);
        let url = format!("http://{host_port}/api/tags");
        let out = crate::web_io::fetch_json("GET", &url, &[], None).await.map(|val| {
            val.get("models")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| m.get("name").and_then(|s| s.as_str()).map(String::from))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        });
        let _ = tx.send(AiLocalWorkerMsg::Tags(out));
    });
    rx
}

#[cfg(target_arch = "wasm32")]
pub fn spawn_ollama_pull(endpoint: String, tag: String) -> std::sync::mpsc::Receiver<AiLocalWorkerMsg> {
    let (tx, rx) = std::sync::mpsc::channel();
    wasm_bindgen_futures::spawn_local(async move {
        let (_, _, host_port) = ollama_base_host_port(&endpoint);
        let url = format!("http://{host_port}/api/pull");
        let _ = tx.send(AiLocalWorkerMsg::PullProgress {
            tag: tag.clone(),
            status: format!("Pulling {tag} via Ollama API…"),
        });
        let body = serde_json::json!({ "name": tag, "stream": false }).to_string();
        let headers = vec![("Content-Type".to_string(), "application/json".to_string())];
        let result = crate::web_io::fetch_json("POST", &url, &headers, Some(&body))
            .await
            .and_then(|val| {
                if let Some(err) = val.get("error").and_then(|s| s.as_str()) {
                    Err(err.to_string())
                } else {
                    Ok(())
                }
            });
        let _ = tx.send(AiLocalWorkerMsg::PullDone { tag, result });
    });
    rx
}

#[cfg(not(target_arch = "wasm32"))]
pub fn spawn_ollama_tags(endpoint: String) -> std::sync::mpsc::Receiver<AiLocalWorkerMsg> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let out = http_get_plain_json(&endpoint, "/api/tags").map(|val| {
            val.get("models")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| m.get("name").and_then(|s| s.as_str()).map(String::from))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        });
        let _ = tx.send(AiLocalWorkerMsg::Tags(out));
    });
    rx
}

#[cfg(not(target_arch = "wasm32"))]
pub fn spawn_ollama_pull(endpoint: String, tag: String) -> std::sync::mpsc::Receiver<AiLocalWorkerMsg> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (host, port, host_port) = ollama_base_host_port(&endpoint);
        let addr = format!("{host}:{port}");
        let mut stream = match TcpStream::connect(&addr) {
            Ok(s) => s,
            Err(e) => {
                let _ = tx.send(AiLocalWorkerMsg::PullDone {
                    tag,
                    result: Err(format!("Could not connect to {addr}: {e}")),
                });
                return;
            }
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(600)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
        let body = serde_json::json!({ "name": tag, "stream": true }).to_string();
        let req = format!(
            "POST /api/pull HTTP/1.1\r\nHost: {host_port}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        if let Err(e) = stream.write_all(req.as_bytes()) {
            let _ = tx.send(AiLocalWorkerMsg::PullDone {
                tag,
                result: Err(format!("Write failed: {e}")),
            });
            return;
        }
        let mut raw = Vec::new();
        let mut tmp = [0u8; 4096];
        let mut hdr_skipped = false;
        let mut line_buf = String::new();
        loop {
            match stream.read(&mut tmp) {
                Ok(0) => break,
                Ok(n) => {
                    raw.extend_from_slice(&tmp[..n]);
                    if !hdr_skipped {
                        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                            let hdr = String::from_utf8_lossy(&raw[..pos]);
                            let code: u16 = hdr
                                .lines()
                                .next()
                                .and_then(|l| l.split_whitespace().nth(1))
                                .and_then(|s| s.parse().ok())
                                .unwrap_or(0);
                            if !(200..300).contains(&code) {
                                let _ = tx.send(AiLocalWorkerMsg::PullDone {
                                    tag,
                                    result: Err(format!("Ollama returned HTTP {code}")),
                                });
                                return;
                            }
                            let rest = String::from_utf8_lossy(&raw[pos + 4..]).to_string();
                            raw.clear();
                            hdr_skipped = true;
                            line_buf.push_str(&rest);
                        }
                    } else {
                        line_buf.push_str(&String::from_utf8_lossy(&raw));
                        raw.clear();
                    }
                    while let Some(nl) = line_buf.find('\n') {
                        let line = line_buf[..nl].trim().to_string();
                        line_buf.drain(..=nl);
                        if !line.starts_with('{') {
                            continue;
                        }
                        if let Ok(pkt) = serde_json::from_str::<serde_json::Value>(&line) {
                            if let Some(err) = pkt.get("error").and_then(|v| v.as_str()) {
                                let _ = tx.send(AiLocalWorkerMsg::PullDone {
                                    tag,
                                    result: Err(err.to_string()),
                                });
                                return;
                            }
                            let st = pkt.get("status").and_then(|v| v.as_str()).unwrap_or("pulling");
                            let msg = if let (Some(comp), Some(tot)) = (
                                pkt.get("completed").and_then(|v| v.as_u64()),
                                pkt.get("total").and_then(|v| v.as_u64()),
                            ) && tot > 0
                            {
                                let pct = ((comp * 100) / tot).min(100);
                                format!("{st} {tag}: {pct}%")
                            } else {
                                format!("{st} ({tag})")
                            };
                            let _ = tx.send(AiLocalWorkerMsg::PullProgress {
                                tag: tag.clone(),
                                status: msg,
                            });
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(AiLocalWorkerMsg::PullDone {
                        tag,
                        result: Err(format!("Read error: {e}")),
                    });
                    return;
                }
            }
        }
        let _ = tx.send(AiLocalWorkerMsg::PullDone {
            tag,
            result: Ok(()),
        });
    });
    rx
}

pub fn paint_chat_icon(color: Hsla) -> AnyElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let x0 = f32::from(bounds.origin.x);
            let y0 = f32::from(bounds.origin.y);
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let cx = x0 + w * 0.5;
            let cy = y0 + h * 0.5;

            let mut bubble = PathBuilder::stroke(px(1.5));
            bubble.move_to(Point::new(px(cx - 5.5), px(cy - 4.5)));
            bubble.line_to(Point::new(px(cx + 5.5), px(cy - 4.5)));
            bubble.line_to(Point::new(px(cx + 5.5), px(cy + 2.5)));
            bubble.line_to(Point::new(px(cx - 0.5), px(cy + 2.5)));
            bubble.line_to(Point::new(px(cx - 4.0), px(cy + 5.5)));
            bubble.line_to(Point::new(px(cx - 3.5), px(cy + 2.5)));
            bubble.line_to(Point::new(px(cx - 5.5), px(cy + 2.5)));
            bubble.close();
            if let Ok(path) = bubble.build() {
                window.paint_path(path, color);
            }

            let mut lines = PathBuilder::stroke(px(1.3));
            lines.move_to(Point::new(px(cx - 3.0), px(cy - 1.8)));
            lines.line_to(Point::new(px(cx + 3.0), px(cy - 1.8)));
            lines.move_to(Point::new(px(cx - 3.0), px(cy + 0.5)));
            lines.line_to(Point::new(px(cx + 1.2), px(cy + 0.5)));
            if let Ok(path) = lines.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w(px(16.0))
    .h(px(16.0))
    .into_any_element()
}

fn render_local_models_section<V: Render + 'static>(
    state: &AiChatState,
    on_action: impl Fn(&mut V, AiDrawerAction, &mut Window, &mut Context<V>) + Copy + 'static,
    cx: &mut Context<V>,
) -> AnyElement {
    let rec_model = recommended_model_for_tier(state.selected_tier);
    let rec_for_hw = recommended_model_for_tier(state.recommended_tier);
    let status_lbl = match state.ollama_online {
        Some(true) => "Ollama Ready",
        Some(false) => "Ollama Offline",
        None => "Checking...",
    };
    let ram_desc = state
        .hardware
        .ram_gb
        .map(|g| format!("{g} GB RAM"))
        .unwrap_or_else(|| "Browser RAM".to_string());
    let core_desc = state
        .hardware
        .cores
        .map(|c| format!("{c} threads"))
        .unwrap_or_else(|| "CPU unknown".to_string());
    let gpu_desc = if state.hardware.gpu_name.is_empty() {
        String::new()
    } else {
        format!(" · {}", state.hardware.gpu_name)
    };
    let hw_line = format!(
        "Machine: {ram_desc}, {core_desc}{gpu_desc}. Suggested: {} ({})",
        state.recommended_tier.short_label(),
        rec_for_hw.tag
    );

    let models = models_for_tier(state.selected_tier);
    let _ = rec_model;

    div()
        .mt(px(4.0))
        .p(px(6.0))
        .rounded(px(5.0))
        .border_1()
        .border_color(border_subtle())
        .bg(surface_bg())
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .child(format!("Local Models ({status_lbl})")),
                )
                .child(
                    div()
                        .id("ai-ollama-check")
                        .px(px(6.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .border_1()
                        .border_color(border_subtle())
                        .bg(surface_elevated())
                        .text_size(px(9.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_action(this, AiDrawerAction::RefreshLocalModels, window, cx);
                            }),
                        )
                        .child("Check Ollama"),
                ),
        )
        .child(
            div()
                .text_size(px(9.5))
                .text_color(text_muted())
                .child(hw_line),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(3.0))
                .children(HardwareTier::all().iter().enumerate().map(|(idx, &tier)| {
                    let active = state.selected_tier == tier;
                    let is_rec = state.recommended_tier == tier;
                    let lbl = if is_rec {
                        format!("{} ★", tier.short_label())
                    } else {
                        tier.short_label().to_string()
                    };
                    div()
                        .id(("ai-tier-btn", idx))
                        .px(px(5.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .border_1()
                        .border_color(if active { wfl_blue() } else { border_subtle() })
                        .bg(if active { accent_bg() } else { surface_elevated() })
                        .text_size(px(9.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_action(this, AiDrawerAction::SelectHardwareTier(tier), window, cx);
                            }),
                        )
                        .child(lbl)
                        .into_any_element()
                })),
        )
        .child(
            div()
                .text_size(px(9.5))
                .text_color(text_muted())
                .child(format!(
                    "{} — {}",
                    state.selected_tier.label(),
                    state.selected_tier.description()
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .children(models.into_iter().enumerate().map(|(idx, m)| {
                    let installed = state
                        .ollama_installed
                        .iter()
                        .any(|t| t == m.tag || t == &format!("{}:latest", m.tag));
                    let selected = (state.config.provider == AiProvider::Local
                        || state.config.provider == AiProvider::Ollama)
                        && state.config.model == m.tag;
                    let tag_act = m.tag.to_string();
                    let tag_sel = m.tag.to_string();
                    let act_lbl = if installed {
                        if selected {
                            "Using"
                        } else {
                            "Use Model"
                        }
                    } else if state.local_pull_busy && state.config.model == m.tag {
                        "Downloading..."
                    } else {
                        "Download & Use"
                    };
                    div()
                        .p(px(5.0))
                        .rounded(px(4.0))
                        .border_1()
                        .border_color(if selected { wfl_blue() } else { border_subtle() })
                        .bg(if selected { accent_bg() } else { surface_elevated() })
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::BOLD)
                                        .child(format!("{} ({})", m.label, m.tag)),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.0))
                                        .text_color(text_muted())
                                        .child(format!(
                                            "{} · {}GB+{}{}",
                                            m.size,
                                            m.min_ram_gb,
                                            if m.recommended { " · Rec" } else { "" },
                                            if installed { " · Inst" } else { "" }
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(9.0))
                                .text_color(text_muted())
                                .child(m.note),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(4.0))
                                .mt(px(2.0))
                                .child(
                                    div()
                                        .id(("ai-local-act", idx))
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(3.0))
                                        .border_1()
                                        .border_color(wfl_blue())
                                        .bg(accent_bg())
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                let act = if installed {
                                                    AiDrawerAction::SelectLocalModel(tag_act.clone())
                                                } else {
                                                    AiDrawerAction::DownloadLocalModel(tag_act.clone())
                                                };
                                                on_action(this, act, window, cx);
                                            }),
                                        )
                                        .child(act_lbl),
                                )
                                .when(!installed, |row| {
                                    row.child(
                                        div()
                                            .id(("ai-local-sel", idx))
                                            .px(px(6.0))
                                            .py(px(2.0))
                                            .rounded(px(3.0))
                                            .border_1()
                                            .border_color(border_subtle())
                                            .bg(surface_bg())
                                            .text_size(px(9.5))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, window, cx| {
                                                    cx.stop_propagation();
                                                    on_action(
                                                        this,
                                                        AiDrawerAction::SelectLocalModel(tag_sel.clone()),
                                                        window,
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .child("Select"),
                                    )
                                }),
                        )
                        .into_any_element()
                })),
        )
        .when_some(state.local_status.as_ref(), |col, msg| {
            col.child(
                div()
                    .p(px(4.0))
                    .rounded(px(3.0))
                    .bg(surface_muted())
                    .text_size(px(9.0))
                    .text_color(text_primary())
                    .child(msg.clone()),
            )
        })
        .into_any_element()
}

pub fn render_ai_drawer<V: Render + 'static>(
    state: &AiChatState,
    caps: AiCapabilities,
    viewport_w: f32,
    cx: &mut Context<V>,
    on_action: impl Fn(&mut V, AiDrawerAction, &mut Window, &mut Context<V>) + Copy + 'static,
) -> AnyElement {
    let local_models_el = (state.subpanel == AiSubPanel::Settings)
        .then(|| render_local_models_section(state, on_action, cx));

    let cap_pill = |label: &'static str, on: bool| {
        div()
            .px(px(6.0))
            .py(px(1.5))
            .rounded(px(999.0))
            .border_1()
            .border_color(if on { rmo_hdr() } else { border_subtle() })
            .bg(if on { rmo_bg() } else { surface_muted() })
            .text_size(px(9.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if on { text_primary() } else { text_muted() })
            .child(format!("{label} {}", if on { "ON" } else { "OFF" }))
    };

    let mini_btn = |id: (&'static str, usize), label: &'static str, active: bool, action: AiDrawerAction| {
        div()
            .id(id)
            .px(px(7.0))
            .py(px(2.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(if active { wfl_blue() } else { border_subtle() })
            .bg(if active { accent_bg() } else { surface_bg() })
            .text_size(px(10.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if active { wfl_blue() } else { text_primary() })
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    on_action(this, action.clone(), window, cx);
                }),
            )
            .child(label)
    };

    let mut quick_prompts: Vec<&'static str> = vec!["Explain this Event Model"];
    if caps.analyzer {
        quick_prompts.push("Check information correctness");
    }
    if caps.analyzer && caps.edit {
        quick_prompts.push("Fix information correctness issues");
    }

    let text_field = |id: (&'static str, usize),
                      label: &'static str,
                      value: String,
                      focused: bool,
                      masked: bool,
                      field: AiFocusField| {
        let display: AnyElement = if focused {
            if masked {
                let total_chars = value.chars().count();
                let before_chars = value
                    .get(..state.edit_buf.cursor.min(value.len()))
                    .map_or(total_chars, |s| s.chars().count());
                let mut masked_buf = TextEditBuffer::new("•".repeat(total_chars));
                masked_buf.cursor = masked_buf
                    .text
                    .char_indices()
                    .nth(before_chars)
                    .map_or(masked_buf.text.len(), |(idx, _)| idx);
                masked_buf.render_inline(10.5, text_primary(), wfl_blue(), accent_bg_soft())
            } else {
                state
                    .edit_buf
                    .render_inline(10.5, text_primary(), wfl_blue(), accent_bg_soft())
            }
        } else {
            let shown = if masked && !value.is_empty() {
                "•".repeat(value.chars().count().min(18))
            } else if value.is_empty() && masked {
                "(optional for local Hermes)".to_string()
            } else {
                value
            };
            div().child(shown).into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .text_size(px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(text_muted())
                    .child(label),
            )
            .child(
                div()
                    .id(id)
                    .px(px(6.0))
                    .py(px(4.0))
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(if focused { wfl_blue() } else { border_subtle() })
                    .bg(surface_bg())
                    .text_size(px(10.5))
                    .text_color(text_primary())
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            on_action(this, AiDrawerAction::FocusField(field), window, cx);
                        }),
                    )
                    .child(display),
            )
    };

    let snippets = if state.subpanel == AiSubPanel::Setup {
        integration_snippets()
    } else {
        Vec::new()
    };

    let composer_el: AnyElement = if state.focus_field == Some(AiFocusField::Composer) {
        state
            .edit_buf
            .render_inline(11.0, text_primary(), wfl_blue(), accent_bg_soft())
    } else if state.draft.is_empty() {
        div()
            .text_color(text_muted())
            .child("Ask or instruct changes to your Event Model… (Enter to send)")
            .into_any_element()
    } else {
        div()
            .text_color(text_primary())
            .child(state.draft.clone())
            .into_any_element()
    };

    let drawer_w = (viewport_w - 12.0).clamp(260.0, 380.0);
    let mut root = div()
        .id("ai-chat-drawer")
        .w(px(drawer_w))
        .h_full()
        .flex_shrink_0()
        .border_l_1()
        .border_color(popover_border())
        .bg(surface_bg())
        .text_color(text_primary())
        .flex()
        .flex_col()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_move(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .px(px(10.0))
                .py(px(8.0))
                .border_b_1()
                .border_color(border_subtle())
                .bg(surface_elevated())
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::BOLD)
                        .child("AI Chat"),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(4.0))
                        .child(mini_btn(
                            ("ai-setup-btn", 1),
                            "Setup",
                            state.subpanel == AiSubPanel::Setup,
                            AiDrawerAction::ToggleSetup,
                        ))
                        .child(mini_btn(
                            ("ai-cfg-btn", 2),
                            "Settings",
                            state.subpanel == AiSubPanel::Settings,
                            AiDrawerAction::ToggleSettings,
                        ))
                        .child(mini_btn(
                            ("ai-clr-btn", 3),
                            "Clear",
                            false,
                            AiDrawerAction::ClearChat,
                        ))
                        .child(mini_btn(
                            ("ai-cls-btn", 4),
                            "×",
                            false,
                            AiDrawerAction::Close,
                        )),
                ),
        )
        .child(
            div()
                .px(px(10.0))
                .py(px(5.0))
                .border_b_1()
                .border_color(border_subtle())
                .bg(surface_elevated())
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(4.0))
                .child(cap_pill("+Edit", caps.edit))
                .child(cap_pill("+Analyzer", caps.analyzer))
                .child(cap_pill("+MCP", caps.mcp)),
        );

    if state.subpanel == AiSubPanel::Setup {
        root = root.child(
            div()
                .id("ai-setup-panel")
                .max_h(px(280.0))
                .overflow_y_scroll()
                .p(px(8.0))
                .border_b_1()
                .border_color(border_subtle())
                .bg(surface_elevated())
                .flex()
                .flex_col()
                .gap(px(6.0))
                .children(snippets.into_iter().enumerate().map(|(idx, (hdr, code))| {
                    let copy_code = code.clone();
                    div()
                        .p(px(6.0))
                        .rounded(px(5.0))
                        .border_1()
                        .border_color(border_subtle())
                        .bg(surface_bg())
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::BOLD)
                                        .child(hdr),
                                )
                                .child(
                                    div()
                                        .id(("ai-copy-snip", idx))
                                        .px(px(6.0))
                                        .py(px(1.5))
                                        .rounded(px(4.0))
                                        .border_1()
                                        .border_color(border_subtle())
                                        .bg(surface_elevated())
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                on_action(
                                                    this,
                                                    AiDrawerAction::CopySnippet(copy_code.clone()),
                                                    window,
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("Copy"),
                                ),
                        )
                        .child(
                            div()
                                .p(px(5.0))
                                .rounded(px(4.0))
                                .bg(surface_muted())
                                .text_size(px(9.5))
                                .child(code),
                        )
                        .into_any_element()
                })),
        );
    } else if state.subpanel == AiSubPanel::Settings {
        root = root.child(
            div()
                .id("ai-settings-panel")
                .max_h(px(300.0))
                .overflow_y_scroll()
                .p(px(8.0))
                .border_b_1()
                .border_color(border_subtle())
                .bg(surface_elevated())
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(4.0))
                        .children(AiProvider::all().iter().enumerate().map(|(idx, &prov)| {
                            let active = state.config.provider == prov;
                            div()
                                .id(("ai-prov", idx))
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(if active { wfl_blue() } else { border_subtle() })
                                .bg(if active { accent_bg() } else { surface_bg() })
                                .text_size(px(10.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if active { wfl_blue() } else { text_primary() })
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        on_action(
                                            this,
                                            AiDrawerAction::SelectProvider(prov),
                                            window,
                                            cx,
                                        );
                                    }),
                                )
                                .child(prov.label())
                                .into_any_element()
                        })),
                )
                .child(text_field(
                    ("ai-field-ep", 1),
                    "Endpoint URL (click & type)",
                    state.config.endpoint.clone(),
                    state.focus_field == Some(AiFocusField::Endpoint),
                    false,
                    AiFocusField::Endpoint,
                ))
                .child(text_field(
                    ("ai-field-mod", 2),
                    "Model",
                    state.config.model.clone(),
                    state.focus_field == Some(AiFocusField::Model),
                    false,
                    AiFocusField::Model,
                ))
                .child(text_field(
                    ("ai-field-key", 3),
                    "API Key / Bearer Token",
                    state.config.api_key.clone(),
                    state.focus_field == Some(AiFocusField::ApiKey),
                    true,
                    AiFocusField::ApiKey,
                ))
                .child(
                    div()
                        .id("ai-chk-confirm")
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(5.0))
                        .text_size(px(10.5))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_action(this, AiDrawerAction::ToggleConfirmEdits, window, cx);
                            }),
                        )
                        .child(if state.config.confirm_edits { "☑" } else { "☐" })
                        .child("Confirm before applying AI board edits"),
                )
                .child(
                    div()
                        .id("ai-chk-hermes-mcp")
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(5.0))
                        .text_size(px(10.5))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_action(this, AiDrawerAction::ToggleUseHermesMcp, window, cx);
                            }),
                        )
                        .child(if state.config.use_hermes_mcp { "☑" } else { "☐" })
                        .child("Let Hermes use its own MCP tools directly"),
                )
                .children(local_models_el),
        );
    }

    root = root
        .child(
            div()
                .px(px(8.0))
                .py(px(6.0))
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(4.0))
                .children(quick_prompts.into_iter().enumerate().map(|(idx, prompt)| {
                    div()
                        .id(("ai-chip", idx))
                        .px(px(7.0))
                        .py(px(3.0))
                        .rounded(px(999.0))
                        .border_1()
                        .border_color(border_subtle())
                        .bg(surface_elevated())
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_action(
                                    this,
                                    AiDrawerAction::QuickPrompt(prompt.to_string()),
                                    window,
                                    cx,
                                );
                            }),
                        )
                        .child(prompt)
                        .into_any_element()
                })),
        )
        .child(
            div()
                .id("ai-msg-scroll")
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .px(px(8.0))
                .py(px(4.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .when(state.messages.is_empty(), |col| {
                    col.child(
                        div()
                            .p(px(8.0))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(border_subtle())
                            .bg(surface_elevated())
                            .text_size(px(11.0))
                            .text_color(text_muted())
                            .child("Ask about workflows, slices, data flow, or Information Correctness. Defaults to local Hermes (http://127.0.0.1:8642/v1) — open Setup for ~/.hermes & Antigravity snippets."),
                    )
                })
                .children(state.messages.iter().enumerate().map(|(idx, m)| {
                    let (bg, border, col) = match m.role {
                        AiMsgRole::User => (accent_bg_soft(), accent_border(), text_primary()),
                        AiMsgRole::Assistant => (surface_elevated(), border_subtle(), text_primary()),
                        AiMsgRole::Tool => (surface_muted(), border_subtle(), text_muted()),
                        AiMsgRole::Error => (err_bg(), err_hdr(), hsla(0.0, 0.72, 0.48, 1.0)),
                    };
                    let shown = if m.ui_text.is_empty() {
                        m.content.clone()
                    } else {
                        m.ui_text.clone()
                    };
                    div()
                        .id(("ai-msg", idx))
                        .p(px(7.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(border)
                        .bg(bg)
                        .text_size(px(11.0))
                        .text_color(col)
                        .child(shown)
                        .into_any_element()
                })),
        )
        .when_some(state.pending_approval.clone(), |d, pend| {
            d.child(
                div()
                    .mx(px(8.0))
                    .mb(px(6.0))
                    .p(px(7.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(wfl_blue())
                    .bg(accent_bg_soft())
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::BOLD)
                            .child(format!("Confirm edit: {}", pend.call.name)),
                    )
                    .child(
                        div()
                            .p(px(4.0))
                            .rounded(px(4.0))
                            .bg(surface_bg())
                            .text_size(px(9.5))
                            .child(
                                serde_json::to_string_pretty(&pend.call.arguments)
                                    .unwrap_or_default(),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .child(mini_btn(
                                ("ai-pend-apply", 1),
                                "Apply edit",
                                true,
                                AiDrawerAction::ApprovePendingEdit,
                            ))
                            .child(mini_btn(
                                ("ai-pend-skip", 2),
                                "Skip",
                                false,
                                AiDrawerAction::SkipPendingEdit,
                            )),
                    ),
            )
        })
        .child(
            div()
                .p(px(8.0))
                .border_t_1()
                .border_color(border_subtle())
                .bg(surface_elevated())
                .flex()
                .flex_row()
                .items_end()
                .gap(px(6.0))
                .child(
                    div()
                        .id("ai-composer-box")
                        .flex_1()
                        .min_w(px(0.0))
                        .min_h(px(44.0))
                        .max_h(px(110.0))
                        .overflow_hidden()
                        .overflow_y_scroll()
                        .p(px(6.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(if state.focus_field == Some(AiFocusField::Composer) {
                            wfl_blue()
                        } else {
                            border_subtle()
                        })
                        .bg(surface_bg())
                        .text_size(px(11.0))
                        .text_color(if state.draft.is_empty()
                            && state.focus_field != Some(AiFocusField::Composer)
                        {
                            text_muted()
                        } else {
                            text_primary()
                        })
                        .cursor_text()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_action(
                                    this,
                                    AiDrawerAction::FocusField(AiFocusField::Composer),
                                    window,
                                    cx,
                                );
                            }),
                        )
                        .child(composer_el),
                )
                .child(
                    div()
                        .id("ai-send-btn")
                        .flex_shrink_0()
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(if state.busy { err_hdr() } else { wfl_blue() })
                        .bg(if state.busy { err_bg() } else { accent_bg() })
                        .text_size(px(11.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if state.busy {
                            hsla(0.0, 0.72, 0.48, 1.0)
                        } else {
                            wfl_blue()
                        })
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_action(this, AiDrawerAction::SendOrStop, window, cx);
                            }),
                        )
                        .child(if state.busy { "Stop" } else { "Send" }),
                ),
        );

    root.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn tool_definitions_respect_optional_capabilities() {
        let names = |edit, analyzer| -> Vec<String> {
            build_tool_definitions(edit, analyzer)
                .into_iter()
                .filter_map(|v| v.get("name").and_then(|s| s.as_str()).map(String::from))
                .collect()
        };
        let base = names(false, false);
        assert!(base.iter().any(|n| n == "get_ast"));
        assert!(!base.iter().any(|n| n == "analyze_board"));
        assert!(!base.iter().any(|n| n.starts_with("edit_")));

        let with_ana = names(false, true);
        assert!(with_ana.iter().any(|n| n == "analyze_board"));
        assert!(!with_ana.iter().any(|n| n.starts_with("edit_")));

        let with_all = names(true, true);
        assert!(with_all.iter().any(|n| n == "analyze_board"));
        assert!(with_all.iter().any(|n| n == "edit_add_slice"));
    }

    #[test]
    fn parses_openai_anthropic_and_gemini_responses() {
        let (t1, c1) = parse_provider_response(
            "openai",
            &serde_json::json!({
                "choices": [{
                    "message": {
                        "content": "Checking model.",
                        "tool_calls": [{
                            "id": "call_1",
                            "type": "function",
                            "function": { "name": "analyze_board", "arguments": "{}" }
                        }]
                    }
                }]
            }),
        );
        assert_eq!(t1, "Checking model.");
        assert_eq!(c1.len(), 1);
        assert_eq!(c1[0].name, "analyze_board");

        let (t2, c2) = parse_provider_response(
            "anthropic",
            &serde_json::json!({
                "content": [
                    { "type": "text", "text": "Ok" },
                    { "type": "tool_use", "id": "tu_1", "name": "edit_add_user", "input": { "name": "Buyer" } }
                ]
            }),
        );
        assert_eq!(t2, "Ok");
        assert_eq!(c2[0].name, "edit_add_user");
        assert_eq!(c2[0].arguments["name"], "Buyer");

        let (t3, c3) = parse_provider_response(
            "gemini",
            &serde_json::json!({
                "candidates": [{
                    "content": {
                        "parts": [
                            { "text": "Done" },
                            { "functionCall": { "name": "get_ast", "args": {} } }
                        ]
                    }
                }]
            }),
        );
        assert_eq!(t3, "Done");
        assert_eq!(c3[0].name, "get_ast");
    }

    #[test]
    fn mock_local_hermes_http_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let srv = thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut req_buf = Vec::new();
            let mut tmp = [0u8; 2048];
            let mut target_len = None;
            loop {
                let n = sock.read(&mut tmp).unwrap();
                if n == 0 {
                    break;
                }
                req_buf.extend_from_slice(&tmp[..n]);
                if target_len.is_none()
                    && let Some(pos) = req_buf.windows(4).position(|w| w == b"\r\n\r\n")
                {
                    let hdr = String::from_utf8_lossy(&req_buf[..pos]);
                    let cl = hdr
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            k.trim().eq_ignore_ascii_case("content-length").then(|| v.trim().parse::<usize>().ok())?
                        })
                        .unwrap_or(0);
                    target_len = Some(pos + 4 + cl);
                }
                if let Some(t) = target_len
                    && req_buf.len() >= t
                {
                    break;
                }
            }
            let body = serde_json::json!({
                "choices": [{
                    "message": { "content": "Event Model has 5 slices." }
                }]
            })
            .to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                body.len(),
                body
            );
            sock.write_all(resp.as_bytes()).unwrap();
            let _ = sock.shutdown(std::net::Shutdown::Both);
        });

        let cfg = AiConfig {
            provider: AiProvider::Hermes,
            endpoint: format!("http://127.0.0.1:{port}/v1/chat/completions"),
            ..AiConfig::default()
        };
        let req = build_provider_request(&cfg, "sys", &[], &[]);
        let rx = spawn_ai_request(1, req);
        let res = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        let (text, calls) = res.outcome.unwrap();
        assert_eq!(text, "Event Model has 5 slices.");
        assert!(calls.is_empty());
        srv.join().unwrap();
    }

    #[test]
    fn classify_hardware_tiers_covers_phone_through_gx10() {
        assert_eq!(
            classify_hardware_tier(&LocalHardwareInfo {
                ram_gb: Some(4),
                is_mobile: true,
                ..Default::default()
            }),
            HardwareTier::Phone
        );
        assert_eq!(
            classify_hardware_tier(&LocalHardwareInfo {
                ram_gb: Some(8),
                is_tablet: true,
                ..Default::default()
            }),
            HardwareTier::Tablet
        );
        assert_eq!(
            classify_hardware_tier(&LocalHardwareInfo {
                ram_gb: Some(8),
                cores: Some(4),
                ..Default::default()
            }),
            HardwareTier::OlderLaptop
        );
        assert_eq!(
            classify_hardware_tier(&LocalHardwareInfo {
                ram_gb: Some(32),
                cores: Some(12),
                ..Default::default()
            }),
            HardwareTier::NewerLaptop
        );
        assert_eq!(
            classify_hardware_tier(&LocalHardwareInfo {
                ram_gb: Some(128),
                gpu_name: "NVIDIA GB10".to_string(),
                ..Default::default()
            }),
            HardwareTier::Workstation
        );
        assert_eq!(
            recommended_model_for_tier(HardwareTier::Workstation).tag,
            "qwen2.5:72b"
        );
    }
}
