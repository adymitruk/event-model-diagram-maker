#[cfg(not(target_arch = "wasm32"))]
use std::collections::HashSet;
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleMeta {
    pub id: String,
    pub name: String,
    pub description: String,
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
            enabled: true,
        },
        ModuleMeta {
            id: "export".to_string(),
            name: "Export & Clipboard".to_string(),
            description: "Export or copy the Event Model Diagram to Lucidchart, Google Drawings, Miro, draw.io, Excalidraw, Mermaid, and SVG.".to_string(),
            enabled: true,
        },
        ModuleMeta {
            id: "mcp".to_string(),
            name: "MCP Bridge".to_string(),
            description: "Connect this board to the local EMD MCP server for live inspection and control.".to_string(),
            enabled: true,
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
        out.push(ModuleMeta {
            id,
            name,
            description,
            enabled: true,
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
        .filter(|m| !m.enabled)
        .map(|m| m.id.as_str())
        .collect();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&off) {
        let _ = std::fs::write(path, json);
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
            for m in &mut modules {
                if off.contains(&m.id) {
                    m.enabled = false;
                }
            }
        }
        Self {
            modules,
            config_path,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn discover_and_load(modules_dir: Option<&Path>) -> Self {
        Self::discover_with_config(modules_dir, default_config_path())
    }

    #[cfg(target_arch = "wasm32")]
    pub fn discover_and_load(_modules_dir: Option<&Path>) -> Self {
        Self {
            modules: builtin_defaults(),
        }
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.modules
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.enabled)
            .unwrap_or(true)
    }

    pub fn toggle(&mut self, index: usize) -> Option<&ModuleMeta> {
        let item = self.modules.get_mut(index)?;
        item.enabled = !item.enabled;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(cfg) = &self.config_path {
            save_off_set(cfg, &self.modules);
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
        assert!(reg.is_enabled("edit"));
        assert!(reg.is_enabled("export"));
        assert!(reg.is_enabled("mcp"));

        let edit_idx = reg.modules.iter().position(|m| m.id == "edit").unwrap();
        let export_idx = reg.modules.iter().position(|m| m.id == "export").unwrap();
        reg.toggle(edit_idx);
        reg.toggle(export_idx);

        let reloaded = ModuleRegistry::discover_with_config(Some(&mods_dir), Some(tmp.clone()));
        assert!(!reloaded.is_enabled("edit"));
        assert!(!reloaded.is_enabled("export"));
        assert!(reloaded.is_enabled("mcp"));

        let _ = std::fs::remove_file(&tmp);
    }
}
