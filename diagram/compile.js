/**
 * Deterministic EMD.md -> .emd / .emd.html compiler.
 * Dual-mode: works in browsers (window.emdCompile) and Node.js (module.exports).
 */
(function (rootScope) {
  function escHtml(str) {
    return String(str == null ? "" : str)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function kebab(str) {
    const out = String(str || "")
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "");
    return out || "item";
  }

  function laneKeyOf(label) {
    const base = String(label || "").replace(/\s*\(.*$/, "").trim();
    return kebab(base || label);
  }

  function splitCsvTop(str) {
    return String(str || "")
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
  }

  function parseKvList(raw) {
    const pairs = [];
    const text = String(raw || "").trim();
    if (!text || /^\(empty\)$/i.test(text)) return pairs;
    // Match `key = value` segments separated by commas where next segment has `=`
    const parts = text.split(/,\s*(?=[A-Za-z0-9_.-]+\s*=)/);
    for (const part of parts) {
      const eq = part.indexOf("=");
      if (eq <= 0) continue;
      const name = part.slice(0, eq).trim();
      let value = part.slice(eq + 1).trim();
      if (/^\(empty\)$/i.test(value)) value = "";
      pairs.push({ name, value });
    }
    return pairs;
  }

  function stripCardNote(cellText) {
    let s = String(cellText || "").trim();
    // Strip trailing `← MAP ...`
    s = s.replace(/\s*←\s*MAP\s+.+$/i, "").trim();
    // Strip trailing `(title)` or similar annotation in diagram table
    s = s.replace(/\s*\((?:title|summary)\)\s*$/i, "").trim();
    return s;
  }

  function parseDiagramCellCards(cellText) {
    const cleaned = stripCardNote(cellText);
    if (!cleaned) return [];
    const items = [];
    const parts = cleaned.split(/,\s*(?=(?:SCR|PRO|COM|RMO|EVT|ERR)\b)/);
    for (const part of parts) {
      const m = part.trim().match(/^(SCR|PRO|COM|RMO|EVT|ERR)\s+(.+)$/);
      if (m) items.push({ kind: m[1].toLowerCase(), title: m[2].trim() });
    }
    return items;
  }

  function parseEmd(markdown) {
    const lines = String(markdown || "").replace(/\r\n/g, "\n").split("\n");
    const ast = {
      title: "EMD",
      usrs: [],
      svcs: [],
      comCatalog: new Map(),
      evtCatalog: new Map(),
      rmoCatalog: new Map(),
      wfls: [],
      maps: [],
      errs: [],
      slices: 0,
      diagram: {
        wflRow: [],
        ubaRows: [],
        mbaRow: [],
        lbaRows: [],
        gwtRow: [],
      },
      arrows: [],
      sliceProps: {},
    };

    let section = "";
    let currentCatalogItem = null;
    let currentCatalogKind = "";
    let currentSlc = 0;
    let currentPropCtx = null; // { type: 'scr' | 'gwt', obj }
    let currentArea = null;

    function ensureSliceProps(slc) {
      if (!ast.sliceProps[slc]) {
        ast.sliceProps[slc] = {
          scrs: [],
          pros: [],
          coms: [],
          rmos: [],
          evts: [],
          errs: [],
          maps: [],
          gwts: [],
        };
      }
      return ast.sliceProps[slc];
    }

    for (let idx = 0; idx < lines.length; idx++) {
      const line = lines[idx];
      const trimmed = line.trim();
      if (!trimmed) continue;

      // Document title
      const titleMatch = trimmed.match(/^#\s+EMD:\s*(.+)$/);
      if (titleMatch && ast.title === "EMD") {
        ast.title = titleMatch[1].trim();
        continue;
      }

      // Inline header fields
      const usrMatch = trimmed.match(/^\*\*USRs:\*\*\s*(.+)$/);
      if (usrMatch) {
        const val = usrMatch[1].trim();
        if (!/^\(none\)$/i.test(val)) {
          ast.usrs = splitCsvTop(val).map((name) => ({ name, lane: laneKeyOf(name) }));
        }
        continue;
      }
      const svcMatch = trimmed.match(/^\*\*SVCs:\*\*\s*(.+)$/);
      if (svcMatch) {
        const val = svcMatch[1].trim();
        if (!/^\(none\)$/i.test(val)) {
          ast.svcs = splitCsvTop(val).map((name) => ({ name, lane: laneKeyOf(name) }));
        }
        continue;
      }

      // Section switches
      const secMatch = trimmed.match(
        /^\*\*(COMs|EVTs|RMOs|WFLs|MAPs|ERRs|Diagram|Slice types|Arrows between SLCs|Properties):\*\*(.*)$/
      );
      if (secMatch) {
        section = secMatch[1];
        currentCatalogItem = null;
        currentCatalogKind = "";
        currentPropCtx = null;
        currentArea = null;
        continue;
      }

      // Catalog sections
      if (section === "COMs" || section === "EVTs" || section === "RMOs") {
        const top = line.match(/^-\s+(COM|EVT|RMO)\s+(.+)$/);
        if (top) {
          const kind = top[1];
          let rest = top[2].trim();
          let svc = "";
          const svcParen = rest.match(/^(.+?)\s*\(([^)]+)\)\s*$/);
          if (svcParen && kind !== "COM") {
            rest = svcParen[1].trim();
            svc = svcParen[2].trim();
          }
          const item = { title: rest, svc, props: [], collections: [], from: "", to: "", fails: "" };
          if (kind === "COM") ast.comCatalog.set(rest, item);
          if (kind === "EVT") ast.evtCatalog.set(rest, item);
          if (kind === "RMO") ast.rmoCatalog.set(rest, item);
          currentCatalogItem = item;
          currentCatalogKind = kind;
          continue;
        }
        const sub = line.match(/^\s+-\s+(properties|collections|from|to|fails):\s*(.+)$/);
        if (sub && currentCatalogItem) {
          const key = sub[1];
          const val = sub[2].trim();
          if (key === "collections") {
            val.split(";").forEach((seg) => {
              const cm = seg.trim().match(/^(?:([A-Za-z0-9 _-]+?)\s+)?\[([^\]]+)\]/);
              if (cm) {
                currentCatalogItem.collections.push({
                  caption: cm[1] ? cm[1].trim() : "",
                  headers: cm[2].split(",").map((h) => h.trim()).filter(Boolean),
                });
              }
            });
          } else if (key === "properties") {
            const bm = val.match(/^\[([^\]]+)\]/);
            if (bm && currentCatalogKind === "RMO") {
              currentCatalogItem.collections.push({
                caption: "",
                headers: bm[1].split(",").map((h) => h.trim()).filter(Boolean),
              });
            } else if (!/^\(none\)$/i.test(val)) {
              currentCatalogItem.props = val
                .replace(/\s*\([^)]*\)\s*$/, "")
                .split(",")
                .map((p) => p.trim())
                .filter(Boolean);
            }
          } else {
            currentCatalogItem[key] = val;
          }
          continue;
        }
      }

      if (section === "WFLs") {
        const wm = trimmed.match(/^-\s+WFL(\d+)\s+(.+?):\s*SLC(\d+)(?:[–-]SLC(\d+))?/);
        if (wm) {
          const start = parseInt(wm[3], 10);
          const end = wm[4] ? parseInt(wm[4], 10) : start;
          ast.wfls.push({
            n: parseInt(wm[1], 10),
            goal: wm[2].trim(),
            start,
            end,
            span: end - start + 1,
          });
        }
        continue;
      }

      if (section === "MAPs") {
        const mm = trimmed.match(/^-\s+MAP\s+([^:]+):\s*(.+?)\s*→\s*([^,]+)(?:,\s*on\s+(.+))?$/);
        if (mm) {
          const slcM = (mm[4] || "").match(/SLC(\d+)/);
          ast.maps.push({
            name: mm[1].trim(),
            inputs: mm[2].trim(),
            outputs: mm[3].trim(),
            on: (mm[4] || "").trim(),
            slc: slcM ? parseInt(slcM[1], 10) : 0,
          });
        }
        continue;
      }

      if (section === "ERRs") {
        const em = trimmed.match(/^-\s+ERR\s+([^,]+)(?:,\s*on\s+(.+))?$/);
        if (em) ast.errs.push({ title: em[1].trim(), detail: (em[2] || "").trim() });
        continue;
      }

      if (section === "Diagram" && trimmed.startsWith("|")) {
        const cells = trimmed.slice(1, trimmed.endsWith("|") ? -1 : undefined).split("|").map((c) => c.trim());
        if (!cells.length) continue;
        // Separator row |---|---|
        if (cells.every((c) => /^:?-+:?$/.test(c))) continue;
        const head = cells[0];
        if (!head && cells.slice(1).some((c) => /^SLC\d+$/i.test(c))) {
          ast.slices = Math.max(ast.slices, cells.length - 1);
          continue;
        }
        const rowCells = cells.slice(1);
        ast.slices = Math.max(ast.slices, rowCells.length);
        if (head === "**WFL**") {
          ast.diagram.wflRow = rowCells;
        } else if (head.startsWith("**UBA:")) {
          const usrName = head.replace(/^\*\*UBA:\s*/, "").replace(/\*\*$/, "").trim();
          const lane = laneKeyOf(usrName);
          if (!ast.usrs.some((u) => u.lane === lane)) {
            ast.usrs.push({ name: usrName, lane });
          }
          ast.diagram.ubaRows.push({ name: usrName, lane, cells: rowCells });
        } else if (head === "**MBA**") {
          ast.diagram.mbaRow = rowCells;
        } else if (head.startsWith("**LBA:")) {
          const svcName = head.replace(/^\*\*LBA:\s*/, "").replace(/\*\*$/, "").trim();
          const lane = laneKeyOf(svcName);
          if (!ast.svcs.some((s) => s.lane === lane)) {
            ast.svcs.push({ name: svcName, lane });
          }
          ast.diagram.lbaRows.push({ name: svcName, lane, cells: rowCells });
        } else if (head === "**GWT**") {
          ast.diagram.gwtRow = rowCells;
        }
        continue;
      }

      if (section === "Arrows between SLCs") {
        const am = trimmed.match(
          /^-\s+(EVT|RMO|ERR)\s+(.+?)\s+\(SLC(\d+)\)\s*→(?:\s*MAP\s+[^→]+→)?\s*(RMO|SCR|PRO)\s+(.+?)\s+\(SLC(\d+)\)/
        );
        if (am) {
          let toTitle = am[5].trim();
          let toUsr = "";
          const usrHint = toTitle.match(/^(.+?)\s*\(([^)]+)\)\s*$/);
          if (usrHint) {
            toTitle = usrHint[1].trim();
            toUsr = usrHint[2].trim();
          }
          ast.arrows.push({
            fromKind: am[1].toLowerCase(),
            fromTitle: am[2].trim(),
            fromSlc: parseInt(am[3], 10),
            toKind: am[4].toLowerCase(),
            toTitle,
            toUsr,
            toSlc: parseInt(am[6], 10),
          });
        }
        continue;
      }

      if (section === "Properties") {
        const slcHead = trimmed.match(/^\*\*SLC(\d+)\b/);
        if (slcHead) {
          currentSlc = parseInt(slcHead[1], 10);
          ast.slices = Math.max(ast.slices, currentSlc);
          ensureSliceProps(currentSlc);
          currentPropCtx = null;
          currentArea = null;
          continue;
        }
        if (/^\*\*WFL\d+/.test(trimmed) || /^\*\*\(unassigned slices\)/.test(trimmed)) {
          currentPropCtx = null;
          currentArea = null;
          continue;
        }
        if (!currentSlc) continue;
        const slcBucket = ensureSliceProps(currentSlc);

        // Top-level bullet in SLCn
        const topBullet = line.match(/^-\s+(.+)$/);
        if (topBullet) {
          currentPropCtx = null;
          currentArea = null;
          const body = topBullet[1].trim();

          const gwtM = body.match(/^(EMD\s+GWT|GWT)\s+timeline(?:\s*\(([^)]+)\))?.*:\s*$/i);
          if (gwtM) {
            const gwtObj = {
              isEmd: /^EMD/i.test(gwtM[1]),
              idHint: gwtM[2] ? gwtM[2].trim() : "",
              cards: [],
            };
            slcBucket.gwts.push(gwtObj);
            currentPropCtx = { type: "gwt", obj: gwtObj };
            continue;
          }

          const scrM = body.match(/^SCR\s+(.+?)(?:\s*\(([^)]+)\))?(?:\s*—.*)?:\s*(.*)$/);
          if (scrM) {
            const scrObj = {
              title: scrM[1].trim(),
              usr: scrM[2] ? scrM[2].trim() : "",
              areas: [],
              flat: [],
            };
            slcBucket.scrs.push(scrObj);
            currentPropCtx = { type: "scr", obj: scrObj };
            continue;
          }

          const proM = body.match(/^PRO\s+(.+?)(?:\s*\(([^)]+)\))?$/);
          if (proM) {
            slcBucket.pros.push({
              title: proM[1].trim(),
              usr: proM[2] ? proM[2].trim() : "",
            });
            continue;
          }

          const cardM = body.match(/^(COM|RMO|EVT|ERR)\s+(.+?)(?:\s*\(([^)]+)\))?(?::\s*(.*))?$/);
          if (cardM) {
            const kind = cardM[1].toLowerCase();
            let title = cardM[2].trim();
            const paren = cardM[3] ? cardM[3].trim() : "";
            const rest = cardM[4] ? cardM[4].trim() : "";
            // Handle `COM Name: k = v` where regex matched colon inside body
            const obj = {
              title,
              svc: paren,
              raw: rest,
              props: parseKvList(rest),
              empty: /^\(empty\)$/i.test(rest),
            };
            slcBucket[kind + "s"].push(obj);
            continue;
          }

          const mapM = body.match(/^MAP\s+([^:]+):\s*(.+)$/);
          if (mapM) {
            slcBucket.maps.push("MAP " + mapM[1].trim() + ": " + mapM[2].trim());
            continue;
          }
          continue;
        }

        // Indented bullet inside SCR or GWT
        const indentM = line.match(/^(\s+)-\s+(.+)$/);
        if (indentM && currentPropCtx) {
          const indent = indentM[1].length;
          const body = indentM[2].trim();
          if (currentPropCtx.type === "gwt") {
            const gm = body.match(/^(COM|RMO|EVT|ERR)\s+(.+?)(?:\s*\(([^)]+)\))?(?::\s*(.*))?$/);
            if (gm) {
              currentPropCtx.obj.cards.push({
                kind: gm[1].toLowerCase(),
                title: gm[2].trim(),
                raw: gm[4] ? gm[4].trim() : "",
                props: parseKvList(gm[4] || ""),
              });
            }
            continue;
          }
          if (currentPropCtx.type === "scr") {
            // Area line: `area Add: ...` or `area Dates (active)`
            const areaM = body.match(/^area\s+([^:(]+?)(?:\s*\([^)]*\))?(?::\s*(.*))?$/i);
            if (areaM && indent <= 4) {
              currentArea = {
                legend: areaM[1].trim(),
                inline: areaM[2] ? areaM[2].trim() : "",
                items: [],
              };
              currentPropCtx.obj.areas.push(currentArea);
              continue;
            }
            if (currentArea && indent >= 4) {
              currentArea.items.push(body);
            } else {
              currentPropCtx.obj.flat.push(body);
            }
          }
        }
      }
    }

    // Derive WFLs from diagram row if **WFLs:** wasn't populated
    if (!ast.wfls.length && ast.diagram.wflRow.length) {
      let cur = null;
      ast.diagram.wflRow.forEach((cell, idx) => {
        const slc = idx + 1;
        const m = cell.match(/^WFL(\d+)\s+(.+)$/);
        if (m) {
          if (cur) ast.wfls.push(cur);
          cur = { n: parseInt(m[1], 10), goal: m[2].trim(), start: slc, end: slc, span: 1 };
        } else if (cur && /^WFL\d+$/.test(cell)) {
          cur.end = slc;
          cur.span = cur.end - cur.start + 1;
        }
      });
      if (cur) ast.wfls.push(cur);
    }

    return ast;
  }

  const PRO_GEAR_SVG =
    '<svg class="gear" viewBox="0 0 24 24" aria-hidden="true">' +
    '<path fill="currentColor" d="M19.14 12.94c.04-.31.06-.63.06-.94s-.02-.63-.06-.94l2.03-1.58a.5.5 0 0 0 .12-.64l-1.92-3.32a.5.5 0 0 0-.6-.22l-2.39.96a7.03 7.03 0 0 0-1.63-.94l-.36-2.54A.5.5 0 0 0 13.9 2h-3.8a.5.5 0 0 0-.49.42l-.36 2.54c-.59.24-1.13.55-1.63.94l-2.39-.96a.5.5 0 0 0-.6.22L2.71 8.48a.5.5 0 0 0 .12.64l2.03 1.58c-.04.31-.06.63-.06.94s.02.63.06.94l-2.03 1.58a.5.5 0 0 0-.12.64l1.92 3.32c.13.22.39.31.6.22l2.39-.96c.5.39 1.04.7 1.63.94l.36 2.54c.05.24.26.42.49.42h3.8c.23 0 .44-.18.49-.42l.36-2.54c.59-.24 1.13-.55 1.63-.94l2.39.96c.22.09.47 0 .6-.22l1.92-3.32a.5.5 0 0 0-.12-.64l-2.03-1.58zM12 15.5A3.5 3.5 0 1 1 12 8.5a3.5 3.5 0 0 1 0 7z"/>' +
    "</svg>";

  function renderPropsDl(pairs) {
    if (!pairs || !pairs.length) return "";
    const rows = pairs
      .map((p) => "<div><dt>" + escHtml(p.name) + "</dt><dd>" + escHtml(p.value) + "</dd></div>")
      .join("");
    return '<dl class="props">' + rows + "</dl>";
  }

  function renderScrFieldItem(itemStr, sliceType) {
    const s = String(itemStr || "").trim();
    if (!s) return "";
    if (/^row,\s*right-aligned$/i.test(s)) return "";
    const dataCls = sliceType === "com" ? "com-data" : sliceType === "rmo" ? "rmo-data" : "";
    const clsAttr = dataCls ? ' class="' + dataCls + '"' : "";

    // `button Next → COM ...` or `button Add (pressed) → COM ...`
    const btnM = s.match(/^button\s+([^→(]+?)(?:\s*\((pressed)\))?(?:\s*→.*)?$/i);
    if (btnM) {
      const pressed = !!btnM[2] || (sliceType === "com" && /→\s*COM/i.test(s));
      const bCls = pressed ? ' class="com-data"' : "";
      return '<div class="row end"><button type="button"' + bCls + ">" + escHtml(btnM[1].trim()) + "</button></div>";
    }

    // `heading ...`
    const headM = s.match(/^heading\s+(.+)$/i);
    if (headM) return '<p class="heading">' + escHtml(headM[1].trim()) + "</p>";

    // `text box Label (prop) = val` or `date picker Label (prop) = val`
    const inputM = s.match(/^(?:text box|date picker|dropdown)\s+([^(]*?)\(([^)]+)\)(?:\s*=\s*(.*))?$/i);
    if (inputM) {
      const label = inputM[1].trim() || inputM[2].trim();
      const prop = inputM[2].trim();
      let val = (inputM[3] || "").trim();
      if (/^\(empty\)$/i.test(val)) val = "";
      const isDate = /^date/i.test(s);
      const labCls = isDate ? "date" : "text";
      const typeAttr = isDate ? ' type="date"' : "";
      return (
        '<label class="' + labCls + '">' + escHtml(label) +
        " <input" + clsAttr + typeAttr + ' data-prop="' + escHtml(prop) + '" value="' + escHtml(val) + '" readonly></label>'
      );
    }

    // `label Caption (prop) = val`
    const labM = s.match(/^label\s+([^(]*?)\(([^)]+)\)(?:\s*=\s*(.*))?$/i);
    if (labM) {
      const caption = labM[1].trim();
      const prop = labM[2].trim();
      const val = (labM[3] || "").trim();
      return (
        '<p class="label">' +
        (caption ? escHtml(caption) + " " : "") +
        '<span data-prop="' + escHtml(prop) + '">' + escHtml(val) + "</span></p>"
      );
    }

    // Exported format: `Caption (prop) = val` or `prop = val`
    const expM = s.match(/^([^(]+?)\s*\(([^)]+)\)(?:\s*=\s*(.*))?$/);
    if (expM) {
      const label = expM[1].trim();
      const prop = expM[2].trim();
      const val = (expM[3] || "").trim();
      return (
        '<label class="text">' + escHtml(label) +
        " <input" + clsAttr + ' data-prop="' + escHtml(prop) + '" value="' + escHtml(val) + '" readonly></label>'
      );
    }
    const kvM = s.match(/^([A-Za-z0-9_.-]+)\s*=\s*(.*)$/);
    if (kvM) {
      return (
        '<label class="text">' + escHtml(kvM[1]) +
        " <input" + clsAttr + ' data-prop="' + escHtml(kvM[1]) + '" value="' + escHtml(kvM[2].trim()) + '" readonly></label>'
      );
    }
    return '<p class="label">' + escHtml(s) + "</p>";
  }

  function renderScrAreasOrWire(scrInfo, title, sliceType) {
    if (!scrInfo || (!scrInfo.areas.length && !scrInfo.flat.length)) {
      return '<div class="wire"><div class="col"><p class="heading">' + escHtml(title) + "</p></div></div>";
    }
    let body = "";
    if (scrInfo.areas.length) {
      body = scrInfo.areas
        .map((area) => {
          const items = area.items.length
            ? area.items
            : area.inline && !/^\(empty\)$/i.test(area.inline)
              ? area.inline.split(";").map((x) => x.trim()).filter(Boolean)
              : [];
          const inner = items.map((item) => renderScrFieldItem(item, sliceType)).join("");
          return '<fieldset class="area"><legend>' + escHtml(area.legend) + "</legend>" + inner + "</fieldset>";
        })
        .join("");
    } else {
      body = scrInfo.flat.map((item) => renderScrFieldItem(item, sliceType)).join("");
    }
    return '<div class="wire"><div class="col">' + body + "</div></div>";
  }

  function renderRmoBody(rmoInfo, catalogEntry) {
    if (rmoInfo && rmoInfo.props && rmoInfo.props.length) {
      return renderPropsDl(rmoInfo.props);
    }
    if (catalogEntry && catalogEntry.collections.length) {
      const showCaption = catalogEntry.collections.length > 1 || !!catalogEntry.collections[0].caption;
      const tables = catalogEntry.collections
        .map((col) => {
          const cap = showCaption && col.caption ? "<caption>" + escHtml(col.caption) + "</caption>" : "";
          const ths = col.headers.map((h) => "<th>" + escHtml(h) + "</th>").join("");
          return '<table class="collection">' + cap + "<thead><tr>" + ths + "</tr></thead><tbody></tbody></table>";
        })
        .join("");
      return '<div class="props">' + tables + "</div>";
    }
    if (catalogEntry && catalogEntry.props.length && !(rmoInfo && rmoInfo.empty)) {
      return renderPropsDl(catalogEntry.props.map((name) => ({ name, value: "" })));
    }
    return "";
  }

  function compileAst(ast) {
    const slices = Math.max(1, ast.slices || 0);
    const usedIds = new Set();
    function allocId(prefix, title) {
      const base = prefix + "-" + kebab(title);
      if (!usedIds.has(base)) {
        usedIds.add(base);
        return base;
      }
      let n = 2;
      while (usedIds.has(base + "-" + n)) n++;
      const id = base + "-" + n;
      usedIds.add(id);
      return id;
    }

    // Determine slice types from MBA / LBA diagram & props
    const sliceKind = {};
    for (let s = 1; s <= slices; s++) {
      const mbaCards = parseDiagramCellCards(ast.diagram.mbaRow[s - 1] || "");
      const sp = ast.sliceProps[s] || {};
      if (mbaCards.some((c) => c.kind === "com") || (sp.coms && sp.coms.length)) sliceKind[s] = "com";
      else if (mbaCards.some((c) => c.kind === "rmo") || (sp.rmos && sp.rmos.length)) sliceKind[s] = "rmo";
      else sliceKind[s] = "nav";
    }

    // Pre-allocate card IDs per slice + band for arrow resolution
    const ubaPlacements = new Map(); // `${lane}:${s}` -> [{ kind, title, id }]
    const mbaPlacements = new Map(); // s -> [{ kind, title, id }]
    const lbaPlacements = new Map(); // `${lane}:${s}` -> [{ kind, title, id }]
    const cardsBySlc = {};
    for (let s = 1; s <= slices; s++) cardsBySlc[s] = [];

    ast.usrs.forEach((usr, uIdx) => {
      const row = ast.diagram.ubaRows[uIdx];
      for (let s = 1; s <= slices; s++) {
        let items = row ? parseDiagramCellCards(row.cells[s - 1] || "") : [];
        if (!items.length && uIdx === 0 && ast.sliceProps[s]) {
          if (ast.sliceProps[s].scrs.length) {
            items = ast.sliceProps[s].scrs.map((x) => ({ kind: "scr", title: x.title }));
          } else if (ast.sliceProps[s].pros.length) {
            items = ast.sliceProps[s].pros.map((x) => ({ kind: "pro", title: x.title }));
          }
        }
        const placed = items.map((c) => {
          const id = allocId(c.kind, c.title);
          const rec = { ...c, id, usr: usr.name, lane: usr.lane };
          cardsBySlc[s].push(rec);
          return rec;
        });
        ubaPlacements.set(usr.lane + ":" + s, placed);
      }
    });

    for (let s = 1; s <= slices; s++) {
      let items = parseDiagramCellCards(ast.diagram.mbaRow[s - 1] || "");
      if (!items.length && ast.sliceProps[s]) {
        if (ast.sliceProps[s].coms.length) items = ast.sliceProps[s].coms.map((x) => ({ kind: "com", title: x.title }));
        else if (ast.sliceProps[s].rmos.length) items = ast.sliceProps[s].rmos.map((x) => ({ kind: "rmo", title: x.title }));
      }
      const placed = items.map((c) => {
        const id = allocId(c.kind, c.title);
        const rec = { ...c, id };
        cardsBySlc[s].push(rec);
        return rec;
      });
      mbaPlacements.set(s, placed);
    }

    ast.svcs.forEach((svc, lIdx) => {
      const row = ast.diagram.lbaRows[lIdx];
      for (let s = 1; s <= slices; s++) {
        let items = row ? parseDiagramCellCards(row.cells[s - 1] || "") : [];
        if (!items.length && lIdx === 0 && ast.sliceProps[s]) {
          if (ast.sliceProps[s].evts.length) items = ast.sliceProps[s].evts.map((x) => ({ kind: "evt", title: x.title }));
          else if (ast.sliceProps[s].errs.length) items = ast.sliceProps[s].errs.map((x) => ({ kind: "err", title: x.title }));
        }
        const placed = items.map((c) => {
          const id = allocId(c.kind, c.title);
          const rec = { ...c, id, svc: svc.name, lane: svc.lane };
          cardsBySlc[s].push(rec);
          return rec;
        });
        lbaPlacements.set(svc.lane + ":" + s, placed);
      }
    });

    function findPlaced(slc, kind, title, usrHint) {
      const list = (cardsBySlc[slc] || []).filter((c) => c.kind === kind);
      if (!list.length) return null;
      const byTitle = list.filter((c) => c.title.toLowerCase() === title.toLowerCase());
      const pool = byTitle.length ? byTitle : list;
      if (usrHint) {
        const lk = laneKeyOf(usrHint);
        const hit = pool.find((c) => c.lane === lk);
        if (hit) return hit;
      }
      return pool[0];
    }

    // Resolve data-joins
    const joins = [];
    const joinSeen = new Set();
    ast.arrows.forEach((a) => {
      const from = findPlaced(a.fromSlc, a.fromKind, a.fromTitle);
      const to = findPlaced(a.toSlc, a.toKind, a.toTitle, a.toUsr);
      if (!from || !to) return;
      const pair = from.id + ":" + to.id;
      if (!joinSeen.has(pair)) {
        joinSeen.add(pair);
        joins.push(pair);
      }
    });

    // Build board HTML
    const chunks = [];
    chunks.push('<div class="sheet">');
    chunks.push('<div class="board">');
    chunks.push('<div class="cell lane emd-corner"></div>');

    // WFL row
    if (ast.wfls.length) {
      let cursor = 1;
      ast.wfls.forEach((w) => {
        while (cursor < w.start) {
          chunks.push('<div class="cell wfl" data-slc="' + cursor + '"></div>');
          cursor++;
        }
        const spanAttr = w.span > 1 ? ' data-span="' + w.span + '" style="grid-column: span ' + w.span + '"' : ' data-span="1"';
        chunks.push('<div class="cell wfl" data-slc="' + w.start + '"' + spanAttr + "><span>" + escHtml(w.goal) + "</span></div>");
        cursor = w.end + 1;
      });
    } else {
      chunks.push('<div class="cell wfl" data-slc="1" data-span="' + slices + '" style="grid-column: span ' + slices + '"><span>' + escHtml(ast.title) + "</span></div>");
    }

    // UBA rows
    ast.usrs.forEach((usr) => {
      chunks.push('<div class="cell lane open">' + escHtml(usr.name) + "</div>");
      for (let s = 1; s <= slices; s++) {
        const placed = ubaPlacements.get(usr.lane + ":" + s) || [];
        const sp = ast.sliceProps[s] || {};
        if (!placed.length) {
          chunks.push('<div class="cell uba" data-slc="' + s + '" data-lane="' + escHtml(usr.lane) + '"></div>');
          continue;
        }
        const inner = placed
          .map((c) => {
            if (c.kind === "pro") {
              return '<article class="pro" id="' + escHtml(c.id) + '"><h2>' + escHtml(c.title) + "</h2>" + PRO_GEAR_SVG + "</article>";
            }
            const scrInfo =
              (sp.scrs || []).find((x) => (!x.usr || laneKeyOf(x.usr) === usr.lane) && x.title === c.title) ||
              (sp.scrs || []).find((x) => !x.usr || laneKeyOf(x.usr) === usr.lane) ||
              null;
            return '<article class="scr" id="' + escHtml(c.id) + '"><h2>' + escHtml(c.title) + "</h2>" + renderScrAreasOrWire(scrInfo, c.title, sliceKind[s]) + "</article>";
          })
          .join("");
        const gap =
          sliceKind[s] === "com"
            ? '<div class="gap"><div class="arr v"><div class="shaft"></div></div></div>'
            : sliceKind[s] === "rmo"
              ? '<div class="gap"><div class="arr v"><div class="tile arrow-up"></div><div class="shaft"></div></div></div>'
              : "";
        chunks.push('<div class="cell uba" data-slc="' + s + '" data-lane="' + escHtml(usr.lane) + '">' + inner + gap + "</div>");
      }
    });

    // Upper connector band
    chunks.push('<div class="cell lane open"></div>');
    for (let s = 1; s <= slices; s++) {
      chunks.push('<div class="cell connector connector-upper" data-slc="' + s + '"></div>');
    }

    // MBA row
    chunks.push('<div class="cell lane open"></div>');
    for (let s = 1; s <= slices; s++) {
      const placed = mbaPlacements.get(s) || [];
      const sp = ast.sliceProps[s] || {};
      if (!placed.length) {
        chunks.push('<div class="cell mba" data-slc="' + s + '"></div>');
        continue;
      }
      const emdGwtInfo = (sp.gwts || []).find((g) => g.isEmd);
      const inner = placed
        .map((c) => {
          if (c.kind === "com") {
            const comInfo = (sp.coms || []).find((x) => x.title === c.title) || (sp.coms || [])[0];
            const cat = ast.comCatalog.get(c.title);
            const props = comInfo && comInfo.props.length ? comInfo.props : cat ? cat.props.map((n) => ({ name: n, value: "" })) : [];
            return (
              '<div class="gap"><div class="arr v"><div class="shaft"></div><div class="tile arrow-down"></div></div></div>' +
              '<article class="com" id="' + escHtml(c.id) + '"><h2>' + escHtml(c.title) + "</h2>" + renderPropsDl(props) + "</article>" +
              '<div class="gap"><div class="arr v"><div class="shaft"></div></div></div>'
            );
          }
          const rmoInfo = (sp.rmos || []).find((x) => x.title === c.title) || (sp.rmos || [])[0];
          const cat = ast.rmoCatalog.get(c.title);
          const gwtAttr = emdGwtInfo ? ' data-emd-gwt="' + escHtml(emdGwtInfo.idHint || ("emd-gwt-" + c.id)) + '"' : "";
          return (
            '<div class="gap"><div class="arr v"><div class="shaft"></div></div></div>' +
            '<article class="rmo"' + gwtAttr + ' id="' + escHtml(c.id) + '"><h2>' + escHtml(c.title) + "</h2>" + renderRmoBody(rmoInfo, cat) + "</article>" +
            '<div class="gap"></div>'
          );
        })
        .join("");
      const mapsHtml = (sp.maps || [])
        .map((m) => '<p class="map">' + escHtml(m.replace(/^MAP\s+/i, "")) + "</p>")
        .join("");
      chunks.push('<div class="cell mba" data-slc="' + s + '">' + inner + mapsHtml + "</div>");
    }

    // Lower connector band
    chunks.push('<div class="cell lane open"></div>');
    for (let s = 1; s <= slices; s++) {
      chunks.push('<div class="cell connector" data-slc="' + s + '"></div>');
    }

    // LBA rows
    ast.svcs.forEach((svc, lIdx) => {
      const isHead = lIdx === 0;
      const isFoot = lIdx === ast.svcs.length - 1;
      if (isHead) {
        chunks.push(
          '<div class="cell lane open lba-head"><div class="lba-head-gap" aria-hidden="true"></div><div class="lba-head-label">' +
            escHtml(svc.name) +
            "</div></div>"
        );
      } else {
        chunks.push('<div class="cell lane open' + (isFoot ? " foot" : "") + '">' + escHtml(svc.name) + "</div>");
      }
      for (let s = 1; s <= slices; s++) {
        const placed = lbaPlacements.get(svc.lane + ":" + s) || [];
        const sp = ast.sliceProps[s] || {};
        const footCls = isFoot ? " foot" : "";
        if (!placed.length) {
          chunks.push('<div class="cell lba' + footCls + '" data-slc="' + s + '" data-lane="' + escHtml(svc.lane) + '"></div>');
          continue;
        }
        const inner = placed
          .map((c) => {
            const list = c.kind === "err" ? sp.errs || [] : sp.evts || [];
            const info = list.find((x) => x.title === c.title) || list[0];
            const cat = c.kind === "evt" ? ast.evtCatalog.get(c.title) : null;
            const props = info && info.props.length ? info.props : cat ? cat.props.map((n) => ({ name: n, value: "" })) : [];
            return (
              '<div class="gap"><div class="arr v"><div class="shaft"></div><div class="tile arrow-down"></div></div></div>' +
              '<article class="' + c.kind + '" id="' + escHtml(c.id) + '"><h2>' + escHtml(c.title) + "</h2>" + renderPropsDl(props) + "</article>"
            );
          })
          .join("");
        chunks.push('<div class="cell lba' + footCls + '" data-slc="' + s + '" data-lane="' + escHtml(svc.lane) + '">' + inner + "</div>");
      }
    });

    // GWT row
    chunks.push('<div class="cell lane open">GWT</div>');
    for (let s = 1; s <= slices; s++) {
      const sp = ast.sliceProps[s] || {};
      const rmoPlaced = (mbaPlacements.get(s) || []).find((c) => c.kind === "rmo");
      const gwts = sp.gwts || [];
      if (!gwts.length) {
        chunks.push('<div class="cell gwt" data-slc="' + s + '"></div>');
        continue;
      }
      const tls = gwts
        .map((g) => {
          const id = g.isEmd ? g.idHint || ("emd-gwt-" + (rmoPlaced ? rmoPlaced.id : "slc-" + s)) : "";
          const cls = g.isEmd ? "timeline emd-gwt" : "timeline";
          const idAttr = id ? ' id="' + escHtml(id) + '"' : "";
          const lbl = g.isEmd ? '<p class="emd-gwt-label">EMD GWT</p>' : "";
          const cards = g.cards
            .map((c) => '<article class="' + c.kind + '"><h2>' + escHtml(c.title) + "</h2>" + renderPropsDl(c.props) + "</article>")
            .join("");
          return '<div class="' + cls + '"' + idAttr + ">" + lbl + cards + "</div>";
        })
        .join("");
      chunks.push('<div class="cell gwt" data-slc="' + s + '">' + tls + "</div>");
    }

    chunks.push("</div>");
    chunks.push("</div>");

    return (
      '<main class="emd" style="--slices: ' +
      slices +
      '" data-joins="' +
      escHtml(joins.join(",")) +
      '">\n' +
      chunks.join("\n") +
      "\n</main>"
    );
  }

  function compileBoard(markdown) {
    const ast = parseEmd(markdown);
    return compileAst(ast);
  }

  function compileHtml(markdown, opts) {
    const ast = parseEmd(markdown);
    const board = compileAst(ast);
    const base = (opts && opts.diagramBase) || "../../diagram/";
    const prefix = base.endsWith("/") ? base : base + "/";
    return (
      "<!DOCTYPE html>\n" +
      '<html lang="en">\n' +
      "<head>\n" +
      '  <meta charset="utf-8">\n' +
      "  <title>" + escHtml(ast.title) + "</title>\n" +
      '  <link rel="stylesheet" href="' + escHtml(prefix) + 'diagram.css">\n' +
      "</head>\n" +
      "<body>\n" +
      board + "\n" +
      '<script src="' + escHtml(prefix) + 'connectors.js"></script>\n' +
      '<script src="' + escHtml(prefix) + 'settings.js"></script>\n' +
      '<script src="' + escHtml(prefix) + 'modules.js"></script>\n' +
      "</body>\n" +
      "</html>\n"
    );
  }

  const api = {
    parseEmd,
    compileAst,
    compileBoard,
    compileHtml,
  };

  if (typeof window !== "undefined") {
    window.emdCompile = api;
  }
  if (typeof module !== "undefined" && module.exports) {
    module.exports = api;
  }
})(typeof globalThis !== "undefined" ? globalThis : this);
