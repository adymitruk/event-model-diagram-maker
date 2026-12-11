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
const builder = require(path.join(repoRoot, "diagram", "builder.js"));
const { projectEvents, applyEvent } = builder;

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

test("compile.js compiles unconference-organizer/EMD.md (72 slices, 94 joins)", () => {
  const md = fs.readFileSync(
    path.join(repoRoot, "projects", "unconference-organizer", "EMD.md"),
    "utf8"
  );
  const parsed = parseEmd(md);
  assert.equal(parsed.slices, 72);
  assert.equal(parsed.wfls.length, 7);
  assert.equal(parsed.usrs.length, 4);
  assert.equal(parsed.svcs.length, 2);

  const html = compileHtml(md);
  assert.equal(listSlices(html).length, 72);
  assert.equal(listWorkflows(html).length, 7);
  assert.equal(listUsers(html).length, 4);
  assert.equal(listServices(html).length, 2);
  assert.equal(listJoins(html).length, 94);

  const confirmations = listCards(html, { kind: "SCR" }).filter(
    (c) => c.title === "Payment Confirmation"
  );
  assert.deepEqual(confirmations.map((c) => c.lane), ["pat", "riley", "jordan"]);

  const failedScrs = listCards(html, { kind: "SCR" }).filter(
    (c) => c.title === "Payment Failed"
  );
  assert.deepEqual(failedScrs.map((c) => c.lane), ["jordan"]);

  const pros = listCards(html, { kind: "PRO" });
  assert.equal(pros.length, 8);
  assert.ok(pros.every((c) => c.title === "Process Payment"));
  assert.deepEqual([...new Set(pros.map((c) => c.lane))], ["pat", "riley", "jordan"]);
  assert.equal(
    pros.filter((c) => c.props.some((p) => p.name === "confirmationNumber")).length,
    3,
    "3 success PROs introduce confirmationNumber"
  );
  assert.equal(
    pros.filter(
      (c) =>
        c.props.some((p) => p.name === "errorCode" && p.value === "card_declined") &&
        c.props.some((p) => p.name === "failureReason" && p.value === "Insufficient funds")
    ).length,
    1,
    "1 failure PRO introduces errorCode and failureReason"
  );
  const successComs = listCards(html, { kind: "COM" }).filter(
    (c) => c.title === "Record Successful Payment"
  );
  assert.equal(successComs.length, 3);
  assert.ok(
    successComs.every((c) => !c.props.some((p) => p.name === "status")),
    "Record Successful Payment carries confirmationNumber without redundant status=Paid"
  );
  assert.match(html, /class="pro-dock pro-dock-left has-pro-card"/);
  assert.match(html, /class="pro pro-card pro-half-left"/);
  assert.match(html, /class="gear pro-card-gear"/);
  assert.equal(
    listCards(html, { kind: "EVT" }).filter(
      (c) => c.title === "Payment Succeeded" && c.lane === "payments"
    ).length,
    3
  );
  assert.equal(
    listCards(html, { kind: "EVT" }).filter(
      (c) => c.title === "Payment Failed" && c.lane === "payments"
    ).length,
    1
  );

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

test("builder.js handles locked 2-slice PRO units, seam guard, partner sync, and single-SVC warnings", () => {
  const st = projectEvents([
    { type: "BoardTitleSet", title: "PRO Test" },
    { type: "ServiceAdded", name: "Svc A", lane: "svc-a" },
    { type: "ServiceAdded", name: "Svc B", lane: "svc-b" },
    { type: "WorkflowAdded", goal: "Cross SVC" },
    { type: "SliceAdded", wflIndex: 0, sliceType: "pro", at: 1, autoPlaceholder: true },
  ]);

  assert.equal(st.slices, 2);
  assert.ok(st.usrs.some((u) => u.lane === "system" && u.name === "System (Automation)"));
  const pairs = builder.findProPairs(st);
  assert.equal(pairs.length, 1);
  assert.equal(pairs[0].leftSlc, 1);
  assert.equal(pairs[0].rightSlc, 2);
  assert.equal(builder.isProSeam(st, 2), true);

  // Seam guard pushes slice insertion past the PRO unit rather than splitting SLC1 and SLC2
  applyEvent(st, { type: "SliceAdded", wflIndex: 0, sliceType: "com", at: 2, autoPlaceholder: true });
  assert.equal(st.slices, 3);
  const pairsAfter = builder.findProPairs(st);
  assert.equal(pairsAfter.length, 1);
  assert.equal(pairsAfter[0].leftSlc, 1);
  assert.equal(pairsAfter[0].rightSlc, 2);

  // Synchronized rename & lane move across both halves
  applyEvent(st, { type: "UserAdded", name: "Alex (User)", lane: "alex" });
  applyEvent(st, { type: "CardRenamed", cardId: pairsAfter[0].leftProId, title: "Sync Engine" });
  applyEvent(st, { type: "CardMovedLane", cardId: pairsAfter[0].leftProId, lane: "alex" });
  assert.equal(st.cardsById[pairsAfter[0].rightProId].title, "Sync Engine");
  assert.equal(st.cardsById[pairsAfter[0].rightProId].lane, "alex");

  const html = builder.renderStateToBoardHtml(st);
  assert.ok(html.includes('pro-dock-left" data-pro-pair='));
  assert.ok(html.includes('pro-dock-right" data-pro-pair='));
  assert.ok(html.includes("pro-half-left"));
  assert.ok(html.includes("pro-half-right"));
  assert.ok(html.includes('class="tile turn-br"'));
  assert.ok(html.includes('class="tile turn-bl"'));

  // Multi-SVC violation warning on legacy RMO wired to 2 different services
  const badState = projectEvents([
    { type: "ServiceAdded", name: "Svc A", lane: "svc-a" },
    { type: "ServiceAdded", name: "Svc B", lane: "svc-b" },
    { type: "SliceAdded", sliceType: "com", at: 1, autoPlaceholder: false },
    { type: "CardAdded", id: "evt-a", slc: 1, band: "lba", lane: "svc-a", kind: "evt", title: "Ev A" },
    { type: "SliceAdded", sliceType: "com", at: 2, autoPlaceholder: false },
    { type: "CardAdded", id: "evt-b", slc: 2, band: "lba", lane: "svc-b", kind: "evt", title: "Ev B" },
    { type: "SliceAdded", sliceType: "rmo", at: 3, autoPlaceholder: false },
    { type: "CardAdded", id: "rmo-bad", slc: 3, band: "mba", kind: "rmo", title: "Bad RMO" },
    { type: "JoinAdded", fromId: "evt-a", toId: "rmo-bad" },
    { type: "JoinAdded", fromId: "evt-b", toId: "rmo-bad" },
  ]);
  const badHtml = builder.renderStateToBoardHtml(badState);
  assert.ok(badHtml.includes("emd-svc-warn"));
});
