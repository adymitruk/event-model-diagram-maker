const fs = require("fs");
const path = require("path");

const srcRoot = path.resolve(__dirname, "..", "..", "diagram");
const dstRoot = path.resolve(__dirname, "..", "renderer", "diagram");

const files = [
  "diagram.css",
  "builder.js",
  "connectors.js",
  "settings.js",
  "ast.js",
  "modules.js",
  "compile.js",
];

const dirs = ["arrows", "fonts"];

fs.mkdirSync(dstRoot, { recursive: true });

for (const file of files) {
  const src = path.join(srcRoot, file);
  const dst = path.join(dstRoot, file);
  if (fs.existsSync(src)) {
    fs.copyFileSync(src, dst);
  }
}

for (const dir of dirs) {
  const srcDir = path.join(srcRoot, dir);
  const dstDir = path.join(dstRoot, dir);
  if (!fs.existsSync(srcDir)) continue;
  fs.mkdirSync(dstDir, { recursive: true });
  for (const entry of fs.readdirSync(srcDir)) {
    const src = path.join(srcDir, entry);
    const dst = path.join(dstDir, entry);
    if (fs.statSync(src).isFile()) {
      fs.copyFileSync(src, dst);
    }
  }
}

console.log("Synced diagram assets -> app/renderer/diagram");
