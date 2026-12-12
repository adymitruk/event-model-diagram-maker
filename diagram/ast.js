/**
 * AST export — Settings → AST downloads EMD.md for the current board.
 * An EMD is an AST; the board is its HTML rendering. This walks the live
 * DOM and rebuilds the markdown notation from event-modeling-instructions.md.
 */
(function () {
  function text(el) {
    return el ? String(el.textContent || "").replace(/\s+/g, " ").trim() : "";
  }

  function laneLabel(lane) {
    if (!lane) return "";
    const chip = lane.querySelector(":scope > .lane-label, :scope > .lba-head-label");
    if (chip) return text(chip);
    return text(lane);
  }

  function cardTitle(article) {
    const h2 = article && article.querySelector(":scope > h2, :scope > .pro-card-head > h2");
    if (!h2) return "";
    const clone = h2.cloneNode(true);
    clone
      .querySelectorAll(
        "button, .emd-edit-x, .emd-rmo-hist, [contenteditable], .emd-edit-part"
      )
      .forEach((n) => n.remove());
    return text(clone);
  }

  function kindOf(article) {
    if (!article || !article.classList) return "";
    for (const k of ["scr", "pro", "com", "rmo", "evt", "err"]) {
      if (article.classList.contains(k)) return k;
    }
    return "";
  }

  function prefix(kind) {
    return kind ? kind.toUpperCase() : "";
  }

  function propPairs(card) {
    const out = [];
    if (!card) return out;
    card.querySelectorAll(":scope > .props > div, :scope > dl.props > div").forEach((row) => {
      const dt = row.querySelector(":scope > dt");
      const dd = row.querySelector(":scope > dd");
      if (!dt) return;
      out.push({ name: text(dt), value: dd ? text(dd) : "" });
    });
    return out;
  }

  function collections(card) {
    const tables = [
      ...card.querySelectorAll(":scope > .props > table.collection, :scope > div.props > table.collection"),
    ];
    return tables.map((table) => {
      const caption = text(table.querySelector(":scope > caption")) || "";
      const headers = [...table.querySelectorAll(":scope > thead th")].map((th) => text(th)).filter(Boolean);
      const rows = [...table.querySelectorAll(":scope > tbody > tr")].map((tr) =>
        [...tr.querySelectorAll(":scope > td")].map((td) => {
          const name = (td.getAttribute("data-prop") || "").trim() || text(td);
          return { name: (td.getAttribute("data-prop") || "").trim(), value: text(td) };
        })
      );
      return { caption, headers, rows };
    });
  }

  function formatPropsInline(pairs) {
    if (!pairs.length) return "";
    return pairs.map((p) => p.name + " = " + p.value).join(", ");
  }

  function formatSchemaNames(card) {
    const pairs = propPairs(card);
    if (pairs.length) return pairs.map((p) => p.name).join(", ");
    const cols = collections(card);
    if (!cols.length) return "";
    if (cols.length === 1) {
      return "[" + cols[0].headers.join(", ") + "]";
    }
    return cols
      .map((c) => {
        const name = c.caption || "collection";
        return name + " [" + c.headers.join(", ") + "]";
      })
      .join("; ");
  }

  function mapsNear(card) {
    if (!card || !card.parentElement) return [];
    return [...card.parentElement.querySelectorAll(":scope > p.map, :scope > .map")].map((p) =>
      text(p)
    );
  }

  function parseMap(raw) {
    // "Name: a, b → c" or "Name: a → b"
    const m = raw.match(/^([^:]+):\s*(.+?)\s*→\s*(.+)$/);
    if (!m) return { raw, name: raw, inputs: "", outputs: "" };
    return { raw, name: m[1].trim(), inputs: m[2].trim(), outputs: m[3].trim() };
  }

  function scrLines(scr, usrName) {
    const lines = [];
    const title = cardTitle(scr);
    const who = usrName ? " (" + usrName.replace(/\s*\(.*$/, "").trim() + ")" : "";
    lines.push("- SCR " + title + who + ":");
    const wire = scr.querySelector(".wire");
    if (!wire) return lines;
    const areas = [...wire.querySelectorAll(":scope fieldset.area")];
    if (areas.length) {
      areas.forEach((area) => {
        const legend = text(area.querySelector(":scope > legend")) || "area";
        const bits = [];
        area.querySelectorAll("label, p.label, button, td[data-prop], span[data-prop]").forEach((el) => {
          if (el.tagName === "BUTTON") {
            bits.push("button " + text(el));
            return;
          }
          if (el.tagName === "SPAN") {
            if (el.closest("label, p.label, td")) return;
            const prop = el.getAttribute("data-prop") || "";
            const val = text(el);
            bits.push((prop || "field") + (val !== "" && val !== prop ? " = " + val : ""));
            return;
          }
          if (el.tagName === "P" && el.classList.contains("label")) {
            const span = el.querySelector("[data-prop]");
            const prop = (span && span.getAttribute("data-prop")) || "";
            const val = span ? text(span) : "";
            const full = text(el);
            const rawCap = (span && val ? full.slice(0, full.length - val.length) : full)
              .replace(/:\s*$/, "")
              .trim();
            const cap =
              prop && rawCap.toLowerCase() !== prop.toLowerCase()
                ? rawCap
                : "";
            if (cap && prop) {
              bits.push(cap + " (" + prop + ")" + (val !== "" ? " = " + val : ""));
            } else {
              bits.push((prop || rawCap || "field") + (val !== "" ? " = " + val : ""));
            }
            return;
          }
          if (el.tagName === "LABEL") {
            const input = el.querySelector("input, select, textarea");
            const prop = (input && input.getAttribute("data-prop")) || "";
            const val = input
              ? String(input.value || "").trim()
              : "";
            const labelBits = text(el);
            const label = (prop
              ? labelBits.replace(new RegExp("\\b" + prop + "\\b", "i"), "").trim()
              : labelBits) || prop || "field";
            bits.push(
              label +
                (prop ? " (" + prop + ")" : "") +
                (val !== "" ? " = " + val : "")
            );
            return;
          }
          if (el.matches && el.matches("td[data-prop]")) {
            const prop = el.getAttribute("data-prop") || "";
            bits.push((prop || "field") + (text(el) !== "" ? " = " + text(el) : ""));
          }
        });
        lines.push("  - area " + legend + ": " + (bits.length ? bits.join("; ") : "(empty)"));
      });
      return lines;
    }
    // Flat wire: dump data-prop sites and buttons.
    const bits = [];
    wire.querySelectorAll("[data-prop], button").forEach((el) => {
      if (el.tagName === "BUTTON") {
        bits.push("button " + text(el));
        return;
      }
      const prop = el.getAttribute("data-prop") || "";
      const val =
        el.matches("input, select, textarea")
          ? String(el.value || "").trim()
          : text(el);
      const pLbl = el.closest("p.label");
      let cap = "";
      if (pLbl) {
        const full = text(pLbl);
        const rawCap = (val ? full.slice(0, full.length - val.length) : full).replace(/:\s*$/, "").trim();
        if (rawCap && rawCap.toLowerCase() !== prop.toLowerCase()) cap = rawCap;
      }
      bits.push((cap ? cap + " (" + prop + ")" : prop) + (val !== "" ? " = " + val : ""));
    });
    if (bits.length) lines.push("  - " + bits.join("; "));
    return lines;
  }

  function cardPropLine(kind, card, svcOrUsr) {
    const title = cardTitle(card);
    const head = "- " + prefix(kind) + " " + title;
    const side = svcOrUsr ? " (" + svcOrUsr + ")" : "";
    const pairs = propPairs(card);
    const cols = collections(card);
    if (cols.length) {
      const body = cols
        .map((c) => {
          const name = c.caption ? c.caption + " " : "";
          if (!c.rows.length) {
            return name + "(empty) [" + c.headers.join(", ") + "]";
          }
          const rowText = c.rows
            .map((row) =>
              row
                .map((cell, i) => {
                  const n = cell.name || c.headers[i] || "";
                  return n + " = " + cell.value;
                })
                .join(", ")
            )
            .join("; ");
          return name + rowText;
        })
        .join("; ");
      return head + side + ": " + body;
    }
    if (pairs.length) return head + side + ": " + formatPropsInline(pairs);
    return head + side;
  }

  function gwtLines(cell) {
    const lines = [];
    if (!cell) return lines;
    const timelines = [...cell.querySelectorAll(":scope > .timeline, :scope .timeline")];
    if (!timelines.length) {
      // Bare stacked cards without .timeline wrapper.
      const cards = [...cell.querySelectorAll(":scope > article")];
      if (!cards.length) return lines;
      lines.push("- GWT timeline:");
      cards.forEach((card) => {
        const k = kindOf(card);
        lines.push("  " + cardPropLine(k, card, "").replace(/^- /, "- "));
      });
      return lines;
    }
    timelines.forEach((tl, i) => {
      const isEmd = tl.classList.contains("emd-gwt");
      const id = tl.id || "";
      const label = isEmd
        ? "EMD GWT timeline" + (id ? " (" + id + ")" : "")
        : timelines.length > 1
          ? "GWT timeline " + String.fromCharCode(65 + i)
          : "GWT timeline";
      lines.push("- " + label + ":");
      [...tl.querySelectorAll(":scope > article")].forEach((card) => {
        const k = kindOf(card);
        lines.push("  " + cardPropLine(k, card, "").replace(/^- /, "- "));
      });
    });
    return lines;
  }

  function byId(root, id) {
    if (!id) return null;
    try {
      return root.querySelector("#" + CSS.escape(id));
    } catch (_) {
      return document.getElementById(id);
    }
  }

  function sliceOf(el) {
    const cell = el && el.closest("[data-slc]");
    return cell ? parseInt(cell.getAttribute("data-slc"), 10) : 0;
  }

  function cleanRootClone(root) {
    if (!root) return null;
    const clone = root.cloneNode(true);
    clone.classList.remove("emd-editing");
    const board = clone.querySelector(".board");
    if (board) {
      if (window.emdEdit && typeof window.emdEdit.stripEditChrome === "function") {
        window.emdEdit.stripEditChrome(board);
      } else {
        board
          .querySelectorAll(
            ".emd-edit-x, .emd-edit-addbar, .emd-edit-hint, .emd-edit-joins, .emd-edit-overlays, .emd-edit-plus"
          )
          .forEach((el) => el.remove());
        board.querySelectorAll(".emd-edit-item, .emd-edit-part, .emd-edit-ph").forEach((el) => {
          el.classList.remove("emd-edit-item", "emd-edit-part", "emd-edit-ph");
        });
      }
      const corner = board.querySelector(":scope > .emd-corner, :scope > .lane:first-child");
      if (corner) {
        corner
          .querySelectorAll(".emd-corner-tools, .emd-popover")
          .forEach((el) => el.remove());
      }
    }
    clone
      .querySelectorAll(
        "#emd-history-btn, #emd-history-pop, #emd-edit-help-pop, .emd-edit-overlays, .emd-unlock-focus, .emd-rmo-replay, .emd-rmo-replay-btn"
      )
      .forEach((el) => el.remove());
    return clone;
  }

  function analyzeBoard(rawRoot) {
    const root = cleanRootClone(rawRoot) || rawRoot;
    const board = root.querySelector(".board") || root;
    const rawSlices =
      (root.style && root.style.getPropertyValue("--slices")) ||
      (rawRoot && rawRoot.isConnected
        ? getComputedStyle(rawRoot).getPropertyValue("--slices")
        : "");
    const sliceCount = Math.max(0, parseInt(rawSlices, 10) || 0);
    const slices = sliceCount || Math.max(
      0,
      ...[...board.querySelectorAll("[data-slc]")].map((el) => parseInt(el.getAttribute("data-slc"), 10) || 0)
    );

    // USRs: UBA lanes (have .uba siblings / lane text with role).
    const usrs = [];
    const svcs = [];
    const usrLanes = [];
    const svcLanes = [];
    [...board.children].forEach((cell) => {
      if (!cell.classList.contains("lane") || !cell.classList.contains("open")) return;
      if (cell.classList.contains("emd-corner")) return;
      const label = laneLabel(cell);
      if (!label || label === "GWT") return;
      // Peek next sibling class to know band.
      let next = cell.nextElementSibling;
      while (next && next.classList.contains("lane")) next = next.nextElementSibling;
      if (!next) return;
      const laneKey = (next.getAttribute("data-lane") || "").trim();
      if (next.classList.contains("uba")) {
        usrs.push(label);
        usrLanes.push({ name: label, lane: laneKey });
      } else if (next.classList.contains("lba")) {
        if (!svcs.includes(label)) {
          svcs.push(label);
          svcLanes.push({ name: label, lane: laneKey });
        }
      }
    });

    // WFLs (skip blank gap filler .wfl cells without goal text or span)
    const wfls = [...board.querySelectorAll(":scope > .wfl")]
      .filter((w) => w.hasAttribute("data-span") || text(w.querySelector("span") || w))
      .map((w, i) => {
        const start = parseInt(w.getAttribute("data-slc"), 10) || 1;
        const span = parseInt(w.getAttribute("data-span"), 10) || 1;
        return {
          n: i + 1,
          goal: text(w.querySelector("span") || w),
          start,
          end: start + span - 1,
          span,
        };
      });

    function wflFor(slc) {
      return wfls.find((w) => slc >= w.start && slc <= w.end) || null;
    }

    function slcLbl(slc) {
      const w = wflFor(slc);
      return w ? w.n + "." + (slc - w.start + 1) : String(slc);
    }

    // Index cards per slice (MBA / LBA / UBA only — not GWT copies).
    const mbaBySlc = {};
    const lbaBySlc = {};
    const ubaBySlc = {};
    for (let s = 1; s <= slices; s++) {
      mbaBySlc[s] = [];
      lbaBySlc[s] = [];
      ubaBySlc[s] = [];
    }
    board.querySelectorAll(":scope > .mba[data-slc]").forEach((cell) => {
      const s = parseInt(cell.getAttribute("data-slc"), 10);
      if (!mbaBySlc[s]) mbaBySlc[s] = [];
      cell.querySelectorAll(":scope > article").forEach((a) => mbaBySlc[s].push(a));
    });
    board.querySelectorAll(":scope > .lba[data-slc]").forEach((cell) => {
      const s = parseInt(cell.getAttribute("data-slc"), 10);
      const lane = cell.getAttribute("data-lane") || "";
      if (!lbaBySlc[s]) lbaBySlc[s] = [];
      cell.querySelectorAll(":scope > article").forEach((a) => {
        a._emdSvcLane = lane;
        lbaBySlc[s].push(a);
      });
    });
    board.querySelectorAll(":scope > .uba[data-slc]").forEach((cell) => {
      const s = parseInt(cell.getAttribute("data-slc"), 10);
      const lane = cell.getAttribute("data-lane") || "";
      if (!ubaBySlc[s]) ubaBySlc[s] = [];
      // Match USR display name for this lane.
      let usr = usrs.find((u) => u.toLowerCase().startsWith(lane.replace(/-/g, " "))) || "";
      if (!usr) {
        // Fallback: find UBA lane row whose data-lane matches via first uba of that lane.
        usr = usrs.find((u) => {
          const name = u.replace(/\s*\(.*$/, "").trim().toLowerCase().replace(/\s+/g, "-");
          return name === lane;
        }) || "";
      }
      cell.querySelectorAll(":scope > article, :scope > .pro-dock > article").forEach((a) => {
        a._emdUsr = usr;
        a._emdUsrLane = lane;
        ubaBySlc[s].push(a);
      });
    });

    function svcNameForEvt(card) {
      const lane = card._emdSvcLane || "";
      if (!lane) return svcs[0] || "";
      const hit = svcs.find((s) => s.toLowerCase().replace(/\s+/g, "-") === lane);
      return hit || lane;
    }

    // Catalog keyed by title (first appearance).
    const comCatalog = new Map();
    const evtCatalog = new Map();
    const rmoCatalog = new Map();
    const errCatalog = new Map();
    const mapCatalog = [];
    const cards = [];

    for (let s = 1; s <= slices; s++) {
      ubaBySlc[s].forEach((card) => {
        const k = kindOf(card);
        cards.push({
          id: card.id || "",
          kind: prefix(k),
          title: cardTitle(card),
          slc: s,
          slcLabel: slcLbl(s),
          lane: card._emdUsrLane || "",
          props: propPairs(card),
          collections: collections(card),
        });
      });
      mbaBySlc[s].forEach((card) => {
        const k = kindOf(card);
        const title = cardTitle(card);
        cards.push({
          id: card.id || "",
          kind: prefix(k),
          title,
          slc: s,
          slcLabel: slcLbl(s),
          lane: "",
          props: propPairs(card),
          collections: collections(card),
        });
        if (k === "com" && !comCatalog.has(title)) {
          const from =
            ubaBySlc[s].find((a) => kindOf(a) === "scr" || kindOf(a) === "pro") || null;
          const to =
            lbaBySlc[s].find((a) => kindOf(a) === "evt") ||
            lbaBySlc[s].find((a) => kindOf(a) === "err") ||
            null;
          comCatalog.set(title, {
            title,
            props: formatSchemaNames(card),
            from: from ? prefix(kindOf(from)) + " " + cardTitle(from) : "",
            to: to ? prefix(kindOf(to)) + " " + cardTitle(to) : "",
            fails: "",
            card,
          });
          mapsNear(card).forEach((raw) => {
            const m = parseMap(raw);
            mapCatalog.push({
              ...m,
              on:
                "COM " +
                title +
                " → " +
                (to ? prefix(kindOf(to)) + " " + cardTitle(to) : "?") +
                " (SLC" +
                slcLbl(s) +
                ")",
            });
          });
        }
        if (k === "rmo" && !rmoCatalog.has(title)) {
          const schema = formatSchemaNames(card);
          const isColl = schema.includes("[");
          rmoCatalog.set(title, {
            title,
            props: isColl ? "" : schema,
            collections: isColl ? schema : "",
            from: [],
            to: "",
            svc: svcs[0] || "",
            card,
          });
          mapsNear(card).forEach((raw) => {
            const m = parseMap(raw);
            mapCatalog.push({
              ...m,
              on: "→ RMO " + title + " (SLC" + slcLbl(s) + ")",
            });
          });
        }
      });
      lbaBySlc[s].forEach((card) => {
        const k = kindOf(card);
        const title = cardTitle(card);
        cards.push({
          id: card.id || "",
          kind: prefix(k),
          title,
          slc: s,
          slcLabel: slcLbl(s),
          lane: card._emdSvcLane || "",
          props: propPairs(card),
          collections: collections(card),
        });
        if (k === "evt" && !evtCatalog.has(title)) {
          const fromCom = mbaBySlc[s].find((a) => kindOf(a) === "com");
          evtCatalog.set(title, {
            title,
            svc: svcNameForEvt(card),
            props: formatSchemaNames(card),
            from: fromCom ? "COM " + cardTitle(fromCom) : "",
            to: [],
            card,
          });
        }
        if (k === "err" && !errCatalog.has(title)) {
          const fromCom = mbaBySlc[s].find((a) => kindOf(a) === "com");
          errCatalog.set(title, {
            title,
            on: fromCom ? "COM " + cardTitle(fromCom) + " (SLC" + slcLbl(s) + ")" : "SLC" + slcLbl(s),
            to: "",
            card,
            slc: s,
          });
        }
      });
    }

    // Joins
    const joinsRaw = (root.getAttribute("data-joins") || "")
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    const arrows = [];
    const joins = [];
    joinsRaw.forEach((pair) => {
      const [fromId, toId] = pair.split(":").map((s) => s.trim());
      if (!fromId || !toId) return;
      const fromEl = byId(root, fromId);
      const toEl = byId(root, toId);
      if (!fromEl || !toEl) return;
      const fk = kindOf(fromEl);
      const tk = kindOf(toEl);
      const fs = sliceOf(fromEl);
      const ts = sliceOf(toEl);
      const ft = cardTitle(fromEl);
      const tt = cardTitle(toEl);
      const line =
        prefix(fk) +
        " " +
        ft +
        " (SLC" +
        slcLbl(fs) +
        ") → " +
        prefix(tk) +
        " " +
        tt +
        " (SLC" +
        slcLbl(ts) +
        ")";
      arrows.push({ line, fk, tk, fromEl, toEl, fs, ts });
      joins.push({
        fromId,
        toId,
        fromKind: prefix(fk),
        toKind: prefix(tk),
        fromTitle: ft,
        toTitle: tt,
        fromSlc: fs,
        fromSlcLabel: slcLbl(fs),
        toSlc: ts,
        toSlcLabel: slcLbl(ts),
        band: fk === "rmo" && tk === "scr" && ts > fs ? "upper" : "lower",
      });

      if (fk === "evt" && tk === "rmo") {
        if (evtCatalog.has(ft)) {
          const list = evtCatalog.get(ft).to;
          const label = "RMO " + tt;
          if (!list.includes(label)) list.push(label);
        }
        if (rmoCatalog.has(tt)) {
          const list = rmoCatalog.get(tt).from;
          const label = "EVT " + ft;
          if (!list.includes(label)) list.push(label);
        }
      }
      if (fk === "rmo" && tk === "scr") {
        if (rmoCatalog.has(ft)) {
          rmoCatalog.get(ft).to = "SCR " + tt;
        }
      }
      if (fk === "err" && tk === "scr") {
        if (errCatalog.has(ft)) {
          errCatalog.get(ft).to = "SCR " + tt + " (SLC" + slcLbl(ts) + ")";
        }
        // Attach fails to COM of that ERR's slice.
        const errMeta = errCatalog.get(ft);
        if (errMeta) {
          const com = mbaBySlc[errMeta.slc] && mbaBySlc[errMeta.slc].find((a) => kindOf(a) === "com");
          if (com && comCatalog.has(cardTitle(com))) {
            const c = comCatalog.get(cardTitle(com));
            const fail = "ERR " + ft + " → SCR " + tt;
            c.fails = c.fails ? c.fails + "; " + fail : fail;
          }
        }
      }
    });

    // RMO → same-slice SCR as catalog to when missing.
    rmoCatalog.forEach((meta) => {
      if (meta.to) return;
      for (let s = 1; s <= slices; s++) {
        const hit = mbaBySlc[s].find((a) => kindOf(a) === "rmo" && cardTitle(a) === meta.title);
        if (!hit) continue;
        const scr = ubaBySlc[s].find((a) => kindOf(a) === "scr" || kindOf(a) === "pro");
        if (scr) {
          meta.to = prefix(kindOf(scr)) + " " + cardTitle(scr);
          break;
        }
      }
    });

    // Fill evt to: none
    evtCatalog.forEach((meta) => {
      if (!meta.to.length) meta.to = ["none"];
    });

    // Slice types
    const comSlices = [];
    const rmoSlices = [];
    const navSlices = [];
    const sliceMeta = [];
    for (let s = 1; s <= slices; s++) {
      const hasCom = mbaBySlc[s].some((a) => kindOf(a) === "com");
      const hasRmo = mbaBySlc[s].some((a) => kindOf(a) === "rmo");
      const hasErr = lbaBySlc[s].some((a) => kindOf(a) === "err");
      const wfl = wflFor(s);
      const slbl = slcLbl(s);
      if (hasCom) comSlices.push(hasErr ? "SLC" + slbl + " (ERR)" : "SLC" + slbl);
      else if (hasRmo) rmoSlices.push("SLC" + slbl);
      else navSlices.push("SLC" + slbl);
      sliceMeta.push({
        slc: s,
        slcLabel: slbl,
        type: hasCom ? "COM" : hasRmo ? "RMO" : "NAV",
        hasErr,
        wfl: wfl ? wfl.n : null,
      });
    }

    const title =
      text(document.querySelector("title")) ||
      (wfls[0] && wfls[0].goal) ||
      "EMD";

    return {
      root,
      board,
      title,
      slices,
      usrs,
      svcs,
      usrLanes,
      svcLanes,
      wfls,
      wflFor,
      slcLbl,
      mbaBySlc,
      lbaBySlc,
      ubaBySlc,
      svcNameForEvt,
      comCatalog,
      evtCatalog,
      rmoCatalog,
      errCatalog,
      mapCatalog,
      arrows,
      joins,
      comSlices,
      rmoSlices,
      navSlices,
      sliceMeta,
      cards,
    };
  }

  function buildAst(rawRoot) {
    const info = analyzeBoard(rawRoot);
    const {
      board,
      title,
      slices,
      usrs,
      svcs,
      wfls,
      wflFor,
      slcLbl,
      mbaBySlc,
      lbaBySlc,
      ubaBySlc,
      svcNameForEvt,
      comCatalog,
      evtCatalog,
      rmoCatalog,
      errCatalog,
      mapCatalog,
      arrows,
      comSlices,
      rmoSlices,
      navSlices,
    } = info;

    const out = [];
    out.push("# EMD: " + title);
    out.push("");
    out.push("**USRs:** " + (usrs.length ? usrs.join(", ") : "(none)"));
    out.push("**SVCs:** " + (svcs.length ? svcs.join(", ") : "(none)"));
    out.push("");

    out.push("**COMs:**");
    if (!comCatalog.size) out.push("(none)");
    comCatalog.forEach((c) => {
      out.push("- COM " + c.title);
      out.push("  - properties: " + (c.props || "(none)"));
      if (c.from) out.push("  - from: " + c.from);
      if (c.to) out.push("  - to: " + c.to);
      if (c.fails) out.push("  - fails: " + c.fails);
    });

    out.push("**EVTs:**");
    if (!evtCatalog.size) out.push("(none)");
    evtCatalog.forEach((e) => {
      out.push("- EVT " + e.title + " (" + e.svc + ")");
      out.push("  - properties: " + (e.props || "(none)"));
      if (e.from) out.push("  - from: " + e.from);
      out.push("  - to: " + e.to.join(", "));
    });

    out.push("**RMOs:**");
    if (!rmoCatalog.size) out.push("(none)");
    rmoCatalog.forEach((r) => {
      out.push("- RMO " + r.title + (r.svc ? " (" + r.svc + ")" : ""));
      if (r.collections) out.push("  - collections: " + r.collections);
      else out.push("  - properties: " + (r.props || "(none)"));
      out.push("  - from: " + (r.from.length ? r.from.join(", ") : "none"));
      if (r.to) out.push("  - to: " + r.to);
    });

    out.push("");
    out.push("**WFLs:**");
    if (!wfls.length) out.push("(none)");
    wfls.forEach((w) => {
      out.push(
        "- WFL" + w.n + " " + w.goal + ": SLC" + slcLbl(w.start) + "–SLC" + slcLbl(w.end)
      );
    });

    out.push("");
    out.push("**MAPs:**");
    if (!mapCatalog.length) out.push("(none)");
    else {
      mapCatalog.forEach((m) => {
        out.push(
          "- MAP " + m.name + ": " + m.inputs + " → " + m.outputs + ", on " + m.on
        );
      });
    }

    out.push("");
    out.push("**ERRs:**");
    if (!errCatalog.size) out.push("(none)");
    else {
      errCatalog.forEach((e) => {
        out.push(
          "- ERR " + e.title + ", on " + e.on + (e.to ? " → " + e.to : "")
        );
      });
    }

    // Diagram table
    out.push("");
    out.push("**Diagram:**");
    out.push("");
    const header = ["| |"].concat(
      Array.from({ length: slices }, (_, i) => " SLC" + slcLbl(i + 1) + " |")
    );
    out.push(header.join(""));
    out.push(
      "|" +
        Array.from({ length: slices + 1 }, () => "---").join("|") +
        "|"
    );

    // WFL row
    const wflRow = ["| **WFL** |"];
    for (let s = 1; s <= slices; s++) {
      const w = info.wflFor(s);
      if (!w) {
        wflRow.push(" |");
        continue;
      }
      if (s === w.start) wflRow.push(" WFL" + w.n + " " + w.goal + " |");
      else wflRow.push(" WFL" + w.n + " |");
    }
    out.push(wflRow.join(""));

    usrs.forEach((usr) => {
      const laneKey = usr
        .replace(/\s*\(.*$/, "")
        .trim()
        .toLowerCase()
        .replace(/\s+/g, "-");
      const row = ["| **UBA: " + usr + "** |"];
      for (let s = 1; s <= slices; s++) {
        const cards = ubaBySlc[s].filter((a) => {
          const u = a._emdUsr || "";
          const key = u
            .replace(/\s*\(.*$/, "")
            .trim()
            .toLowerCase()
            .replace(/\s+/g, "-");
          return key === laneKey || !u;
        });
        // Prefer cards whose lane matches; if _emdUsr empty, check cell data-lane.
        const cellCards = [
          ...board.querySelectorAll(
            ':scope > .uba[data-slc="' + s + '"][data-lane="' + laneKey + '"] > article, ' +
            ':scope > .uba[data-slc="' + s + '"][data-lane="' + laneKey + '"] > .pro-dock > article'
          ),
        ];
        const use = cellCards.length ? cellCards : cards.filter((a) => (a._emdUsr || "") === usr);
        if (!use.length) {
          row.push(" |");
          continue;
        }
        row.push(
          " " +
            use.map((a) => prefix(kindOf(a)) + " " + cardTitle(a)).join(", ") +
            " |"
        );
      }
      out.push(row.join(""));
    });

    const mbaRow = ["| **MBA** |"];
    for (let s = 1; s <= slices; s++) {
      const cards = mbaBySlc[s];
      if (!cards.length) {
        mbaRow.push(" |");
        continue;
      }
      const maps = cards.flatMap((c) => mapsNear(c).map((m) => "MAP " + parseMap(m).name));
      mbaRow.push(
        " " +
          cards.map((a) => prefix(kindOf(a)) + " " + cardTitle(a)).join(", ") +
          (maps.length ? " ← " + maps.join(", ") : "") +
          " |"
      );
    }
    out.push(mbaRow.join(""));

    svcs.forEach((svc) => {
      const laneKey = svc.toLowerCase().replace(/\s+/g, "-");
      const row = ["| **LBA: " + svc + "** |"];
      for (let s = 1; s <= slices; s++) {
        const cellCards = [
          ...board.querySelectorAll(
            ':scope > .lba[data-slc="' + s + '"][data-lane="' + laneKey + '"] > article'
          ),
        ];
        if (!cellCards.length) {
          row.push(" |");
          continue;
        }
        row.push(
          " " +
            cellCards.map((a) => prefix(kindOf(a)) + " " + cardTitle(a)).join(", ") +
            " |"
        );
      }
      out.push(row.join(""));
    });

    const gwtRow = ["| **GWT** |"];
    for (let s = 1; s <= slices; s++) {
      const cell = board.querySelector(':scope > .gwt[data-slc="' + s + '"]');
      const has = cell && cell.querySelector("article");
      gwtRow.push(has ? " yes |" : " |");
    }
    out.push(gwtRow.join(""));

    out.push("");
    out.push("**Slice types:**");
    if (comSlices.length) out.push("- COM slices: " + comSlices.join(", "));
    if (rmoSlices.length) out.push("- RMO slices: " + rmoSlices.join(", "));
    if (navSlices.length) out.push("- NAV slices: " + navSlices.join(", "));

    out.push("");
    out.push("**Arrows between SLCs:**");
    if (!arrows.length) out.push("(none)");
    else arrows.forEach((a) => out.push("- " + a.line));

    out.push("");
    out.push("**Properties:**");
    out.push("");

    wfls.forEach((w) => {
      out.push("**WFL" + w.n + " " + w.goal + " (SLC" + slcLbl(w.start) + "–SLC" + slcLbl(w.end) + ")**");
      out.push("");
      for (let s = w.start; s <= w.end; s++) {
        const hasCom = mbaBySlc[s].some((a) => kindOf(a) === "com");
        const hasRmo = mbaBySlc[s].some((a) => kindOf(a) === "rmo");
        const hasErr = lbaBySlc[s].some((a) => kindOf(a) === "err");
        const kind = hasCom
          ? hasErr
            ? "COM slice, ERR"
            : "COM slice"
          : hasRmo
            ? "RMO slice"
            : "NAV slice";
        out.push("**SLC" + slcLbl(s) + " (" + kind + ")**");
        ubaBySlc[s].forEach((a) => {
          const k = kindOf(a);
          if (k === "scr") {
            scrLines(a, a._emdUsr || "").forEach((line) => out.push(line));
          } else if (k === "pro") {
            const who = a._emdUsr ? " (" + a._emdUsr.replace(/\s*\(.*$/, "").trim() + ")" : "";
            const pairs = propPairs(a);
            const propTail = pairs.length ? ": " + pairs.map((p) => p.name + (p.value ? " = " + p.value : "")).join(", ") : "";
            out.push("- PRO " + cardTitle(a) + who + propTail);
          }
        });
        mbaBySlc[s].forEach((a) => {
          const k = kindOf(a);
          out.push(cardPropLine(k, a, k === "rmo" ? svcs[0] || "" : ""));
          mapsNear(a).forEach((raw) => {
            const m = parseMap(raw);
            out.push("  - MAP " + m.name + ": " + m.inputs + " → " + m.outputs);
          });
        });
        lbaBySlc[s].forEach((a) => {
          const k = kindOf(a);
          out.push(cardPropLine(k, a, k === "evt" || k === "err" ? svcNameForEvt(a) : ""));
        });
        const gwtCell = board.querySelector(':scope > .gwt[data-slc="' + s + '"]');
        gwtLines(gwtCell).forEach((line) => out.push(line));
        out.push("");
      }
    });

    // Orphan slices (no WFL)
    const covered = new Set();
    wfls.forEach((w) => {
      for (let s = w.start; s <= w.end; s++) covered.add(s);
    });
    const orphans = [];
    for (let s = 1; s <= slices; s++) if (!covered.has(s)) orphans.push(s);
    if (orphans.length) {
      out.push("**(unassigned slices)**");
      out.push("");
      orphans.forEach((s) => {
        out.push("**SLC" + slcLbl(s) + "**");
        ubaBySlc[s].forEach((a) => {
          if (kindOf(a) === "scr") scrLines(a, a._emdUsr || "").forEach((l) => out.push(l));
          else out.push(cardPropLine(kindOf(a), a, ""));
        });
        mbaBySlc[s].forEach((a) => out.push(cardPropLine(kindOf(a), a, "")));
        lbaBySlc[s].forEach((a) =>
          out.push(cardPropLine(kindOf(a), a, svcNameForEvt(a)))
        );
        out.push("");
      });
    }

    return out.join("\n").replace(/\n{3,}/g, "\n\n") + "\n";
  }

  function downloadAst(opts) {
    const root = document.querySelector("main.emd");
    if (!root) return "";
    const md = buildAst(root);
    if (!opts || opts.download !== false) {
      const blob = new Blob([md], { type: "text/markdown;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = "EMD.md";
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
    }
    return md;
  }

  function activeRoot(root) {
    return root || (typeof document !== "undefined" ? document.querySelector("main.emd") : null);
  }

  function getAst(root) {
    const r = activeRoot(root);
    return r ? buildAst(r) : "";
  }

  function getBoardHtml(root) {
    const r = activeRoot(root);
    if (!r) return "";
    const clone = cleanRootClone(r);
    return clone ? clone.outerHTML : "";
  }

  function listWorkflows(root) {
    const r = activeRoot(root);
    return r ? analyzeBoard(r).wfls : [];
  }

  function listSlices(root) {
    const r = activeRoot(root);
    return r ? analyzeBoard(r).sliceMeta : [];
  }

  function listUsers(root) {
    const r = activeRoot(root);
    return r ? analyzeBoard(r).usrLanes : [];
  }

  function listServices(root) {
    const r = activeRoot(root);
    return r ? analyzeBoard(r).svcLanes : [];
  }

  function listCards(filter, root) {
    const r = activeRoot(root);
    if (!r) return [];
    let list = analyzeBoard(r).cards;
    if (filter && typeof filter === "object") {
      if (filter.kind) {
        const want = String(filter.kind).toUpperCase();
        list = list.filter((c) => c.kind === want);
      }
      if (filter.slc != null) {
        const slc = Number(filter.slc);
        list = list.filter((c) => c.slc === slc);
      }
      if (filter.lane) {
        const lane = String(filter.lane);
        list = list.filter((c) => c.lane === lane);
      }
      if (filter.title) {
        const q = String(filter.title).toLowerCase();
        list = list.filter((c) => c.title.toLowerCase().includes(q));
      }
    }
    return list;
  }

  function listJoins(root) {
    const r = activeRoot(root);
    return r ? analyzeBoard(r).joins : [];
  }

  function syncCopySelectionBtn() {
    const ta = document.getElementById("emd-ast-text");
    const btn = document.getElementById("emd-ast-copy-sel");
    if (!ta || !btn) return;
    const hasSel = (ta.selectionEnd || 0) > (ta.selectionStart || 0);
    btn.hidden = !hasSel;
  }

  function ensureAstViewer() {
    if (typeof document === "undefined" || !document.body) return null;
    let viewer = document.getElementById("emd-ast-pop");
    if (viewer) return viewer;
    viewer = document.createElement("div");
    viewer.id = "emd-ast-pop";
    viewer.className = "emd-popover emd-ast-pop";
    viewer.setAttribute("role", "dialog");
    viewer.setAttribute("aria-label", "EMD AST Markdown");
    viewer.innerHTML =
      '<div class="emd-ast-head">' +
        '<div class="emd-ast-title-wrap">' +
          '<h2 id="emd-ast-title">EMD AST Markdown</h2>' +
          '<div class="emd-ast-sub">Scroll · Drag or double-click to select · Ctrl+C copies · Read-only</div>' +
        '</div>' +
        '<div class="emd-ast-actions">' +
          '<button type="button" id="emd-ast-copy-sel" data-ast="copy-sel" hidden>Copy Selection</button>' +
          '<button type="button" class="is-primary" data-ast="copy-all">Copy All</button>' +
          '<button type="button" data-ast="download">Save EMD.md</button>' +
          '<button type="button" data-ast="close" aria-label="Close">×</button>' +
        '</div>' +
      '</div>' +
      '<div class="emd-ast-body">' +
        '<pre id="emd-ast-gutter" class="emd-ast-gutter" aria-hidden="true"></pre>' +
        '<textarea id="emd-ast-text" class="emd-ast-text" readonly spellcheck="false" wrap="off"></textarea>' +
      '</div>';
    document.body.appendChild(viewer);
    const ta = viewer.querySelector("#emd-ast-text");
    const gutter = viewer.querySelector("#emd-ast-gutter");
    if (ta && gutter && typeof ta.addEventListener === "function") {
      ta.addEventListener("scroll", () => {
        gutter.scrollTop = ta.scrollTop;
      });
      ["select", "mouseup", "keyup", "input"].forEach((ev) => {
        ta.addEventListener(ev, syncCopySelectionBtn);
      });
    }
    if (typeof viewer.addEventListener === "function") {
      viewer.addEventListener("click", (e) => {
        e.stopPropagation();
        const actBtn = e.target.closest("[data-ast]");
        if (!actBtn) return;
        const area = document.getElementById("emd-ast-text");
        const act = actBtn.dataset.ast;
        if (act === "close") {
          setAstOpen(false);
        } else if (act === "download") {
          downloadAst();
        } else if (act === "copy-all" && area) {
          navigator.clipboard?.writeText(area.value).catch(() => {});
          window.emdSettings?.showToast?.("Copied AST markdown");
        } else if (act === "copy-sel" && area) {
          const s = area.selectionStart || 0;
          const end = area.selectionEnd || 0;
          const text = end > s ? area.value.slice(s, end) : area.value;
          navigator.clipboard?.writeText(text).catch(() => {});
          window.emdSettings?.showToast?.(
            end > s ? "Copied selection" : "Copied AST markdown"
          );
        }
      });
    }
    return viewer;
  }

  function setAstOpen(open, anchorBtn) {
    const viewer = ensureAstViewer();
    if (!viewer) return false;
    const isOpen = !!open;
    if (isOpen) {
      document.querySelectorAll(".emd-popover.is-open").forEach((el) => {
        if (el !== viewer) el.classList.remove("is-open");
      });
      document.querySelectorAll("[aria-expanded='true']").forEach((b) => {
        b.setAttribute("aria-expanded", "false");
      });
      const ta = document.getElementById("emd-ast-text");
      const gutter = document.getElementById("emd-ast-gutter");
      const titleEl = document.getElementById("emd-ast-title");
      const md = getAst() || "";
      const lineCount = md ? md.split("\n").length : 0;
      if (titleEl) {
        titleEl.textContent = "EMD AST Markdown (" + lineCount + " lines)";
      }
      if (gutter) {
        gutter.textContent = Array.from({ length: lineCount }, (_, i) => String(i + 1)).join("\n");
        gutter.scrollTop = 0;
      }
      if (ta) {
        ta.value = md;
        ta.scrollTop = 0;
        ta.scrollLeft = 0;
      }
      syncCopySelectionBtn();
      window.emdSettings?.setHeaderOpen?.(true);
    }
    viewer.classList.toggle("is-open", isOpen);
    const hdrBtn = anchorBtn || document.getElementById("emd-header-ast-btn");
    if (hdrBtn && typeof hdrBtn.setAttribute === "function") {
      hdrBtn.setAttribute("aria-expanded", isOpen ? "true" : "false");
    }
    if (typeof window !== "undefined" && typeof window.dispatchEvent === "function" && typeof Event === "function") {
      window.dispatchEvent(new Event("emd:dialog-change"));
    }
    return isOpen;
  }

  function toggleViewer(anchorBtn) {
    const viewer = ensureAstViewer();
    const currently = !!(viewer && viewer.classList.contains("is-open"));
    return setAstOpen(!currently, anchorBtn);
  }

  function ensureButton(pop) {
    if (document.getElementById("emd-ast-btn")) return;
    const row = document.createElement("div");
    row.className = "emd-settings-actions";
    const btn = document.createElement("button");
    btn.type = "button";
    btn.id = "emd-ast-btn";
    btn.className = "emd-settings-action";
    btn.title = "Open scrollable/selectable EMD.md (AST) viewer";
    btn.textContent = "View / Copy AST";
    if (typeof btn.addEventListener === "function") {
      btn.addEventListener("click", (e) => {
        e.preventDefault();
        e.stopPropagation();
        setAstOpen(true);
      });
    }
    row.appendChild(btn);
    // Place above Modules fieldset when present, else at end.
    const modules = document.getElementById("emd-modules-fieldset");
    if (modules) pop.insertBefore(row, modules);
    else pop.appendChild(row);
  }

  function whenSettings(done) {
    const pop = document.getElementById("emd-settings-pop");
    if (pop) {
      done(pop);
      return;
    }
    const observer = new MutationObserver(() => {
      const found = document.getElementById("emd-settings-pop");
      if (!found) return;
      observer.disconnect();
      done(found);
    });
    observer.observe(document.documentElement, { childList: true, subtree: true });
  }

  const astApi = {
    build: buildAst,
    download: downloadAst,
    openViewer: () => setAstOpen(true),
    closeViewer: () => setAstOpen(false),
    toggleViewer,
    cleanRootClone,
    analyzeBoard,
    getAst,
    getBoardHtml,
    listWorkflows,
    listSlices,
    listUsers,
    listServices,
    listCards,
    listJoins,
  };

  if (typeof window !== "undefined") {
    window.emdAst = astApi;
    window.emd = Object.assign(window.emd || {}, {
      getAst: () => getAst(),
      getBoardHtml: () => getBoardHtml(),
      exportAst: (opts) => downloadAst(opts),
      listWorkflows: () => listWorkflows(),
      listSlices: () => listSlices(),
      listUsers: () => listUsers(),
      listServices: () => listServices(),
      listCards: (filter) => listCards(filter),
      listJoins: () => listJoins(),
    });
  }

  if (typeof document !== "undefined") {
    whenSettings((pop) => {
      ensureButton(pop);
      ensureAstViewer();
      const gear = document.getElementById("emd-settings-btn");
      if (gear && typeof gear.addEventListener === "function") {
        gear.addEventListener("click", () => ensureButton(pop));
      }
    });
    if (typeof window !== "undefined" && typeof window.addEventListener === "function") {
      window.addEventListener("emd:settings-mounted", (e) => {
        const pop = (e && e.detail && e.detail.pop) || document.getElementById("emd-settings-pop");
        if (pop) ensureButton(pop);
        ensureAstViewer();
      });
    }
  }
})();
