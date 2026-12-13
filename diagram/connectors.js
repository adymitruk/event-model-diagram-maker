/**
 * Dual-band connectors — port of diagram/tiling-example.html.
 *
 * Lower `.cell.connector` (MBA↔LBA): EVT→RMO, ERR→SCR, COM→EVT local vertical.
 * Upper `.cell.connector.connector-upper` (UBA↔MBA): RMO→later SCR, plus
 * same-slice SCR↔COM/RMO local vertical (bridges CSS shafts through the band).
 * CSS keeps arrow tiles in UBA/MBA/LBA gaps; each band paints its middle.
 *
 *   <main class="emd" data-joins="evt-a:rmo-x,rmo-y:scr-z,…">
 */
(function () {
  function tileSize() {
    const raw = getComputedStyle(document.documentElement).getPropertyValue('--tile').trim();
    const n = parseFloat(raw);
    return Number.isFinite(n) && n > 0 ? n : 16;
  }

  function sliceOf(el) {
    if (!el) return 0;
    if (el.dataset && el.dataset.slc) return parseInt(el.dataset.slc, 10);
    const host = el.closest('[data-slc]');
    return host ? parseInt(host.dataset.slc, 10) : 0;
  }

  function drawJoins(emd) {
    emd._propGraph = null; // DOM / joins may have changed
    const mergedConnectors = document.documentElement.dataset.emdMergedConnectors === '1';
    if (typeof emd._hideMergePopout === 'function') emd._hideMergePopout();
    const TILE = tileSize();
    // Remove legacy absolute layer if present.
    const sheet = emd.querySelector('.sheet') || emd;
    const legacy = sheet.querySelector('#connector-layer');
    if (legacy) legacy.remove();

    const joinsAttr = emd.getAttribute('data-joins') || '';
    const pairs = joinsAttr.split(',').map((s) => s.trim()).filter(Boolean);

    const lowerCells = [
      ...emd.querySelectorAll('.cell.connector:not(.connector-upper)'),
    ].sort((a, b) => sliceOf(a) - sliceOf(b));
    const upperCells = [
      ...emd.querySelectorAll('.cell.connector.connector-upper'),
    ].sort((a, b) => sliceOf(a) - sliceOf(b));
    if (!lowerCells.length && !upperCells.length) return;

    // Slice index from MBA columns (always present) so both bands share si.
    const mbaCells = [...emd.querySelectorAll('.cell.mba[data-slc]')].sort(
      (a, b) => sliceOf(a) - sliceOf(b)
    );
    const sliceIndex = {}; // data-slc → array index
    mbaCells.forEach((cell, idx) => {
      sliceIndex[sliceOf(cell)] = idx;
    });
    const sliceOfEl = sliceOf;
    const wflSpans = [...emd.querySelectorAll('.board > .cell.wfl')]
      .filter((w) => w.hasAttribute('data-span') || (w.querySelector('span') && w.querySelector('span').textContent.trim()))
      .map((w, i) => {
        const start = parseInt(w.getAttribute('data-slc') || '1', 10) || 1;
        const span = parseInt(w.getAttribute('data-span') || '1', 10) || 1;
        return { n: i + 1, start, end: start + span - 1, goal: w.textContent.trim() };
      });
    function slcLabelOf(slc) {
      const n = Number(slc) || 0;
      if (n < 1 || !wflSpans.length) return String(slc);
      for (let i = 0; i < wflSpans.length; i += 1) {
        const w = wflSpans[i];
        if (w.end >= w.start && n >= w.start && n <= w.end) {
          return w.n + '.' + (n - w.start + 1);
        }
      }
      return String(n);
    }
    const sliceCount = mbaCells.length;
    if (!sliceCount) return;

    function prepareBandCells(cells) {
      const middles = [];
      const cellByIdx = Array(sliceCount).fill(null);
      const middleByIdx = Array(sliceCount).fill(null);
      cells.forEach((cell) => {
        const si = sliceOf(cell);
        const idx = sliceIndex[si];
        if (idx == null) return;
        cell.innerHTML = '';
        const middle = document.createElement('div');
        middle.className = 'middle';
        cell.appendChild(middle);
        cellByIdx[idx] = cell;
        middleByIdx[idx] = middle;
        middles.push(middle);
      });
      return { cells, middles, cellByIdx, middleByIdx };
    }

    const lowerBand = prepareBandCells(lowerCells);
    const upperBand = prepareBandCells(upperCells);

    // Cross-slice joins from data-joins — classify upper vs lower.
    let nextId = 1;
    const crossLower = [];
    const crossUpper = [];
    pairs.forEach((pair) => {
      const [fromId, toId] = pair.split(':').map((s) => s.trim());
      const fromEl = document.getElementById(fromId);
      const toEl = document.getElementById(toId);
      if (!fromEl || !toEl) return;
      const fromSi = sliceOf(fromEl);
      const toSi = sliceOf(toEl);
      if (sliceIndex[fromSi] == null || sliceIndex[toSi] == null) return;
      const isUpperRmoScr =
        fromEl.classList.contains('rmo') &&
        toEl.classList.contains('scr') &&
        toSi > fromSi;
      const entry = {
        id: nextId++,
        fromId,
        toId,
        fromEl,
        toEl,
        from: { si: sliceIndex[fromSi], part: isUpperRmoScr ? 'mba' : 'lower' },
        to: { si: sliceIndex[toSi], part: isUpperRmoScr ? 'uba' : 'upper' },
        fromSi,
        toSi,
        band: isUpperRmoScr ? 'upper' : 'lower',
      };
      if (isUpperRmoScr) crossUpper.push(entry);
      else crossLower.push(entry);
      // Tag dynamic error message sites on SCR targets so they fill soft red like com-data / rmo-data.
      if (fromEl.classList.contains('err') && toEl.classList.contains('scr')) {
        const errProps = new Set();
        fromEl.querySelectorAll('.props > div').forEach((row) => {
          const dt = row.querySelector(':scope > dt');
          const dd = row.querySelector(':scope > dd');
          const k = dt ? dt.textContent.trim() : '';
          const v = dd ? dd.textContent.trim() : '';
          if (k && v) errProps.add(k + '\0' + v);
        });
        toEl.querySelectorAll('[data-prop]').forEach((site) => {
          const k = (site.getAttribute('data-prop') || '').trim();
          const v =
            site.matches && site.matches('input, select, textarea')
              ? String(site.value || '').trim()
              : String(site.textContent || '').trim();
          if (
            k &&
            v &&
            errProps.has(k + '\0' + v) &&
            !site.classList.contains('com-data') &&
            !site.classList.contains('rmo-data')
          ) {
            site.classList.add('err-data');
          }
        });
      }
    });

    // Same-slice writes: MBA has a .com → treat as upper→lower local join (lower band).
    const local = [];
    const vertical = Array(sliceCount).fill(null);
    emd.querySelectorAll('.cell.mba[data-slc] .com').forEach((com) => {
      const si = sliceOf(com);
      const idx = sliceIndex[si];
      if (idx == null) return;
      const id = nextId++;
      const evt =
        emd.querySelector(`.cell.lba[data-slc="${si}"] .evt`) ||
        emd.querySelector(`.cell.lba[data-slc="${si}"] .err`);
      local.push({
        id,
        fromId: com.id || null,
        toId: evt ? evt.id : null,
        fromEl: com,
        toEl: evt || null,
        from: { si: idx, part: 'upper' },
        to: { si: idx, part: 'lower' },
        cellSi: si,
        band: 'lower',
      });
      vertical[idx] = 'down';
    });

    // Same-slice UBA↔MBA: SCR above COM/RMO → local vertical through the upper band
    // (same mechanism as COM→EVT through the lower band). CSS keeps the gap shafts
    // and arrow tiles; the band middle bridges the gap the upper row opened.
    const localUpper = [];
    const verticalUpper = Array(sliceCount).fill(null);
    emd.querySelectorAll('.cell.mba[data-slc]').forEach((mba) => {
      const host = mba.querySelector(':scope > .com, :scope > .rmo');
      if (!host) return;
      const si = sliceOf(mba);
      const idx = sliceIndex[si];
      if (idx == null) return;
      const scr = emd.querySelector(
        `.cell.uba[data-slc="${si}"] .scr, .cell.uba[data-slc="${si}"] .pro, .cell.uba[data-slc="${si}"] .gear-dock.split`
      );
      if (!scr) return;
      const mbaTopGap = mba.querySelector(':scope > .gap .arr.v');
      const ubaShaft = emd.querySelector(
        `.cell.uba[data-slc="${si}"] .gap .arr.v .shaft, .cell.uba[data-slc="${si}"] .gap .arr.v .tile`
      );
      if (!mbaTopGap && !ubaShaft) return;
      const id = nextId++;
      const isRmo = host.classList.contains('rmo');
      localUpper.push({
        id,
        fromId: isRmo ? host.id || null : scr.id || null,
        toId: isRmo ? scr.id || null : host.id || null,
        fromEl: isRmo ? host : scr,
        toEl: isRmo ? scr : host,
        from: { si: idx, part: isRmo ? 'mba' : 'uba' },
        to: { si: idx, part: isRmo ? 'uba' : 'mba' },
        cellSi: si,
        band: 'upper',
      });
      verticalUpper[idx] = 'up';
    });

    const cross = crossLower.concat(crossUpper);
    const joins = local.concat(localUpper).concat(cross);
    // Shared across drawJoins re-entries (replay / one-shot listeners).
    emd._joins = joins;

    // Legacy board guard: flag any MBA RMO wired to EVTs from multiple LBA SVCs.
    emd.querySelectorAll('.cell.mba > article.rmo').forEach((rmo) => {
      const lanes = new Set();
      joins.forEach((j) => {
        if (j.toEl !== rmo || !j.fromEl || !j.fromEl.classList.contains('evt')) return;
        const lba = j.fromEl.closest('.cell.lba[data-lane]');
        const lane = lba ? lba.dataset.lane || '' : '';
        if (lane) lanes.add(lane);
      });
      let warn = rmo.nextElementSibling;
      while (warn && !warn.classList.contains('emd-svc-warn')) warn = null;
      if (lanes.size > 1) {
        if (!warn) {
          warn = document.createElement('p');
          warn.className = 'emd-svc-warn';
          warn.title = 'RMOs may only project EVTs from one SVC; use a PRO to cross services';
          rmo.after(warn);
        }
        warn.textContent = '⚠ Multi-SVC (' + [...lanes].join(' / ') + ')';
      } else if (warn) {
        warn.remove();
      }
    });
    if (emd._rmoReplay && emd._rmoReplay.index >= 0 && typeof emd._restoreReplayHighlight === 'function') {
      // Join ids were renumbered — repaint connectors for the current replay step.
      queueMicrotask(() => emd._restoreReplayHighlight());
    }

    // --- Leftness band assignment (tiling-example), per connector band ---
    const leftnessOf = (j) => j.from.si + j.to.si;
    const throughSlice = (j, si) => j.from.si < si && si < j.to.si;
    function bandConflicts(a, b) {
      if (throughSlice(a, b.to.si) || throughSlice(b, a.to.si)) return true;
      if (throughSlice(a, b.from.si) || throughSlice(b, a.from.si)) return true;
      return false;
    }

    function bundleConflictsDisjoint(aFrom, aTo, o) {
      return !(aTo < o.from.si || o.to.si < aFrom);
    }

    function assignBands(crossList) {
      const bandOf = new Map();
      const bandMembers = [];
      let leftnessFloor = 0;

      // Bundle joins that share a destination (e.g. many EVTs → one RMO) onto
      // consecutive bands (unmerged) or one shared horizontal bus (merged).
      const byTo = new Map();
      for (const j of crossList) {
        const key = j.toId || `\0${j.id}`;
        if (!byTo.has(key)) byTo.set(key, []);
        byTo.get(key).push(j);
      }
      const bundles = [...byTo.values()].map((members) => {
        const sorted = [...members].sort(
          (a, b) =>
            a.from.si - b.from.si || a.to.si - b.to.si || a.id - b.id
        );
        const first = sorted[0];
        const maxTo = sorted.reduce((acc, m) => Math.max(acc, m.to.si), first.to.si);
        return {
          members: sorted,
          leftness: leftnessOf(first),
          fromSi: first.from.si,
          toSi: maxTo,
          id: first.id,
        };
      });
      bundles.sort(
        (a, b) =>
          a.leftness - b.leftness ||
          a.fromSi - b.fromSi ||
          a.toSi - b.toSi ||
          a.id - b.id
      );

      function bandFreeFor(band, join) {
        const existing = bandMembers[band];
        if (!existing || !existing.length) return true;
        return existing.every((o) => !bandConflicts(join, o));
      }

      if (mergedConnectors) {
        bundles.forEach((bundle) => {
          let band = bandMembers.findIndex(
            (existing) =>
              !existing ||
              existing.every((o) => !bundleConflictsDisjoint(bundle.fromSi, bundle.toSi, o))
          );
          if (band < 0) band = bandMembers.length;
          if (!bandMembers[band]) bandMembers[band] = [];
          bundle.members.forEach((m) => {
            bandMembers[band].push(m);
            bandOf.set(m.id, band);
          });
        });
      } else {
        bundles.forEach((bundle) => {
          const n = bundle.members.length;
          let placedAt = -1;
          const searchEnd = bandMembers.length + n + 1;
          for (let b = leftnessFloor; b < searchEnd; b++) {
            let ok = true;
            for (let k = 0; k < n; k++) {
              if (!bandFreeFor(b + k, bundle.members[k])) {
                ok = false;
                break;
              }
            }
            if (ok) {
              placedAt = b;
              break;
            }
          }
          if (placedAt < 0) placedAt = Math.max(leftnessFloor, bandMembers.length);
          for (let k = 0; k < n; k++) {
            const band = placedAt + k;
            if (!bandMembers[band]) bandMembers[band] = [];
            bandMembers[band].push(bundle.members[k]);
            bandOf.set(bundle.members[k].id, band);
          }
          leftnessFloor = placedAt;
        });
      }

      const nBands = bandMembers.length;
      const middleTiles = Math.max(3, nBands + 2);
      const middleH = middleTiles * TILE;
      return { bandOf, nBands, middleH };
    }

    function layoutBandHost(bandPrep, crossList, localList, vertArr) {
      const { bandOf, nBands, middleH } = assignBands(crossList);
      bandPrep.middles.forEach((m) => {
        if (!m) return;
        // minHeight only — flex grows .middle if the grid row is taller (lane pad).
        m.style.minHeight = middleH + 'px';
        m.style.height = '';
        m.innerHTML = '';
      });
      bandPrep.cells.forEach((cell) => {
        cell.style.minHeight = middleH + 'px';
      });
      const outFrom = Array.from({ length: sliceCount }, () => []);
      const inTo = Array.from({ length: sliceCount }, () => []);
      for (const j of crossList) {
        outFrom[j.from.si].push(j);
        inTo[j.to.si].push(j);
      }
      const byLeftness = (a, b) =>
        leftnessOf(a) - leftnessOf(b) || a.from.si - b.from.si || a.id - b.id;
      outFrom.forEach((list) => list.sort(byLeftness));
      inTo.forEach((list) => list.sort(byLeftness));
      const inGroups = inTo.map((list) => {
        if (!mergedConnectors) {
          return list.map((j) => ({ band: bandOf.get(j.id), toId: j.toId, toEl: j.toEl, ids: [j.id] }));
        }
        const groups = [];
        for (const j of list) {
          const b = bandOf.get(j.id);
          const existing = groups.find((g) => g.band === b && g.toId === j.toId);
          if (existing) {
            if (!existing.ids.includes(j.id)) existing.ids.push(j.id);
          } else {
            groups.push({ band: b, toId: j.toId, toEl: j.toEl, ids: [j.id] });
          }
        }
        return groups;
      });
      return {
        bandOf,
        nBands,
        middleH,
        outFrom,
        inTo: inGroups,
        localList: localList || [],
        vertArr: vertArr || Array(sliceCount).fill(null),
        cellByIdx: bandPrep.cellByIdx,
        middleByIdx: bandPrep.middleByIdx,
      };
    }

    const lowerLayout = layoutBandHost(
      lowerBand,
      crossLower,
      local,
      vertical
    );
    const upperLayout = layoutBandHost(
      upperBand,
      crossUpper,
      localUpper,
      verticalUpper
    );
    // Connector hover lights one join + its two ends only. Do not hang EVT→RMO
    // ids on the destination SCR↔RMO upper vertical — that pulled the write
    // corridor into projection hover (and the reverse).
    upperLayout.corridorExtra = Array.from({ length: sliceCount }, () => []);

    function tagJoins(el, joinIds) {
      if (!joinIds || !joinIds.length) return;
      el.dataset.joinIds = joinIds.join(',');
    }

    /**
     * When set on the board, hover leave/enter must not clear or replace the
     * active highlight. Stored on `emd` so Escape / re-init share one lock.
     */
    function focusLock() {
      return emd._focusLock || null;
    }

    function clearConnectionHighlight() {
      emd.classList.remove('path-focus');
      emd.querySelectorAll('.path-hot').forEach((el) => el.classList.remove('path-hot'));
      emd.querySelectorAll('.hop.hot-v, .hop.hot-h').forEach((el) => {
        el.classList.remove('hot-v', 'hot-h');
      });
      emd.querySelectorAll('.endpoint-hot').forEach((el) => el.classList.remove('endpoint-hot'));
      emd.querySelectorAll('.prop-hot').forEach((el) => el.classList.remove('prop-hot'));
      hideClippedEndCues();
    }

    /**
     * MBA RMO history replayer — control opens Start + EVTs this RMO family
     * subscribes to (EMD GWT feeds). Same-title instances chain so later feeds
     * (past this column) stay in the strip and update the card; footprint is
     * the final projection. Own feeds stay lit; other subscribed rows are dim.
     */
    // Replay session on emd so retile / one-shot listeners share one state.

    function rmoCardTitle(el) {
      return (el?.querySelector(':scope > h2')?.textContent || '').trim();
    }

    function sliceOf(el) {
      const cell = el?.closest?.('[data-slc]');
      if (!cell) return 0;
      const n = parseInt(cell.getAttribute('data-slc'), 10);
      return Number.isFinite(n) ? n : 0;
    }

    /** EMD GWT timeline on the last SLC that features this RMO (`id` = data-emd-gwt). */
    function rmoEmdGwtTimeline(el) {
      if (!el || !el.classList.contains('rmo') || !el.closest('.cell.mba')) return null;
      const id = el.getAttribute('data-emd-gwt');
      if (!id) return null;
      const node = document.getElementById(id);
      if (!node) return null;
      if (node.classList.contains('timeline')) return node;
      return node.querySelector('.timeline.emd-gwt, .timeline');
    }

    /** Parse EMD GWT into Start + progress EVT → RMO snapshot pairs (cloned cards). */
    function parseRmoGwtProgress(timelineSrc) {
      if (!timelineSrc) return null;
      const timeline = timelineSrc.cloneNode(true);
      const cards = [...timeline.children].filter((el) =>
        el.matches('article.rmo, article.evt')
      );
      if (!cards.length || !cards[0].classList.contains('rmo')) return null;
      const progress = [];
      let i = 1;
      while (i < cards.length) {
        const evt = cards[i];
        const rmo = cards[i + 1];
        if (!evt || !evt.classList.contains('evt') || !rmo || !rmo.classList.contains('rmo')) {
          break;
        }
        progress.push({ evt, rmo });
        i += 2;
      }
      return { startRmo: cards[0], progress };
    }

    /** Every LBA EVT left→right (story order), including those after this RMO. */
    function allLbaEvts() {
      return [...emd.querySelectorAll('.cell.lba article.evt')];
    }

    /** MBA RMOs with the same title, story order (e.g. Agenda Builder ×2). */
    function sameTitleRmos(rmoEl) {
      const title = rmoCardTitle(rmoEl);
      return [...emd.querySelectorAll('.cell.mba article.rmo[data-emd-gwt]')]
        .filter((el) => rmoCardTitle(el) === title)
        .sort((a, b) => sliceOf(a) - sliceOf(b));
    }

    /**
     * Chain every same-title EMD GWT. Snapshots from later instances let you walk
     * past this column; footprint uses the final snapshot of the family.
     */
    function collectFamilyReplayStory(rmoEl) {
      const family = sameTitleRmos(rmoEl);
      const familyIds = new Set(family.map((el) => el.id).filter(Boolean));
      let startRmo = null;
      const familyHits = [];
      const ownProgressIds = new Set();
      // Same timeline id on two MBA cards (or overlapping GWTs) must not
      // replay a board EVT twice — e.g. Pat Registered joined to both
      // Registrations instances while both pointed at one full EMD GWT.
      const seenBoardEvtIds = new Set();
      const seenTimelines = new Set();
      family.forEach((member) => {
        const timeline = rmoEmdGwtTimeline(member);
        if (!timeline || seenTimelines.has(timeline)) return;
        seenTimelines.add(timeline);
        const gwt = parseRmoGwtProgress(timeline);
        if (!gwt) return;
        if (!startRmo) startRmo = gwt.startRmo;
        gwt.progress.forEach((p) => {
          // Match against whichever family member actually subscribes to the EVT.
          let boardEvt = null;
          let matchRmo = null;
          for (const m of family) {
            boardEvt = matchBoardEvtForReplay(p.evt, m);
            if (boardEvt) {
              matchRmo = m;
              break;
            }
          }
          if (!boardEvt) return;
          if (boardEvt.id && seenBoardEvtIds.has(boardEvt.id)) return;
          if (boardEvt.id) seenBoardEvtIds.add(boardEvt.id);
          familyHits.push({
            boardEvt,
            rmo: p.rmo,
            replayEvt: p.evt,
            matchRmo,
          });
        });
      });
      // Own feeds = EVTs this card's data-joins subscribe to (not "first matcher").
      familyHits.forEach((hit) => {
        if (hit.boardEvt?.id && matchBoardEvtForReplay(hit.replayEvt, rmoEl)) {
          ownProgressIds.add(hit.boardEvt.id);
        }
      });
      const endRmo = familyHits.length
        ? familyHits[familyHits.length - 1].rmo
        : startRmo;
      return { startRmo, endRmo, familyHits, familyIds, ownProgressIds, family };
    }

    /**
     * Replay strip: Start + only EVTs this RMO family subscribes to (EMD GWT).
     * That includes later same-title feeds past this column (walk forward); it
     * never includes unrelated LBA EVTs. Own feeds stay lit; other subscribed
     * rows (pre-previous instance / later instance) are dimmed but still update.
     */
    function buildRmoReplaySteps(rmoEl) {
      const story = collectFamilyReplayStory(rmoEl);
      if (!story.startRmo) return null;
      const thisSlice = sliceOf(rmoEl);
      let snap = story.startRmo;
      let openIndex = 0;
      const steps = [
        {
          kind: 'blank',
          rmo: story.startRmo,
          evt: null,
          boardEvt: null,
          progress: false,
          matchRmo: null,
          affects: false,
        },
      ];
      // Story order of subscribed feeds only (familyHits already left→right).
      story.familyHits.forEach((hit) => {
        const boardEvt = hit.boardEvt;
        snap = hit.rmo;
        const progress = !!(boardEvt.id && story.ownProgressIds.has(boardEvt.id));
        steps.push({
          kind: 'evt',
          rmo: snap,
          evt: boardEvt,
          boardEvt,
          replayEvt: hit.replayEvt,
          progress,
          matchRmo: hit.matchRmo,
          affects: true,
        });
        if (progress && sliceOf(boardEvt) <= thisSlice) {
          openIndex = steps.length - 1;
        }
      });
      if (openIndex === 0) {
        for (let i = steps.length - 1; i >= 0; i--) {
          if (steps[i].progress) {
            openIndex = i;
            break;
          }
        }
      }
      return {
        steps,
        openIndex,
        endRmo: story.endRmo,
        familyIds: story.familyIds,
      };
    }

    function rmoBodyNodes(rmoArticle) {
      return [...rmoArticle.children].filter((ch) => ch.tagName !== 'H2');
    }

    /** Pin collection table columns (and dl label widths) to the end-state sizer. */
    function lockRmoReplayColumnWidths(stack) {
      const sizer = stack.querySelector(':scope > .emd-rmo-replay-sizer');
      if (!sizer) return;
      const layers = [...stack.querySelectorAll(':scope > .emd-rmo-replay-layer')];

      function applyTableWidths(srcTable, destTable) {
        const headerCells = srcTable.tHead?.rows?.[0]
          ? [...srcTable.tHead.rows[0].cells]
          : srcTable.rows[0]
            ? [...srcTable.rows[0].cells]
            : [];
        if (!headerCells.length) return;
        const widths = headerCells.map((cell) => cell.getBoundingClientRect().width);
        const tableW = srcTable.getBoundingClientRect().width;
        destTable.style.tableLayout = 'fixed';
        if (tableW > 0) destTable.style.width = `${tableW}px`;
        let colgroup = destTable.querySelector(':scope > colgroup');
        if (!colgroup) {
          colgroup = document.createElement('colgroup');
          destTable.insertBefore(colgroup, destTable.firstChild);
        }
        colgroup.replaceChildren();
        widths.forEach((w) => {
          const col = document.createElement('col');
          col.style.width = `${Math.max(0, w)}px`;
          colgroup.appendChild(col);
        });
      }

      const sizerTables = [...sizer.querySelectorAll('table.collection')];
      sizerTables.forEach((src, ti) => {
        applyTableWidths(src, src);
        layers.forEach((layer) => {
          const dest = layer.querySelectorAll('table.collection')[ti];
          if (dest) applyTableWidths(src, dest);
        });
      });

      // Flat dl rows: freeze dt width so values don't shove the label column.
      const sizerDts = [...sizer.querySelectorAll('.props > div > dt')];
      sizerDts.forEach((srcDt, i) => {
        const w = srcDt.getBoundingClientRect().width;
        if (w <= 0) return;
        const applyDt = (dt) => {
          dt.style.flex = `0 0 ${w}px`;
          dt.style.width = `${w}px`;
          dt.style.maxWidth = `${w}px`;
        };
        applyDt(srcDt);
        layers.forEach((layer) => {
          const dest = layer.querySelectorAll('.props > div > dt')[i];
          if (dest) applyDt(dest);
        });
      });
    }

    /**
     * Prefetch snapshots as absolute layers. Invisible sizer uses the family's
     * final RMO body so the card keeps the end footprint while replaying.
     */
    function mountRmoReplayStack(rmoEl, steps, endRmo) {
      const h2 = rmoEl.querySelector(':scope > h2');
      if (!h2) return [];
      // Drop the MBA body (caller saved clones); footprint comes from the end.
      rmoBodyNodes(rmoEl).forEach((ch) => ch.remove());
      const stack = document.createElement('div');
      stack.className = 'emd-rmo-replay-stack';
      const sizer = document.createElement('div');
      sizer.className = 'emd-rmo-replay-sizer';
      sizer.setAttribute('aria-hidden', 'true');
      const footprint = endRmo || steps[steps.length - 1]?.rmo;
      if (footprint) {
        rmoBodyNodes(footprint).forEach((ch) => sizer.appendChild(ch.cloneNode(true)));
      }
      stack.appendChild(sizer);
      const layers = steps.map((step) => {
        const layer = document.createElement('div');
        layer.className = 'emd-rmo-replay-layer';
        rmoBodyNodes(step.rmo).forEach((ch) => {
          layer.appendChild(ch.cloneNode(true));
        });
        stack.appendChild(layer);
        return layer;
      });
      rmoEl.appendChild(stack);
      lockRmoReplayColumnWidths(stack);
      return layers;
    }

    function evtTitle(evtEl) {
      return (evtEl?.querySelector(':scope > h2')?.textContent || '').trim();
    }

    function evtPropMap(evtEl) {
      const map = new Map();
      if (!evtEl) return map;
      evtEl.querySelectorAll('dt').forEach((dt) => {
        const dd = dt.nextElementSibling;
        map.set(
          (dt.textContent || '').trim(),
          (dd?.textContent || '').trim()
        );
      });
      return map;
    }

    /**
     * Match a replay-timeline EVT to the board EVT that feeds this RMO.
     * EMD GWT examples may omit props — require title + every replay prop/value
     * present on the board card (subset match), prefer the tightest fit.
     */
    function matchBoardEvtForReplay(replayEvt, rmoEl) {
      if (!replayEvt || !rmoEl?.id) return null;
      const title = evtTitle(replayEvt);
      const want = evtPropMap(replayEvt);
      const liveJoins = emd._joins || joins;
      const candidates = liveJoins.filter(
        (j) => j.toId === rmoEl.id && j.fromEl && j.fromEl.classList.contains('evt')
      );
      let best = null;
      let bestScore = -1;
      candidates.forEach((j) => {
        if (evtTitle(j.fromEl) !== title) return;
        const have = evtPropMap(j.fromEl);
        for (const [k, v] of want) {
          if (have.get(k) !== v) return;
        }
        // More overlapping props + closer prop counts win (disambiguate twins).
        const score = want.size * 100 - Math.abs(have.size - want.size);
        if (score > bestScore) {
          bestScore = score;
          best = j.fromEl;
        }
      });
      return best;
    }

    /** Re-paint replay time highlight after a hover session ends. */
    function restoreReplayHighlight() {
      if (!emd._rmoReplay || emd._rmoReplay.index < 0) return;
      highlightReplayStep(emd._rmoReplay.index);
    }
    emd._restoreReplayHighlight = restoreReplayHighlight;

    /**
     * Light EVT → same-title RMO joins for every family hit through the selected
     * step (including future instances you walked into). Never touch SCRs.
     */
    function highlightReplayStep(i) {
      if (!emd._rmoReplay) return;
      const { rmo, steps, familyIds } = emd._rmoReplay;
      clearConnectionHighlight();
      const liveJoins = emd._joins || joins;
      const targets = familyIds?.size ? familyIds : new Set(rmo.id ? [rmo.id] : []);
      const idSet = new Set();
      for (let s = 0; s <= i; s++) {
        const step = steps[s];
        if (!step || !step.affects || !step.boardEvt?.id) continue;
        liveJoins
          .filter((j) => j.fromId === step.boardEvt.id && targets.has(j.toId))
          .forEach((j) => idSet.add(String(j.id)));
      }
      if (idSet.size) {
        applyJoinHighlight(idSet, { skipScr: true });
        markEndpoint(rmo); // keep the card being replayed lit even when joins target a later same-title RMO
        return;
      }
      emd.classList.add('path-focus');
      markEndpoint(rmo);
    }

    /**
     * Expand this MBA card to at least the last same-title instance’s box
     * before mounting replay layers (width especially — a narrow early card
     * wraps the end-state last column and bumps height).
     */
    function sizeRmoToFamilyFootprint(rmoEl) {
      const family = sameTitleRmos(rmoEl);
      const last = family.length ? family[family.length - 1] : rmoEl;
      const r = (last || rmoEl).getBoundingClientRect();
      const w = Math.ceil(r.width);
      const h = Math.ceil(r.height);
      rmoEl.style.boxSizing = 'border-box';
      rmoEl.style.width = `${w}px`;
      rmoEl.style.minWidth = `${w}px`;
      rmoEl.style.minHeight = `${h}px`;
      rmoEl.style.maxHeight = '';
      rmoEl.style.overflow = '';
    }

    /**
     * After layers mount, grow further if any replay snapshot is taller/wider
     * than the last MBA card (e.g. Agenda Builder with 10 unassigned rows vs
     * a later card that moved most into schedule). Avoids scroll-off clipping.
     */
    function fitRmoToReplayLayers(rmoEl) {
      const stack = rmoEl.querySelector(':scope > .emd-rmo-replay-stack');
      if (!stack) return;
      const h2 = rmoEl.querySelector(':scope > h2');
      const h2h = h2 ? h2.getBoundingClientRect().height : 0;
      const sizer = stack.querySelector(':scope > .emd-rmo-replay-sizer');
      let bodyH = sizer ? sizer.scrollHeight : 0;
      let bodyW = sizer ? sizer.scrollWidth : 0;
      stack.querySelectorAll(':scope > .emd-rmo-replay-layer').forEach((layer) => {
        // Absolute layers report the stack box, not content — probe statically.
        const css = layer.style.cssText;
        layer.style.position = 'static';
        layer.style.visibility = 'hidden';
        layer.style.inset = 'auto';
        layer.style.width = '100%';
        layer.style.height = 'auto';
        layer.style.overflow = 'visible';
        bodyH = Math.max(bodyH, layer.scrollHeight);
        bodyW = Math.max(bodyW, layer.scrollWidth);
        layer.style.cssText = css;
      });
      const pad = 10;
      const needBody = Math.ceil(bodyH);
      const needH = Math.ceil(h2h + needBody + pad);
      const needW = Math.ceil(bodyW + 16);
      // Grow the in-flow sizer so absolute layers (inset:0) get that tall a box.
      if (sizer && needBody > sizer.offsetHeight) {
        sizer.style.minHeight = `${needBody}px`;
      }
      stack.style.minHeight = `${needBody}px`;
      const curH = parseFloat(rmoEl.style.minHeight) || 0;
      const curW = parseFloat(rmoEl.style.width) || 0;
      if (needH > curH) rmoEl.style.minHeight = `${needH}px`;
      if (needW > curW) {
        rmoEl.style.width = `${needW}px`;
        rmoEl.style.minWidth = `${needW}px`;
      }
    }

    function unlockRmoReplayLayout(rmoEl) {
      rmoEl.style.boxSizing = '';
      rmoEl.style.width = '';
      rmoEl.style.minWidth = '';
      rmoEl.style.minHeight = '';
      rmoEl.style.maxHeight = '';
      rmoEl.style.overflow = '';
    }

    function retileConnectors() {
      window.dispatchEvent(new Event('emd:retile'));
    }

    /** Immediate retile (no 40ms debounce) — replay resize must re-aim shafts now. */
    function retileConnectorsSync() {
      window.dispatchEvent(new Event('emd:retile-sync'));
    }

    /**
     * After the replay card’s final box is known, wait for layout then re-aim
     * lower/upper band shafts at the RMO (growth is absorbed by the MBA bottom
     * flex gap, so the connector row does not move — tips must be redrawn).
     */
    function afterReplayLayout(fn) {
      requestAnimationFrame(() => {
        requestAnimationFrame(() => {
          retileConnectorsSync();
          if (typeof fn === 'function') fn();
        });
      });
    }

    /** Max tape offset: last step’s top under the pin. */
    function replayMaxY() {
      if (!emd._rmoReplay) return 0;
      const { stepEls } = emd._rmoReplay;
      const last = stepEls[stepEls.length - 1];
      return last ? last.offsetTop : 0;
    }

    /** Step currently under the pin for a given tape offset. */
    function stepIndexAtY(y) {
      const { stepEls } = emd._rmoReplay;
      let i = 0;
      for (let k = 0; k < stepEls.length; k++) {
        if (stepEls[k].offsetTop <= y + 0.5) i = k;
        else break;
      }
      return i;
    }

    /** Sync selected step / RMO layer / path highlight — does not move the tape. */
    function applyReplayIndex(i) {
      if (!emd._rmoReplay) return;
      const { stepEls, layers } = emd._rmoReplay;
      const next = Math.max(0, Math.min(i, stepEls.length - 1));
      const prev = emd._rmoReplay.index;
      if (next === prev) return;
      if (prev >= 0) {
        stepEls[prev].classList.remove('is-selected');
        if (layers[prev]) layers[prev].classList.remove('is-active');
      }
      emd._rmoReplay.index = next;
      stepEls[next].classList.add('is-selected');
      if (layers[next]) layers[next].classList.add('is-active');
      highlightReplayStep(next);
    }

    function stopReplayMomentum() {
      const replay = emd._rmoReplay;
      if (!replay) return;
      if (replay._momentumRaf) {
        cancelAnimationFrame(replay._momentumRaf);
        replay._momentumRaf = 0;
      }
      replay.velocity = 0;
      replay._momentumLast = 0;
    }

    /** Coast the tape after a wheel flick or drag release. */
    function tickReplayMomentum(now) {
      const replay = emd._rmoReplay;
      if (!replay) return;
      const last = replay._momentumLast || now;
      const dt = Math.min(0.048, Math.max(0.001, (now - last) / 1000));
      replay._momentumLast = now;
      // Exponential friction (~ glide, then settle).
      replay.velocity *= Math.exp(-3.2 * dt);
      if (Math.abs(replay.velocity) < 8) {
        replay.velocity = 0;
        replay._momentumRaf = 0;
        return;
      }
      const max = replayMaxY();
      let next = replay.scrollY + replay.velocity * dt;
      if (next <= 0) {
        next = 0;
        replay.velocity = 0;
      } else if (next >= max) {
        next = max;
        replay.velocity = 0;
      }
      setReplayScrollY(next, { jump: true });
      if (replay.velocity === 0) {
        replay._momentumRaf = 0;
        return;
      }
      replay._momentumRaf = requestAnimationFrame(tickReplayMomentum);
    }

    function startReplayMomentum() {
      const replay = emd._rmoReplay;
      if (!replay || Math.abs(replay.velocity || 0) < 8) {
        if (replay) replay.velocity = 0;
        return;
      }
      if (replay._momentumRaf) return;
      replay._momentumLast = performance.now();
      replay._momentumRaf = requestAnimationFrame(tickReplayMomentum);
    }

    /**
     * Scroll the tape so offset `y` sits under the pin. Wheel / drag feed
     * velocity for momentum; click / arrows can `{ seek: true }` for a short ease.
     */
    function setReplayScrollY(y, opts) {
      if (!emd._rmoReplay) return;
      const { shell, col } = emd._rmoReplay;
      const max = replayMaxY();
      const next = Math.max(0, Math.min(Number(y) || 0, max));
      // Seek eases to a clicked / arrow target; everything else tracks 1:1.
      const seek = !!(opts && opts.seek) && !(opts && opts.jump);
      if (seek) stopReplayMomentum();
      if (emd._rmoReplay._seekClear) {
        col.removeEventListener('transitionend', emd._rmoReplay._seekClear);
        emd._rmoReplay._seekClear = null;
      }
      shell.classList.toggle('is-seeking', seek);
      emd._rmoReplay.scrollY = next;
      col.style.transform = `translateY(${-next}px)`;
      applyReplayIndex(stepIndexAtY(next));
      if (seek) {
        const clearSeek = (ev) => {
          if (ev && ev.propertyName && ev.propertyName !== 'transform') return;
          if (!emd._rmoReplay) return;
          shell.classList.remove('is-seeking');
          col.removeEventListener('transitionend', clearSeek);
          emd._rmoReplay._seekClear = null;
        };
        emd._rmoReplay._seekClear = clearSeek;
        col.addEventListener('transitionend', clearSeek);
      }
    }

    /** Align a step’s top with the pin (open / click / arrow). */
    function selectRmoReplayStep(index, opts) {
      if (!emd._rmoReplay) return;
      const { stepEls } = emd._rmoReplay;
      const i = Math.max(0, Math.min(index, stepEls.length - 1));
      const row = stepEls[i];
      if (!row) return;
      stopReplayMomentum();
      setReplayScrollY(row.offsetTop, opts);
    }

    /**
     * Pin the strip beside the replayed RMO card. Prefer the left; flip to the
     * right (and reverse the arrow) when there is no room — the pin always
     * points at `rmo`, not away from it.
     */
    function positionReplayOverlay(opts) {
      if (!emd._rmoReplay) return;
      const { shell, slide, arrow, rmo } = emd._rmoReplay;
      const r = rmo.getBoundingClientRect();
      const gap = 10;
      const arrowSpace = Math.max(
        14,
        (arrow && arrow.offsetWidth) || 14
      );
      const w = (slide && slide.offsetWidth) || shell.offsetWidth || 220;
      const preferLeft = r.left - w - arrowSpace - gap;
      const flipped = preferLeft < 8;
      shell.classList.toggle('is-flipped', flipped);
      let left;
      if (flipped) {
        left = Math.min(r.right + gap, window.innerWidth - w - arrowSpace - 8);
      } else {
        left = preferLeft;
      }
      // Align pin with the RMO title band (card top) — the card beside the arrow.
      shell.style.left = `${Math.round(left)}px`;
      shell.style.top = `${Math.round(r.top)}px`;
      // Keep continuous tape offset (re-clamp after scale/retile).
      const y =
        emd._rmoReplay.scrollY != null
          ? emd._rmoReplay.scrollY
          : emd._rmoReplay.index >= 0
            ? emd._rmoReplay.stepEls[emd._rmoReplay.index]?.offsetTop || 0
            : 0;
      setReplayScrollY(y, opts && opts.jump ? { jump: true } : { jump: true });
    }

    function ensureRmoReplayBtn(rmoEl) {
      const h2 = rmoEl.querySelector(':scope > h2');
      if (!h2) return null;
      h2.classList.add('emd-rmo-title');
      let btn = h2.querySelector(':scope > .emd-rmo-replay-btn');
      if (btn) return btn;
      btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'emd-rmo-replay-btn';
      btn.title = 'Replay read-model history (click or scroll wheel)';
      btn.setAttribute('aria-label', 'Replay read-model history');
      btn.innerHTML =
        '<svg viewBox="0 0 24 24" width="1em" height="1em" aria-hidden="true">' +
        '<circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2"/>' +
        '<path d="M12 7v5l3 2" fill="none" stroke="currentColor" stroke-width="2" ' +
        'stroke-linecap="round" stroke-linejoin="round"/></svg>';
      btn.addEventListener('click', (e) => {
        e.preventDefault();
        e.stopPropagation();
        toggleRmoReplay(rmoEl);
      });
      btn.addEventListener('wheel', (e) => {
        if (!rmoEmdGwtTimeline(rmoEl)) return;
        let delta = e.deltaY === 0 ? e.deltaX : e.deltaY;
        if (delta === 0) return;
        if (e.deltaMode === 1) delta *= 16;
        else if (e.deltaMode === 2) delta *= 48;
        e.preventDefault();
        e.stopPropagation();
        if (!emd._rmoReplay || emd._rmoReplay.rmo !== rmoEl) {
          openRmoReplay(rmoEl);
        }
        if (emd._rmoReplay && typeof emd._rmoReplay.scrollByWheel === 'function') {
          emd._rmoReplay.scrollByWheel(delta);
        }
      }, { passive: false });
      h2.appendChild(btn);
      return btn;
    }

    function setRmoReplayBtnVisible(rmoEl, on) {
      const btn = rmoEl.querySelector(':scope > h2 > .emd-rmo-replay-btn');
      if (!btn) return;
      btn.classList.toggle('is-visible', !!on);
    }

    function beginRmoReplaySession() {
      cancelHoverShow();
      cancelHoverClear();
      emd._hoverClearPending = false;
      emd.classList.add('is-rmo-replaying');
    }

    function closeRmoReplay() {
      if (!emd._rmoReplay) return;
      stopReplayMomentum();
      const { rmo, savedBody, shell, onReposition, onOutside, onRetile } =
        emd._rmoReplay;
      if (onReposition) {
        emd.removeEventListener('scroll', onReposition);
        window.removeEventListener('scroll', onReposition, true);
        window.removeEventListener('resize', onReposition);
      }
      if (onRetile) {
        window.removeEventListener('emd:retile', onRetile);
      }
      if (onOutside) {
        document.removeEventListener('pointerdown', onOutside, true);
      }
      const h2 = rmo.querySelector(':scope > h2');
      while (h2 && h2.nextSibling) h2.nextSibling.remove();
      savedBody.forEach((node) => rmo.appendChild(node));
      shell.remove();
      unlockRmoReplayLayout(rmo);
      rmo.classList.remove('is-replaying');
      emd.classList.remove('is-rmo-replaying');
      clearConnectionHighlight();
      emd._rmoReplay = null;
      setRmoReplayBtnVisible(rmo, rmo.matches(':hover'));
      afterReplayLayout();
    }

    function openRmoReplay(rmoEl) {
      if (!rmoEmdGwtTimeline(rmoEl)) return;
      const built = buildRmoReplaySteps(rmoEl);
      if (!built?.steps?.length) return;
      const { steps, openIndex, endRmo, familyIds } = built;
      if (emd._rmoReplay) closeRmoReplay();

      beginRmoReplaySession();

      const savedBody = rmoBodyNodes(rmoEl).map((n) => n.cloneNode(true));
      // Grow to last same-title RMO, mount layers, pin columns, then fit height.
      // Column lock can change wrap/height — fit must run after it, and connectors
      // retile only once the final box is laid out (see afterReplayLayout below).
      sizeRmoToFamilyFootprint(rmoEl);
      const layers = mountRmoReplayStack(rmoEl, steps, endRmo);
      const stack = rmoEl.querySelector(':scope > .emd-rmo-replay-stack');
      if (stack) lockRmoReplayColumnWidths(stack);
      fitRmoToReplayLayers(rmoEl);

      const shell = document.createElement('div');
      shell.className = 'emd-rmo-replay';
      shell.setAttribute('role', 'dialog');
      shell.setAttribute('aria-label', 'Replay read-model history');

      const slide = document.createElement('div');
      slide.className = 'emd-rmo-replay-slide';
      const col = document.createElement('div');
      col.className = 'emd-rmo-replay-col';
      col.tabIndex = 0;

      let lastWflKey = null;
      const stepEls = steps.map((step, idx) => {
        if (step.kind !== 'blank' && step.boardEvt) {
          const evtSlc = sliceOfEl(step.boardEvt);
          const ownerWfl = wflSpans.find((w) => evtSlc >= w.start && evtSlc <= w.end);
          if (ownerWfl && ownerWfl.n !== lastWflKey) {
            lastWflKey = ownerWfl.n;
            const bar = document.createElement('div');
            bar.className = 'emd-rmo-wfl-bar';
            const lbl = 'WFL' + ownerWfl.n + (ownerWfl.goal ? ' ' + ownerWfl.goal : '');
            bar.textContent = lbl;
            bar.title = lbl;
            col.appendChild(bar);
          }
        }
        const row = document.createElement('div');
        row.className = 'emd-rmo-replay-step';
        row.dataset.step = String(idx);
        if (step.kind === 'blank') {
          row.classList.add('emd-rmo-replay-blank');
          row.innerHTML = '<span class="emd-rmo-replay-blank-label">Start</span>';
        } else {
          row.classList.add(step.progress ? 'is-progress' : 'is-context');
          const clone = step.evt.cloneNode(true);
          clone.removeAttribute('id');
          clone.querySelectorAll('[id]').forEach((n) => n.removeAttribute('id'));
          row.appendChild(clone);
        }
        // Click seeks (ignored after a drag). Wheel / drag free-scroll with momentum.
        row.addEventListener('click', () => {
          if (emd._rmoReplay && emd._rmoReplay._dragMoved) return;
          selectRmoReplayStep(idx, { seek: true });
        });
        col.appendChild(row);
        return row;
      });

      const scrollByWheel = (delta) => {
        const replay = emd._rmoReplay;
        if (!replay || delta === 0) return;
        if (replay._seekClear) {
          replay.col.removeEventListener('transitionend', replay._seekClear);
          replay._seekClear = null;
          replay.shell.classList.remove('is-seeking');
        }
        // Impulse + short immediate move; RAF coasts the rest.
        const impulse = delta * 14;
        replay.velocity = (replay.velocity || 0) * 0.55 + impulse;
        setReplayScrollY(replay.scrollY + delta * 0.45, { jump: true });
        if (!replay._momentumRaf) {
          replay._momentumLast = performance.now();
          replay._momentumRaf = requestAnimationFrame(tickReplayMomentum);
        }
      };

      const onWheel = (e) => {
        if (!emd._rmoReplay) return;
        e.preventDefault();
        e.stopPropagation();
        let delta = e.deltaY === 0 ? e.deltaX : e.deltaY;
        if (delta === 0) return;
        // Normalize line/page deltas to pixels so the tape tracks the wheel.
        if (e.deltaMode === 1) delta *= 16;
        else if (e.deltaMode === 2) delta *= 48;
        scrollByWheel(delta);
      };
      shell.addEventListener('wheel', onWheel, { passive: false });

      // Drag the tape like a physical strip; release keeps momentum.
      const onPointerDown = (e) => {
        if (!emd._rmoReplay || e.button !== 0) return;
        const replay = emd._rmoReplay;
        stopReplayMomentum();
        if (replay._seekClear) {
          replay.col.removeEventListener('transitionend', replay._seekClear);
          replay._seekClear = null;
          replay.shell.classList.remove('is-seeking');
        }
        replay._dragging = true;
        replay._dragMoved = false;
        replay._dragLastY = e.clientY;
        replay._dragLastT = performance.now();
        replay.velocity = 0;
        replay.shell.classList.add('is-dragging');
        try {
          col.setPointerCapture(e.pointerId);
        } catch (_) {
          /* ignore */
        }
      };
      const onPointerMove = (e) => {
        const replay = emd._rmoReplay;
        if (!replay || !replay._dragging) return;
        const dy = replay._dragLastY - e.clientY;
        const now = performance.now();
        const dt = Math.max(1, now - replay._dragLastT);
        if (Math.abs(dy) > 2) replay._dragMoved = true;
        setReplayScrollY(replay.scrollY + dy, { jump: true });
        // px/s from this sample (blend so release velocity is stable).
        const sample = (dy / dt) * 1000;
        replay.velocity = replay.velocity * 0.35 + sample * 0.65;
        replay._dragLastY = e.clientY;
        replay._dragLastT = now;
      };
      const onPointerUp = () => {
        const replay = emd._rmoReplay;
        if (!replay || !replay._dragging) return;
        replay._dragging = false;
        replay.shell.classList.remove('is-dragging');
        startReplayMomentum();
        // Keep _dragMoved through the click that follows pointerup.
        requestAnimationFrame(() => {
          requestAnimationFrame(() => {
            if (emd._rmoReplay) emd._rmoReplay._dragMoved = false;
          });
        });
      };
      col.addEventListener('pointerdown', onPointerDown);
      col.addEventListener('pointermove', onPointerMove);
      col.addEventListener('pointerup', onPointerUp);
      col.addEventListener('pointercancel', onPointerUp);

      slide.appendChild(col);
      const arrow = document.createElement('div');
      arrow.className = 'emd-rmo-replay-arrow';
      arrow.setAttribute('aria-hidden', 'true');
      shell.appendChild(slide);
      shell.appendChild(arrow);
      // Hide until left/top are set — fixed + auto insets paint at the viewport
      // edge for a frame if we wait on afterReplayLayout alone.
      shell.style.visibility = 'hidden';
      // Overlay on body: tape + pin share this layer (not the board / connector band).
      document.body.appendChild(shell);

      rmoEl.classList.add('is-replaying');
      ensureRmoReplayBtn(rmoEl);
      setRmoReplayBtnVisible(rmoEl, true);
      const onReposition = () => positionReplayOverlay();
      const onOutside = (e) => {
        if (!emd._rmoReplay) return;
        const t = e.target;
        if (t && t.closest && t.closest('.emd-rmo-replay, .emd-rmo-replay-btn')) return;
        closeRmoReplay();
      };
      const onRetile = () => positionReplayOverlay({ jump: true });
      emd._rmoReplay = {
        rmo: rmoEl,
        steps,
        openIndex,
        familyIds,
        index: -1,
        scrollY: 0,
        velocity: 0,
        _momentumRaf: 0,
        _dragging: false,
        _dragMoved: false,
        savedBody,
        shell,
        slide,
        col,
        arrow,
        stepEls,
        layers,
        onReposition,
        onOutside,
        onRetile,
        scrollByWheel,
      };
      emd.addEventListener('scroll', onReposition, { passive: true });
      window.addEventListener('scroll', onReposition, { passive: true, capture: true });
      window.addEventListener('resize', onReposition);
      window.addEventListener('emd:retile', onRetile);
      // Defer so the opening clock click cannot immediately dismiss.
      requestAnimationFrame(() => {
        document.addEventListener('pointerdown', onOutside, true);
      });
      // Open step first (active layer), pin beside the RMO before first paint,
      // then retile shafts to the final RMO box and re-pin if the card shifted.
      selectRmoReplayStep(openIndex, { jump: true });
      positionReplayOverlay({ jump: true });
      shell.style.visibility = '';
      afterReplayLayout(() => positionReplayOverlay({ jump: true }));
      col.focus({ preventScroll: true });
    }

    function toggleRmoReplay(rmoEl) {
      if (emd._rmoReplay && emd._rmoReplay.rmo === rmoEl) {
        closeRmoReplay();
        return;
      }
      openRmoReplay(rmoEl);
    }

    function bindRmoReplayControls() {
      emd.querySelectorAll('.cell.mba article.rmo[data-emd-gwt]').forEach((rmoEl) => {
        if (rmoEl._rmoReplayBound) return;
        rmoEl._rmoReplayBound = true;
        ensureRmoReplayBtn(rmoEl);
        rmoEl.addEventListener('mouseenter', () => {
          if (hasMenuDialogOpen() || !rmoEmdGwtTimeline(rmoEl)) return;
          setRmoReplayBtnVisible(rmoEl, true);
        });
        rmoEl.addEventListener('mouseleave', (e) => {
          if (emd._rmoReplay && emd._rmoReplay.rmo === rmoEl) return;
          const to = e.relatedTarget;
          if (to && (rmoEl.contains(to) || to.closest?.('.emd-rmo-replay'))) return;
          setRmoReplayBtnVisible(rmoEl, false);
        });
      });
    }
    bindRmoReplayControls();

    /**
     * Settle delay before painting hover — stops flicker while the pointer moves.
     * Gear → Hover delay (0–5s); 0 paints/clears immediately. Default 200ms until settings mount.
     * When delay > 0 and a hover has already painted: leave does not clear right away
     * (clear is deferred by the same delay); moving to another hover target in that
     * window paints immediately (delay treated as 0).
     * Scroll drops pointer-events on hoverables, so leave may not fire — after scroll
     * settles, clear if the pointer is no longer over a hover target.
     */
    let hoverShowTimer = null;
    let hoverClearTimer = null;

    function hoverShowMs() {
      const raw = document.documentElement.dataset.emdHoverDelayMs;
      if (raw == null || raw === '') return 200;
      const n = parseInt(raw, 10);
      return Number.isFinite(n) && n >= 0 ? n : 200;
    }

    /** Hover path-focus is up, or a deferred clear is still holding the last paint. */
    function hoverSessionActive() {
      if (focusLock()) return false;
      return (
        emd.classList.contains('path-focus') ||
        hoverClearTimer != null ||
        !!emd._hoverClearPending
      );
    }

    function cancelHoverShow() {
      if (hoverShowTimer == null) return;
      clearTimeout(hoverShowTimer);
      hoverShowTimer = null;
    }

    function cancelHoverClear() {
      if (hoverClearTimer == null) return;
      clearTimeout(hoverClearTimer);
      hoverClearTimer = null;
    }

    function pointerOverHoverTarget() {
      const pt = emd._hoverPointer;
      if (!pt) return false;
      const el = document.elementFromPoint(pt.x, pt.y);
      if (!el) return false;
      if (el.closest('.emd-merge-popout')) return true;
      if (!emd.contains(el)) return false;
      if (
        el.closest(
          'article.scr, article.com, article.rmo, article.evt, article.err, .mba > .map'
        )
      ) {
        return true;
      }
      if (el.closest('[data-join-ids]')) return true;
      return false;
    }

    function scheduleDeferredClear() {
      cancelHoverClear();
      const ms = hoverShowMs();
      emd._hoverClearPending = true;
      if (ms <= 0) {
        emd._hoverClearPending = false;
        clearConnectionHighlight();
        restoreReplayHighlight();
        return;
      }
      hoverClearTimer = setTimeout(() => {
        hoverClearTimer = null;
        if (focusLock()) {
          emd._hoverClearPending = false;
          return;
        }
        if (emd._scrolling) {
          // Keep pending — scroll settle will finish the clear.
          return;
        }
        emd._hoverClearPending = false;
        if (emd._mergePopoutPointerIn || pointerOverHoverTarget()) return;
        clearConnectionHighlight();
        restoreReplayHighlight();
      }, ms);
    }

    function hasMenuDialogOpen() {
      return !!document.querySelector('.emd-popover.is-open');
    }

    function suspendHoverForDialog() {
      cancelHoverShow();
      cancelHoverClear();
      emd._hoverClearPending = false;
      hideMergePopout();
      clearConnectionHighlight();
      hideClippedEndCues();
      emd.querySelectorAll('.emd-rmo-replay-btn.is-visible').forEach((btn) => {
        btn.classList.remove('is-visible');
      });
    }

    function scheduleHoverHighlight(fn) {
      // History simulator or an open menu dialog owns focus — ignore board hover until it closes.
      if (emd._rmoReplay || hasMenuDialogOpen()) return;
      cancelHoverShow();
      // Content slides under the pointer while scrolling — skip work until idle.
      if (emd._scrolling) return;
      let ms = hoverShowMs();
      // After a hover has painted (or leave deferred a clear), switch targets now.
      if (ms > 0 && hoverSessionActive()) ms = 0;
      cancelHoverClear();
      emd._hoverClearPending = false;
      if (ms <= 0) {
        if (focusLock()) return;
        fn();
        return;
      }
      hoverShowTimer = setTimeout(() => {
        hoverShowTimer = null;
        if (focusLock() || emd._scrolling || hasMenuDialogOpen()) return;
        fn();
      }, ms);
    }

    function clearHoverHighlight() {
      cancelHoverShow();
      if (focusLock() || emd._rmoReplay || emd._mergePopoutPointerIn) return;
      // Content slides under the pointer (and pointer-events drop) while
      // scrolling — remember to clear after scroll settles.
      if (emd._scrolling) {
        if (emd.classList.contains('path-focus')) emd._hoverClearPending = true;
        return;
      }
      const ms = hoverShowMs();
      // Delay > 0 and highlight already showing: defer clear so leave does not
      // flash off; entering another target cancels this and paints with delay 0.
      if (ms > 0 && emd.classList.contains('path-focus')) {
        scheduleDeferredClear();
        return;
      }
      cancelHoverClear();
      emd._hoverClearPending = false;
      clearConnectionHighlight();
    }

    /** After fling: drop sticky hover if the pointer is no longer on a target. */
    function settleHoverAfterScroll() {
      if (focusLock()) return;
      if (!emd.classList.contains('path-focus') && !emd._hoverClearPending) return;
      if (pointerOverHoverTarget()) {
        cancelHoverClear();
        emd._hoverClearPending = false;
        return;
      }
      cancelHoverClear();
      emd._hoverClearPending = false;
      clearConnectionHighlight();
      restoreReplayHighlight();
    }

    // Latest paint owns these so the one-shot scroll guard can call current logic.
    emd._hoverScrollBegin = () => {
      cancelHoverShow();
      hideClippedEndCues();
      if (hoverClearTimer != null || emd._hoverClearPending) {
        cancelHoverClear();
        emd._hoverClearPending = true;
      }
    };
    emd._hoverScrollSettle = settleHoverAfterScroll;

    if (!emd._hoverPointerBound) {
      emd._hoverPointerBound = true;
      emd._hoverPointer = { x: 0, y: 0 };
      document.addEventListener(
        'pointermove',
        (e) => {
          emd._hoverPointer.x = e.clientX;
          emd._hoverPointer.y = e.clientY;
          if (hasMenuDialogOpen()) {
            if (emd._clipCueActive && typeof emd._hideClippedEndCues === 'function') {
              emd._hideClippedEndCues();
            }
            return;
          }
          if (
            emd._clipCueActive &&
            typeof emd._updateClippedEndCues === 'function'
          ) {
            emd._updateClippedEndCues(e.clientX, e.clientY);
          }
        },
        { passive: true }
      );
    }

    // One scroll guard per board: cancel pending hover paint; flag idle for retile;
    // toggle .is-scrolling so CSS can drop transitions / pointer-events mid-fling.
    if (!emd._scrollGuardBound) {
      emd._scrollGuardBound = true;
      let scrollIdle = 0;
      emd.addEventListener(
        'scroll',
        () => {
          emd._scrolling = true;
          if (!emd.classList.contains('is-scrolling')) {
            emd.classList.add('is-scrolling');
          }
          if (typeof emd._hoverScrollBegin === 'function') emd._hoverScrollBegin();
          clearTimeout(scrollIdle);
          scrollIdle = setTimeout(() => {
            emd._scrolling = false;
            emd.classList.remove('is-scrolling');
            if (typeof emd._hoverScrollSettle === 'function') emd._hoverScrollSettle();
            if (emd._retileAfterScroll) {
              emd._retileAfterScroll = false;
              // Soft check only — forced retile wiped every connector tile
              // even when the board size never changed (visible post-scroll jump).
              window.dispatchEvent(new Event('emd:retile-check'));
            }
          }, 180);
        },
        { passive: true }
      );
    }

    const UNLOCK_PADLOCK_SVG =
      '<svg viewBox="0 0 24 24" width="1.1em" height="1.1em" aria-hidden="true">' +
      '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" ' +
      'stroke-linejoin="round" d="M7 11V8a5 5 0 0 1 9.9-1"/>' +
      '<rect x="5" y="11" width="14" height="10" rx="2" fill="none" stroke="currentColor" stroke-width="2"/>' +
      '<circle cx="12" cy="16" r="1.25" fill="currentColor"/>' +
      '</svg>';

    function ensureUnlockButton() {
      let bar = document.querySelector('.emd-unlock-focus');
      if (bar) return bar;
      bar = document.createElement('div');
      bar.className = 'emd-unlock-focus';
      bar.hidden = true;
      bar.innerHTML =
        '<button type="button" class="emd-unlock-nav emd-unlock-prev" title="Previous instance" aria-label="Previous instance">‹</button>' +
        '<button type="button" class="emd-unlock-main">' +
        UNLOCK_PADLOCK_SVG +
        '<span class="emd-unlock-focus-label"></span>' +
        '</button>' +
        '<button type="button" class="emd-unlock-nav emd-unlock-next" title="Next instance" aria-label="Next instance">›</button>';
      bar.addEventListener('click', (e) => e.stopPropagation());
      bar.querySelector('.emd-unlock-main').addEventListener('click', (e) => {
        e.stopPropagation();
        unlockFocus();
      });
      bar.querySelector('.emd-unlock-prev').addEventListener('click', (e) => {
        e.stopPropagation();
        stepFocusInstance(-1);
      });
      bar.querySelector('.emd-unlock-next').addEventListener('click', (e) => {
        e.stopPropagation();
        stepFocusInstance(1);
      });
      document.body.appendChild(bar);
      return bar;
    }

    function setUnlockButtonLabel(label) {
      const bar = ensureUnlockButton();
      const text = String(label || '').replace(/\s+/g, ' ').trim() || 'highlight';
      const tip = `Unlock: ${text}`;
      const main = bar.querySelector('.emd-unlock-main');
      if (main) {
        main.title = tip;
        main.setAttribute('aria-label', tip);
      }
      const span = bar.querySelector('.emd-unlock-focus-label');
      if (span) span.textContent = text;
      return bar;
    }

    function syncUnlockNav() {
      const bar = document.querySelector('.emd-unlock-focus');
      const lock = focusLock();
      if (!bar) return;
      const n = lock?.instances?.length || 0;
      const multi = n > 1;
      bar.classList.toggle('has-nav', multi);
      const prev = bar.querySelector('.emd-unlock-prev');
      const next = bar.querySelector('.emd-unlock-next');
      if (prev) {
        prev.disabled = !multi;
        prev.hidden = !multi;
      }
      if (next) {
        next.disabled = !multi;
        next.hidden = !multi;
      }
      if (multi && lock) {
        const i = lock.index + 1;
        prev.title = `Previous instance (${i}/${n})`;
        next.title = `Next instance (${i}/${n})`;
        prev.setAttribute('aria-label', prev.title);
        next.setAttribute('aria-label', next.title);
      }
    }

    function cardTitleOf(el) {
      if (!el) return '';
      const h2 = el.querySelector(':scope > h2');
      if (!h2) return '';
      // Clone without chrome (clock) so the lock label stays clean.
      const clone = h2.cloneNode(true);
      clone.querySelectorAll('.emd-rmo-replay-btn').forEach((n) => n.remove());
      return clone.textContent.replace(/\s+/g, ' ').trim();
    }

    function cardKindOf(el) {
      if (!el) return 'Card';
      if (el.classList.contains('rmo')) return 'RMO';
      if (el.classList.contains('com')) return 'COM';
      if (el.classList.contains('evt')) return 'EVT';
      if (el.classList.contains('err')) return 'ERR';
      if (el.classList.contains('scr')) return 'SCR';
      return 'Card';
    }

    function cardLockLabel(el) {
      const kind = cardKindOf(el);
      const title = cardTitleOf(el);
      return title ? `${kind}: ${title}` : kind;
    }

    function propLockLabel(propEl, hostCard) {
      const start = resolvePropStart(propEl);
      if (!start?.prop) return 'Value';
      const detail = start.value
        ? `${start.prop}: ${start.value}`
        : start.prop;
      const host = cardTitleOf(hostCard || start.card);
      return host ? `${detail} · ${host}` : detail;
    }

    function mapLockLabel(mapEl) {
      const raw = String(mapEl?.textContent || '')
        .replace(/\s+/g, ' ')
        .trim();
      if (!raw) return 'MAP';
      return raw.length > 42 ? `MAP: ${raw.slice(0, 40)}…` : `MAP: ${raw}`;
    }

    /** Same kind + title, left→right by slice (story order). */
    function sameTitleInstances(el) {
      if (!el) return [];
      const kind = ['rmo', 'com', 'evt', 'err', 'scr'].find((k) =>
        el.classList.contains(k)
      );
      if (!kind) return [el];
      const title = cardTitleOf(el);
      const list = [
        ...emd.querySelectorAll(`article.${kind}`),
      ].filter((c) => cardTitleOf(c) === title);
      list.sort((a, b) => {
        const ds = (sliceOf(a) || 0) - (sliceOf(b) || 0);
        if (ds) return ds;
        return a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING
          ? -1
          : 1;
      });
      return list.length ? list : [el];
    }

    /** Cards on the locked value’s prop graph, story order. */
    function propTraceInstances(propEl) {
      const start = resolvePropStart(propEl);
      if (!start?.prop) return [];
      const adj = propGraph();
      const startKey = siteKey(start.card, start.prop, start.value);
      const seen = new Set([startKey]);
      const queue = [startKey];
      const cards = new Set([start.card]);
      while (queue.length) {
        const key = queue.shift();
        (adj.get(key) || []).forEach((edge) => {
          if (edge.card) cards.add(edge.card);
          if (!seen.has(edge.key)) {
            seen.add(edge.key);
            queue.push(edge.key);
          }
        });
      }
      const list = [...cards];
      list.sort((a, b) => {
        const ds = (sliceOf(a) || 0) - (sliceOf(b) || 0);
        if (ds) return ds;
        return a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING
          ? -1
          : 1;
      });
      return list;
    }

    function mapTraceInstances(mapEl) {
      const related = joinsForMap(mapEl);
      const seen = new Set();
      const list = [];
      const add = (el) => {
        if (!el || seen.has(el)) return;
        seen.add(el);
        list.push(el);
      };
      related.forEach((j) => {
        add(j.fromEl);
        add(j.toEl);
      });
      add(mapEl);
      list.sort((a, b) => {
        const ds = (sliceOf(a) || 0) - (sliceOf(b) || 0);
        if (ds) return ds;
        return a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING
          ? -1
          : 1;
      });
      return list.length ? list : [mapEl];
    }

    /** Center `el` in the board’s effective viewport (sticky chrome excluded). */
    function centerInEffectiveView(el) {
      if (!el) return;
      const er = el.getBoundingClientRect();
      const v = effectiveViewport();
      const viewW = v.right - v.left;
      const viewH = v.bottom - v.top;
      const elCx = er.left + er.width / 2;
      const elCy = er.top + er.height / 2;
      const viewCx = v.left + viewW / 2;
      const viewCy = v.top + viewH / 2;
      let dx = elCx - viewCx;
      let dy = elCy - viewCy;
      if (Math.abs(dx) < 1) dx = 0;
      if (Math.abs(dy) < 1) dy = 0;
      if (dx || dy) {
        emd.scrollBy({ left: dx, top: dy, behavior: 'smooth' });
      }
    }

    function stepFocusInstance(dir) {
      const lock = focusLock();
      if (!lock?.instances?.length) return;
      const n = lock.instances.length;
      if (n < 2) return;
      lock.index = (lock.index + dir + n) % n;
      const el = lock.instances[lock.index];
      // Keep the original lock label — arrows only move the viewport.
      syncUnlockNav();
      if (typeof lock.apply === 'function') lock.apply();
      centerInEffectiveView(el);
    }

    function unlockFocus() {
      cancelHoverShow();
      cancelHoverClear();
      emd._hoverClearPending = false;
      emd._focusLock = null;
      emd.classList.remove('focus-locked');
      const bar = document.querySelector('.emd-unlock-focus');
      if (bar) bar.hidden = true;
      hideMergePopout();
      clearConnectionHighlight();
      restoreReplayHighlight();
    }

    /**
     * Pin the current highlight; padlock / click elsewhere / Escape releases.
     * `instances` are story-ordered cards for ← → navigation.
     */
    function lockFocus(apply, label, opts) {
      cancelHoverShow();
      const instances = (opts && opts.instances) || [];
      const startEl = opts && opts.startEl;
      let index = 0;
      if (startEl && instances.length) {
        const i = instances.indexOf(startEl);
        if (i >= 0) index = i;
      }
      emd._focusLock = {
        apply,
        instances,
        index,
        kind: (opts && opts.kind) || 'card',
        propEl: opts && opts.propEl,
        mapEl: opts && opts.mapEl,
        startEl,
        label,
      };
      emd.classList.add('focus-locked');
      const bar = setUnlockButtonLabel(label);
      syncUnlockNav();
      bar.hidden = false;
      // Retrigger appear animation each time a lock is set.
      bar.classList.remove('is-appear');
      void bar.offsetWidth;
      bar.classList.add('is-appear');
      apply();
    }

    function propTargetFromEvent(el, target) {
      const propEl =
        target.closest('.props > table.collection td[data-prop]') ||
        target.closest('.props > div') ||
        target.closest('[data-prop]') ||
        (target.closest('article.scr') === el
          ? (() => {
              const site = scrPropSites(el).find(
                (s) => s.el === target || s.el.contains(target)
              );
              return site ? site.el : null;
            })()
          : null);
      return propEl && el.contains(propEl) ? propEl : null;
    }

    /** Hover prefs from settings.js (`data-emd-hover-*`); default on when unset. */
    function hoverOn(kind) {
      const key =
        kind === 'connectors'
          ? 'emdHoverConnectors'
          : kind === 'values'
            ? 'emdHoverValues'
            : 'emdHoverCards';
      return document.documentElement.dataset[key] !== '0';
    }

    /** "Signup Url: signupToken → signupUrl" → { inputs, outputs } (or array of specs). */
    function parseMapRules(text) {
      const chunks = String(text || '')
        .split(';')
        .map((c) => c.trim())
        .filter(Boolean);
      const rules = [];
      chunks.forEach((chunk) => {
        const raw = chunk.replace(/\s+/g, ' ').trim();
        const arrow = raw.indexOf('→');
        const arrowAlt = arrow >= 0 ? -1 : raw.indexOf('->');
        const idx = arrow >= 0 ? arrow : arrowAlt;
        if (idx < 0) return;
        let left = raw.slice(0, idx).trim();
        const right = raw.slice(idx + (arrow >= 0 ? 1 : 2)).trim();
        const colon = left.indexOf(':');
        if (colon >= 0) left = left.slice(colon + 1).trim();
        const splitProps = (s) =>
          s
            .split(',')
            .map((p) => p.trim())
            .filter(Boolean);
        const inputs = splitProps(left);
        const outputs = splitProps(right);
        if (inputs.length && outputs.length) rules.push({ inputs, outputs });
      });
      return rules;
    }

    function parseMapNote(text) {
      const rules = parseMapRules(text);
      if (!rules.length) return { inputs: [], outputs: [] };
      return {
        inputs: [...new Set(rules.flatMap((r) => r.inputs))],
        outputs: [...new Set(rules.flatMap((r) => r.outputs))],
      };
    }

    /**
     * Flat `.props > div` rows, or `td[data-prop]` cells in named collection
     * tables (multi-row RMOs).
     */
    function propRows(card) {
      if (!card) return [];
      return [
        ...card.querySelectorAll(
          '.props > div, .props > table.collection td[data-prop]'
        ),
      ];
    }

    /** Property name on a flat `dt`/`dd` row or a `data-prop` cell. */
    function propNameOf(el) {
      if (!el) return '';
      if (el.hasAttribute && el.hasAttribute('data-prop')) {
        return el.getAttribute('data-prop').trim();
      }
      const dt = el.querySelector && el.querySelector(':scope > dt');
      return dt ? dt.textContent.trim() : '';
    }

    /** Example value on a prop row or SCR control (input/select/td/span). */
    function propValueOf(el) {
      if (!el) return '';
      if (el.matches && el.matches('input, select, textarea')) {
        return String(el.value || '').trim();
      }
      if (el.matches && el.matches('td[data-prop]')) {
        return String(el.textContent || '').trim();
      }
      const dd = el.matches && el.matches('dd') ? el : el.querySelector(':scope > dd');
      if (dd) return dd.textContent.trim();
      return String(el.textContent || '').trim();
    }

    /**
     * Value sites for one property on a card. Optional `value` keeps only that
     * example (so a collection row does not light every sibling's same field).
     */
    function propSitesOn(card, prop, value) {
      if (!card || !prop) return [];
      const wantVal = value == null ? null : String(value).trim();
      const sites = [];
      propRows(card).forEach((row) => {
        const name = propNameOf(row);
        if (name !== prop) return;
        const val = propValueOf(row);
        if (wantVal != null && val !== wantVal) return;
        sites.push({ el: row, prop, value: val });
      });
      if (card.classList.contains('scr')) {
        const matches = [...card.querySelectorAll('[data-prop]')].filter(
          (el) => el.getAttribute('data-prop').trim() === prop
        );
        // A specific example (hover/lock) must hit every matching site — including
        // carried-forward spans — even when a live com-data/rmo-data input exists
        // for the same prop name with a different value. Prefer live fields only
        // when listing the prop without a value filter.
        let candidates = matches;
        if (wantVal == null) {
          const live = matches.filter(
            (el) =>
              el.classList.contains('com-data') || el.classList.contains('rmo-data')
          );
          if (live.length) candidates = live;
        }
        candidates.forEach((el) => {
          const val = propValueOf(el);
          if (wantVal != null && val !== wantVal) return;
          sites.push({ el, prop, value: val });
        });
      }
      return sites;
    }

    function markProps(card, names, value) {
      if (!card || !names.length) return;
      names.forEach((name) => {
        propSitesOn(card, name, value === undefined ? null : value).forEach((site) => {
          site.el.classList.add('prop-hot');
        });
      });
    }

    /** Named value sites on a SCR: prefer data-prop; else infer from labels/table headers. */
    function scrPropSites(scr) {
      const sites = [];
      scr.querySelectorAll('[data-prop]').forEach((el) => {
        const name = el.getAttribute('data-prop').trim();
        if (name) sites.push({ name, el });
      });
      if (sites.length) return sites;
      scr.querySelectorAll('label.text, label.date, label.dropdown, label.check, label.radio').forEach((lab) => {
        const control = lab.querySelector('input, select');
        if (!control) return;
        const name = lab.childNodes[0] && lab.childNodes[0].textContent
          ? lab.childNodes[0].textContent.trim()
          : '';
        if (name) sites.push({ name, el: control });
      });
      scr.querySelectorAll('table').forEach((table) => {
        const headers = [...table.querySelectorAll('thead th')].map((th) =>
          th.textContent.trim()
        );
        table.querySelectorAll('tbody tr').forEach((tr) => {
          [...tr.children].forEach((td, i) => {
            const name = headers[i];
            if (name && td.tagName === 'TD') sites.push({ name, el: td });
          });
        });
      });
      return sites;
    }

    function propNamesOn(card) {
      if (!card) return [];
      // SCR wires use UX captions; schema names live on data-prop (needed so
      // ERR→SCR / RMO→SCR joins still match message, title, …).
      if (card.classList.contains('scr')) {
        return [
          ...new Set(scrPropSites(card).map((s) => s.name).filter(Boolean)),
        ];
      }
      return [...new Set(propRows(card).map(propNameOf).filter(Boolean))];
    }

    function mapElsForJoin(j) {
      if (j.fromEl && j.fromEl.classList.contains('com')) {
        return j.fromEl.parentElement
          ? [...j.fromEl.parentElement.querySelectorAll(':scope > .map')]
          : [];
      }
      if (j.toEl && j.toEl.classList.contains('rmo')) {
        return j.toEl.parentElement
          ? [...j.toEl.parentElement.querySelectorAll(':scope > .map')]
          : [];
      }
      return [];
    }

    function siteKey(card, prop, value) {
      return (card.id || '') + '\0' + prop + '\0' + String(value ?? '');
    }

    /**
     * Undirected graph of property *values* across SCR ↔ COM/RMO ↔ EVT/ERR.
     * Same-name edges keep one example value; MAP edges rename the property and
     * pick up the destination site's own example value(s).
     */
    function buildPropGraph() {
      const adj = new Map(); // key → [{ key, joinId, mapEl, card, prop, value }]
      function linkSites(aCard, aProp, aValue, bCard, bProp, bValue, joinId, mapEl) {
        if (!aCard || !bCard || !aProp || !bProp) return;
        const a = siteKey(aCard, aProp, aValue);
        const b = siteKey(bCard, bProp, bValue);
        if (!adj.has(a)) adj.set(a, []);
        if (!adj.has(b)) adj.set(b, []);
        adj.get(a).push({
          key: b,
          joinId,
          mapEl,
          card: bCard,
          prop: bProp,
          value: bValue,
        });
        adj.get(b).push({
          key: a,
          joinId,
          mapEl,
          card: aCard,
          prop: aProp,
          value: aValue,
        });
      }

      joins.forEach((j) => {
        if (!j.fromEl || !j.toEl) return;
        const mapEls = mapElsForJoin(j);
        const fromNames = propNamesOn(j.fromEl);
        const toNames = propNamesOn(j.toEl);
        const mappedIn = new Set();
        const mappedOut = new Set();
        // MAP: each input example links to each output example on the other card.
        mapEls.forEach((mapEl) => {
          parseMapRules(mapEl.textContent).forEach(({ inputs, outputs }) => {
            inputs.forEach((inp) => mappedIn.add(inp));
            outputs.forEach((out) => mappedOut.add(out));
            inputs.forEach((inp) => {
              const fromSites = propSitesOn(j.fromEl, inp);
              outputs.forEach((out) => {
                const toSites = propSitesOn(j.toEl, out);
                fromSites.forEach((fs) => {
                  toSites.forEach((ts) => {
                    linkSites(
                      j.fromEl,
                      inp,
                      fs.value,
                      j.toEl,
                      out,
                      ts.value,
                      j.id,
                      mapEl
                    );
                  });
                });
              });
            });
          });
        });
        // Same name: only when both sides share that exact example value.
        fromNames.forEach((p) => {
          if (!toNames.includes(p)) return;
          if (mappedIn.has(p) && mappedOut.size && !mappedOut.has(p)) return;
          const fromSites = propSitesOn(j.fromEl, p);
          const toByVal = new Map();
          propSitesOn(j.toEl, p).forEach((ts) => {
            if (!toByVal.has(ts.value)) toByVal.set(ts.value, []);
            toByVal.get(ts.value).push(ts);
          });
          fromSites.forEach((fs) => {
            (toByVal.get(fs.value) || []).forEach((ts) => {
              linkSites(j.fromEl, p, fs.value, j.toEl, p, ts.value, j.id, null);
            });
          });
        });
      });

      // Same-slice SCR ↔ COM / RMO by property name + matching example value (plus MAP notes).
      emd.querySelectorAll('.cell.mba[data-slc]').forEach((mba) => {
        const si = sliceOf(mba);
        const host = mba.querySelector(':scope > .com, :scope > .rmo');
        if (!host) return;
        const hostNames = new Set(propNamesOn(host));
        const mbaMaps = [...mba.querySelectorAll(':scope > .map')];
        // SCR↔COM / SCR↔RMO corridor is the upper-band local — never the
        // COM→EVT write join (that left the upper shaft dark when a later MAP
        // value was locked while the SCR was still marked as a write endpoint).
        const joinId = (() => {
          const upperJoin = localUpper.find(
            (j) => j.cellSi === si && (j.fromEl === host || j.toEl === host)
          );
          return upperJoin ? upperJoin.id : null;
        })();
        const wantClass = host.classList.contains('com') ? 'com-data' : 'rmo-data';
        emd.querySelectorAll(`.cell.uba[data-slc="${si}"] .scr`).forEach((scr) => {
          const sites = scrPropSites(scr);
          // Prefer live fields per property name — do not drop carried-forward
          // spans for "room" just because this SCR also has live dates/times.
          const liveByName = new Map();
          sites.forEach((s) => {
            if (!s.el.classList.contains(wantClass)) return;
            if (!liveByName.has(s.name)) liveByName.set(s.name, []);
            liveByName.get(s.name).push(s);
          });
          sites.forEach(({ name, el }) => {
            if (!hostNames.has(name)) return;
            const liveForName = liveByName.get(name);
            if (liveForName && liveForName.length && !el.classList.contains(wantClass)) {
              return;
            }
            const scrVal = propValueOf(el);
            propSitesOn(host, name, scrVal).forEach((hs) => {
              linkSites(scr, name, scrVal, host, name, hs.value, joinId, null);
            });
          });
          if (host.classList.contains('rmo') && mbaMaps.length) {
            mbaMaps.forEach((mapEl) => {
              parseMapRules(mapEl.textContent).forEach(({ inputs, outputs }) => {
                inputs.forEach((inp) => {
                  const hostSites = propSitesOn(host, inp);
                  outputs.forEach((out) => {
                    propSitesOn(scr, out).forEach((ss) => {
                      const sVal = ss.el ? propValueOf(ss.el) : '';
                      hostSites.forEach((hs) => {
                        linkSites(host, inp, hs.value, scr, out, sVal, joinId, mapEl);
                      });
                    });
                  });
                });
              });
            });
          }
        });
        // Same-slice PRO TODO RMO -> PRO COM (and white-card PRO -> PRO COM) by matching property + value.
        const proDockLeft = emd.querySelector(`.cell.uba[data-slc="${si}"] .pro-dock-left`);
        if (proDockLeft && host.classList.contains('rmo')) {
          const nextCom = emd.querySelector(`.cell.mba[data-slc="${si + 1}"] > .com`);
          if (nextCom) {
            const comNames = new Set(propNamesOn(nextCom));
            propNamesOn(host).forEach((name) => {
              if (!comNames.has(name)) return;
              propSitesOn(host, name).forEach((rs) => {
                propSitesOn(nextCom, name, rs.value).forEach((cs) => {
                  linkSites(host, name, rs.value, nextCom, name, cs.value, joinId, null);
                });
              });
            });
            const rightUpperJoin = localUpper.find(
              (u) => u.cellSi === si + 1 && (u.fromEl === nextCom || u.toEl === nextCom)
            );
            const rightJoinId = rightUpperJoin ? rightUpperJoin.id : joinId;
            const proCard = proDockLeft.querySelector('article.pro');
            if (proCard) {
              propNamesOn(proCard).forEach((name) => {
                if (!comNames.has(name)) return;
                propSitesOn(proCard, name).forEach((ps) => {
                  propSitesOn(nextCom, name, ps.value).forEach((cs) => {
                    linkSites(proCard, name, ps.value, nextCom, name, cs.value, rightJoinId, null);
                  });
                });
              });
            }
          }
        }
      });

      // SCR → SCR: same name + value carried in session / query state across screens
      // (a later SCR assumes what an earlier SCR already showed, even when that
      // field is display-only and not on the COM).
      const scrByPropVal = new Map();
      emd.querySelectorAll('article.scr').forEach((scr) => {
        scrPropSites(scr).forEach(({ name, el }) => {
          const value = propValueOf(el);
          if (!name || value === '') return;
          const k = name + '\0' + value;
          if (!scrByPropVal.has(k)) scrByPropVal.set(k, []);
          scrByPropVal.get(k).push({ scr, name, value });
        });
      });
      scrByPropVal.forEach((sites) => {
        for (let i = 0; i < sites.length; i++) {
          for (let j = i + 1; j < sites.length; j++) {
            if (sites[i].scr === sites[j].scr) continue;
            linkSites(
              sites[i].scr,
              sites[i].name,
              sites[i].value,
              sites[j].scr,
              sites[j].name,
              sites[j].value,
              null,
              null
            );
          }
        }
      });

      return adj;
    }

    function resolvePropStart(el) {
      if (!el) return null;
      const cell = el.closest('.props > table.collection td[data-prop]');
      if (cell) {
        const card = cell.closest('article.com, article.rmo, article.evt, article.err');
        const prop = propNameOf(cell);
        if (card && prop) {
          return { card, prop, row: cell, value: propValueOf(cell) };
        }
      }
      const row = el.closest('.props > div');
      if (row) {
        const card = row.closest('article.com, article.rmo, article.evt, article.err, article.pro');
        const prop = propNameOf(row);
        if (card && prop) {
          return {
            card,
            prop,
            row,
            value: propValueOf(row),
          };
        }
      }
      const field = el.closest('[data-prop]');
      if (field) {
        const card = field.closest(
          'article.scr, article.com, article.rmo, article.evt, article.err, article.pro'
        );
        const prop = field.getAttribute('data-prop').trim();
        if (card && prop) {
          return { card, prop, row: field, value: propValueOf(field) };
        }
      }
      const scr = el.closest('article.scr');
      if (scr) {
        const site = scrPropSites(scr).find((s) => s.el === el || s.el.contains(el));
        if (site) {
          return {
            card: scr,
            prop: site.name,
            row: site.el,
            value: propValueOf(site.el),
          };
        }
      }
      return null;
    }

    function propGraph() {
      if (!emd._propGraph) emd._propGraph = buildPropGraph();
      return emd._propGraph;
    }

    function highlightPropTrace(startEl) {
      clearConnectionHighlight();
      const start = resolvePropStart(startEl);
      if (!start || !start.prop) return;
      const adj = propGraph();
      const startKey = siteKey(start.card, start.prop, start.value);
      const seen = new Set([startKey]);
      const queue = [startKey];
      // card → Map(prop → Set(value)) so collections only light the hovered example
      const cards = new Map();
      const joinIds = new Set();
      const maps = new Set();
      function remember(card, prop, value) {
        if (!cards.has(card)) cards.set(card, new Map());
        const byProp = cards.get(card);
        if (!byProp.has(prop)) byProp.set(prop, new Set());
        byProp.get(prop).add(value);
      }
      remember(start.card, start.prop, start.value);

      while (queue.length) {
        const key = queue.shift();
        const edges = adj.get(key) || [];
        edges.forEach((edge) => {
          if (edge.joinId != null) joinIds.add(String(edge.joinId));
          if (edge.mapEl) maps.add(edge.mapEl);
          remember(edge.card, edge.prop, edge.value);
          if (!seen.has(edge.key)) {
            seen.add(edge.key);
            queue.push(edge.key);
          }
        });
      }

      if (joinIds.size) {
        applyJoinHighlight(joinIds, { propTrace: true });
      } else {
        emd.classList.add('path-focus');
      }
      const traced = [];
      cards.forEach((byProp, card) => {
        markEndpoint(card);
        byProp.forEach((values, prop) => {
          values.forEach((value) => {
            traced.push({ prop, value });
            markProps(card, [prop], value);
          });
        });
      });
      // SCR wire sites can miss the graph when only some fields are live — paint
      // every screen that shows a traced example so values stay readable.
      emd.querySelectorAll('article.scr').forEach((scr) => {
        let hit = false;
        traced.forEach(({ prop, value }) => {
          propSitesOn(scr, prop, value).forEach((site) => {
            site.el.classList.add('prop-hot');
            hit = true;
          });
        });
        if (hit) markEndpoint(scr);
      });
      maps.forEach(markEndpoint);
      if (start.row) start.row.classList.add('prop-hot');
      // Light split-gear PRO halves + dock shafts when tracing crosses RMO TODO -> COM.
      emd.querySelectorAll('.pro-dock-left[data-pro-pair]').forEach((leftDock) => {
        const ls = sliceOf(leftDock);
        const rmo = emd.querySelector(`.cell.mba[data-slc="${ls}"] > .rmo`);
        const com = emd.querySelector(`.cell.mba[data-slc="${ls + 1}"] > .com`);
        if (rmo && com && cards.has(rmo) && cards.has(com)) {
          const lp = leftDock.querySelector('article.pro');
          const rpDock = emd.querySelector(`.cell.uba[data-slc="${ls + 1}"] .pro-dock-right`);
          const rp = rpDock ? rpDock.querySelector('article.pro') : null;
          markEndpoint(lp);
          markEndpoint(rp);
          const extraIds = new Set();
          localUpper.forEach((u) => {
            if (u.cellSi === ls || u.cellSi === ls + 1) extraIds.add(String(u.id));
          });
          if (extraIds.size) {
            emd.querySelectorAll('[data-join-ids]').forEach((el) => {
              if (el.classList.contains('hop')) {
                const hIds = (el.dataset.hJoinIds || '').split(',').filter(Boolean);
                const vIds = (el.dataset.vJoinIds || '').split(',').filter(Boolean);
                if (hIds.some((id) => extraIds.has(id))) el.classList.add('hot-h');
                if (vIds.some((id) => extraIds.has(id))) el.classList.add('hot-v');
                return;
              }
              const ids = el.dataset.joinIds.split(',');
              if (ids.some((id) => extraIds.has(id))) el.classList.add('path-hot');
            });
          }
        }
      });
    }

    function joinsForMap(mapEl) {
      const mba = mapEl.closest('.mba');
      if (!mba) return [];
      const host = mba.querySelector(':scope > .com, :scope > .rmo');
      if (!host) return [];
      if (host.classList.contains('rmo')) {
        const si = sliceOf(host);
        const { outputs } = parseMapNote(mapEl.textContent);
        const hostNames = new Set(propNamesOn(host));
        const scrJoins = localUpper.filter((j) => j.cellSi === si && j.fromEl === host);
        if (
          scrJoins.length &&
          outputs.some((o) => !hostNames.has(o) && scrJoins.some((j) => propNamesOn(j.toEl).includes(o)))
        ) {
          return scrJoins;
        }
        return joins.filter((j) => j.toId === host.id);
      }
      if (host.classList.contains('com')) {
        return local.filter((j) => j.fromId === host.id);
      }
      return [];
    }

    function highlightMap(mapEl) {
      clearConnectionHighlight();
      const related = joinsForMap(mapEl);
      if (related.length) {
        applyJoinHighlight(new Set(related.map((j) => String(j.id))), { mapHover: true });
      } else {
        emd.classList.add('path-focus');
      }
      markEndpoint(mapEl);
      const { inputs, outputs } = parseMapNote(mapEl.textContent);
      related.forEach((j) => {
        markProps(j.fromEl, inputs);
        markProps(j.toEl, outputs);
      });
    }

    function markEndpoint(el) {
      if (!el) return;
      el.classList.add('endpoint-hot');
      if (el.classList && el.classList.contains('pro')) {
        const dock = el.closest('.pro-dock[data-pro-pair]');
        if (dock) {
          const pairVal = dock.getAttribute('data-pro-pair');
          emd.querySelectorAll(`.pro-dock[data-pro-pair="${pairVal}"] .pro`).forEach((peer) => {
            peer.classList.add('endpoint-hot');
          });
        }
      }
    }

    function applyJoinHighlight(idSet, opts) {
      if (!idSet.size) return;
      const skipScr = !!(opts && opts.skipScr);
      const endsOnly = !!(opts && opts.endsOnly);
      const propTrace = !!(opts && opts.propTrace);
      const mapHover = !!(opts && opts.mapHover);
      const exactOnly = endsOnly || propTrace || mapHover;
      // Tile paint set: during full-card hover, a lit COM→EVT write also lights
      // the SCR↔COM upper shaft and paired PRO bridge. During value/MAP/connector
      // hover (`exactOnly`), only exact traced joins light up.
      const paintIds = new Set(idSet);
      const proPairsToMark = new Set();
      if (!exactOnly) {
        joins.forEach((j) => {
          if (!idSet.has(String(j.id))) return;
          if (j.band === 'upper' && j.cellSi != null) {
            const pairSlice =
              emd.querySelector(`.cell.uba[data-slc="${j.cellSi}"] .pro-dock-left`)
                ? j.cellSi
                : emd.querySelector(`.cell.uba[data-slc="${j.cellSi}"] .pro-dock-right`)
                  ? j.cellSi - 1
                  : null;
            if (pairSlice != null) {
              proPairsToMark.add(pairSlice);
              localUpper.forEach((u) => {
                if (u.cellSi === pairSlice || u.cellSi === pairSlice + 1) {
                  paintIds.add(String(u.id));
                }
              });
            }
          }
          if (j.band !== 'lower' || j.cellSi == null) return;
          if (!j.fromEl || !j.fromEl.classList.contains('com')) return;
          const upper = localUpper.find((u) => u.cellSi === j.cellSi);
          if (upper) paintIds.add(String(upper.id));
        });
      }
      emd.classList.add('path-focus');
      emd.querySelectorAll('[data-join-ids]').forEach((el) => {
        if (el.classList.contains('hop')) {
          const hIds = (el.dataset.hJoinIds || '').split(',').filter(Boolean);
          const vIds = (el.dataset.vJoinIds || '').split(',').filter(Boolean);
          if (hIds.some((id) => paintIds.has(id))) el.classList.add('hot-h');
          if (vIds.some((id) => paintIds.has(id))) el.classList.add('hot-v');
          return;
        }
        const ids = el.dataset.joinIds.split(',');
        if (ids.some((id) => paintIds.has(id))) el.classList.add('path-hot');
      });
      if (!exactOnly) {
        proPairsToMark.forEach((pairSlice) => {
          markEndpoint(emd.querySelector(`.cell.mba[data-slc="${pairSlice}"] > .rmo`));
          markEndpoint(emd.querySelector(`.cell.mba[data-slc="${pairSlice + 1}"] > .com`));
          markEndpoint(emd.querySelector(`.cell.uba[data-slc="${pairSlice}"] .pro`));
          markEndpoint(emd.querySelector(`.cell.uba[data-slc="${pairSlice + 1}"] .pro`));
        });
      }
      joins
        .filter((j) => idSet.has(String(j.id)))
        .forEach((j) => {
          markEndpoint(j.fromEl);
          markEndpoint(j.toEl);
          // Value / MAP / connector hover: path tiles + the exact endpoints only (no SCR / PRO / MAP fan-out).
          if (exactOnly) return;
          // Same-slice write: keep SCR / PRO above the COM lit.
          if (!skipScr && j.cellSi != null) {
            emd
              .querySelectorAll(`.cell.uba[data-slc="${j.cellSi}"] .scr, .cell.uba[data-slc="${j.cellSi}"] .pro`)
              .forEach((uEl) => {
                markEndpoint(uEl);
                const dock = uEl.closest('.pro-dock[data-pro-pair]');
                if (dock) {
                  const pairVal = dock.getAttribute('data-pro-pair');
                  emd.querySelectorAll(`.pro-dock[data-pro-pair="${pairVal}"] .pro`).forEach(markEndpoint);
                }
              });
          }
          // Projection into RMO: keep reader SCR(s) / PRO(s) + MAP lit.
          if (j.toEl && j.toEl.classList.contains('rmo')) {
            if (!skipScr) {
              const si = sliceOf(j.toEl);
              emd
                .querySelectorAll(`.cell.uba[data-slc="${si}"] .scr, .cell.uba[data-slc="${si}"] .pro`)
                .forEach((uEl) => {
                  markEndpoint(uEl);
                  const dock = uEl.closest('.pro-dock[data-pro-pair]');
                  if (dock) {
                    const pairVal = dock.getAttribute('data-pro-pair');
                    emd.querySelectorAll(`.pro-dock[data-pro-pair="${pairVal}"] .pro`).forEach(markEndpoint);
                  }
                });
            }
            const map = j.toEl.parentElement
              ? j.toEl.parentElement.querySelector(':scope > .map')
              : null;
            markEndpoint(map);
          }
        });
    }

    /**
     * Connector hover/click: light one join’s tiles and its two endpoint cards.
     * Shared DOM tags (write shaft ∪ projection) must not fan into both joins.
     */
    function highlightByJoinIds(joinIdsCsv, opts) {
      clearConnectionHighlight();
      let ids = String(joinIdsCsv || '')
        .split(',')
        .filter(Boolean);
      if (opts && opts.connectorHover && ids.length > 1) {
        const localIds = new Set(
          local.concat(localUpper).map((j) => String(j.id))
        );
        const locals = ids.filter((id) => localIds.has(id));
        const cross = ids.filter((id) => !localIds.has(id));
        // Mixed local + cross on one tile → keep the local write / SCR↔RMO join.
        if (locals.length && cross.length) ids = [locals[0]];
      }
      applyJoinHighlight(new Set(ids), {
        skipScr: !!(opts && (opts.skipScr || opts.endsOnly || opts.connectorHover)),
        endsOnly: !!(opts && (opts.endsOnly || opts.connectorHover)),
      });
    }

    /**
     * Visible content box inside `.emd`, excluding sticky chrome that covers
     * the board (lane labels on the left, workflow row on top) and the
     * scrollbar gutters (`clientWidth` / `clientHeight` omit those).
     */
    function effectiveViewport() {
      const cr = emd.getBoundingClientRect();
      const lane = emd.querySelector('.board > .lane');
      const wfl = emd.querySelector('.board > .wfl');
      const left = lane ? lane.getBoundingClientRect().right : cr.left;
      const top = wfl ? wfl.getBoundingClientRect().bottom : cr.top;
      // client* excludes classic scrollbar tracks that sit over the board edge.
      return {
        left,
        top,
        right: cr.left + emd.clientWidth,
        bottom: cr.top + emd.clientHeight,
      };
    }

    /** True when the card is inside the effective viewport (1px epsilon; oversized cards count if they cover the viewport). */
    function isFullyInScroller(el) {
      const er = el.getBoundingClientRect();
      const v = effectiveViewport();
      const eps = 1;
      const viewW = v.right - v.left;
      const viewH = v.bottom - v.top;
      const inX =
        (er.left >= v.left - eps && er.right <= v.right + eps) ||
        (er.width > viewW && er.left <= v.left + eps && er.right >= v.right - eps);
      const inY =
        (er.top >= v.top - eps && er.bottom <= v.bottom + eps) ||
        (er.height > viewH && er.top <= v.top + eps && er.bottom >= v.bottom - eps);
      return inX && inY;
    }

    /** How far `card` sticks out of the effective viewport (px). */
    function overflowDistance(card) {
      const er = card.getBoundingClientRect();
      const v = effectiveViewport();
      let d = 0;
      if (er.left < v.left) d += v.left - er.left;
      if (er.right > v.right) d += er.right - v.right;
      if (er.top < v.top) d += v.top - er.top;
      if (er.bottom > v.bottom) d += er.bottom - v.bottom;
      return d;
    }

    /** Scroll so `card` sits fully inside the effective viewport (nearest edges). */
    function scrollCardIntoEffectiveView(card) {
      const er = card.getBoundingClientRect();
      const v = effectiveViewport();
      let dx = 0;
      let dy = 0;
      if (er.left < v.left) dx = er.left - v.left;
      else if (er.right > v.right) dx = er.right - v.right;
      if (er.top < v.top) dy = er.top - v.top;
      else if (er.bottom > v.bottom) dy = er.bottom - v.bottom;
      // Ignore subpixel jitter so repeat clicks don't nudge horizontally.
      if (Math.abs(dx) < 1) dx = 0;
      if (Math.abs(dy) < 1) dy = 0;
      if (dx || dy) {
        emd.scrollBy({ left: dx, top: dy, behavior: 'smooth' });
      }
    }

    // Last end brought into view per join-id set — enables click back-and-forth.
    if (!emd._emdLastReveal) emd._emdLastReveal = new Map();

    /**
     * Reveal targets depend on what was clicked:
     * - UBA/MBA/LBA corridor → same-slice vertical ends (SCR↔RMO / SCR↔COM↔EVT)
     * - connector tiles (shaft-h, etc.) → join wire ends only (EVT↔RMO), never SCR
     */
    function endsForReveal(related, originEl) {
      const ends = [];
      const seen = new Set();
      const add = (card) => {
        if (!card || seen.has(card)) return;
        seen.add(card);
        ends.push(card);
      };
      const ubaActors = (si) =>
        emd.querySelectorAll(
          `.cell.uba[data-slc="${si}"] .scr, .cell.uba[data-slc="${si}"] .pro`
        );

      const cell = originEl && originEl.closest('.cell[data-slc]');
      const verticalCorridor =
        cell &&
        (cell.classList.contains('uba') ||
          cell.classList.contains('mba') ||
          cell.classList.contains('lba'));

      if (verticalCorridor) {
        const si = parseInt(cell.dataset.slc, 10);
        for (const j of related) {
          if (j.fromEl && sliceOf(j.fromEl) === si) add(j.fromEl);
          if (j.toEl && sliceOf(j.toEl) === si) add(j.toEl);
          if (j.cellSi === si) ubaActors(si).forEach(add);
          if (j.toEl && j.toEl.classList.contains('rmo') && sliceOf(j.toEl) === si) {
            ubaActors(si).forEach(add);
          }
        }
        return ends;
      }

      // Horizontal (and other) connector tiles: EVT ↔ RMO / COM ↔ EVT only.
      for (const j of related) {
        add(j.fromEl);
        add(j.toEl);
      }
      return ends;
    }

    /**
     * Bring a clipped path end into view. One end per click so repeated clicks
     * ping-pong when ends cannot fit in the viewport at once (including
     * vertical SCR ↔ COM/RMO ↔ EVT corridors).
     */
    function revealJoinEndpointSlices(joinIdsCsv, originEl) {
      const idSet = new Set(
        String(joinIdsCsv || '')
          .split(',')
          .filter(Boolean)
      );
      const related = joins.filter((j) => idSet.has(String(j.id)));
      const ends = endsForReveal(related, originEl);
      if (!ends.length) return;

      const clipped = ends.filter((card) => !isFullyInScroller(card));
      if (!clipped.length) return;

      const key = [...idSet].sort().join(',');
      const last = emd._emdLastReveal.get(key);
      let target;
      if (clipped.length === 1) {
        target = clipped[0];
      } else {
        // Prefer a different end than last time; otherwise the most out-of-view one.
        const others = clipped.filter((card) => card !== last);
        if (others.length) {
          others.sort((a, b) => overflowDistance(b) - overflowDistance(a));
          target = others[0];
        } else {
          target = clipped[0];
        }
      }
      emd._emdLastReveal.set(key, target);
      scrollCardIntoEffectiveView(target);
    }

    function joinIdsForConnector(el) {
      if (el.classList.contains('hop')) {
        return el.dataset.hJoinIds || el.dataset.joinIds;
      }
      return el.dataset.joinIds;
    }

    /** Settings: off-screen end chips beside the pointer (default on). */
    function clippedEndsCueOn() {
      return document.documentElement.dataset.emdHoverClippedEnds !== '0';
    }

    /** Horizontal run pieces only — shafts, hops, elbows, merges (not vertical stubs). */
    function isHorizontalHoverTarget(el) {
      if (!el) return false;
      const t = el.dataset.tile || '';
      if (t === 'shaft-h' || el.classList.contains('shaft-h')) return true;
      if (t === 'hop' || el.classList.contains('hop')) return true;
      if (t === 'merge-br' || el.classList.contains('merge-br')) return true;
      if (t.indexOf('elbow') === 0) return true;
      return false;
    }

    function ensureMergePopout() {
      let pop = document.querySelector('.emd-merge-popout');
      if (pop) return pop;
      pop = document.createElement('div');
      pop.className = 'emd-merge-popout';
      pop.hidden = true;
      pop.setAttribute('role', 'dialog');
      pop.setAttribute('aria-label', 'Merged connections');
      pop.addEventListener('mouseenter', () => {
        emd._mergePopoutPointerIn = true;
        cancelMergePopoutHide();
        cancelHoverClear();
      });
      pop.addEventListener('mouseleave', () => {
        emd._mergePopoutPointerIn = false;
        scheduleMergePopoutHide();
      });
      pop.addEventListener('click', (e) => e.stopPropagation());
      document.body.appendChild(pop);
      return pop;
    }

    function cancelMergePopoutHide() {
      if (emd._mergePopoutHideTimer != null) {
        clearTimeout(emd._mergePopoutHideTimer);
        emd._mergePopoutHideTimer = null;
      }
    }

    function hideMergePopout() {
      cancelMergePopoutHide();
      emd._mergePopoutPointerIn = false;
      emd._mergePopoutKey = '';
      const pop = document.querySelector('.emd-merge-popout');
      if (pop) {
        pop.hidden = true;
        pop.replaceChildren();
      }
    }
    emd._hideMergePopout = hideMergePopout;

    function scheduleMergePopoutHide() {
      cancelMergePopoutHide();
      emd._mergePopoutHideTimer = setTimeout(() => {
        emd._mergePopoutHideTimer = null;
        if (emd._mergePopoutPointerIn) return;
        const pt = emd._hoverPointer;
        if (pt) {
          const under = document.elementFromPoint(pt.x, pt.y);
          if (under && under.closest && under.closest('.emd-merge-popout')) return;
        }
        hideMergePopout();
        if (!focusLock() && !emd._rmoReplay) {
          clearConnectionHighlight();
          restoreReplayHighlight();
        }
      }, 220);
    }

    function showMergePopout(joinIdsCsv, pointer) {
      if (!mergedConnectors || focusLock() || emd._rmoReplay || hasMenuDialogOpen()) {
        hideMergePopout();
        return;
      }
      const idSet = new Set(String(joinIdsCsv || '').split(',').filter(Boolean));
      const items = joins
        .filter((j) => idSet.has(String(j.id)))
        .sort((a, b) => a.from.si - b.from.si || a.id - b.id);
      if (items.length < 2) {
        hideMergePopout();
        return;
      }
      const key = items.map((j) => j.id).join(',');
      const pop = ensureMergePopout();
      cancelMergePopoutHide();
      if (emd._mergePopoutKey === key && !pop.hidden) return;
      emd._mergePopoutKey = key;

      const destCard = items[0].toEl;
      const destTitle = cardTitleOf(destCard) || cardKindOf(destCard) || 'Target';

      const head = document.createElement('div');
      head.className = 'emd-merge-popout-head';
      const headTitle = document.createElement('span');
      headTitle.textContent = '→ ' + destTitle;
      const headCount = document.createElement('span');
      headCount.className = 'emd-merge-popout-count';
      headCount.textContent = items.length + ' lines';
      head.append(headTitle, headCount);

      const list = document.createElement('div');
      list.className = 'emd-merge-popout-list';

      items.forEach((j) => {
        const row = document.createElement('button');
        row.type = 'button';
        row.className = 'emd-merge-popout-row';
        row.dataset.tile = 'shaft-h';

        const swatch = document.createElement('span');
        swatch.className = 'emd-merge-popout-line';

        const slcSpan = document.createElement('span');
        slcSpan.className = 'emd-merge-popout-slc';
        slcSpan.textContent = 'SLC' + slcLabelOf(j.fromSi || j.from.si + 1);

        const titleSpan = document.createElement('span');
        titleSpan.className = 'emd-merge-popout-title';
        titleSpan.textContent = cardTitleOf(j.fromEl) || cardKindOf(j.fromEl) || j.fromId;

        row.append(swatch, slcSpan, titleSpan);
        row.addEventListener('mouseenter', (ev) => {
          emd._hoverPointer = { x: ev.clientX, y: ev.clientY };
          list.querySelectorAll('.emd-merge-popout-row.is-active').forEach((r) => r.classList.remove('is-active'));
          row.classList.add('is-active');
          highlightByJoinIds(String(j.id), { connectorHover: true });
          armClippedEndCues(row, String(j.id));
        });
        row.addEventListener('mouseleave', () => {
          row.classList.remove('is-active');
          if (emd._mergePopoutPointerIn && !focusLock() && !emd._rmoReplay) {
            highlightByJoinIds(joinIdsCsv, { connectorHover: true });
            hideClippedEndCues();
          }
        });
        row.addEventListener('click', (ev) => {
          ev.stopPropagation();
          revealJoinEndpointSlices(String(j.id), row);
          if (focusLock()) focusLock().apply();
        });
        list.appendChild(row);
      });

      pop.replaceChildren(head, list);
      pop.hidden = false;
      const x = pointer ? pointer.x : emd._hoverPointer ? emd._hoverPointer.x : 200;
      const y = pointer ? pointer.y : emd._hoverPointer ? emd._hoverPointer.y : 200;
      const popW = pop.offsetWidth || 320;
      const popH = pop.offsetHeight || 200;
      const leftPx = Math.max(8, Math.min(x - 24, window.innerWidth - popW - 8));
      const topPx =
        y + 8 + popH <= window.innerHeight - 8
          ? y + 6
          : Math.max(48, y - popH - 6);
      pop.style.left = Math.round(leftPx) + 'px';
      pop.style.top = Math.round(topPx) + 'px';
    }

    function hideClippedEndCues() {
      emd._clipCueActive = null;
      const layer = document.querySelector('.emd-clip-cues');
      if (!layer) return;
      layer.hidden = true;
      layer.replaceChildren();
    }

    function ensureClipCueLayer() {
      let layer = document.querySelector('.emd-clip-cues');
      if (layer) return layer;
      layer = document.createElement('div');
      layer.className = 'emd-clip-cues';
      layer.hidden = true;
      layer.setAttribute('aria-hidden', 'true');
      document.body.appendChild(layer);
      return layer;
    }

    function cueKindClass(card) {
      return (
        ['rmo', 'com', 'evt', 'err', 'scr', 'pro'].find((k) =>
          card.classList.contains(k)
        ) || 'card'
      );
    }

    /**
     * While hovering a horizontal connector, show title chips for any end that
     * is not fully in the scrollport — left of the pointer when the card sits
     * (or clips) leftward, right when rightward.
     */
    function updateClippedEndCues(clientX, clientY) {
      const state = emd._clipCueActive;
      if (!state || !clippedEndsCueOn() || emd._scrolling || focusLock()) {
        if (!state) return;
        hideClippedEndCues();
        return;
      }
      const ends = endsForReveal(state.related, state.originEl);
      const clipped = ends.filter((card) => card && !isFullyInScroller(card));
      if (!clipped.length) {
        const layer = document.querySelector('.emd-clip-cues');
        if (layer) {
          layer.hidden = true;
          layer.replaceChildren();
        }
        return;
      }

      const x =
        clientX != null
          ? clientX
          : emd._hoverPointer
            ? emd._hoverPointer.x
            : 0;
      const y =
        clientY != null
          ? clientY
          : emd._hoverPointer
            ? emd._hoverPointer.y
            : 0;
      const v = effectiveViewport();
      const left = [];
      const right = [];
      clipped.forEach((card) => {
        const er = card.getBoundingClientRect();
        const mid = (er.left + er.right) / 2;
        if (er.right < v.left + 1) left.push(card);
        else if (er.left > v.right - 1) right.push(card);
        else if (mid < x) left.push(card);
        else right.push(card);
      });

      const layer = ensureClipCueLayer();
      layer.hidden = false;
      layer.replaceChildren();

      const GAP = 14;
      const STACK = 6;
      const popEl = document.querySelector('.emd-merge-popout:not([hidden])');
      const popRect = popEl ? popEl.getBoundingClientRect() : null;
      const anchorL = popRect ? popRect.left : x;
      const anchorR = popRect ? popRect.right : x;
      const placeSide = (cards, side) => {
        const cues = cards.map((card) => {
          const cue = document.createElement('div');
          cue.className =
            'emd-clip-cue emd-clip-cue--' + side + ' ' + cueKindClass(card);
          const title = cardTitleOf(card) || cardKindOf(card);
          cue.textContent = side === 'left' ? '‹ ' + title : title + ' ›';
          cue.title = cardLockLabel(card);
          layer.appendChild(cue);
          return cue;
        });
        // Measure after append; stack vertically centered on the pointer.
        let totalH = 0;
        const heights = cues.map((cue) => {
          const h = cue.offsetHeight || 28;
          totalH += h;
          return h;
        });
        totalH += Math.max(0, cues.length - 1) * STACK;
        let top = y - totalH / 2;
        cues.forEach((cue, i) => {
          const h = heights[i];
          const w = cue.offsetWidth || 120;
          let leftPx =
            side === 'left' ? anchorL - GAP - w : anchorR + GAP;
          // Keep chips inside the window.
          leftPx = Math.max(8, Math.min(leftPx, window.innerWidth - w - 8));
          top = Math.max(8, Math.min(top, window.innerHeight - h - 8));
          cue.style.left = Math.round(leftPx) + 'px';
          cue.style.top = Math.round(top) + 'px';
          top += h + STACK;
        });
      };

      placeSide(left, 'left');
      placeSide(right, 'right');
    }

    function armClippedEndCues(originEl, joinIdsCsv) {
      if (
        !clippedEndsCueOn() ||
        !isHorizontalHoverTarget(originEl) ||
        focusLock() ||
        emd._rmoReplay
      ) {
        hideClippedEndCues();
        return;
      }
      const idSet = new Set(
        String(joinIdsCsv || '')
          .split(',')
          .filter(Boolean)
      );
      const related = joins.filter((j) => idSet.has(String(j.id)));
      if (!related.length) {
        hideClippedEndCues();
        return;
      }
      emd._clipCueActive = { originEl, related };
      updateClippedEndCues(
        emd._hoverPointer ? emd._hoverPointer.x : 0,
        emd._hoverPointer ? emd._hoverPointer.y : 0
      );
    }

    // Retile recreates these closures — one-shot listeners call through emd.
    emd._hideClippedEndCues = hideClippedEndCues;
    emd._updateClippedEndCues = updateClippedEndCues;

    function bindConnectorHover(el) {
      if (!el.dataset.joinIds) return;
      if (el._joinHover) {
        el.removeEventListener('mouseenter', el._joinHover.over || el._joinHover.enter);
        el.removeEventListener('mouseleave', el._joinHover.leave);
        el.removeEventListener('click', el._joinHover.click);
      }
      const enter = () => {
        if (emd.classList.contains('emd-editing') || focusLock() || emd._rmoReplay || hasMenuDialogOpen() || !hoverOn('connectors')) return;
        const ids = joinIdsForConnector(el);
        const idList = String(ids || '').split(',').filter(Boolean);
        scheduleHoverHighlight(() => {
          if (mergedConnectors && isHorizontalHoverTarget(el) && idList.length >= 2) {
            highlightByJoinIds(ids, { connectorHover: true });
            hideClippedEndCues();
            showMergePopout(ids, emd._hoverPointer);
          } else {
            hideMergePopout();
            highlightByJoinIds(ids, { connectorHover: true });
            armClippedEndCues(el, ids);
          }
        });
      };
      const leave = () => {
        if (emd.classList.contains('emd-editing') || emd._rmoReplay) return;
        const pop = document.querySelector('.emd-merge-popout');
        if (pop && !pop.hidden) {
          scheduleMergePopoutHide();
          return;
        }
        clearHoverHighlight();
      };
      const click = (e) => {
        if (emd.classList.contains('emd-editing')) return;
        e.stopPropagation();
        const ids = joinIdsForConnector(el);
        // Connectors never lock: click only pans clipped ends into view.
        // If a value/card lock is already on, re-apply it after scrolling.
        revealJoinEndpointSlices(ids, el);
        if (focusLock()) focusLock().apply();
      };
      el._joinHover = { enter, leave, click };
      el.style.cursor = 'pointer';
      el.addEventListener('mouseenter', enter);
      el.addEventListener('mouseleave', leave);
      el.addEventListener('click', click);
    }

    function tagCorridorPieces(pieces, joinIds) {
      const ids = joinIds.map(String);
      pieces.forEach((el) => {
        const existing = (el.dataset.joinIds || '').split(',').filter(Boolean);
        tagJoins(el, [...new Set(existing.concat(ids))]);
        el.style.cursor = 'pointer';
        bindConnectorHover(el);
      });
    }

    /**
     * Shafts and arrow tiles inside CSS corridors only — never the wrapping
     * `.gap` (that was a full-slice hit target; hovering empty column space
     * painted path-focus while scrolling and hitching the fling).
     */
    function piecesFromGaps(gaps) {
      const pieces = [];
      gaps.forEach((gap) => {
        pieces.push(...gap.querySelectorAll('.shaft, .tile, .pro-stem'));
      });
      return pieces;
    }

    function ensureProStems() {
      emd.querySelectorAll('.pro-route-left, .pro-route-right').forEach((route) => {
        if (!route.querySelector('.pro-stem')) {
          const stem = document.createElement('div');
          stem.className = 'pro-stem';
          route.appendChild(stem);
        }
      });
    }
    ensureProStems();

    // Tag CSS corridor shafts/tiles so card/connector hover can light them;
    // hover/click stay on those elements (and cards / values / MAP / JS tiles).
    function bindCssCorridors() {
      // Lower local COM→EVT: MBA bottom gap (after .com) + LBA gaps only.
      // Upper SCR/PRO↔COM corridors stay tagged exclusively by localUpper.
      local.forEach((j) => {
        const si = j.cellSi;
        const pieces = [];
        const mba = emd.querySelector(`.cell.mba[data-slc="${si}"]`);
        if (mba) {
          const gaps = [...mba.querySelectorAll(':scope > .gap')];
          if (gaps.length > 1) {
            pieces.push(...piecesFromGaps([gaps[gaps.length - 1]]));
          } else if (gaps.length === 1 && !gaps[0].previousElementSibling) {
            // Skip sole gap if it sits above the card (gaps[0] before article)
          } else if (gaps.length === 1) {
            pieces.push(...piecesFromGaps([gaps[0]]));
          }
        }
        const lbaCells = emd.querySelectorAll(`.cell.lba[data-slc="${si}"]`);
        lbaCells.forEach((lba) => {
          pieces.push(...piecesFromGaps([...lba.querySelectorAll('.gap')]));
        });
        tagCorridorPieces(pieces, [j.id]);
      });
      // Upper local SCR↔COM/RMO: UBA pass-through shafts + dock shafts/tiles + MBA top gap.
      localUpper.forEach((j) => {
        const si = j.cellSi;
        const pieces = piecesFromGaps([
          ...emd.querySelectorAll(`.cell.uba[data-slc="${si}"] .gap`),
          ...emd.querySelectorAll(`.cell.uba[data-slc="${si}"] .pro-dock`),
        ]);
        const mba = emd.querySelector(`.cell.mba[data-slc="${si}"]`);
        if (mba) {
          const gaps = [...mba.querySelectorAll(':scope > .gap')];
          if (gaps[0]) pieces.push(...piecesFromGaps([gaps[0]]));
        }
        tagCorridorPieces(pieces, [j.id]);
      });
      crossLower.forEach((j) => {
        // Connector path-hot is join tiles + two ends. Do not retag the source
        // LBA write corridor or the destination SCR↔RMO MBA shaft with EVT→RMO
        // ids — that made projection hover light the COM→EVT vertical (and the
        // reverse). ERR→SCR may still use the destination UBA corridor to the SCR.
        if (!j.toEl || !j.toEl.classList.contains('scr')) return;
        const pieces = piecesFromGaps([
          ...emd.querySelectorAll(`.cell.uba[data-slc="${j.toSi}"] .gap`),
        ]);
        if (pieces.length) tagCorridorPieces(pieces, [j.id]);
      });
      // Upper RMO→SCR: only the destination SCR corridor (CSS under the SCR).
      // Source RMO’s MBA top shaft is the same-slice SCR↔RMO local — leave it
      // to localUpper, not these cross joins.
      crossUpper.forEach((j) => {
        const pieces = piecesFromGaps([
          ...emd.querySelectorAll(`.cell.uba[data-slc="${j.toSi}"] .gap`),
        ]);
        tagCorridorPieces(pieces, [j.id]);
      });
    }
    bindCssCorridors();

    function placeTile(middle, className, x, y, joinIds) {
      const el = document.createElement('div');
      el.className = 'tile ' + className;
      el.dataset.tile = className;
      el.style.left = x + 'px';
      el.style.top = y + 'px';
      tagJoins(el, joinIds);
      bindConnectorHover(el);
      middle.appendChild(el);
      return el;
    }

    function placeHop(middle, x, y, hJoinIds, vJoinIds) {
      const el = document.createElement('div');
      el.className = 'tile hop';
      el.dataset.tile = 'hop';
      el.style.left = x + 'px';
      el.style.top = y + 'px';
      const hIds = hJoinIds || [];
      const vIds = vJoinIds || [];
      if (hIds.length) el.dataset.hJoinIds = hIds.join(',');
      if (vIds.length) el.dataset.vJoinIds = vIds.join(',');
      tagJoins(el, [...new Set([...hIds, ...vIds])]);
      bindConnectorHover(el);
      middle.appendChild(el);
      return el;
    }

    function placeShaftV(middle, x, y, h, joinIds) {
      if (h <= 0) return;
      const el = document.createElement('div');
      el.className = 'shaft-v';
      el.dataset.tile = 'shaft-v';
      el.style.left = x + 'px';
      el.style.top = y + 'px';
      el.style.height = h + 'px';
      tagJoins(el, joinIds);
      bindConnectorHover(el);
      middle.appendChild(el);
    }

    function placeShaftH(middle, x, y, w, joinIds) {
      if (w <= 0) return;
      const el = document.createElement('div');
      el.className = 'shaft-h';
      el.dataset.tile = 'shaft-h';
      el.style.left = x + 'px';
      el.style.top = y + 'px';
      el.style.width = w + 'px';
      tagJoins(el, joinIds);
      bindConnectorHover(el);
      middle.appendChild(el);
    }

    function placeShaftHHopped(middle, y, x0, x1, obstacles, joinIds, vIdsAt) {
      const hits = obstacles
        .filter((x) => x + TILE > x0 && x < x1)
        .sort((a, b) => a - b);
      let x = x0;
      for (const ox of hits) {
        if (ox > x) placeShaftH(middle, x, y, ox - x, joinIds);
        if (ox + TILE > x0 && ox < x1) {
          placeHop(middle, ox, y, joinIds, vIdsAt ? vIdsAt(ox) : []);
        }
        x = Math.max(x, ox + TILE);
      }
      if (x1 > x) placeShaftH(middle, x, y, x1 - x, joinIds);
    }

    function placeShaftVHopped(middle, x, y0, y1, hopYs, joinIds) {
      const hops = [...new Set(hopYs)]
        .filter((y) => y + TILE > y0 && y < y1)
        .sort((a, b) => a - b);
      let y = y0;
      for (const hy of hops) {
        if (hy > y) placeShaftV(middle, x, y, hy - y, joinIds);
        y = Math.max(y, hy + TILE);
      }
      if (y1 > y) placeShaftV(middle, x, y, y1 - y, joinIds);
    }

    function relatedJoinsFor(el) {
      if (el.classList.contains('pro')) {
        const dock = el.closest('.pro-dock[data-pro-pair]');
        if (dock) {
          const si = sliceOf(el);
          const leftSlc = dock.classList.contains('pro-dock-left') ? si : si - 1;
          const rightSlc = leftSlc + 1;
          const rmo = emd.querySelector(`.cell.mba[data-slc="${leftSlc}"] > .rmo`);
          const com = emd.querySelector(`.cell.mba[data-slc="${rightSlc}"] > .com`);
          const list = [];
          if (rmo) list.push(...joins.filter((j) => j.toEl === rmo));
          if (com) list.push(...joins.filter((j) => j.fromEl === com));
          list.push(...localUpper.filter((j) => j.cellSi === leftSlc || j.cellSi === rightSlc));
          return [...new Set(list)];
        }
      }
      const direct = joins.filter(
        (j) => j.fromId === el.id || j.toId === el.id
      );
      if (direct.length) return direct;
      if (el.classList.contains('scr') || el.classList.contains('pro')) {
        const si = sliceOf(el);
        const localsAt = local.filter((j) => j.cellSi === si);
        if (localsAt.length) return localsAt;
        const rmo = emd.querySelector(`.cell.mba[data-slc="${si}"] .rmo`);
        if (rmo) return joins.filter((j) => j.toId === rmo.id);
      }
      return [];
    }

    function highlightCard(el) {
      clearConnectionHighlight();
      const related = relatedJoinsFor(el);
      if (related.length) {
        applyJoinHighlight(new Set(related.map((j) => String(j.id))));
        return;
      }
      emd.classList.add('path-focus');
      markEndpoint(el);
      const dock = el.closest('.pro-dock[data-pro-pair]');
      if (dock) {
        const pairVal = dock.getAttribute('data-pro-pair');
        emd.querySelectorAll(`.pro-dock[data-pro-pair="${pairVal}"] .pro`).forEach(markEndpoint);
      }
    }

    // Card / property hover — a property value isolates that example through
    // the system (name + value); otherwise the card's joins stay lit.
    // Click the hovered target to lock the highlight for scrolling; click
    // elsewhere, the padlock, or Escape to release. MBA RMO time replaying is
    // separate (replay control on the title — see bindRmoReplayControls).
    emd
      .querySelectorAll('article.scr, article.pro, article.com, article.rmo, article.evt, article.err, .pro-dock.has-pro-card > .pro-gear-row > .gear-half')
      .forEach((el) => {
        if (el._joinHover) {
          el.removeEventListener('mouseover', el._joinHover.over);
          el.removeEventListener('mouseout', el._joinHover.out);
          el.removeEventListener('click', el._joinHover.click);
        }
        const targetCard = el.matches('.gear-half')
          ? (el.closest('.pro-dock')?.querySelector(':scope > article.pro') || el)
          : el;
        const over = (e) => {
          if (emd.classList.contains('emd-editing') || focusLock() || emd._rmoReplay || hasMenuDialogOpen()) return;
          const propEl = propTargetFromEvent(targetCard, e.target);
          if (propEl && hoverOn('values')) {
            scheduleHoverHighlight(() => highlightPropTrace(propEl));
            return;
          }
          if (hoverOn('cards')) {
            scheduleHoverHighlight(() => highlightCard(targetCard));
            return;
          }
          clearHoverHighlight();
        };
        const out = (e) => {
          if (el.contains(e.relatedTarget)) return;
          if (emd.classList.contains('emd-editing') || emd._rmoReplay) return;
          clearHoverHighlight();
        };
        const click = (e) => {
          if (emd.classList.contains('emd-editing')) return;
          if (e.target.closest('.emd-rmo-replay-btn, .emd-rmo-replay')) return;
          if (emd._rmoReplay) return;
          // Any click while locked clears the pin (empty board uses the
          // emd listener; cards stop here so we do not re-lock on this click).
          if (focusLock()) {
            e.stopPropagation();
            unlockFocus();
            return;
          }
          const propEl = propTargetFromEvent(targetCard, e.target);
          if (propEl && hoverOn('values')) {
            e.stopPropagation();
            const start = resolvePropStart(propEl);
            lockFocus(() => highlightPropTrace(propEl), propLockLabel(propEl), {
              kind: 'prop',
              propEl,
              startEl: start?.card || targetCard,
              instances: propTraceInstances(propEl),
            });
            return;
          }
          if (!hoverOn('cards')) return;
          e.stopPropagation();
          lockFocus(() => highlightCard(targetCard), cardLockLabel(targetCard), {
            kind: 'card',
            startEl: targetCard,
            instances: sameTitleInstances(targetCard),
          });
        };
        el._joinHover = { over, out, click };
        el.addEventListener('mouseover', over);
        el.addEventListener('mouseout', out);
        el.addEventListener('click', click);
      });

    emd
      .querySelectorAll(
        '.props > div, .props > table.collection td[data-prop], [data-prop]'
      )
      .forEach((el) => {
        el.style.cursor = 'pointer';
      });

    // MAP hover — light the join and the mapped property rows on each side.
    emd.querySelectorAll('.mba > .map').forEach((el) => {
      if (el._joinHover) {
        el.removeEventListener('mouseenter', el._joinHover.enter);
        el.removeEventListener('mouseleave', el._joinHover.leave);
        el.removeEventListener('click', el._joinHover.click);
      }
      const enter = () => {
        if (emd.classList.contains('emd-editing') || focusLock() || emd._rmoReplay || hasMenuDialogOpen() || !hoverOn('values')) return;
        scheduleHoverHighlight(() => highlightMap(el));
      };
      const leave = () => {
        if (emd.classList.contains('emd-editing') || emd._rmoReplay) return;
        clearHoverHighlight();
      };
      const click = (e) => {
        if (emd.classList.contains('emd-editing')) return;
        e.stopPropagation();
        if (emd._rmoReplay || !hoverOn('values')) return;
        if (focusLock()) {
          unlockFocus();
          return;
        }
        lockFocus(() => highlightMap(el), mapLockLabel(el), {
          kind: 'map',
          mapEl: el,
          startEl: el,
          instances: mapTraceInstances(el),
        });
      };
      el._joinHover = { enter, leave, click };
      el.style.cursor = 'pointer';
      el.addEventListener('mouseenter', enter);
      el.addEventListener('mouseleave', leave);
      el.addEventListener('click', click);
    });

    if (!emd._hoverPrefsBound) {
      emd._hoverPrefsBound = true;
      window.addEventListener('emd:hover-prefs', () => {
        unlockFocus();
        if (typeof emd._hideClippedEndCues === 'function') {
          emd._hideClippedEndCues();
        }
      });
      window.addEventListener('emd:dialog-change', () => {
        if (hasMenuDialogOpen()) {
          suspendHoverForDialog();
        }
      });
    }
    // Empty board / chrome click clears a locked highlight (card handlers
    // stopPropagation when they re-lock, so those clicks stay locked).
    if (!emd._focusLockClickUnlockBound) {
      emd._focusLockClickUnlockBound = true;
      emd.addEventListener('click', (e) => {
        if (!emd._focusLock) return;
        if (
          e.target.closest(
            '.emd-unlock-focus, .emd-corner-tools, .emd-popover, .emd-search-bar, .emd-rmo-replay, .emd-rmo-replay-btn'
          )
        ) {
          return;
        }
        unlockFocus();
      });
    }
    if (!emd._focusLockEscBound) {
      emd._focusLockEscBound = true;
      window.addEventListener('keydown', (e) => {
        if (emd._rmoReplay && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
          e.preventDefault();
          selectRmoReplayStep(
            emd._rmoReplay.index + (e.key === 'ArrowUp' ? -1 : 1),
            { seek: true }
          );
          return;
        }
        if (e.key !== 'Escape') return;
        if (typeof emd._hideMergePopout === 'function') emd._hideMergePopout();
        if (emd._rmoReplay) {
          closeRmoReplay();
          return;
        }
        if (!emd._focusLock) return;
        unlockFocus();
      });
    }

    function paintBandLayout(layout, crossList, bandKind) {
      const {
        bandOf,
        nBands,
        middleH: layoutMiddleH,
        outFrom,
        inTo,
        localList,
        vertArr,
        cellByIdx,
        middleByIdx,
        corridorExtra,
      } = layout;

      for (let si = 0; si < sliceCount; si++) {
        const middle = middleByIdx[si];
        if (!middle) continue;
        const w = middle.clientWidth;
        // Prefer measured height so local verticals fill a row stretched by lane pad.
        const middleH = Math.max(middle.clientHeight || 0, layoutMiddleH);
        const stubY = middleH - TILE;
        const bands = [];
        for (let b = 0; b < nBands; b++) {
          bands[b] = middleH - TILE * (nBands - b + 1);
        }
        const cell = cellByIdx[si];
        const cellSi = cell ? sliceOf(cell) : mbaCells[si] ? sliceOf(mbaCells[si]) : si + 1;
        const arr = emd.querySelector(`.cell.mba[data-slc="${cellSi}"] .gap .arr.v`);
        let cx;
        if (arr) {
          const mr = middle.getBoundingClientRect();
          const ar = arr.getBoundingClientRect();
          cx = ar.left - mr.left;
        } else {
          cx = (w - TILE) / 2;
        }

        const hasVert = vertArr[si] != null;
        const outBase = hasVert ? 1 : 0;
        const outXs = outFrom[si].map((_, oi) => cx + TILE * (oi + outBase));
        const nIn = inTo[si].length;
        const inStart = cx - ((nIn - 1) * TILE) / 2;
        const inXs = inTo[si].map((_, ii) => inStart + TILE * ii);

        const throughByBand = new Map();
        for (const j of crossList) {
          if (j.from.si >= si || j.to.si <= si) continue;
          const b = bandOf.get(j.id);
          if (!throughByBand.has(b)) throughByBand.set(b, []);
          throughByBand.get(b).push(j.id);
        }
        const throughBands = new Set(throughByBand.keys());

        function obstaclesOnBand(b, { skipOutOi = -1, skipInIi = -1 } = {}) {
          const obstacles = [];
          if (hasVert) obstacles.push(cx);
          outFrom[si].forEach((j, oi) => {
            if (oi === skipOutOi) return;
            if (bandOf.get(j.id) < b) obstacles.push(outXs[oi]);
          });
          inTo[si].forEach((grp, ii) => {
            if (ii === skipInIi) return;
            if (grp.band > b) obstacles.push(inXs[ii]);
          });
          return obstacles;
        }

        function hopYsAt(x) {
          const ys = [];
          for (let b = 0; b < nBands; b++) {
            if (!obstaclesOnBand(b).some((ox) => Math.abs(ox - x) < 0.5)) continue;
            let covers = throughBands.has(b);
            outFrom[si].forEach((j, oi) => {
              if (bandOf.get(j.id) !== b) return;
              if (outXs[oi] + TILE <= x + 0.5 && x < w) covers = true;
            });
            inTo[si].forEach((grp, ii) => {
              if (grp.band !== b) return;
              if (x < inXs[ii]) covers = true;
            });
            if (covers) ys.push(bands[b]);
          }
          return ys;
        }

        const localJoinIds = localList
          .filter((j) => j.from.si === si || j.to.si === si)
          .map((j) => j.id);
        // Center write / SCR↔RMO vertical is the local join only. Outbound
        // EVT→RMO stubs carry their own ids — do not union them here or
        // projection hover lights the COM→EVT shaft.
        const vertJoinIds = [
          ...new Set([
            ...localJoinIds,
            ...((corridorExtra && corridorExtra[si]) || []),
          ]),
        ];

        function vJoinIdsAt(x) {
          const ids = [];
          if (hasVert && Math.abs(x - cx) < 0.5) ids.push(...vertJoinIds);
          outFrom[si].forEach((j, oi) => {
            if (Math.abs(outXs[oi] - x) < 0.5) ids.push(j.id);
          });
          inTo[si].forEach((grp, ii) => {
            if (Math.abs(inXs[ii] - x) < 0.5) ids.push(...grp.ids);
          });
          return ids;
        }

        // Local vertical through the middle (CSS keeps arrow tiles in UBA/MBA/LBA).
        if (hasVert) {
          placeShaftVHopped(middle, cx, 0, stubY + TILE, hopYsAt(cx), vertJoinIds);
        }

        // Outbound vertical risers from below the band (EVT or RMO) up into the band row.
        const outByBand = new Map();
        outFrom[si].forEach((j, oi) => {
          const band = bandOf.get(j.id);
          const ox = outXs[oi];
          const ids = [j.id];
          const hops = new Set(hopYsAt(ox));
          const mr = middle.getBoundingClientRect();
          const fromTop =
            Math.round(j.fromEl.getBoundingClientRect().top - mr.top) + 2;
          if (fromTop > stubY + TILE) {
            placeShaftV(middle, ox, stubY + TILE, fromTop - (stubY + TILE), ids);
          }
          placeTile(middle, 'vline', ox, stubY, ids);
          for (let b = nBands - 1; b > band; b--) {
            if (hops.has(bands[b])) continue;
            placeTile(middle, 'vline', ox, bands[b], ids);
          }
          if (!outByBand.has(band)) outByBand.set(band, []);
          outByBand.get(band).push({ j, oi });
        });

        const mergedOutBands = new Set();
        outByBand.forEach((entries, band) => {
          const y = bands[band];
          if (!mergedConnectors) {
            entries.forEach(({ j, oi }) => {
              const ox = outXs[oi];
              const ids = [j.id];
              placeTile(middle, 'elbow-br', ox, y, ids);
              placeShaftHHopped(
                middle,
                y,
                ox + TILE,
                w,
                obstaclesOnBand(band, { skipOutOi: oi }),
                ids,
                vJoinIdsAt
              );
            });
            return;
          }

          mergedOutBands.add(band);
          const runningIds = [...(throughByBand.get(band) || [])];
          let curX = 0;
          const obs = obstaclesOnBand(band);
          entries.forEach(({ j, oi }, idxInBand) => {
            const ox = outXs[oi];
            const ids = [j.id];
            if (idxInBand === 0 && runningIds.length === 0) {
              placeTile(middle, 'elbow-br', ox, y, ids);
            } else {
              placeShaftHHopped(middle, y, curX, ox, obs, runningIds, vJoinIdsAt);
              const mTile = placeTile(
                middle,
                'merge-br',
                ox,
                y,
                [...new Set([...runningIds, ...ids])]
              );
              mTile.dataset.hJoinIds = runningIds.join(',');
              mTile.dataset.branchJoinIds = ids.join(',');
            }
            if (!runningIds.includes(j.id)) runningIds.push(j.id);
            curX = ox + TILE;
          });
          placeShaftHHopped(middle, y, curX, w, obs, runningIds, vJoinIdsAt);
        });

        for (const b of throughBands) {
          if (mergedConnectors && mergedOutBands.has(b)) continue;
          placeShaftHHopped(
            middle,
            bands[b],
            0,
            w,
            obstaclesOnBand(b),
            throughByBand.get(b),
            vJoinIdsAt
          );
        }

        // Inbound rises into targets above the band (RMO or SCR).
        inTo[si].forEach((grp, ii) => {
          const band = grp.band;
          const y = bands[band];
          const ax = inXs[ii];
          const ids = grp.ids;
          const hops = hopYsAt(ax);
          const mr = middle.getBoundingClientRect();
          // Overlap the card slightly so the arrow-up tip seats on the edge.
          const toBottom =
            Math.round(grp.toEl.getBoundingClientRect().bottom - mr.top) - 2;

          placeShaftHHopped(
            middle,
            y,
            0,
            ax,
            obstaclesOnBand(band, { skipInIi: ii }),
            ids,
            vJoinIdsAt
          );
          placeTile(middle, 'elbow-tl', ax, y, ids);

          // Upper band → SCR: UBA already has the CSS shaft (+ arrow-up). Painting
          // another shaft/arrow up into that gap doubles the stroke near the tip.
          // Stay inside this middle; CSS corridor continues to the screen.
          if (bandKind === 'upper' && toBottom < 0) {
            if (y > 0) placeShaftVHopped(middle, ax, 0, y, hops, ids);
            return;
          }

          if (y > toBottom + TILE) {
            placeShaftVHopped(middle, ax, toBottom + TILE, y, hops, ids);
          }
          placeTile(middle, 'arrow-up', ax, toBottom, ids);
        });
      }
    }

    function layoutInterleavedUba() {
      const board = emd.querySelector('.board');
      if (!board) return;
      const escCss =
        typeof CSS !== 'undefined' && CSS.escape
          ? CSS.escape
          : (s) => String(s).replace(/([^a-zA-Z0-9_-])/g, '\\$1');
      const lanesOrder = [];
      const laneSeen = new Set();
      emd.querySelectorAll('.board > .cell.uba[data-slc]').forEach((cell) => {
        const lk = cell.dataset.lane || '';
        if (!laneSeen.has(lk)) {
          laneSeen.add(lk);
          lanesOrder.push(lk);
        }
      });
      if (!lanesOrder.length) return;
      const lastLaneKey = lanesOrder[lanesOrder.length - 1];
      emd.querySelectorAll('.board > .uba-last-row').forEach((el) => el.classList.remove('uba-last-row'));
      const firstLastUba = emd.querySelector(`.board > .cell.uba[data-lane="${escCss(lastLaneKey)}"]`);
      if (
        firstLastUba &&
        firstLastUba.previousElementSibling &&
        firstLastUba.previousElementSibling.classList.contains('lane')
      ) {
        firstLastUba.previousElementSibling.classList.add('uba-last-row');
      }
      emd.querySelectorAll(`.board > .cell.uba[data-lane="${escCss(lastLaneKey)}"]`).forEach((c) => {
        c.classList.add('uba-last-row');
      });

      board.style.removeProperty('--uba-last-h');
      emd.querySelectorAll('.board > .cell.uba > .gap').forEach((g) => {
        g.style.display = '';
        g.style.height = '';
        g.style.flex = '';
      });
      emd.querySelectorAll('.board > .cell.uba .pro-stem').forEach((st) => {
        st.style.height = '';
      });
      emd.querySelectorAll('.board > .cell.uba .pro-dock.has-pro-card').forEach((dock) => {
        dock.style.minHeight = '';
        dock.querySelectorAll('.pro-card-ghost').forEach((ghost) => {
          ghost.style.height = '';
        });
        dock.querySelectorAll('.pro-route-left, .pro-route-right').forEach((route) => {
          route.style.top = '';
          route.style.bottom = '';
          route.style.left = '';
          route.style.right = '';
        });
      });
      if (!firstLastUba) return;

      const nonLastUba = emd.querySelector('.board > .cell.uba:not(.uba-last-row)');
      const ubaRowPx = nonLastUba ? Math.max(40, nonLastUba.getBoundingClientRect().height) : Math.max(40, TILE * 3.4);
      const lastUbaTop = firstLastUba.getBoundingClientRect().top;
      let maxBottom = lastUbaTop + ubaRowPx;
      const bottomPad = Math.max(Math.round(TILE * 1.5), 16);
      emd
        .querySelectorAll('.board > .cell.uba > article.scr, .board > .cell.uba > article.pro, .board > .cell.uba > .pro-dock')
        .forEach((card) => {
          const r = card.getBoundingClientRect();
          if (r.height > 0) maxBottom = Math.max(maxBottom, r.bottom + bottomPad);
        });
      board.style.setProperty(
        '--uba-last-h',
        Math.ceil(Math.max(ubaRowPx, maxBottom - lastUbaTop)) + 'px'
      );

      const anchorEl = upperCells[0] || mbaCells[0];
      if (!anchorEl) return;
      const upperConnTop = anchorEl.getBoundingClientRect().top;

      mbaCells.forEach((mbaCell) => {
        const s = sliceOf(mbaCell);
        const uCells = [...emd.querySelectorAll(`.board > .cell.uba[data-slc="${s}"]`)];
        const active = [];
        uCells.forEach((cell) => {
          const dock = cell.querySelector(':scope > .pro-dock');
          const card = cell.querySelector(':scope > article.scr, :scope > article.pro');
          if (dock) active.push({ cell, el: dock, isDock: true });
          else if (card) active.push({ cell, el: card, isDock: false });
        });
        const lastActive = active.length ? active[active.length - 1] : null;
        const mbaArr = mbaCell.querySelector(':scope > .gap .arr.v');
        const arrRect = mbaArr ? mbaArr.getBoundingClientRect() : null;

        uCells.forEach((cell) => {
          const gap = cell.querySelector(':scope > .gap');
          const dock = cell.querySelector(':scope > .pro-dock');
          if (dock) {
            if (gap) gap.style.display = 'none';
            const isLeft = dock.classList.contains('pro-dock-left');
            const route = dock.querySelector(isLeft ? '.pro-route-left' : '.pro-route-right');
            const stem = route ? route.querySelector('.pro-stem') : null;
            const turn = route ? route.querySelector('.tile.turn-br, .tile.turn-bl') : null;
            const hasCard = dock.classList.contains('has-pro-card');
            if (hasCard && route) {
              const pairVal = dock.getAttribute('data-pro-pair') || '';
              const leftDock = isLeft
                ? dock
                : emd.querySelector(`.pro-dock-left[data-pro-pair="${escCss(pairVal)}"]`);
              const proCard = leftDock ? leftDock.querySelector('.pro-card') : null;
              if (leftDock && proCard) {
                const cr = proCard.getBoundingClientRect();
                if (!isLeft) {
                  const ghost = dock.querySelector('.pro-card-ghost');
                  if (ghost) ghost.style.height = Math.round(cr.height) + 'px';
                  const lRect = leftDock.getBoundingClientRect();
                  dock.style.minHeight = Math.ceil(lRect.height) + 'px';
                }
                const dr = dock.getBoundingClientRect();
                if (isLeft) {
                  if (arrRect) route.style.left = Math.round(arrRect.left - dr.left) + 'px';
                } else {
                  if (arrRect) route.style.right = Math.round(dr.right - arrRect.right) + 'px';
                }
              }
            } else if (route && arrRect) {
              const dr = dock.getBoundingClientRect();
              if (isLeft) {
                route.style.left = Math.round(arrRect.left - dr.left) + 'px';
              } else {
                route.style.right = Math.round(dr.right - arrRect.right) + 'px';
              }
            }
            if (stem && turn) {
              const tr = turn.getBoundingClientRect();
              stem.style.height = Math.max(0, Math.ceil(upperConnTop - tr.bottom)) + 'px';
            }
            return;
          }
          if (lastActive && cell === lastActive.cell) {
            if (gap) {
              gap.style.display = 'flex';
              gap.style.flex = '0 0 auto';
              const cr = lastActive.el.getBoundingClientRect();
              gap.style.height = Math.max(0, Math.round(upperConnTop - cr.bottom)) + 'px';
            }
          } else if (gap) {
            if (active.length) {
              gap.style.display = 'none';
            } else {
              gap.style.display = '';
            }
          }
        });
      });
    }

    const layoutSliceHeaderBar = () => {
      const board = emd.querySelector('.board');
      if (!board) return;
      const br = board.getBoundingClientRect();
      let bar = board.querySelector(':scope > .emd-slc-bar');
      if (!bar) {
        bar = document.createElement('div');
        bar.className = 'emd-slc-bar';
        bar.setAttribute('aria-hidden', 'true');
        board.appendChild(bar);
      }
      const cols = mbaCells.map((cell) => {
        const s = sliceOfEl(cell);
        const r = cell.getBoundingClientRect();
        return {
          s,
          label: 'SLC' + slcLabelOf(s),
          left: Math.round(r.left - br.left),
          width: Math.max(24, Math.round(r.width)),
        };
      });
      if (bar.children.length !== cols.length) {
        bar.replaceChildren(
          ...cols.map((c) => {
            const el = document.createElement('span');
            el.className = 'emd-slc-no';
            el.dataset.slc = String(c.s);
            el.textContent = c.label;
            el.style.left = c.left + 'px';
            el.style.width = c.width + 'px';
            return el;
          })
        );
      } else {
        cols.forEach((c, idx) => {
          const el = bar.children[idx];
          el.dataset.slc = String(c.s);
          if (el.textContent !== c.label) el.textContent = c.label;
          el.style.left = c.left + 'px';
          el.style.width = c.width + 'px';
        });
      }
    };

    const paintBands = () => {
      layoutInterleavedUba();
      layoutSliceHeaderBar();
      if (lowerCells.length) paintBandLayout(lowerLayout, crossLower, 'lower');
      if (upperCells.length) paintBandLayout(upperLayout, crossUpper, 'upper');
      if (
        !emd.classList.contains('emd-editing') &&
        emd._focusLock &&
        typeof emd._focusLock.apply === 'function'
      ) {
        emd._focusLock.apply();
      }
    };
    // Replay open/close needs shafts aimed at the post-resize RMO in the same
    // turn — a deferred rAF left tips short while the card had already grown.
    if (emd._replaySyncPaint) paintBands();
    else requestAnimationFrame(paintBands);

    function findCardById(id) {
      if (!id) return null;
      const esc =
        typeof CSS !== 'undefined' && CSS.escape
          ? CSS.escape
          : (s) => String(s).replace(/([^a-zA-Z0-9_-])/g, '\\$1');
      return emd.querySelector('#' + esc(id)) || document.getElementById(id);
    }

    function replayStatus() {
      const r = emd._rmoReplay;
      if (!r) return { open: false, cardId: null, step: -1, total: 0 };
      return {
        open: true,
        cardId: r.rmo ? r.rmo.id || null : null,
        step: typeof r.index === 'number' ? r.index : 0,
        total: Array.isArray(r.stepEls) ? r.stepEls.length : 0,
      };
    }

    emd._controller = {
      getPropertyFlow(opts) {
        const adj = propGraph();
        const nodesMap = new Map();
        const edges = [];
        const seenEdges = new Set();
        const filterProp = opts && opts.prop ? String(opts.prop).trim() : '';
        const filterCardId = opts && opts.cardId ? String(opts.cardId).trim() : '';

        adj.forEach((list, key) => {
          const [cardId, prop, value] = key.split('\0');
          if (!nodesMap.has(key)) {
            const card = findCardById(cardId);
            nodesMap.set(key, {
              key,
              cardId,
              kind: card ? cardKindOf(card) : '',
              title: card ? cardTitleOf(card) : '',
              slc: card ? sliceOf(card) : 0,
              prop,
              value,
            });
          }
          list.forEach((edge) => {
            const pairKey = [key, edge.key, String(edge.joinId || '')].sort().join('|');
            if (seenEdges.has(pairKey)) return;
            seenEdges.add(pairKey);
            if (!nodesMap.has(edge.key)) {
              nodesMap.set(edge.key, {
                key: edge.key,
                cardId: edge.card ? edge.card.id || '' : '',
                kind: edge.card ? cardKindOf(edge.card) : '',
                title: edge.card ? cardTitleOf(edge.card) : '',
                slc: edge.card ? sliceOf(edge.card) : 0,
                prop: edge.prop,
                value: edge.value,
              });
            }
            edges.push({
              from: key,
              to: edge.key,
              joinId: edge.joinId != null ? String(edge.joinId) : null,
              map: edge.mapEl ? edge.mapEl.textContent.replace(/\s+/g, ' ').trim() : null,
            });
          });
        });

        let nodes = [...nodesMap.values()];
        let outEdges = edges;
        if (filterProp || filterCardId) {
          const keepKeys = new Set(
            nodes
              .filter(
                (n) =>
                  (!filterProp || n.prop === filterProp) &&
                  (!filterCardId || n.cardId === filterCardId)
              )
              .map((n) => n.key)
          );
          outEdges = edges.filter((e) => keepKeys.has(e.from) || keepKeys.has(e.to));
          const connected = new Set(keepKeys);
          outEdges.forEach((e) => {
            connected.add(e.from);
            connected.add(e.to);
          });
          nodes = nodes.filter((n) => connected.has(n.key));
        }
        return { nodes, edges: outEdges };
      },

      getHoverLock() {
        const lock = focusLock();
        if (!lock) return null;
        return {
          locked: true,
          kind: lock.kind || 'card',
          label: lock.label || '',
          index: lock.index || 0,
          count: (lock.instances && lock.instances.length) || 0,
          instances: (lock.instances || []).map((el) => ({
            id: el.id || '',
            kind: cardKindOf(el),
            title: cardTitleOf(el),
            slc: sliceOf(el),
          })),
        };
      },

      setHoverLock(opts) {
        if (!opts || opts.clear) {
          unlockFocus();
          return null;
        }
        if (opts.mapText || opts.slc != null) {
          const maps = [...emd.querySelectorAll('.mba > .map')];
          const match = maps.find((m) => {
            if (opts.slc != null && sliceOf(m) !== Number(opts.slc)) return false;
            if (opts.mapText && !m.textContent.toLowerCase().includes(String(opts.mapText).toLowerCase())) {
              return false;
            }
            return true;
          });
          if (match) {
            lockFocus(() => highlightMap(match), mapLockLabel(match), {
              kind: 'map',
              mapEl: match,
              startEl: match,
              instances: mapTraceInstances(match),
            });
          }
          return this.getHoverLock();
        }
        if (opts.cardId && opts.prop) {
          const card = findCardById(opts.cardId);
          if (card) {
            let sites = propSitesOn(card, opts.prop, opts.value !== undefined ? opts.value : null);
            if (!sites.length && card.classList.contains('scr')) {
              const found = scrPropSites(card).find((s) => s.name === opts.prop);
              if (found) sites = [{ el: found.el, prop: found.name, value: propValueOf(found.el) }];
            }
            const site = sites[0];
            if (site && site.el) {
              lockFocus(() => highlightPropTrace(site.el), propLockLabel(site.el, card), {
                kind: 'prop',
                propEl: site.el,
                startEl: card,
                instances: propTraceInstances(site.el),
              });
            }
          }
          return this.getHoverLock();
        }
        if (opts.cardId) {
          const card = findCardById(opts.cardId);
          if (card) {
            lockFocus(() => highlightCard(card), cardLockLabel(card), {
              kind: 'card',
              startEl: card,
              instances: sameTitleInstances(card),
            });
          }
          return this.getHoverLock();
        }
        return this.getHoverLock();
      },

      focusLockedInstance(opts) {
        const lock = focusLock();
        if (!lock || !lock.instances || !lock.instances.length) return null;
        if (opts && typeof opts.index === 'number' && Number.isFinite(opts.index)) {
          const n = lock.instances.length;
          lock.index = ((Math.trunc(opts.index) % n) + n) % n;
          syncUnlockNav();
          if (typeof lock.apply === 'function') lock.apply();
          centerInEffectiveView(lock.instances[lock.index]);
        } else {
          const dir = opts && opts.dir === -1 ? -1 : 1;
          stepFocusInstance(dir);
        }
        return this.getHoverLock();
      },

      openRmoReplayer(opts) {
        if (opts && opts.close) {
          closeRmoReplay();
          return replayStatus();
        }
        const rmo = opts && opts.cardId ? findCardById(opts.cardId) : emd.querySelector('article.rmo[data-emd-gwt]');
        if (rmo) openRmoReplay(rmo);
        return replayStatus();
      },

      seekRmoReplayer(opts) {
        if (!emd._rmoReplay) return replayStatus();
        const step = opts && typeof opts.step === 'number' ? opts.step : 0;
        selectRmoReplayStep(step, { jump: true });
        return replayStatus();
      },

      scrollConnectorEnd(opts) {
        if (opts && opts.cardId) {
          const el = findCardById(opts.cardId);
          if (el) {
            scrollCardIntoEffectiveView(el);
            return { scrolled: true, cardId: el.id || null };
          }
        }
        if (opts && opts.fromId && opts.toId) {
          const hit = joins.find((j) => j.fromId === opts.fromId && j.toId === opts.toId);
          if (hit) {
            revealJoinEndpointSlices(String(hit.id), null);
            return { scrolled: true, joinId: hit.id };
          }
        }
        return { scrolled: false };
      },

      focusSearchMatch(match) {
        if (!match) {
          unlockFocus();
          return null;
        }
        if (match.matchKind === 'prop' && match.cardId) {
          this.setHoverLock({ cardId: match.cardId, prop: match.prop || undefined });
          const card = findCardById(match.cardId);
          if (card) scrollCardIntoEffectiveView(card);
          return this.getHoverLock();
        }
        if (match.matchKind === 'card' && match.cardId) {
          this.setHoverLock({ cardId: match.cardId });
          const card = findCardById(match.cardId);
          if (card) scrollCardIntoEffectiveView(card);
          return this.getHoverLock();
        }
        if (match.matchKind === 'map' && match.slc) {
          const mapEl = emd.querySelector(`.cell.mba[data-slc="${match.slc}"] .map`);
          if (mapEl) {
            lockFocus(() => highlightMap(mapEl), mapLockLabel(mapEl), {
              kind: 'map',
              mapEl,
              startEl: mapEl,
              instances: mapTraceInstances(mapEl),
            });
            scrollCardIntoEffectiveView(mapEl);
            return this.getHoverLock();
          }
        }
        unlockFocus();
        if (match.slc) {
          const sel =
            match.matchKind === 'workflow'
              ? `.cell.wfl[data-slc="${match.slc}"]`
              : match.matchKind === 'gwt'
              ? `.cell.gwt[data-slc="${match.slc}"]`
              : `.cell[data-slc="${match.slc}"]`;
          const el = emd.querySelector(sel);
          if (el) scrollCardIntoEffectiveView(el);
        }
        return this.getHoverLock();
      },
    };
  }

  function bindBoard(emd) {
    if (!emd) return;
    if (emd._emdBindAbort) emd._emdBindAbort.abort();
    if (emd._emdRO) emd._emdRO.disconnect();

    if (!emd.hasAttribute('data-joins')) emd.setAttribute('data-joins', '');

    const abort = new AbortController();
    emd._emdBindAbort = abort;
    const { signal } = abort;

    let timer = 0;
    let lastW = 0;
    let lastH = 0;
    const board = () => emd.querySelector('.board') || emd;
    /**
     * Full connector retile is expensive. Skip no-op resizes, and defer any
     * ResizeObserver blip that fires while the board is scrolling (scrollbar
     * gutter / sticky reflow) until scroll settles.
     */
    const run = (force) => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        const el = board();
        const w = el.clientWidth;
        const h = el.clientHeight;
        if (!force && emd._scrolling) {
          if (w !== lastW || h !== lastH) emd._retileAfterScroll = true;
          return;
        }
        if (!force && emd.classList.contains('is-rmo-replaying')) return;
        if (!force && w === lastW && h === lastH) return;
        lastW = w;
        lastH = h;
        drawJoins(emd);
      }, 40);
    };

    drawJoins(emd);
    const el0 = board();
    lastW = el0.clientWidth;
    lastH = el0.clientHeight;
    window.addEventListener('resize', () => run(true), { signal });
    window.addEventListener('emd:retile', () => run(true), { signal });
    window.addEventListener('emd:retile-check', () => run(false), { signal });
    window.addEventListener(
      'emd:retile-sync',
      () => {
        clearTimeout(timer);
        const el = board();
        lastW = el.clientWidth;
        lastH = el.clientHeight;
        emd._replaySyncPaint = true;
        try {
          drawJoins(emd);
        } finally {
          emd._replaySyncPaint = false;
        }
      },
      { signal }
    );
    if (document.fonts && document.fonts.ready) {
      document.fonts.ready.then(() => {
        if (!signal.aborted) run(true);
      });
    }
    const ro = new ResizeObserver(() => run(false));
    ro.observe(el0);
    emd._emdRO = ro;
    signal.addEventListener('abort', () => {
      clearTimeout(timer);
      ro.disconnect();
    });
  }

  function activeCtrl() {
    const emd = document.querySelector('main.emd');
    return emd && emd._controller ? emd._controller : null;
  }

  window.emdConnectors = {
    bind: bindBoard,
    retile(emd, sync) {
      const target = emd || document.querySelector('main.emd');
      if (!target) return;
      if (sync) window.dispatchEvent(new Event('emd:retile-sync'));
      else window.dispatchEvent(new Event('emd:retile'));
    },
  };

  window.emd = Object.assign(window.emd || {}, {
    getPropertyFlow: (opts) => {
      const c = activeCtrl();
      return c ? c.getPropertyFlow(opts) : { nodes: [], edges: [] };
    },
    getHoverLock: () => {
      const c = activeCtrl();
      return c ? c.getHoverLock() : null;
    },
    setHoverLock: (opts) => {
      const c = activeCtrl();
      return c ? c.setHoverLock(opts) : null;
    },
    focusLockedInstance: (opts) => {
      const c = activeCtrl();
      return c ? c.focusLockedInstance(opts) : null;
    },
    openRmoReplayer: (opts) => {
      const c = activeCtrl();
      return c ? c.openRmoReplayer(opts) : { open: false, cardId: null, step: -1, total: 0 };
    },
    seekRmoReplayer: (opts) => {
      const c = activeCtrl();
      return c ? c.seekRmoReplayer(opts) : { open: false, cardId: null, step: -1, total: 0 };
    },
    scrollConnectorEnd: (opts) => {
      const c = activeCtrl();
      return c ? c.scrollConnectorEnd(opts) : { scrolled: false };
    },
    focusSearchMatch: (match) => {
      const c = activeCtrl();
      return c ? c.focusSearchMatch(match) : null;
    },
  });

  function boot() {
    document.querySelectorAll('main.emd').forEach(bindBoard);
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', boot);
  } else {
    boot();
  }
})();
