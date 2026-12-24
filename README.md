# Event modeling framework

Generic event modeling and event-sourcing tooling. No client or product-specific models live here — those live under `projects/`, each as its **own git repository** (the parent repo ignores that folder). Clone or open a project next to this framework so `../../diagram/` links resolve.

An EMD is an AST. An EMD board renders that AST using HTML/CSS.

**Modeling rules (short).** We use **Event Sourcing only** — `EVT`s are append-only database transaction-log decisions, **never** pub/sub messages that "publish information". **Vet every EVT with the deletion test:** remove any property derivable from earlier `EVT`s (already recorded on that entity or a referenced entity, calculated aggregates like `total`/`count`, or implied status flags), and remove any entire `EVT` whose facts are already derivable from prior events. `COM`s and `EVT`s stay in strict **3NF**: refer to other entities by id only and carry the absolute minimum state change. `RMO`s are the opposite — deliberately denormalized for the view (and compute calculations via `MAP`). When an RMO projects an EVT that carries a foreign id, it keeps a **lookup** collection from that entity's own EVTs (e.g. `topicId → title, kind`), including entities that never appear on a later joined row. RMOs used by PROs **must** be named `"TODO: <Name>"` (e.g. `"TODO: Payments"`), never `"Pending ..."`, because being pending is implied by what PROs do. **SCRs** show what people see — UX captions or self-evident values, not schema names or technical join keys unless the id is user-facing (invoice/PO number). Shared RMO views appear in every actor swim lane that uses them. Full rules and HTML templates: [`event-modeling-instructions.md`](event-modeling-instructions.md).

| Path | Role |
|---|---|
| [`event-modeling-instructions.md`](event-modeling-instructions.md) | How to construct an EMD, and the HTML templates that turn an `EMD.md` into `.emd.html` |
| [`html-css.md`](html-css.md) | Stylesheet lookup (tiles, sticky rows, corridor measurements, **scroll performance**) |
| [`diagram/`](diagram/) | Shared diagram CSS, connectors JS, modules host, arrow tiles, and fonts — every `.emd.html` links these so boards inherit hover + smooth scroll |
| [`editor.html`](editor.html) | Standalone browser EMD editor — create, edit, import `EMD.md`, and export event-sourced `.emd.html` / `.emd` / `.json` |
| [`app/`](app/) | Electron standalone editor & viewer — create blank boards, import `EMD.md`, load and save `.emd`, `.emd.html`, and `.json` boards |
| [`modules/`](modules/) | Optional board modules — each `modules/<name>/` is its **own git repository** (the parent repo ignores that folder), same pattern as `projects/` |

## App

```bash
cd app
npm install
npm start
```

Opens the bike-rental example (generic). Side menu: **Load…**, **Save**, **Save as…**.

## `.emd` files

An `.emd` file is one EMD board: the outer HTML of `<main class="emd" style="--slices: N">…</main>`. CSS and tiles stay in the app/diagram bundles; the file is board markup only.

## `.emd.html` files

An `.emd.html` file is a shareable EMD board you open in any browser — no Electron app required. It shows the timeline of workflows, screens, commands, events, and read models, with arrows for how data flows between them.

**Features.** Scroll the board in both directions (smooth fling via shared `diagram/` scroll guard — see **Scroll performance** in [`html-css.md`](html-css.md)); workflow labels and swim-lane names stay pinned. Hover a card or arrow to highlight that path and fade the rest. Connectors run in two bands: EVT→RMO below the MBA, and RMO→later SCR above it. Click a connector to bring any end that is partly out of view fully into the viewport. A gear in the top-left corner adjusts scale, connector tile size, fade strength, and hover delay; `?` opens **About this board** (bands, COM/RMO/ERR/NAV, how to read GWTs, arrows/MAP, interactions — kept in sync with [`event-modeling-instructions.md`](event-modeling-instructions.md)). Preferences stick in the browser.

**How to use.** Open the file in a browser (or serve the repo and open its URL). Keep it under a project folder so its links to `diagram/` resolve — for example `projects/unconference-organizer/unconference-organizer.emd.html`. Name new boards `<name>.emd.html`. To build one from any `EMD.md`, follow **Emit from an EMD** and the templates in [`event-modeling-instructions.md`](event-modeling-instructions.md) (**HTML board**) — that section is the complete markup recipe (including `data-prop`, `com-data` / `rmo-data`, SPA areas, joins, and scripts).

## Per-EMD Processes & MCP Architecture

- **One MCP process per EMD / project (not a global system service):** Run a lightweight per-project process (`modules/mcp/server.mjs`, stdio or `--http`) for each diagram you are working on. This keeps event logs, AI branches, and module states isolated so you can edit multiple EMDs concurrently in Antigravity, Hermes, `emd-desktop`, and browser tabs. When default port `4789` is occupied, new processes automatically pick a free port and register `~/.config/emd/sessions/emd-<pid>.json`; point any board to a process with `?mcp=ws://127.0.0.1:<port>/ws` (HTML) or `--mcp-url ws://127.0.0.1:<port>/ws` (`emd-desktop`), and use `list_boards` / `select_board` when both HTML and Rust views attach to the same process.
- **Event Sourcing as the Source of Truth:** All mutations support `expectedCursor` optimistic concurrency, `list_events`, `list_branches`, `seek_history`, `fork_branch`, `switch_branch`, `undo`/`redo`, and atomic slice macros (`add_command_slice`, `add_read_model_slice`, `add_processor_unit`) so AI assistants can fork safely and validate with `analyze_board` before merging back to `main`.
- **Hosted Multi-User Collaboration (Future Roadmap Note):** Concurrent multi-user hosted editing of the same EMD is planned for later and is **not** a current priority. The append-only event stream, `expectedCursor` optimistic concurrency checks, and branch heads are intentionally structured so a hosted WebSocket relay/server can broadcast and merge remote event streams cleanly when multi-user collaboration is added later.

## Hosted `eventmodeling.org/ai` + Local Antigravity MCP

To host `eventmodeling.org/ai` as a fast web studio (HTML `editor.html`/modules or Rust WASM `rust/apps/emd-web`) that connects straight into a visitor's local **Antigravity**:

1. **Serve static assets at `https://eventmodeling.org/ai`**: publish either the static HTML studio (`diagram/`, `modules/`, `editor.html`) or compiled `emd-web` WASM bundle, persisting user boards in browser `IndexedDB` / OPFS and letting them export standalone `.emd.html` / `EMD.md` / events JSON.
2. **One-command local bridge on the user's machine**: the visitor runs a small loopback Node server (e.g., `npx emd-mcp --http --token <pair-code> --allow-origin https://eventmodeling.org`), which binds `ws://127.0.0.1:4789/ws` + `POST http://127.0.0.1:4789/mcp` and sets `Access-Control-Allow-Private-Network: true`.
3. **Why HTTPS → localhost works securely**: modern Chromium browsers allow `https://eventmodeling.org/ai` (a Secure Context) to open `ws://127.0.0.1:<port>/ws` without mixed-content errors when the user approves Chrome's Local Network Access prompt and the page includes `?mcp=ws://127.0.0.1:4789/ws&mcpToken=<pair-code>` (or sets it in the `MCP Bridge` settings).
4. **Plug into Antigravity**: the visitor adds the bridge to `~/.gemini/config/mcp_config.json` (either `"url": "http://127.0.0.1:4789/mcp"` when running `--http`, or stdio `"command": "node", "args": ["/path/to/modules/mcp/server.mjs"]`). See [`modules/mcp/readme.md`](modules/mcp/readme.md) for flags and setup details.
