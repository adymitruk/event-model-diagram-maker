/**
 * Module host for a board page.
 *
 * Discovers ../modules/<id>/module.json via the directory listing and
 * modules/index.json, lists each one in the settings popover, resolves module
 * dependencies, exposes per-module ? help popovers, and loads the script for
 * every module that is switched on. A module calls
 * emdModules.register({ id, install, uninstall }) and hooks the generated
 * board itself. This file has no knowledge of any particular module.
 *
 * A module id is off when it is listed in localStorage emd-modules-off.
 * Anything discovered and not listed there is on.
 */
(function () {
  if (window.emdModules) return;
  const modulesRoot = window.emdModulesRoot
    ? new URL(window.emdModulesRoot, location.href)
    : new URL("../modules/", document.currentScript.src);
  const OFF_KEY = "emd-modules-off";

  /** @type {Map<string, { id: string, name: string, description: string, dependencies: string[], help: { summary: string, details: string[] }, main: string, base: URL }>} */
  const metas = new Map();
  /** @type {Map<string, { id: string, install: Function, uninstall?: Function }>} */
  const registered = new Map();
  /** @type {Set<string>} */
  const active = new Set();
  /** @type {Set<string>} */
  const loading = new Set();

  let scan = 0;

  function readOff() {
    try {
      const raw = JSON.parse(localStorage.getItem(OFF_KEY) || "[]");
      return new Set(Array.isArray(raw) ? raw.filter((id) => typeof id === "string") : []);
    } catch (_) {
      return new Set();
    }
  }

  function writeOff(off) {
    try {
      localStorage.setItem(OFF_KEY, JSON.stringify([...off]));
    } catch (_) {}
  }

  function isEnabled(id) {
    return !readOff().has(id);
  }

  function setEnabled(id, on) {
    const off = readOff();
    if (on) off.delete(id);
    else off.add(id);
    writeOff(off);
  }

  function validId(id) {
    return typeof id === "string" && /^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(id);
  }

  /** Return transitive dependency IDs for `id` in topological order (deps before target). */
  function transitiveDeps(id, visited = new Set(), out = []) {
    const meta = metas.get(id);
    if (!meta || visited.has(id)) return out;
    visited.add(id);
    for (const dep of meta.dependencies || []) {
      if (dep !== id && metas.has(dep)) {
        transitiveDeps(dep, visited, out);
        if (!out.includes(dep)) out.push(dep);
      }
    }
    return out;
  }

  /** Return transitive dependent IDs that require `id` (closest dependents first). */
  function transitiveDependents(id, visited = new Set(), out = []) {
    if (visited.has(id)) return out;
    visited.add(id);
    for (const [candidateId, meta] of metas) {
      if (candidateId === id) continue;
      if ((meta.dependencies || []).includes(id)) {
        transitiveDependents(candidateId, visited, out);
        if (!out.includes(candidateId)) out.push(candidateId);
      }
    }
    return out;
  }

  function reconcileDependencies() {
    const off = readOff();
    let changed = true;
    while (changed) {
      changed = false;
      for (const [id, meta] of metas) {
        if (off.has(id)) continue;
        const missingOrOff = (meta.dependencies || []).some(
          (dep) => !metas.has(dep) || off.has(dep)
        );
        if (missingOrOff) {
          off.add(id);
          changed = true;
        }
      }
    }
    writeOff(off);
  }

  function syncModuleCheckboxes() {
    const list = document.getElementById("emd-modules-list");
    if (!list) return;
    const off = readOff();
    list.querySelectorAll("input[data-module-id]").forEach((input) => {
      const id = input.dataset.moduleId;
      const enabled = !off.has(id);
      input.checked = enabled;
      const row = input.closest(".emd-mod-item");
      if (row) row.classList.toggle("is-enabled", enabled);
    });
  }

  function idsFromListing(html) {
    const ids = [];
    const re = /href="([A-Za-z0-9][^"/?#]*)\/"/g;
    let match;
    while ((match = re.exec(html))) {
      const id = match[1];
      if (id !== "." && id !== ".." && !ids.includes(id)) ids.push(id);
    }
    return ids;
  }

  async function discover() {
    /** @type {string[]} */
    const ids = [];
    function add(id) {
      if (id && !ids.includes(id)) ids.push(id);
    }

    const indexUrl = new URL("index.json", modulesRoot);
    const listing = await Promise.all([
      fetch(indexUrl, { cache: "no-store" })
        .then((res) => (res.ok ? res.json() : null))
        .catch(() => null),
      fetch(modulesRoot, { cache: "no-store" })
        .then((res) => (res.ok ? res.text() : ""))
        .catch(() => ""),
    ]);

    const index = listing[0];
    const listed = Array.isArray(index) ? index : index && index.modules;
    if (Array.isArray(listed)) listed.forEach((id) => add(String(id)));
    if (listing[1].includes("<a ") || listing[1].includes("<A ")) {
      idsFromListing(listing[1]).forEach(add);
    }

    const found = [];
    for (const id of ids) {
      if (!validId(id)) continue;
      const base = new URL(encodeURIComponent(id) + "/", modulesRoot);
      let json = null;
      try {
        const res = await fetch(new URL("module.json", base), { cache: "no-store" });
        if (res.ok) json = await res.json();
      } catch (_) {
        json = null;
      }
      if (!json || typeof json !== "object") continue;
      const main = typeof json.main === "string" && json.main ? json.main : "module.js";
      if (!/^[A-Za-z0-9._-]+$/.test(main)) continue;
      const dependencies = Array.isArray(json.dependencies)
        ? json.dependencies.filter((d) => validId(d) && d !== id)
        : [];
      const helpObj = json.help && typeof json.help === "object" ? json.help : null;
      const details = helpObj && Array.isArray(helpObj.details)
        ? helpObj.details.filter((s) => typeof s === "string" && s.trim())
        : Array.isArray(json.help)
          ? json.help.filter((s) => typeof s === "string" && s.trim())
          : [];
      const summary =
        helpObj && typeof helpObj.summary === "string" && helpObj.summary.trim()
          ? helpObj.summary.trim()
          : typeof json.description === "string"
            ? json.description.trim()
            : "";
      found.push({
        id,
        name: typeof json.name === "string" && json.name ? json.name : id,
        description: typeof json.description === "string" ? json.description : "",
        dependencies,
        help: { summary, details },
        main,
        base,
      });
    }
    return found;
  }

  function ensureModuleHelpPopover() {
    let pop = document.getElementById("emd-mod-help-pop");
    if (pop) return pop;
    pop = document.createElement("div");
    pop.id = "emd-mod-help-pop";
    pop.className = "emd-popover emd-help-pop emd-mod-help-pop";
    pop.setAttribute("role", "dialog");
    pop.setAttribute("aria-label", "Module help");
    pop.addEventListener("click", (e) => e.stopPropagation());
    document.body.appendChild(pop);
    return pop;
  }

  function closeModuleHelp() {
    const pop = document.getElementById("emd-mod-help-pop");
    if (!pop || !pop.classList.contains("is-open")) return;
    pop.classList.remove("is-open");
    pop.dataset.moduleId = "";
    window.dispatchEvent(new Event("emd:dialog-change"));
  }

  function openModuleHelp(meta) {
    const pop = ensureModuleHelpPopover();
    const sameOpen = pop.classList.contains("is-open") && pop.dataset.moduleId === meta.id;
    if (sameOpen) {
      closeModuleHelp();
      return;
    }
    pop.dataset.moduleId = meta.id;
    pop.replaceChildren();

    const head = document.createElement("div");
    head.className = "emd-mod-help-head";
    const title = document.createElement("h2");
    title.textContent = meta.name;
    const closeBtn = document.createElement("button");
    closeBtn.type = "button";
    closeBtn.className = "emd-mod-help-close";
    closeBtn.setAttribute("aria-label", "Close module help");
    closeBtn.textContent = "×";
    closeBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      closeModuleHelp();
    });
    head.append(title, closeBtn);
    pop.appendChild(head);

    const summaryText = (meta.help && meta.help.summary) || meta.description || "";
    if (summaryText) {
      const p = document.createElement("p");
      p.className = "emd-help-note";
      p.textContent = summaryText;
      pop.appendChild(p);
    }

    const reqNames = (meta.dependencies || []).map((dep) => {
      const m = metas.get(dep);
      return m ? m.name : dep;
    });
    const reqByNames = [...metas.values()]
      .filter((m) => (m.dependencies || []).includes(meta.id))
      .map((m) => m.name);

    if (reqNames.length || reqByNames.length) {
      const depBar = document.createElement("div");
      depBar.className = "emd-mod-help-deps";
      if (reqNames.length) {
        const span = document.createElement("span");
        span.className = "emd-mod-dep-pill";
        span.textContent = "Requires: " + reqNames.join(", ");
        depBar.appendChild(span);
      }
      if (reqByNames.length) {
        const span = document.createElement("span");
        span.className = "emd-mod-dep-pill";
        span.textContent = "Required by: " + reqByNames.join(", ");
        depBar.appendChild(span);
      }
      pop.appendChild(depBar);
    }

    const details = (meta.help && meta.help.details) || [];
    if (details.length) {
      const h3 = document.createElement("h3");
      h3.textContent = "What it does";
      pop.appendChild(h3);
      const ul = document.createElement("ul");
      for (const line of details) {
        const li = document.createElement("li");
        li.textContent = line;
        ul.appendChild(li);
      }
      pop.appendChild(ul);
    }

    const settingsPop = document.getElementById("emd-settings-pop");
    if (settingsPop) {
      const rect = settingsPop.getBoundingClientRect();
      const leftPx = rect.right + 12;
      if (leftPx + 360 <= window.innerWidth) {
        pop.style.left = Math.round(leftPx) + "px";
      } else {
        pop.style.left = "10px";
      }
      pop.style.top = Math.round(Math.max(44, rect.top)) + "px";
    }

    pop.classList.add("is-open");
    window.dispatchEvent(new Event("emd:dialog-change"));
  }

  function toggleModuleWithDeps(id, on) {
    const meta = metas.get(id);
    if (!meta) return;
    if (on) {
      const deps = transitiveDeps(id);
      for (const depId of deps) {
        setEnabled(depId, true);
        const depMeta = metas.get(depId);
        if (depMeta) loadAndInstall(depMeta);
      }
      setEnabled(id, true);
      syncModuleCheckboxes();
      loadAndInstall(meta);
    } else {
      const dependents = transitiveDependents(id);
      for (const depId of dependents) {
        setEnabled(depId, false);
        deactivate(depId);
      }
      setEnabled(id, false);
      syncModuleCheckboxes();
      deactivate(id);
    }
  }

  function ensureFieldset(pop) {
    let fieldset = document.getElementById("emd-modules-fieldset");
    if (fieldset) return fieldset;
    fieldset = document.createElement("fieldset");
    fieldset.id = "emd-modules-fieldset";
    fieldset.className = "emd-settings-fieldset";
    const legend = document.createElement("legend");
    legend.textContent = "Modules";
    const list = document.createElement("div");
    list.id = "emd-modules-list";
    fieldset.append(legend, list);
    fieldset.addEventListener("change", (event) => {
      const input = event.target.closest("input[data-module-id]");
      if (!input) return;
      toggleModuleWithDeps(input.dataset.moduleId, input.checked);
    });
    pop.appendChild(fieldset);
    return fieldset;
  }

  function render(found) {
    const pop = document.getElementById("emd-settings-pop");
    if (!pop) return;
    ensureFieldset(pop);
    const list = document.getElementById("emd-modules-list");
    list.replaceChildren();
    metas.clear();
    for (const meta of found) metas.set(meta.id, meta);
    reconcileDependencies();
    if (!found.length) {
      const empty = document.createElement("p");
      empty.className = "emd-modules-empty";
      empty.textContent = "No modules in the modules directory.";
      list.appendChild(empty);
      return;
    }
    for (const meta of found) {
      const enabled = isEnabled(meta.id);
      const item = document.createElement("div");
      item.className = "emd-mod-item" + (enabled ? " is-enabled" : "");

      const head = document.createElement("div");
      head.className = "emd-mod-row-head";

      const label = document.createElement("label");
      label.className = "emd-settings-check emd-mod-check";
      const input = document.createElement("input");
      input.type = "checkbox";
      input.dataset.moduleId = meta.id;
      input.checked = enabled;
      const nameSpan = document.createElement("span");
      nameSpan.className = "emd-mod-name";
      nameSpan.textContent = meta.name;
      label.append(input, nameSpan);

      if (meta.dependencies && meta.dependencies.length) {
        const depBadge = document.createElement("span");
        depBadge.className = "emd-mod-dep";
        const depNames = meta.dependencies.map((d) => (metas.get(d) ? metas.get(d).name : d));
        depBadge.textContent = "Requires " + depNames.join(", ");
        label.appendChild(depBadge);
      }

      const helpBtn = document.createElement("button");
      helpBtn.type = "button";
      helpBtn.className = "emd-mod-help-btn";
      helpBtn.setAttribute("aria-label", "What " + meta.name + " does");
      helpBtn.dataset.tooltip = "What " + meta.name + " does";
      helpBtn.title = "What " + meta.name + " does";
      helpBtn.textContent = "?";
      helpBtn.addEventListener("click", (e) => {
        e.preventDefault();
        e.stopPropagation();
        openModuleHelp(meta);
      });

      head.append(label, helpBtn);
      item.appendChild(head);

      if (meta.description) {
        const desc = document.createElement("div");
        desc.className = "emd-mod-desc";
        desc.textContent = meta.description;
        item.appendChild(desc);
      }
      list.appendChild(item);
    }
  }

  function depsReady(id) {
    const meta = metas.get(id);
    if (!meta) return true;
    return (meta.dependencies || []).every((dep) => active.has(dep));
  }

  function activateReadyDependents(depId) {
    for (const [id, mod] of registered) {
      if (active.has(id) || !isEnabled(id)) continue;
      const meta = metas.get(id);
      if (meta && (meta.dependencies || []).includes(depId) && depsReady(id)) {
        activate(mod);
      }
    }
  }

  function activate(mod) {
    if (active.has(mod.id)) return;
    if (!depsReady(mod.id)) return;
    const root = document.querySelector("main.emd");
    if (!root) return;
    mod.install({ root });
    active.add(mod.id);
    activateReadyDependents(mod.id);
  }

  function deactivate(id) {
    const dependents = transitiveDependents(id);
    for (const depId of dependents) {
      if (active.has(depId)) {
        const depMod = registered.get(depId);
        if (depMod && typeof depMod.uninstall === "function") depMod.uninstall();
        active.delete(depId);
      }
    }
    const mod = registered.get(id);
    if (mod && active.has(id) && typeof mod.uninstall === "function") {
      mod.uninstall();
    }
    active.delete(id);
  }

  function loadAndInstall(meta) {
    if (!isEnabled(meta.id)) return;
    for (const depId of transitiveDeps(meta.id)) {
      const depMeta = metas.get(depId);
      if (depMeta && isEnabled(depId)) loadAndInstall(depMeta);
    }
    const existing = registered.get(meta.id);
    if (existing) {
      activate(existing);
      return;
    }
    if (loading.has(meta.id)) return;
    loading.add(meta.id);
    const script = document.createElement("script");
    const modUrl = new URL(meta.main, meta.base);
    if (!modUrl.search) modUrl.searchParams.set("v", "mod3");
    script.src = modUrl.href;
    script.dataset.emdModule = meta.id;
    script.onload = () => {
      loading.delete(meta.id);
      const mod = registered.get(meta.id);
      if (mod && isEnabled(meta.id)) activate(mod);
    };
    script.onerror = () => {
      loading.delete(meta.id);
    };
    document.body.appendChild(script);
  }

  window.emdModules = {
    /**
     * @param {{ id: string, install: Function, uninstall?: Function }} mod
     */
    register(mod) {
      if (!mod || typeof mod.id !== "string" || typeof mod.install !== "function") return;
      registered.set(mod.id, mod);
      if (isEnabled(mod.id)) activate(mod);
    },
    rebind() {
      const root = document.querySelector("main.emd");
      if (!root) return;
      for (const id of [...active]) {
        deactivate(id);
      }
      for (const [id, mod] of registered) {
        if (isEnabled(id)) activate(mod);
      }
    },
    isEnabled,
    getMetas() {
      return [...metas.values()];
    },
    openModuleHelp(id) {
      const meta = metas.get(id);
      if (meta) openModuleHelp(meta);
    },
    closeModuleHelp,
    refresh,
  };

  function whenSettings(done) {
    const pop = document.getElementById("emd-settings-pop");
    if (pop) {
      done(pop);
      return;
    }
    const observer = new MutationObserver(() => {
      const found = document.getElementById("emd-settings-pop");
      if (!found) return;
      observer.disconnect();
      done(found);
    });
    observer.observe(document.documentElement, { childList: true, subtree: true });
  }

  async function refresh() {
    const token = ++scan;
    const found = await discover();
    if (token !== scan) return;
    render(found);
    for (const meta of found) {
      if (isEnabled(meta.id)) loadAndInstall(meta);
    }
  }

  whenSettings(() => {
    refresh();
    const button = document.getElementById("emd-settings-btn");
    if (button) {
      button.addEventListener("click", () => {
        refresh();
      });
    }
  });
  window.addEventListener("emd:settings-mounted", () => {
    refresh();
  });
})();
