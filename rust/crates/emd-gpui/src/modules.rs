use std::collections::HashSet;
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleMeta {
    pub id: String,
    pub name: String,
    pub description: String,
    pub dependencies: Vec<String>,
    pub optional_dependencies: Vec<String>,
    pub optional_dependency_effects: Vec<(String, String)>,
    pub help_summary: String,
    pub help_details: Vec<String>,
    pub default_enabled: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct ModuleRegistry {
    pub modules: Vec<ModuleMeta>,
    #[cfg(not(target_arch = "wasm32"))]
    config_path: Option<PathBuf>,
}

pub fn builtin_defaults() -> Vec<ModuleMeta> {
    vec![
        ModuleMeta {
            id: "edit".to_string(),
            name: "Edit".to_string(),
            description: "Edit the board: slices, joins, and event-sourced history.".to_string(),
            dependencies: Vec::new(),
            optional_dependencies: Vec::new(),
            optional_dependency_effects: Vec::new(),
            help_summary: "Interactive Event Model editor with event-sourced undo/history and live board mutations.".to_string(),
            help_details: vec![
                "Toggle Edit mode from the top toolbar to add workflows (WFL), slices (COM, RMO, NAV, or 2-slice PRO), actors (UBA lanes), and services (SVC lanes).".to_string(),
                "Automatically maintains Event Modeling rules (adding a COM creates its EVT; adding a PRO creates its TODO RMO + PRO + COM + EVT unit).".to_string(),
                "Click cards to edit titles, lane assignment, properties, collections, and screen wireframes; use Link to connect cards and attach MAP notes.".to_string(),
                "Includes the History scrubber with event-sourced forking and selectable branch heads.".to_string(),
            ],
            default_enabled: true,
            enabled: true,
        },
        ModuleMeta {
            id: "mcp".to_string(),
            name: "MCP Bridge".to_string(),
            description: "Connect this board to the local EMD MCP server for live inspection and control.".to_string(),
            dependencies: Vec::new(),
            optional_dependencies: vec!["analyzer".to_string()],
            optional_dependency_effects: vec![
                ("analyzer".to_string(), "Enables the analyze_board MCP API so assistants can check the Event Model for Information Correctness violations.".to_string()),
            ],
            help_summary: "Connects the live board (HTML browser, Rust desktop, or WASM studio) over WebSocket (ws://127.0.0.1:4789/ws) to external assistants such as Hermes or Antigravity via modules/mcp/server.mjs.".to_string(),
            help_details: vec![
                "Live inspection and authoring work directly via MCP without needing to toggle visual Edit mode or show edit UI clutter on the board.".to_string(),
                "Includes inspect tools (get_ast, list_*, get_property_flow), live edit/macro tools (edit_*, add_command_slice, add_read_model_slice, add_processor_unit), and event-sourced history/branching.".to_string(),
                "Optional +Analyzer: unlocks analyze_board to return Information Correctness issues ('No source for this data in the EMD').".to_string(),
                "Hermes setup: add emd (`command: node`, `args: [\"/path/to/modules/mcp/server.mjs\"]`) under `mcp_servers` in `~/.hermes/config.yaml` and enable `API_SERVER_ENABLED=true` in `~/.hermes/.env`.".to_string(),
                "Antigravity setup: add the same stdio `node modules/mcp/server.mjs` entry under `mcpServers` in your Antigravity `mcp_config.json`.".to_string(),
            ],
            default_enabled: true,
            enabled: true,
        },
        ModuleMeta {
            id: "export".to_string(),
            name: "Export & Clipboard".to_string(),
            description: "Export or copy the Event Model Diagram to Lucidchart, Google Drawings, Miro, draw.io, Excalidraw, Mermaid, and SVG.".to_string(),
            dependencies: Vec::new(),
            optional_dependencies: Vec::new(),
            optional_dependency_effects: Vec::new(),
            help_summary: "Multi-format diagram export and rich clipboard integration for external whiteboards.".to_string(),
            help_details: vec![
                "Adds the Export icon button to the top toolbar (beside AST).".to_string(),
                "Lucidchart: copy clipboard payload for direct paste or download a native .lucid archive.".to_string(),
                "Google Drawings & Slides: export editable vector .pptx (open in Google Slides, copy/paste into Google Drawings).".to_string(),
                "Miro, draw.io, Excalidraw & Mermaid: copy native board/diagram payloads or download standalone .svg.".to_string(),
            ],
            default_enabled: true,
            enabled: true,
        },
        ModuleMeta {
            id: "analyzer".to_string(),
            name: "Analyzer".to_string(),
            description: "Highlight Information Correctness problems where a value or connector has no source in the EMD.".to_string(),
            dependencies: Vec::new(),
            optional_dependencies: Vec::new(),
            optional_dependency_effects: Vec::new(),
            help_summary: "Walks the Event Model value chain left to right to verify Information Correctness.".to_string(),
            help_details: vec![
                "Paints unsourced property values red directly on COM, RMO, EVT, ERR, and SCR cards.".to_string(),
                "Paints broken, backward, multi-service, or unsourced data-flow connectors red.".to_string(),
                "Adds an Issues badge in the top toolbar listing every violation ('No source for this data in the EMD'); click an issue to jump straight to it.".to_string(),
            ],
            default_enabled: true,
            enabled: true,
        },
        ModuleMeta {
            id: "ai".to_string(),
            name: "AI Chat".to_string(),
            description: "Chat with your Event Model via local Hermes, OpenAI-compatible, Ollama, Anthropic, or Gemini APIs.".to_string(),
            dependencies: Vec::new(),
            optional_dependencies: vec!["edit".to_string(), "analyzer".to_string(), "mcp".to_string()],
            optional_dependency_effects: vec![
                ("edit".to_string(), "Lets AI chat propose or directly apply live changes (add WFL, SLC, PRO, EVT, cards, joins, MAPs) into event-sourced history.".to_string()),
                ("analyzer".to_string(), "Lets AI chat run analyze_board to find and help fix Information Correctness issues.".to_string()),
                ("mcp".to_string(), "Lets a running local Hermes gateway or Antigravity session inspect and edit this board externally via modules/mcp/server.mjs.".to_string()),
            ],
            help_summary: "Opens a docked right-side AI assistant drawer next to the live board. Defaults to local Hermes (http://127.0.0.1:8642/v1) and supports OpenAI-compatible, Ollama, Anthropic, and Gemini endpoints.".to_string(),
            help_details: vec![
                "Always read-aware: injects board workflows, slices, lanes, cards, joins, and Event Modeling rules (COM->EVT, 2-slice PRO gear units, single-SVC RMOs).".to_string(),
                "Optional +Edit: grants live editing tools in chat; applies edits straight into undoable history unless 'Confirm before editing' is enabled.".to_string(),
                "Optional +Analyzer: exposes Information Correctness diagnostics and quick-fix prompts in chat.".to_string(),
                "Hermes & Antigravity: open Setup inside the AI drawer to copy ~/.hermes/.env, ~/.hermes/config.yaml, and Antigravity mcp_config.json snippets.".to_string(),
            ],
            default_enabled: true,
            enabled: true,
        },
        ModuleMeta {
            id: "video-games".to_string(),
            name: "Video Games".to_string(),
            description: "Replace UI mockup screens with 2D video game scene mockups: character renderings, drawings, hit boxes, maps, platform floors, ceilings, walls, and stairs.".to_string(),
            dependencies: Vec::new(),
            optional_dependencies: vec!["edit".to_string(), "ai".to_string()],
            optional_dependency_effects: vec![
                ("edit".to_string(), "Adds a Game Scene element palette (+ Char, + HitBox, + Floor, + Ceiling, + Wall, + Stairs, + Map, + Draw) to SCR cards in Edit mode.".to_string()),
                ("ai".to_string(), "Lets AI chat author and refine game scene mockups on SCR cards.".to_string()),
            ],
            help_summary: "Swaps standard UI wireframe mockups on SCR cards for 2D video game scene mockups tailored to platformers, action games, and level design.".to_string(),
            help_details: vec![
                "Character renderings: hero, enemy, NPC, and jumping silhouette vector sprites.".to_string(),
                "Drawings: trajectory/slash arcs, collectible stars, crates, doors, and custom polylines.".to_string(),
                "Hit boxes: translucent hurt boxes (cyan), attack hit boxes (red), and trigger zones (amber).".to_string(),
                "Mini-map: top-right room grid with corridors, player marker, and goal dot.".to_string(),
                "Architecture: platform floors, overhead ceilings with beams, brick walls, and stepped stairs.".to_string(),
                "Optional +Edit: adds a Game Scene palette to SCR cards to add, cycle variants, or remove elements.".to_string(),
            ],
            default_enabled: false,
            enabled: false,
        },
    ]
}

#[cfg(not(target_arch = "wasm32"))]
fn is_valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

#[cfg(not(target_arch = "wasm32"))]
fn discover_from_dir(dir: &Path) -> Vec<ModuleMeta> {
    let mut ids: Vec<String> = Vec::new();
    let mut push_id = |raw: &str| {
        if is_valid_id(raw) && !ids.iter().any(|x| x == raw) {
            ids.push(raw.to_string());
        }
    };

    if let Ok(raw) = std::fs::read_to_string(dir.join("index.json"))
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
    {
        let arr = val
            .as_array()
            .or_else(|| val.get("modules").and_then(|v| v.as_array()));
        if let Some(items) = arr {
            for item in items {
                if let Some(id) = item.as_str() {
                    push_id(id);
                }
            }
        }
    }

    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut dirs: Vec<String> = rd
            .flatten()
            .filter_map(|e| {
                let ft = e.file_type().ok()?;
                if !ft.is_dir() {
                    return None;
                }
                e.file_name().into_string().ok()
            })
            .collect();
        dirs.sort();
        for name in dirs {
            push_id(&name);
        }
    }

    let mut out = Vec::new();
    for id in ids {
        let manifest = dir.join(&id).join("module.json");
        let Ok(raw) = std::fs::read_to_string(&manifest) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        if !val.is_object() {
            continue;
        }
        let name = val
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&id)
            .to_string();
        let description = val
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let dependencies: Vec<String> = val
            .get("dependencies")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str())
                    .filter(|s| is_valid_id(s) && *s != id)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();
        let optional_dependencies: Vec<String> = val
            .get("optionalDependencies")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str())
                    .filter(|s| is_valid_id(s) && *s != id && !dependencies.iter().any(|d| d == *s))
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();
        let optional_dependency_effects: Vec<(String, String)> = val
            .get("optionalDependencyEffects")
            .and_then(|v| v.as_object())
            .map(|obj| {
                optional_dependencies
                    .iter()
                    .filter_map(|opt_id| {
                        obj.get(opt_id)
                            .and_then(|v| v.as_str())
                            .map(|s| s.trim())
                            .filter(|s| !s.is_empty())
                            .map(|s| (opt_id.clone(), s.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let help_obj = val.get("help");
        let help_summary = help_obj
            .and_then(|h| h.get("summary"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| description.clone());
        let help_details: Vec<String> = help_obj
            .and_then(|h| h.get("details").and_then(|d| d.as_array()).or_else(|| h.as_array()))
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let default_enabled = val
            .get("defaultEnabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        out.push(ModuleMeta {
            id,
            name,
            description,
            dependencies,
            optional_dependencies,
            optional_dependency_effects,
            help_summary,
            help_details,
            default_enabled,
            enabled: default_enabled,
        });
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
fn find_modules_dir(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = explicit
        && p.is_dir()
    {
        return Some(p.to_path_buf());
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        roots.push(parent.to_path_buf());
    }
    for root in roots {
        for rel in ["modules", "../modules", "../../modules", "../../../modules"] {
            let candidate = root.join(rel);
            if candidate.is_dir() {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn default_config_path() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return Some(PathBuf::from(xdg).join("emd").join("modules-off.json"));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config").join("emd").join("modules-off.json"))
}

#[cfg(not(target_arch = "wasm32"))]
fn on_config_path(off_path: &Path) -> PathBuf {
    let fname = off_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("modules-off.json");
    if fname == "modules-off.json" {
        off_path.with_file_name("modules-on.json")
    } else {
        off_path.with_file_name(format!("{fname}.on.json"))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn load_off_set(path: &Path) -> HashSet<String> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return HashSet::new();
    };
    let Ok(list) = serde_json::from_str::<Vec<String>>(&raw) else {
        return HashSet::new();
    };
    list.into_iter().collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn save_off_set(path: &Path, modules: &[ModuleMeta]) {
    let off: Vec<&str> = modules
        .iter()
        .filter(|m| m.default_enabled && !m.enabled)
        .map(|m| m.id.as_str())
        .collect();
    let on: Vec<&str> = modules
        .iter()
        .filter(|m| !m.default_enabled && m.enabled)
        .map(|m| m.id.as_str())
        .collect();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&off) {
        let _ = std::fs::write(path, json);
    }
    let on_path = on_config_path(path);
    if on.is_empty() {
        let _ = std::fs::remove_file(on_path);
    } else if let Ok(json) = serde_json::to_string_pretty(&on) {
        let _ = std::fs::write(on_path, json);
    }
}

impl ModuleRegistry {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn discover_with_config(
        modules_dir: Option<&Path>,
        config_path: Option<PathBuf>,
    ) -> Self {
        let mut modules = find_modules_dir(modules_dir)
            .map(|d| discover_from_dir(&d))
            .filter(|v| !v.is_empty())
            .unwrap_or_else(builtin_defaults);
        if let Some(cfg) = &config_path {
            let off = load_off_set(cfg);
            let on = load_off_set(&on_config_path(cfg));
            for m in &mut modules {
                m.enabled = m.default_enabled;
                if off.contains(&m.id) {
                    m.enabled = false;
                }
                if on.contains(&m.id) {
                    m.enabled = true;
                }
            }
        }
        let mut reg = Self {
            modules,
            config_path,
        };
        reg.reconcile_dependencies();
        reg
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn discover_and_load(modules_dir: Option<&Path>) -> Self {
        Self::discover_with_config(modules_dir, default_config_path())
    }

    #[cfg(target_arch = "wasm32")]
    pub fn discover_and_load(_modules_dir: Option<&Path>) -> Self {
        let mut modules = builtin_defaults();
        for m in &mut modules {
            m.enabled = m.default_enabled;
        }
        if let Some(raw) = crate::web_io::storage_get("emd:v2:modules_off")
            && let Ok(off) = serde_json::from_str::<Vec<String>>(&raw)
        {
            for m in &mut modules {
                if off.iter().any(|id| id == &m.id) {
                    m.enabled = false;
                }
            }
        }
        if let Some(raw) = crate::web_io::storage_get("emd:v2:modules_on")
            && let Ok(on) = serde_json::from_str::<Vec<String>>(&raw)
        {
            for m in &mut modules {
                if on.iter().any(|id| id == &m.id) {
                    m.enabled = true;
                }
            }
        }
        let mut reg = Self { modules };
        reg.reconcile_dependencies();
        reg
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.modules
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.enabled)
            .unwrap_or(true)
    }

    pub fn name_for(&self, id: &str) -> String {
        self.modules
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| id.to_string())
    }

    pub fn dependents_of(&self, id: &str) -> Vec<String> {
        self.modules
            .iter()
            .filter(|m| m.dependencies.iter().any(|d| d == id))
            .map(|m| m.name.clone())
            .collect()
    }

    fn collect_transitive_deps(&self, id: &str, visited: &mut HashSet<String>, out: &mut Vec<String>) {
        if !visited.insert(id.to_string()) {
            return;
        }
        let Some(meta) = self.modules.iter().find(|m| m.id == id) else {
            return;
        };
        for dep in &meta.dependencies {
            if self.modules.iter().any(|m| m.id == *dep) {
                self.collect_transitive_deps(dep, visited, out);
                if !out.iter().any(|x| x == dep) {
                    out.push(dep.clone());
                }
            }
        }
    }

    fn collect_transitive_dependents(
        &self,
        id: &str,
        visited: &mut HashSet<String>,
        out: &mut Vec<String>,
    ) {
        if !visited.insert(id.to_string()) {
            return;
        }
        let children: Vec<String> = self
            .modules
            .iter()
            .filter(|m| m.dependencies.iter().any(|d| d == id))
            .map(|m| m.id.clone())
            .collect();
        for child in children {
            self.collect_transitive_dependents(&child, visited, out);
            if !out.iter().any(|x| x == &child) {
                out.push(child);
            }
        }
    }

    pub fn reconcile_dependencies(&mut self) {
        let mut changed = true;
        while changed {
            changed = false;
            let enabled_ids: HashSet<String> = self
                .modules
                .iter()
                .filter(|m| m.enabled)
                .map(|m| m.id.clone())
                .collect();
            for m in &mut self.modules {
                if !m.enabled {
                    continue;
                }
                if m.dependencies.iter().any(|dep| !enabled_ids.contains(dep)) {
                    m.enabled = false;
                    changed = true;
                }
            }
        }
    }

    pub fn toggle(&mut self, index: usize) -> Option<&ModuleMeta> {
        let (target_id, next_enabled) = {
            let item = self.modules.get(index)?;
            (item.id.clone(), !item.enabled)
        };
        if next_enabled {
            let mut deps = Vec::new();
            let mut visited = HashSet::new();
            self.collect_transitive_deps(&target_id, &mut visited, &mut deps);
            for m in &mut self.modules {
                if m.id == target_id || deps.iter().any(|d| d == &m.id) {
                    m.enabled = true;
                }
            }
        } else {
            let mut dependents = Vec::new();
            let mut visited = HashSet::new();
            self.collect_transitive_dependents(&target_id, &mut visited, &mut dependents);
            for m in &mut self.modules {
                if m.id == target_id || dependents.iter().any(|d| d == &m.id) {
                    m.enabled = false;
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(cfg) = &self.config_path {
            save_off_set(cfg, &self.modules);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let off: Vec<&str> = self
                .modules
                .iter()
                .filter(|m| m.default_enabled && !m.enabled)
                .map(|m| m.id.as_str())
                .collect();
            let on: Vec<&str> = self
                .modules
                .iter()
                .filter(|m| !m.default_enabled && m.enabled)
                .map(|m| m.id.as_str())
                .collect();
            if let Ok(json) = serde_json::to_string(&off) {
                crate::web_io::storage_set("emd:v2:modules_off", &json);
            }
            if let Ok(json) = serde_json::to_string(&on) {
                crate::web_io::storage_set("emd:v2:modules_on", &json);
            }
        }
        self.modules.get(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_modules_and_persists_disabled_flags() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mods_dir = manifest_dir
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .map(|p| p.join("modules"))
            .expect("workspace modules path");
        assert!(mods_dir.is_dir(), "expected {} to exist", mods_dir.display());

        let tmp = std::env::temp_dir().join(format!("emd-mods-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&tmp);

        let mut reg = ModuleRegistry::discover_with_config(Some(&mods_dir), Some(tmp.clone()));
        assert!(reg.modules.iter().any(|m| m.id == "edit"));
        assert!(reg.modules.iter().any(|m| m.id == "export"));
        assert!(reg.modules.iter().any(|m| m.id == "mcp"));
        assert!(reg.modules.iter().any(|m| m.id == "analyzer"));
        assert!(reg.is_enabled("edit"));
        assert!(reg.is_enabled("export"));
        assert!(reg.is_enabled("mcp"));
        assert!(reg.is_enabled("analyzer"));

        let mcp_meta = reg.modules.iter().find(|m| m.id == "mcp").unwrap().clone();
        assert!(mcp_meta.dependencies.is_empty());
        assert!(!mcp_meta.optional_dependencies.iter().any(|d| d == "edit"));
        assert!(mcp_meta.optional_dependencies.iter().any(|d| d == "analyzer"));

        let analyzer_idx = reg.modules.iter().position(|m| m.id == "analyzer").unwrap();
        let export_idx = reg.modules.iter().position(|m| m.id == "export").unwrap();

        // Disabling an optional dependency (`analyzer`) does NOT auto-disable `mcp`.
        reg.toggle(analyzer_idx);
        assert!(!reg.is_enabled("analyzer"));
        assert!(reg.is_enabled("mcp"));

        reg.toggle(export_idx);

        let mut reloaded = ModuleRegistry::discover_with_config(Some(&mods_dir), Some(tmp.clone()));
        assert!(!reloaded.is_enabled("analyzer"));
        assert!(!reloaded.is_enabled("export"));
        assert!(reloaded.is_enabled("mcp"));

        // Hard dependency test: synthetic module with `dependencies: ["analyzer"]` cascades both ways.
        let mut with_hard = reloaded.clone();
        with_hard.modules.push(ModuleMeta {
            id: "hard-dep".to_string(),
            name: "Hard Dep".to_string(),
            description: String::new(),
            dependencies: vec!["analyzer".to_string()],
            optional_dependencies: Vec::new(),
            optional_dependency_effects: Vec::new(),
            help_summary: String::new(),
            help_details: Vec::new(),
            default_enabled: false,
            enabled: false,
        });
        let hard_idx = with_hard.modules.len() - 1;
        with_hard.toggle(hard_idx);
        assert!(with_hard.is_enabled("hard-dep"));
        assert!(with_hard.is_enabled("analyzer"));
        let analyzer_idx2 = with_hard.modules.iter().position(|m| m.id == "analyzer").unwrap();
        with_hard.toggle(analyzer_idx2);
        assert!(!with_hard.is_enabled("analyzer"));
        assert!(!with_hard.is_enabled("hard-dep"));

        // Re-enable analyzer in reloaded state.
        let analyzer_idx_r = reloaded.modules.iter().position(|m| m.id == "analyzer").unwrap();
        reloaded.toggle(analyzer_idx_r);
        assert!(reloaded.is_enabled("analyzer"));

        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(on_config_path(&tmp));
    }

    #[test]
    fn video_games_module_defaults_off_and_persists_on() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mods_dir = manifest_dir
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .map(|p| p.join("modules"))
            .expect("workspace modules path");

        let tmp = std::env::temp_dir().join(format!("emd-vg-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(on_config_path(&tmp));

        let mut reg = ModuleRegistry::discover_with_config(Some(&mods_dir), Some(tmp.clone()));
        assert!(reg.modules.iter().any(|m| m.id == "video-games"));
        assert!(!reg.is_enabled("video-games"));

        let vg_idx = reg.modules.iter().position(|m| m.id == "video-games").unwrap();
        reg.toggle(vg_idx);
        assert!(reg.is_enabled("video-games"));

        let reloaded = ModuleRegistry::discover_with_config(Some(&mods_dir), Some(tmp.clone()));
        assert!(reloaded.is_enabled("video-games"));

        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(on_config_path(&tmp));
    }
}
