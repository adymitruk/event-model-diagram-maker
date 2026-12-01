const { app, BrowserWindow, dialog, ipcMain } = require("electron");
const fs = require("fs");
const path = require("path");

const EXAMPLE = path.join(__dirname, "examples", "bike-rental.emd");

/** @type {BrowserWindow | null} */
let win = null;
/** @type {string | null} */
let currentPath = null;

function createWindow() {
  win = new BrowserWindow({
    width: 1280,
    height: 800,
    minWidth: 720,
    minHeight: 480,
    title: "EMD",
    webPreferences: {
      preload: path.join(__dirname, "preload.js"),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
    },
  });

  win.loadFile(path.join(__dirname, "renderer", "index.html"));

  win.webContents.once("did-finish-load", () => {
    loadPath(EXAMPLE, { markAsExample: true });
  });
}

const EMPTY_BOARD_HTML =
  '<main class="emd" style="--slices: 0" data-joins="">\n' +
  '  <div class="sheet">\n' +
  '  <div class="board">\n' +
  '    <div class="cell lane emd-corner"></div>\n' +
  "  </div>\n" +
  "  </div>\n" +
  "</main>\n";

/**
 * @param {string} filePath
 * @param {{ markAsExample?: boolean }} [opts]
 */
function loadPath(filePath, opts = {}) {
  if (!win) return;
  const raw = fs.readFileSync(filePath, "utf8");
  currentPath = opts.markAsExample ? null : filePath;
  win.webContents.send("emd:loaded", {
    kind: filePath.endsWith(".json") ? "json" : "html",
    html: raw,
    path: currentPath,
    title: path.basename(filePath),
  });
  win.setTitle(currentPath ? `EMD — ${path.basename(currentPath)}` : "EMD — bike-rental.emd (example)");
}

function wrapStandaloneHtml(payload, targetPath) {
  const obj = typeof payload === "string" ? { html: payload } : payload || {};
  const hasPureEvents = Array.isArray(obj.events) && obj.events.length > 0 && !obj.events.some((e) => e.type === "BoardSnapshotRecorded");
  const trimmed = hasPureEvents ? EMPTY_BOARD_HTML.trim() : String(obj.html || "").trim();
  const eventsTag = hasPureEvents
    ? '<script type="application/json" id="emd-events">' +
      JSON.stringify(obj.events).replace(/<\/script>/gi, "<\\/script>") +
      "</script>\n"
    : "";

  if (fs.existsSync(targetPath) && !hasPureEvents) {
    const existing = fs.readFileSync(targetPath, "utf8");
    const updated = existing.replace(/<main\b[^>]*class=["'][^"']*\bemd\b[^"']*["'][^>]*>[\s\S]*?<\/main>/i, trimmed);
    if (updated !== existing) return updated;
  }
  const titleText =
    obj.title ||
    (() => {
      const m = String(obj.html || "").match(/<div class="cell wfl"[^>]*><span>([^<]+)<\/span>/i);
      return m ? m[1].trim() : path.basename(targetPath, ".emd.html");
    })();
  return (
    "<!DOCTYPE html>\n" +
    '<html lang="en">\n' +
    "<head>\n" +
    '  <meta charset="utf-8">\n' +
    `  <title>${titleText}</title>\n` +
    '  <link rel="stylesheet" href="../../diagram/diagram.css">\n' +
    "</head>\n" +
    "<body>\n" +
    trimmed + "\n" +
    eventsTag +
    '<script src="../../diagram/builder.js"></script>\n' +
    '<script src="../../diagram/connectors.js"></script>\n' +
    '<script src="../../diagram/settings.js"></script>\n' +
    '<script src="../../diagram/modules.js"></script>\n' +
    "</body>\n" +
    "</html>\n"
  );
}

function writeBoardFile(target, payload) {
  const obj = typeof payload === "string" ? { html: payload } : payload || {};
  let out;
  if (target.endsWith(".json")) {
    out = JSON.stringify(obj.historyFile || { version: 2, history: { heads: [{ id: "h1", name: obj.title || "EMD", baseHtml: EMPTY_BOARD_HTML, events: obj.events || [] }], headId: "h1" } }, null, 2);
  } else if (target.endsWith(".emd.html") || target.endsWith(".html")) {
    out = wrapStandaloneHtml(obj, target);
  } else {
    out = String(obj.html || "");
  }
  fs.writeFileSync(target, out, "utf8");
}

ipcMain.handle("emd:new-blank", async () => {
  if (!win) return { ok: false };
  currentPath = null;
  win.webContents.send("emd:loaded", {
    kind: "blank",
    html: EMPTY_BOARD_HTML,
    path: null,
    title: "Untitled",
  });
  win.setTitle("EMD — Untitled");
  return { ok: true };
});

ipcMain.handle("emd:import-md", async () => {
  if (!win) return { ok: false };
  const { canceled, filePaths } = await dialog.showOpenDialog(win, {
    title: "Import EMD.md",
    filters: [
      { name: "EMD Markdown", extensions: ["md"] },
    ],
    properties: ["openFile"],
  });
  if (canceled || !filePaths[0]) return { ok: false };
  const md = fs.readFileSync(filePaths[0], "utf8");
  currentPath = null;
  win.webContents.send("emd:loaded", {
    kind: "md",
    markdown: md,
    path: null,
    title: path.basename(filePaths[0]),
  });
  win.setTitle(`EMD — ${path.basename(filePaths[0])}`);
  return { ok: true };
});

ipcMain.handle("emd:export-ast", async (_event, markdown, defaultName) => {
  if (!win) return { ok: false };
  const { canceled, filePath } = await dialog.showSaveDialog(win, {
    title: "Export EMD.md (AST)",
    defaultPath: defaultName || "EMD.md",
    filters: [{ name: "Markdown", extensions: ["md"] }],
  });
  if (canceled || !filePath) return { ok: false };
  fs.writeFileSync(filePath, String(markdown || ""), "utf8");
  return { ok: true, path: filePath };
});

ipcMain.handle("emd:open", async () => {
  if (!win) return { ok: false };
  const { canceled, filePaths } = await dialog.showOpenDialog(win, {
    title: "Load event model",
    filters: [
      { name: "Event model", extensions: ["emd", "html", "json"] },
    ],
    properties: ["openFile"],
  });
  if (canceled || !filePaths[0]) return { ok: false };
  loadPath(filePaths[0]);
  return { ok: true, path: filePaths[0] };
});

ipcMain.handle("emd:save", async (_event, payload) => {
  if (!win) return { ok: false };
  let target = currentPath;
  if (!target) {
    const { canceled, filePath } = await dialog.showSaveDialog(win, {
      title: "Save event model",
      defaultPath: "diagram.emd.html",
      filters: [
        { name: "Standalone HTML board", extensions: ["emd.html", "html"] },
        { name: "Event model fragment", extensions: ["emd"] },
        { name: "Event history JSON", extensions: ["json"] },
      ],
    });
    if (canceled || !filePath) return { ok: false };
    target =
      filePath.endsWith(".emd") || filePath.endsWith(".html") || filePath.endsWith(".json")
        ? filePath
        : `${filePath}.emd.html`;
  }
  writeBoardFile(target, payload);
  currentPath = target;
  win.setTitle(`EMD — ${path.basename(currentPath)}`);
  return { ok: true, path: currentPath };
});

ipcMain.handle("emd:save-as", async (_event, payload) => {
  if (!win) return { ok: false };
  const { canceled, filePath } = await dialog.showSaveDialog(win, {
    title: "Save event model as",
    defaultPath: currentPath ? path.basename(currentPath) : "diagram.emd.html",
    filters: [
      { name: "Standalone HTML board", extensions: ["emd.html", "html"] },
      { name: "Event model fragment", extensions: ["emd"] },
      { name: "Event history JSON", extensions: ["json"] },
    ],
  });
  if (canceled || !filePath) return { ok: false };
  const target =
    filePath.endsWith(".emd") || filePath.endsWith(".html") || filePath.endsWith(".json")
      ? filePath
      : `${filePath}.emd.html`;
  writeBoardFile(target, payload);
  currentPath = target;
  win.setTitle(`EMD — ${path.basename(currentPath)}`);
  return { ok: true, path: currentPath };
});

ipcMain.handle("emd:current-path", () => currentPath);

app.whenReady().then(createWindow);

app.on("window-all-closed", () => {
  if (process.platform !== "darwin") app.quit();
});

app.on("activate", () => {
  if (BrowserWindow.getAllWindows().length === 0) createWindow();
});
