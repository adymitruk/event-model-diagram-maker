import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

import {
  listWorkflows,
  listSlices,
  listUsers,
  listServices,
  listCards,
  listJoins,
  getAst,
} from "../modules/mcp/board-parser.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..");
const require = createRequire(import.meta.url);
const { parseEmd, compileHtml, emdToEvents } = require(path.join(repoRoot, "diagram", "compile.js"));

test("compile.js compiles illustrations/EMD.md into a complete 5-slice board", () => {
  const md = fs.readFileSync(path.join(repoRoot, "projects", "illustrations", "EMD.md"), "utf8");
  const html = compileHtml(md);

  const wfls = listWorkflows(html);
  assert.equal(wfls.length, 1);
  assert.equal(wfls[0].goal, "Finish a todo");
  assert.equal(wfls[0].start, 1);
  assert.equal(wfls[0].end, 5);

  const slices = listSlices(html);
  assert.deepEqual(
    slices.map((s) => s.type),
    ["COM", "RMO", "COM", "RMO", "RMO"]
  );

  assert.deepEqual(listUsers(html), [{ name: "Alex (Owner)", lane: "alex" }]);
  assert.deepEqual(listServices(html), [{ name: "Todos", lane: "todos" }]);

  const joins = listJoins(html);
  assert.equal(joins.length, 5);
  assert.ok(joins.every((j) => j.fromKind === "EVT" && j.toKind === "RMO"));

  const coms = listCards(html, { kind: "COM" });
  assert.equal(coms.length, 2);
  assert.equal(coms[0].title, "Add Todo");
  assert.deepEqual(coms[0].props, [
    { name: "todoId", value: "T-1" },
    { name: "title", value: "Buy milk" },
  ]);

  const roundTripAst = getAst(html);
  assert.match(roundTripAst, /# EMD: Illustrations — Chapter 1/);
  assert.match(roundTripAst, /WFL1 Finish a todo: SLC1–SLC5/);
});

test("compile.js compiles unconference-organizer/EMD.md (53 slices, 82 joins)", () => {
  const md = fs.readFileSync(
    path.join(repoRoot, "projects", "unconference-organizer", "EMD.md"),
    "utf8"
  );
  const parsed = parseEmd(md);
  assert.equal(parsed.slices, 53);
  assert.equal(parsed.wfls.length, 7);
  assert.equal(parsed.usrs.length, 4);
  assert.equal(parsed.svcs.length, 1);

  const html = compileHtml(md);
  assert.equal(listSlices(html).length, 53);
  assert.equal(listWorkflows(html).length, 7);
  assert.equal(listUsers(html).length, 4);
  assert.equal(listServices(html).length, 1);
  assert.equal(listJoins(html).length, 82);

  const errs = listCards(html, { kind: "ERR" });
  assert.equal(errs.length, 1);
  assert.equal(errs[0].title, "Name Required");
});

test("diagram/ast.js clones root before stripping edit chrome and exposes window.emd API", () => {
  const astSource = fs.readFileSync(path.join(repoRoot, "diagram", "ast.js"), "utf8");

  function makeStubEl(tag, classes = []) {
    const cls = new Set(classes);
    return {
      tagName: tag.toUpperCase(),
      isConnected: true,
      children: [],
      childNodes: [],
      attributes: [],
      style: { getPropertyValue: () => "0" },
      classList: {
        contains: (c) => cls.has(c),
        add: (c) => cls.add(c),
        remove: (c) => cls.delete(c),
      },
      getAttribute: () => "",
      hasAttribute: () => false,
      querySelector: () => null,
      querySelectorAll: () => [],
      remove() {},
      cloneNode() {
        const cloned = makeStubEl(tag, [...cls]);
        cloned.isClone = true;
        cloned._board = makeStubEl("div", ["board"]);
        cloned._board.isClone = true;
        cloned.querySelector = (sel) => (sel === ".board" ? cloned._board : null);
        return cloned;
      },
      outerHTML: "<main class=\"emd\"></main>",
    };
  }

  const liveRoot = makeStubEl("main", ["emd", "emd-editing"]);
  const liveBoard = makeStubEl("div", ["board"]);
  liveRoot.querySelector = (sel) => (sel === ".board" ? liveBoard : null);

  const strippedBoards = [];
  const win = {
    emdEdit: {
      stripEditChrome(board) {
        strippedBoards.push(board);
      },
    },
  };

  const doc = {
    querySelector: (sel) => (sel === "main.emd" ? liveRoot : null),
    querySelectorAll: () => [],
    getElementById: () => null,
    createElement: () => makeStubEl("style"),
    documentElement: makeStubEl("html"),
    head: { appendChild() {} },
    body: { appendChild() {} },
  };

  const ctx = vm.createContext({
    window: win,
    document: doc,
    getComputedStyle: () => ({ getPropertyValue: () => "0" }),
    MutationObserver: class {
      observe() {}
      disconnect() {}
    },
    Blob: class {},
    URL: { createObjectURL: () => "blob:1", revokeObjectURL() {} },
    CSS: { escape: (s) => s },
    setTimeout,
  });

  vm.runInContext(astSource, ctx);

  const md = win.emdAst.download({ download: false });
  assert.match(md, /^# EMD:/);
  assert.equal(liveRoot.classList.contains("emd-editing"), true);
  assert.equal(strippedBoards.length, 1);
  assert.equal(strippedBoards[0].isClone, true);
  assert.notEqual(strippedBoards[0], liveBoard);

  assert.equal(typeof win.emd.getAst, "function");
  assert.equal(typeof win.emd.getBoardHtml, "function");
  assert.equal(typeof win.emd.listWorkflows, "function");
  assert.equal(typeof win.emd.listSlices, "function");
  assert.equal(typeof win.emd.listUsers, "function");
  assert.equal(typeof win.emd.listServices, "function");
  assert.equal(typeof win.emd.listCards, "function");
  assert.equal(typeof win.emd.listJoins, "function");
});

test("compile.js emits JoinAdded progressively right after each target RMO/SCR/PRO is added", () => {
  const md = fs.readFileSync(
    path.join(repoRoot, "projects", "unconference-organizer", "EMD.md"),
    "utf8"
  );
  const events = emdToEvents(md);
  const joinIndicesByTarget = new Map();
  const cardAddedIdx = new Map();

  events.forEach((ev, idx) => {
    if (ev.type === "CardAdded") {
      cardAddedIdx.set(ev.id, idx);
    } else if (ev.type === "JoinAdded") {
      assert.ok(cardAddedIdx.has(ev.fromId), `JoinAdded missing source before idx ${idx}`);
      assert.ok(cardAddedIdx.has(ev.toId), `JoinAdded missing target before idx ${idx}`);
      if (!joinIndicesByTarget.has(ev.toId)) joinIndicesByTarget.set(ev.toId, []);
      joinIndicesByTarget.get(ev.toId).push(idx);
    }
  });

  // Every RMO's feeding joins must immediately follow that RMO's CardAdded event (before any CardPropsSet/SliceAdded).
  events.forEach((ev, idx) => {
    if (ev.type === "CardAdded" && ev.kind === "rmo") {
      const js = joinIndicesByTarget.get(ev.id) || [];
      assert.ok(js.length > 0, `expected feeding joins for RMO ${ev.id}`);
      js.forEach((jIdx, offset) => {
        assert.equal(jIdx, idx + 1 + offset, `RMO ${ev.id} JoinAdded at ${jIdx} expected right after ${idx}`);
      });
    }
  });
});
