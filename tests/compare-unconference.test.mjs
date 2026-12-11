import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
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
const builder = require(path.join(repoRoot, "diagram", "builder.js"));
const { emdToEvents, compileHtml } = require(path.join(repoRoot, "diagram", "compile.js"));

test("event-sourced unconference board matches reference HTML structure", () => {
  const md = fs.readFileSync(
    path.join(repoRoot, "projects", "unconference-organizer", "EMD.md"),
    "utf8"
  );
  const refHtml = fs.readFileSync(
    path.join(repoRoot, "projects", "unconference-organizer", "unconference-organizer.emd.html"),
    "utf8"
  );

  const events = emdToEvents(md);
  assert.ok(events.length > 200, "Expected rich domain event stream");
  assert.ok(events.some((e) => e.type === "BoardTitleSet"));
  assert.ok(events.some((e) => e.type === "UserAdded"));
  assert.ok(events.some((e) => e.type === "ServiceAdded"));
  assert.ok(events.some((e) => e.type === "WorkflowAdded"));
  assert.ok(events.some((e) => e.type === "SliceAdded"));
  assert.ok(events.some((e) => e.type === "CardAdded"));
  assert.ok(events.some((e) => e.type === "ScreenWireSet"));
  assert.ok(events.some((e) => e.type === "JoinAdded"));
  assert.ok(events.some((e) => e.type === "GwtTimelineAdded" && e.isEmd));

  // Partial replay at early prefix works cleanly
  const partialState = builder.projectEvents(events, 15);
  const partialHtml = builder.renderStateToBoardHtml(partialState);
  assert.match(partialHtml, /class="emd"/);

  // Full projection
  const genHtml = compileHtml(md);

  assert.deepEqual(listWorkflows(genHtml), listWorkflows(refHtml));
  assert.deepEqual(listUsers(genHtml), listUsers(refHtml));
  assert.deepEqual(listServices(genHtml), listServices(refHtml));
  assert.deepEqual(listSlices(genHtml), listSlices(refHtml));

  // Card parity per slice & band/kind/title
  const genCards = listCards(genHtml).map((c) => `${c.slc}:${c.kind}:${c.lane}:${c.title}`).sort();
  const refCards = listCards(refHtml).map((c) => `${c.slc}:${c.kind}:${c.lane}:${c.title}`).sort();
  assert.deepEqual(genCards, refCards);

  // Join parity (exact 85 joins by endpoint kind/title/slice/band)
  const normJoin = (j) =>
    `${j.fromKind}:${j.fromTitle}@${j.fromSlc}->${j.toKind}:${j.toTitle}@${j.toSlc}:${j.band}`;
  const genJoins = listJoins(genHtml).map(normJoin).sort();
  const refJoins = listJoins(refHtml).map(normJoin).sort();
  assert.deepEqual(genJoins, refJoins);

  // All 16 MBA RMOs have data-emd-gwt linked to .timeline.emd-gwt
  const genGwtLinks = [...genHtml.matchAll(/<article class="rmo"[^>]*data-emd-gwt="([^"]+)"/g)].map((m) => m[1]);
  assert.equal(genGwtLinks.length, 16);
  genGwtLinks.forEach((id) => {
    assert.ok(genHtml.includes(`id="${id}"`), `Missing timeline id ${id}`);
  });

  // Embedded event-stream HTML (static empty shell + <script id="emd-events">) inspects identically via board-parser
  const embeddedHtml = compileHtml(md, { embedEvents: true });
  assert.match(embeddedHtml, /style="--slices: 0"/);
  assert.match(embeddedHtml, /<script type="application\/json" id="emd-events">/);
  assert.equal(listSlices(embeddedHtml).length, 67);
  assert.equal(listJoins(embeddedHtml).length, 91);
  assert.match(getAst(embeddedHtml), /# EMD: Unconference organizer/);

  // Exact corridor & child-order parity across all 469 UBA/MBA/LBA cells
  function extractCellCorridors(html) {
    const out = {};
    const re = /<div class="cell (uba|mba|lba)[^"]*"[^>]*>/g;
    const matches = [...html.matchAll(re)];
    for (let i = 0; i < matches.length; i += 1) {
      const start = matches[i].index;
      const end = i + 1 < matches.length ? matches[i + 1].index : html.length;
      let chunk = html.slice(start, end);
      const nextCell = chunk.indexOf('<div class="cell ', 1);
      if (nextCell > 0) chunk = chunk.slice(0, nextCell);
      const band = matches[i][1];
      const slc = chunk.match(/data-slc="(\d+)"/)?.[1];
      const lane = chunk.match(/data-lane="([^"]+)"/)?.[1] || "-";
      const hasArt = /<article /.test(chunk);
      const hasMap = /<p class="map"/.test(chunk);
      const gaps = [...chunk.matchAll(/<div class="gap">([\s\S]*?)<\/div>\s*(?=<article|<p|<\/div>|$)/g)].map((g) => {
        const inner = g[1].replace(/\s+/g, " ").trim();
        if (!inner) return "EMPTY_GAP";
        const parts = [];
        if (inner.includes("arrow-up")) parts.push("UP");
        if (inner.includes("arrow-down")) parts.push("DOWN");
        if (inner.includes("shaft")) parts.push("SHAFT");
        return parts.join("+");
      });
      const order = [...chunk.matchAll(/<(article|p class="map"|div class="gap")/g)].map((m) => m[1]);
      out[`SLC${slc}:${band}:${lane}`] = { hasArt, hasMap, gaps, order };
    }
    return out;
  }

  const refCorridors = extractCellCorridors(refHtml);
  const genCorridors = extractCellCorridors(genHtml);
  assert.equal(Object.keys(refCorridors).length, 469);
  for (const [key, expected] of Object.entries(refCorridors)) {
    assert.deepEqual(genCorridors[key], expected, `Corridor mismatch at ${key}`);
  }
});

test("builder handles multi-lane UBA/LBA pass-throughs, NAV variants, and MBA map placement", () => {
  const events = [
    { type: "BoardTitleSet", title: "Corridor Test" },
    { type: "UserAdded", name: "Alice (Admin)", lane: "alice" },
    { type: "UserAdded", name: "Bob (User)", lane: "bob" },
    { type: "UserAdded", name: "Cara (Guest)", lane: "cara" },
    { type: "ServiceAdded", name: "Auth", lane: "auth" },
    { type: "ServiceAdded", name: "Billing", lane: "billing" },
    { type: "ServiceAdded", name: "Audit", lane: "audit" },
    { type: "WorkflowAdded", goal: "Test Corridors" },

    // SLC1: COM with SCR in alice (row 1), EVT in billing (row 2), MAP on COM->EVT
    { type: "SliceAdded", wflIndex: 0, sliceType: "com", at: 1 },
    { type: "CardAdded", id: "scr-1", slc: 1, band: "uba", lane: "alice", kind: "scr", title: "Pay" },
    { type: "CardAdded", id: "com-1", slc: 1, band: "mba", kind: "com", title: "Submit Payment" },
    { type: "MapAdded", slc: 1, text: "Fee: amount -> total" },
    { type: "CardAdded", id: "evt-1", slc: 1, band: "lba", lane: "billing", kind: "evt", title: "Payment Submitted" },

    // SLC2: RMO read by bob (row 2) and cara (row 3)
    { type: "SliceAdded", wflIndex: 0, sliceType: "rmo", at: 2 },
    { type: "CardAdded", id: "scr-2-bob", slc: 2, band: "uba", lane: "bob", kind: "scr", title: "Receipt B" },
    { type: "CardAdded", id: "scr-2-cara", slc: 2, band: "uba", lane: "cara", kind: "scr", title: "Receipt C" },
    { type: "CardAdded", id: "rmo-2", slc: 2, band: "mba", kind: "rmo", title: "Receipts" },

    // SLC3: Failed COM in cara (row 3), ERR in auth (row 1)
    { type: "SliceAdded", wflIndex: 0, sliceType: "err", at: 3 },
    { type: "CardAdded", id: "scr-3", slc: 3, band: "uba", lane: "cara", kind: "scr", title: "Login" },
    { type: "CardAdded", id: "com-3", slc: 3, band: "mba", kind: "com", title: "Authenticate" },
    { type: "CardAdded", id: "err-3", slc: 3, band: "lba", lane: "auth", kind: "err", title: "Invalid Token" },

    // SLC4: NAV title-view (rmo-2 -> scr-4 in alice): arrow-up + shaft under alice, shaft-only under bob & cara
    { type: "SliceAdded", wflIndex: 0, sliceType: "nav", at: 4 },
    { type: "CardAdded", id: "scr-4", slc: 4, band: "uba", lane: "alice", kind: "scr", title: "Title View" },
    { type: "JoinAdded", fromId: "rmo-2", toId: "scr-4" },

    // SLC5: NAV error feedback (err-3 -> scr-5 in bob): shaft-only under bob, shaft-only pass-through in cara
    { type: "SliceAdded", wflIndex: 0, sliceType: "nav", at: 5 },
    { type: "CardAdded", id: "scr-5", slc: 5, band: "uba", lane: "bob", kind: "scr", title: "Error View" },
    { type: "JoinAdded", fromId: "err-3", toId: "scr-5" },

    // SLC6: Wizard NAV in alice (no incoming join): no shaft under alice, no pass-throughs below
    { type: "SliceAdded", wflIndex: 0, sliceType: "nav", at: 6 },
    { type: "CardAdded", id: "scr-6", slc: 6, band: "uba", lane: "alice", kind: "scr", title: "Wizard Step" },

    // SLC7: PRO in bob (row 2), COM->EVT in audit (row 3)
    { type: "SliceAdded", wflIndex: 0, sliceType: "pro", at: 7 },
    { type: "CardAdded", id: "pro-7", slc: 7, band: "uba", lane: "bob", kind: "pro", title: "Auto Job" },
    { type: "CardAdded", id: "com-7", slc: 7, band: "mba", kind: "com", title: "Run Job" },
    { type: "CardAdded", id: "evt-7", slc: 7, band: "lba", lane: "audit", kind: "evt", title: "Job Ran" },
  ];

  const html = builder.renderStateToBoardHtml(builder.projectEvents(events));
  const cell = (cls, slc, lane) => {
    const laneAttr = lane ? ` data-lane="${lane}"` : "";
    const start = html.indexOf(`<div class="${cls}" data-slc="${slc}"${laneAttr}>`);
    assert.ok(start >= 0, `Missing cell ${cls} SLC${slc} ${lane || ""}`);
    let rest = html.slice(start);
    const next = rest.indexOf('<div class="cell ', 1);
    if (next > 0) rest = rest.slice(0, next);
    return rest.trim();
  };

  // SLC1 UBA: alice active shaft, bob+cara shaft pass-throughs; LBA: auth pass-through, billing card, audit empty
  assert.match(cell("cell uba", 1, "alice"), /<div class="shaft"><\/div>/);
  assert.match(cell("cell uba", 1, "bob"), /^<div class="cell uba"[^>]*><div class="gap"><div class="arr v"><div class="shaft"><\/div><\/div><\/div><\/div>$/);
  assert.match(cell("cell uba", 1, "cara"), /^<div class="cell uba"[^>]*><div class="gap"><div class="arr v"><div class="shaft"><\/div><\/div><\/div><\/div>$/);
  assert.match(cell("cell lba", 1, "auth"), /^<div class="cell lba"[^>]*><div class="gap"><div class="arr v"><div class="shaft"><\/div><\/div><\/div><\/div>$/);
  assert.match(cell("cell lba", 1, "billing"), /<article class="evt"/);
  assert.equal(cell("cell lba foot", 1, "audit"), '<div class="cell lba foot" data-slc="1" data-lane="audit"></div>');

  // SLC1 MBA: p.map sits AFTER <article> and BEFORE lower .gap
  const mba1 = cell("cell mba", 1);
  assert.ok(mba1.indexOf("</article>") < mba1.indexOf('<p class="map">'));
  assert.ok(mba1.indexOf('<p class="map">') < mba1.lastIndexOf('<div class="gap">'));

  // SLC2 RMO: alice empty, bob & cara have arrow-up+shaft
  assert.equal(cell("cell uba", 2, "alice"), '<div class="cell uba" data-slc="2" data-lane="alice"></div>');
  assert.match(cell("cell uba", 2, "bob"), /arrow-up/);
  assert.match(cell("cell uba", 2, "cara"), /arrow-up/);

  // SLC4 NAV title-view: alice arrow-up+shaft, bob+cara pass-through
  assert.match(cell("cell uba", 4, "alice"), /arrow-up/);
  assert.match(cell("cell uba", 4, "bob"), /<div class="shaft"><\/div>/);
  assert.match(cell("cell uba", 4, "cara"), /<div class="shaft"><\/div>/);

  // SLC5 NAV error-feedback: alice empty, bob shaft, cara pass-through
  assert.equal(cell("cell uba", 5, "alice"), '<div class="cell uba" data-slc="5" data-lane="alice"></div>');
  assert.doesNotMatch(cell("cell uba", 5, "bob"), /arrow-up/);
  assert.match(cell("cell uba", 5, "bob"), /<div class="shaft"><\/div>/);
  assert.match(cell("cell uba", 5, "cara"), /<div class="shaft"><\/div>/);

  // SLC6 Wizard NAV: alice no gap, bob+cara empty
  assert.doesNotMatch(cell("cell uba", 6, "alice"), /class="gap"/);
  assert.equal(cell("cell uba", 6, "bob"), '<div class="cell uba" data-slc="6" data-lane="bob"></div>');
  assert.equal(cell("cell uba", 6, "cara"), '<div class="cell uba" data-slc="6" data-lane="cara"></div>');

  // SLC7 PRO: alice empty, bob pro+shaft, cara pass-through; LBA auth+billing pass-through above audit
  assert.equal(cell("cell uba", 7, "alice"), '<div class="cell uba" data-slc="7" data-lane="alice"></div>');
  assert.match(cell("cell uba", 7, "bob"), /<article class="pro"/);
  assert.match(cell("cell uba", 7, "bob"), /<div class="shaft"><\/div>/);
  assert.match(cell("cell uba", 7, "cara"), /<div class="shaft"><\/div>/);
  assert.match(cell("cell lba", 7, "auth"), /<div class="shaft"><\/div>/);
  assert.match(cell("cell lba", 7, "billing"), /<div class="shaft"><\/div>/);
});
