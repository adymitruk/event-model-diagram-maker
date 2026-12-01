const { contextBridge, ipcRenderer } = require("electron");

contextBridge.exposeInMainWorld("emdApi", {
  newBlank: () => ipcRenderer.invoke("emd:new-blank"),
  open: () => ipcRenderer.invoke("emd:open"),
  importMd: () => ipcRenderer.invoke("emd:import-md"),
  save: (payload) => ipcRenderer.invoke("emd:save", payload),
  saveAs: (payload) => ipcRenderer.invoke("emd:save-as", payload),
  exportAst: (markdown, defaultName) => ipcRenderer.invoke("emd:export-ast", markdown, defaultName),
  currentPath: () => ipcRenderer.invoke("emd:current-path"),
  onLoaded: (handler) => {
    ipcRenderer.on("emd:loaded", (_event, payload) => handler(payload));
  },
});
