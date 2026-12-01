#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { compileHtml } = require("./compile.js");

const args = process.argv.slice(2);
if (!args.length || args.includes("-h") || args.includes("--help")) {
  console.error("Usage: node diagram/compile-cli.mjs <input-EMD.md> [output.emd.html] [--diagram-base=../../diagram/]");
  process.exit(args.length ? 0 : 1);
}

let inputPath = "";
let outputPath = "";
let diagramBase = "../../diagram/";

for (const arg of args) {
  if (arg.startsWith("--diagram-base=")) {
    diagramBase = arg.slice("--diagram-base=".length);
  } else if (!inputPath) {
    inputPath = arg;
  } else if (!outputPath) {
    outputPath = arg;
  }
}

const md = fs.readFileSync(path.resolve(inputPath), "utf8");
const html = compileHtml(md, { diagramBase });

if (outputPath) {
  const absOut = path.resolve(outputPath);
  fs.mkdirSync(path.dirname(absOut), { recursive: true });
  fs.writeFileSync(absOut, html, "utf8");
  console.error(`Compiled ${inputPath} -> ${outputPath}`);
} else {
  process.stdout.write(html);
}
