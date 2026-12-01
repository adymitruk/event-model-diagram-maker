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

/**
 * @param {string} filePath
 * @param {{ markAsExample?: boolean }} [opts]
 */
function loadPath(filePath, opts = {}) {
  if (!win) return;
  const html = fs.readFileSync(filePath, "utf8");
  currentPath = opts.markAsExample ? null : filePath;
  win.webContents.send("emd:loaded", {
    html,
    path: currentPath,
    title: path.basename(filePath),
  });
  win.setTitle(currentPath ? `EMD — ${path.basename(currentPath)}` : "EMD — bike-rental.emd (example)");
}

function wrapStandaloneHtml(mainHtml, targetPath) {
  const trimmed = String(mainHtml || "").trim();
  if (fs.existsSync(targetPath)) {
    const existing = fs.readFileSync(targetPath, "utf8");
    const updated = existing.replace(/<main\b[^>]*class=["'][^"']*\bemd\b[^"']*["'][^>]*>[\s\S]*?<\/main>/i, trimmed);
    if (updated !== existing) return updated;
  }
  const titleMatch = trimmed.match(/<div class="cell wfl"[^>]*><span>([^<]+)<\/span>/i);
  const title = titleMatch ? titleMatch[1].trim() : path.basename(targetPath, ".emd.html");
  return (
    "<!DOCTYPE html>\n" +
    '<html lang="en">\n' +
    "<head>\n" +
    '  <meta charset="utf-8">\n' +
    `  <title>${title}</title>\n` +
    '  <link rel="stylesheet" href="../../diagram/diagram.css">\n' +
    "</head>\n" +
    "<body>\n" +
    trimmed + "\n" +
    '<script src="../../diagram/connectors.js"></script>\n' +
    '<script src="../../diagram/settings.js"></script>\n' +
    '<script src="../../diagram/modules.js"></script>\n' +
    "</body>\n" +
    "</html>\n"
  );
}

function writeBoardFile(target, html) {
  const out = target.endsWith(".emd.html") || target.endsWith(".html")
    ? wrapStandaloneHtml(html, target)
    : html;
  fs.writeFileSync(target, out, "utf8");
}

ipcMain.handle("emd:open", async () => {
  if (!win) return { ok: false };
  const { canceled, filePaths } = await dialog.showOpenDialog(win, {
    title: "Load event model",
    filters: [
      { name: "Event model", extensions: ["emd", "html"] },
    ],
    properties: ["openFile"],
  });
  if (canceled || !filePaths[0]) return { ok: false };
  loadPath(filePaths[0]);
  return { ok: true, path: filePaths[0] };
});

ipcMain.handle("emd:save", async (_event, html) => {
  if (!win) return { ok: false };
  let target = currentPath;
  if (!target) {
    const { canceled, filePath } = await dialog.showSaveDialog(win, {
      title: "Save event model",
      defaultPath: "diagram.emd",
      filters: [
        { name: "Event model", extensions: ["emd"] },
        { name: "Standalone HTML board", extensions: ["emd.html", "html"] },
      ],
    });
    if (canceled || !filePath) return { ok: false };
    target = filePath.endsWith(".emd") || filePath.endsWith(".html") ? filePath : `${filePath}.emd`;
  }
  writeBoardFile(target, html);
  currentPath = target;
  win.setTitle(`EMD — ${path.basename(currentPath)}`);
  return { ok: true, path: currentPath };
});

ipcMain.handle("emd:save-as", async (_event, html) => {
  if (!win) return { ok: false };
  const { canceled, filePath } = await dialog.showSaveDialog(win, {
    title: "Save event model as",
    defaultPath: currentPath ? path.basename(currentPath) : "diagram.emd",
    filters: [
      { name: "Event model", extensions: ["emd"] },
      { name: "Standalone HTML board", extensions: ["emd.html", "html"] },
    ],
  });
  if (canceled || !filePath) return { ok: false };
  const target = filePath.endsWith(".emd") || filePath.endsWith(".html") ? filePath : `${filePath}.emd`;
  writeBoardFile(target, html);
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
