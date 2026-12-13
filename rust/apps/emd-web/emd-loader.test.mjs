import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import http from "node:http";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "../../..");

const loader = require("./emd-loader.js");

test("empty location returns null without payload", async () => {
  const res = await loader.decodePayloadFromLocation({
    href: "https://eventmodeling.ai/emd/",
    search: "",
    hash: "",
  });
  assert.equal(res, null);
});

test("encodeEmdGzHash and decodePayloadFromLocation roundtrip todo-app and unconference-organizer EMD.md", async () => {
  const todoMd = fs.readFileSync(path.join(__dirname, "examples/todo-app.emd.md"), "utf8");
  const todoHash = await loader.encodeEmdGzHash(todoMd);
  assert.ok(todoHash.startsWith("#emd-gz="));
  assert.ok(todoHash.length < todoMd.length, `expected compressed hash (${todoHash.length}) < markdown (${todoMd.length})`);

  const decodedTodo = await loader.decodePayloadFromLocation({
    href: `https://eventmodeling.ai/emd/${todoHash}`,
    search: "",
    hash: todoHash,
  });
  assert.equal(decodedTodo.format, "emd");
  assert.equal(decodedTodo.source, "hash:emd-gz");
  const todoEvents = JSON.parse(decodedTodo.json);
  assert.ok(Array.isArray(todoEvents) && todoEvents.length > 10);
  assert.equal(decodedTodo.label, "Todo App");

  const unconfMd = fs.readFileSync(path.join(rootDir, "projects/unconference-organizer/EMD.md"), "utf8");
  const unconfHash = await loader.encodeEmdGzHash(unconfMd);
  const decodedUnconf = await loader.decodePayloadFromLocation({
    href: `https://eventmodeling.ai/emd/${unconfHash}`,
    search: "",
    hash: unconfHash,
  });
  const unconfEvents = JSON.parse(decodedUnconf.json);
  assert.ok(Array.isArray(unconfEvents) && unconfEvents.length > 100);
  assert.equal(decodedUnconf.label, "Unconference organizer");
});

test("decodes plain URI-encoded and base64url #emd= payloads", async () => {
  const miniMd = fs.readFileSync(path.join(__dirname, "examples/todo-app.emd.md"), "utf8");

  const uriHash = `#emd=${encodeURIComponent(miniMd)}`;
  const resUri = await loader.decodePayloadFromLocation({
    href: `https://eventmodeling.ai/emd/${uriHash}`,
    search: "",
    hash: uriHash,
  });
  assert.equal(resUri.format, "emd");
  assert.equal(resUri.source, "hash:emd");
  assert.ok(JSON.parse(resUri.json).length > 10);

  const b64Hash = `#emd=${loader.bytesToBase64Url(new TextEncoder().encode(miniMd))}`;
  const resB64 = await loader.decodePayloadFromLocation({
    href: `https://eventmodeling.ai/emd/${b64Hash}`,
    search: "",
    hash: b64Hash,
  });
  assert.equal(resB64.format, "emd");
  assert.deepEqual(JSON.parse(resB64.json), JSON.parse(resUri.json));
});

test("decodes #events= and #events-gz= payloads", async () => {
  const events = [
    { type: "BoardTitleSet", title: "Fast Events" },
    { type: "WorkflowAdded", goal: "Work" },
  ];
  const rawJson = JSON.stringify(events);

  const resPlain = await loader.decodePayloadFromLocation({
    href: `https://eventmodeling.ai/emd/#events=${encodeURIComponent(rawJson)}`,
    search: "",
    hash: `#events=${encodeURIComponent(rawJson)}`,
  });
  assert.equal(resPlain.format, "events");
  assert.equal(resPlain.label, "Fast Events");
  assert.deepEqual(JSON.parse(resPlain.json), events);

  const gzHash = await loader.encodeEventsGzHash(rawJson);
  const resGz = await loader.decodePayloadFromLocation({
    href: `https://eventmodeling.ai/emd/${gzHash}`,
    search: "",
    hash: gzHash,
  });
  assert.equal(resGz.format, "events");
  assert.equal(resGz.source, "hash:events-gz");
  assert.deepEqual(JSON.parse(resGz.json), events);
});

test("extracts embedded #emd-events from standalone .emd.html", () => {
  const sampleHtml = `<!doctype html><html><body><script type="application/json" id="emd-events">[{"type":"BoardTitleSet","title":"From HTML"}]</script></body></html>`;
  const parsed = loader.parseEmdInput(sampleHtml);
  assert.equal(parsed.format, "html");
  assert.equal(parsed.title, "From HTML");
  assert.deepEqual(JSON.parse(parsed.json), [{ type: "BoardTitleSet", title: "From HTML" }]);
});

test("fetches and compiles ?url= pointing to a CORS-enabled EMD.md server", async () => {
  const todoMd = fs.readFileSync(path.join(__dirname, "examples/todo-app.emd.md"), "utf8");
  const server = http.createServer((req, res) => {
    if (req.url === "/agent-model.emd.md") {
      res.writeHead(200, {
        "Content-Type": "text/markdown; charset=utf-8",
        "Access-Control-Allow-Origin": "*",
      });
      res.end(todoMd);
      return;
    }
    res.writeHead(404);
    res.end("not found");
  });

  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  try {
    const port = server.address().port;
    const remoteUrl = `http://127.0.0.1:${port}/agent-model.emd.md`;
    const decoded = await loader.decodePayloadFromLocation({
      href: `https://eventmodeling.ai/emd/?url=${encodeURIComponent(remoteUrl)}`,
      search: `?url=${encodeURIComponent(remoteUrl)}`,
      hash: "",
    });
    assert.equal(decoded.format, "emd");
    assert.equal(decoded.source, `url:${remoteUrl}`);
    assert.equal(decoded.label, "Todo App");
    assert.ok(JSON.parse(decoded.json).length > 10);
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
});

test("roundtrips nested Rust v2 history envelope via #events-gz=", async () => {
  const v2History = {
    version: 2,
    history: {
      head_id: "main",
      heads: [
        {
          id: "main",
          name: "main",
          fork_step: 0,
          events: [{ type: "BoardTitleSet", title: "Nested V2 Board" }],
        },
      ],
    },
  };
  const gzHash = await loader.encodeEventsGzHash(JSON.stringify(v2History));
  const decoded = await loader.decodePayloadFromLocation({
    href: `https://eventmodeling.ai/${gzHash}`,
    search: "?board=workbench-test&edit=1",
    hash: gzHash,
  });
  assert.equal(decoded.format, "events");
  assert.equal(decoded.title, "Nested V2 Board");
  assert.equal(decoded.label, "Nested V2 Board");
  assert.deepEqual(JSON.parse(decoded.json), v2History);
});
