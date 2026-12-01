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

  // Join parity (exact 82 joins by endpoint kind/title/slice/band)
  const normJoin = (j) =>
    `${j.fromKind}:${j.fromTitle}@${j.fromSlc}->${j.toKind}:${j.toTitle}@${j.toSlc}:${j.band}`;
  const genJoins = listJoins(genHtml).map(normJoin).sort();
  const refJoins = listJoins(refHtml).map(normJoin).sort();
  assert.deepEqual(genJoins, refJoins);

  // All 8 MBA RMOs have data-emd-gwt linked to .timeline.emd-gwt
  const genGwtLinks = [...genHtml.matchAll(/<article class="rmo"[^>]*data-emd-gwt="([^"]+)"/g)].map((m) => m[1]);
  assert.equal(genGwtLinks.length, 8);
  genGwtLinks.forEach((id) => {
    assert.ok(genHtml.includes(`id="${id}"`), `Missing timeline id ${id}`);
  });

  // Embedded event-stream HTML (static empty shell + <script id="emd-events">) inspects identically via board-parser
  const embeddedHtml = compileHtml(md, { embedEvents: true });
  assert.match(embeddedHtml, /style="--slices: 0"/);
  assert.match(embeddedHtml, /<script type="application\/json" id="emd-events">/);
  assert.equal(listSlices(embeddedHtml).length, 53);
  assert.equal(listJoins(embeddedHtml).length, 82);
  assert.match(getAst(embeddedHtml), /# EMD: Unconference organizer/);
});
