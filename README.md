# Event modeling framework

Generic event modeling and event-sourcing tooling. No client or product-specific models live here — those live under `projects/`, each as its **own git repository** (the parent repo ignores that folder). Clone or open a project next to this framework so `../../diagram/` links resolve.

An EMD is an AST. An EMD board renders that AST using HTML/CSS.

**Modeling rules (short).** COMs and EVTs stay in **3NF**: refer to other entities by id only, never copy their descriptions. RMOs are the opposite — deliberately denormalized for the view. When an RMO projects an EVT that carries a foreign id, it must keep a **lookup** collection from that entity's own EVTs (e.g. topicId → title, kind), including entities that never appear on a later joined row. **SCRs** show what people see — UX captions or self-evident values, not schema names (`title`, `message`) or technical join keys (`attendeeId`, `topicId`, …) unless the id is user-facing (invoice number). Shared RMO views appear in every actor swim lane that uses them. RMO row ids stay as client-side hidden data for later COMs; a COM slice that acts on an RMO view keeps the same layout, marks the pressed button, and omits green `rmo-data` when values already came from the earlier screen in that timeline. Full rules and HTML templates: [`event-modeling-instructions.md`](event-modeling-instructions.md).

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
