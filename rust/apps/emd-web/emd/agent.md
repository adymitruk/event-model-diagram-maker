# EMD-Only Viewer — Agent & CLI Guide

URL: `https://eventmodeling.ai/emd/`

Use `/emd/` to render and inspect any Event Model Diagram (`EMD.md`, `.events.json`, or standalone `.emd.html`) in a clean, read-only Rust/WASM GPUI canvas — without Edit controls, AI Chat, or MCP prompts. When passed an event-sourced `.events.json` / `#events-gz=` payload (such as the `viewerUrl` returned by `create_board` / `save_board` in the MCP server), the bottom-left **History Scrubber** lets anyone step through every step of how the EMD was constructed.

---

## Core Event Sourcing Rules (For Agents Authoring EMDs)

- **Event Sourcing ONLY (transaction log, never pub/sub):** Every `EVT` records a **decision or minimal state change** like an append-only database log entry — **never** pub/sub event-carried DTOs that "publish information".
- **Mandatory Event Vetting Gate (Deletion Test):**
  1. Strip any property derivable from earlier `EVT`s (already recorded for that same entity ID or a referenced foreign entity ID — including retries sharing the same parent ID like `orderId` repeating `amount`, implied flags like `status`/`paid`/`completed`, or calculated totals/counts like `total`, `subtotal`, `voteCount`, `balance`). Hold only the ID; join and calculate via `MAP` inside `RMO`s.
  2. Remove any entire `EVT` whose removal makes no difference to reconstructing full state (e.g. deterministic `Game Ended` / `Expired` / `Threshold Reached` when prior EVTs + elapsed time already determine it — compute it in an `RMO` instead; only emit voluntary human/external decisions, RNG, or cross-SVC `PRO` channels).
- **PRO TODO RMO Naming:** RMOs used by `PRO`s **must** be named `"TODO: <Name>"` (e.g., `"TODO: Payments"`), never `"Pending ..."` — being pending is implied because that is what `PRO`s process.
- **MCP Event-Sourced Workflow:** Build boards incrementally via `emd-mcp` (`create_board` → `add_*` with separate `comProps` and minimal 3NF `evtProps` → `analyze_board` = `0` issues → `save_board`), then hand the user the `#events-gz=` `viewerUrl` so the history scrubber works out of the box.

---

## Method 1: Self-Contained Compressed Hash (`#emd-gz=...`) — Recommended

Works completely client-side with **no HTTP server and no CORS setup**. An agent creates an `EMD.md` file locally, gzip + base64url encodes it, and hands the user a single clickable URL.

### Bash (Linux / macOS)

```bash
echo "https://eventmodeling.ai/emd/#emd-gz=$(gzip -c EMD.md | base64 -w0 | tr '+/' '-_' | tr -d '=')"
```

### Python 3

```python
import base64, gzip, pathlib

md = pathlib.Path("EMD.md").read_bytes()
tok = base64.urlsafe_b64encode(gzip.compress(md)).decode().rstrip("=")
print(f"https://eventmodeling.ai/emd/#emd-gz={tok}")
```

### Node.js

```js
import fs from "node:fs";
import zlib from "node:zlib";

const tok = zlib.gzipSync(fs.readFileSync("EMD.md")).toString("base64url");
console.log(`https://eventmodeling.ai/emd/#emd-gz=${tok}`);
```

---

## Method 2: Uncompressed `#emd=...` Hash (Small Models)

Accepts either base64url-encoded UTF-8 or standard URL-encoded UTF-8:

```text
https://eventmodeling.ai/emd/#emd=<url-encoded-or-base64url-EMD.md>
```

You can also pass pre-built event streams via `#events=<json>` or `#events-gz=<base64url(gzip(json))>`.

---

## Method 3: Fetch from URL (`?url=...`)

Fetches any CORS-enabled HTTP(S) file (`Access-Control-Allow-Origin: *`) serving raw `EMD.md`, `.events.json`, or `.emd.html`:

```text
https://eventmodeling.ai/emd/?url=https://raw.githubusercontent.com/<org>/<repo>/main/EMD.md
```

---

## Minimal Valid `EMD.md` Template

```markdown
# EMD: Order Flow

**USRs:** Customer
**SVCs:** Orders

**WFLs:**
- WFL1 Place order: SLC1.1–SLC1.2

**Diagram:**

| | SLC1.1 | SLC1.2 |
|---|---|---|
| **WFL** | WFL1 Place order | WFL1 |
| **UBA: Customer** | SCR Checkout | SCR Order Status |
| **MBA** | COM Place Order | RMO Order Summary |
| **LBA: Orders** | EVT Order Placed | |

**Arrows between SLCs:**
- EVT Order Placed (SLC1.1) → RMO Order Summary (SLC1.2)

**Properties:**

**SLC1.1 (COM slice)**
- SCR Checkout (Customer): [area: Order] item = Widget (com-data), button "Place Order" (com-data)
- COM Place Order: orderId = O-1, item = Widget
- EVT Order Placed (Orders): orderId = O-1, item = Widget

**SLC1.2 (RMO slice)**
- SCR Order Status (Customer): [area: Order] Status: item = Widget (rmo-data)
- RMO Order Summary (Orders): orderId = O-1, item = Widget
```
