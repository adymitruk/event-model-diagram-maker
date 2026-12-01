(function () {
  // Discover repo-root modules/ relative to app/renderer/index.html.
  window.emdModulesRoot = new URL("../../modules/", location.href).href;

  const host = document.getElementById("board-host");
  const menu = document.getElementById("side-menu");
  const backdrop = document.getElementById("menu-backdrop");
  const toggle = document.getElementById("menu-toggle");
  const closeBtn = document.getElementById("menu-close");
  const fileLabel = document.getElementById("file-label");
  const btnNew = document.getElementById("btn-new");
  const btnLoad = document.getElementById("btn-load");
  const btnImportMd = document.getElementById("btn-import-md");
  const btnSave = document.getElementById("btn-save");
  const btnSaveAs = document.getElementById("btn-save-as");
  const btnExportAst = document.getElementById("btn-export-ast");

  function setMenuOpen(open) {
    menu.classList.toggle("open", open);
    menu.setAttribute("aria-hidden", open ? "false" : "true");
    toggle.setAttribute("aria-expanded", open ? "true" : "false");
    backdrop.hidden = !open;
  }

  function currentSavePayload() {
    let html = "";
    if (window.emd && typeof window.emd.getBoardHtml === "function") {
      const clean = window.emd.getBoardHtml();
      if (clean) html = clean + "\n";
    }
    if (!html) {
      const board = host.querySelector("main.emd");
      if (board) {
        const clone = board.cloneNode(true);
        clone.classList.remove("emd-editing");
        if (window.emdEdit && typeof window.emdEdit.stripEditChrome === "function") {
          const inner = clone.querySelector(".board");
          if (inner) window.emdEdit.stripEditChrome(inner);
        }
        clone.querySelectorAll(".emd-corner-tools, .emd-popover, #emd-history-btn, #emd-history-pop, #emd-edit-help-pop").forEach((el) => el.remove());
        html = clone.outerHTML + "\n";
      }
    }
    const edit = window.emdEdit;
    const head = edit && edit.currentHead ? edit.currentHead() : null;
    const events =
      head && Array.isArray(head.events) && edit.canUsePureEvents && edit.canUsePureEvents()
        ? head.events.slice(0, edit.session.cursor)
        : null;
    const historyFile = edit && edit.historyFile ? edit.historyFile() : null;
    const wfl = host.querySelector(".wfl > span");
    const title = (wfl && wfl.textContent.trim()) || "EMD";
    return { html, events, historyFile, title };
  }

  function loadIntoEditOrHost(html, events, name, openEditor) {
    const edit = window.emdEdit;
    if (events && window.emdBuilder) {
      if (edit && edit.session && edit.session.history) {
        if (edit.session.draft) edit.endDraft(false);
        const branch = {
          id: "h" + Date.now().toString(36),
          name: name || "Board",
          baseHtml: edit.EMPTY_BOARD_HTML,
          events,
        };
        edit.session.history.heads.push(branch);
        edit.session.history.headId = branch.id;
        edit.showStep(events.length);
        if (openEditor) edit.setEditing(true);
        return;
      }
      const empty = window.emdBuilder.renderStateToBoardHtml(window.emdBuilder.createEmptyState());
      mountBoard(empty);
      const live = host.querySelector("main.emd");
      if (live) window.emdBuilder.renderEventsToRoot(live, events);
      return;
    }
    mountBoard(html);
    if (edit && edit.session && edit.session.history) {
      const live = host.querySelector("main.emd");
      if (live) {
        const branch = {
          id: "h" + Date.now().toString(36),
          name: name || "Board",
          baseHtml: live.outerHTML,
          events: [],
        };
        edit.session.history.heads.push(branch);
        edit.session.history.headId = branch.id;
        edit.session.cursor = 0;
        edit.rebindRoot();
        edit.persistHistory();
        edit.syncHistoryUi();
        if (openEditor) edit.setEditing(true);
      }
    }
  }

  function mountBoard(html) {
    const doc = new DOMParser().parseFromString(html, "text/html");
    const board = doc.querySelector("main.emd");
    host.replaceChildren();
    if (board) {
      const imported = document.importNode(board, true);
      if (!imported.hasAttribute("data-joins")) imported.setAttribute("data-joins", "");
      host.appendChild(imported);
      if (window.emdBuilder && typeof window.emdBuilder.reconcileCorridors === "function") {
        window.emdBuilder.reconcileCorridors(imported);
      }
      if (window.emdSettings && typeof window.emdSettings.mount === "function") {
        window.emdSettings.mount();
      }
      if (window.emdConnectors && typeof window.emdConnectors.bind === "function") {
        window.emdConnectors.bind(imported);
      }
      if (window.emdModules && typeof window.emdModules.rebind === "function") {
        window.emdModules.rebind();
      }
    } else {
      const fallback = document.createElement("p");
      fallback.style.padding = "2rem";
      fallback.textContent = "This .emd file has no <main class=\"emd\"> board.";
      host.appendChild(fallback);
    }
  }

  function setFileLabel(payload) {
    if (payload.path) {
      fileLabel.textContent = payload.path;
    } else if (payload.title) {
      fileLabel.textContent = `${payload.title}`;
    } else {
      fileLabel.textContent = "No file";
    }
  }

  toggle.addEventListener("click", () => setMenuOpen(!menu.classList.contains("open")));
  closeBtn.addEventListener("click", () => setMenuOpen(false));
  backdrop.addEventListener("click", () => setMenuOpen(false));

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") setMenuOpen(false);
  });

  if (btnNew) {
    btnNew.addEventListener("click", async () => {
      setMenuOpen(false);
      await window.emdApi.newBlank();
    });
  }

  btnLoad.addEventListener("click", async () => {
    setMenuOpen(false);
    await window.emdApi.open();
  });

  if (btnImportMd) {
    btnImportMd.addEventListener("click", async () => {
      setMenuOpen(false);
      await window.emdApi.importMd();
    });
  }

  btnSave.addEventListener("click", async () => {
    setMenuOpen(false);
    const result = await window.emdApi.save(currentSavePayload());
    if (result.ok && result.path) fileLabel.textContent = result.path;
  });

  btnSaveAs.addEventListener("click", async () => {
    setMenuOpen(false);
    const result = await window.emdApi.saveAs(currentSavePayload());
    if (result.ok && result.path) fileLabel.textContent = result.path;
  });

  if (btnExportAst) {
    btnExportAst.addEventListener("click", async () => {
      setMenuOpen(false);
      const md = window.emdAst && typeof window.emdAst.toMarkdown === "function"
        ? window.emdAst.toMarkdown(host.querySelector("main.emd"))
        : "";
      if (md) await window.emdApi.exportAst(md, "EMD.md");
    });
  }

  window.emdApi.onLoaded((payload) => {
    if (payload.kind === "blank") {
      loadIntoEditOrHost(payload.html, [], "Blank", true);
    } else if (payload.kind === "md") {
      const toEvents =
        (window.emdCompile && window.emdCompile.emdToEvents) ||
        (window.emdBuilder && window.emdBuilder.emdToEvents);
      if (typeof toEvents === "function") {
        const events = toEvents(payload.markdown || "");
        loadIntoEditOrHost("", events, payload.title || "Imported EMD", false);
      }
    } else if (payload.kind === "json") {
      try {
        const parsed = JSON.parse(payload.html || "null");
        if (window.emdEdit && window.emdEdit.applyHistoryFile && window.emdEdit.applyHistoryFile(parsed)) {
          setFileLabel(payload);
          return;
        }
        const events = Array.isArray(parsed) ? parsed : parsed && Array.isArray(parsed.events) ? parsed.events : null;
        if (events) loadIntoEditOrHost("", events, payload.title, false);
      } catch (_) {}
    } else {
      const doc = new DOMParser().parseFromString(payload.html || "", "text/html");
      const embedded = doc.getElementById("emd-events");
      let events = null;
      if (embedded && embedded.textContent.trim()) {
        try {
          const parsed = JSON.parse(embedded.textContent);
          if (Array.isArray(parsed) && parsed.length) events = parsed;
        } catch (_) {}
      }
      loadIntoEditOrHost(payload.html, events, payload.title, false);
    }
    setFileLabel(payload);
  });
})();
