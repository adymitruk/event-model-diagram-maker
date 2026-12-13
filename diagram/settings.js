/**
 * Board chrome: floating Settings/? chip + SWL `.lane-label` chips; sizes
 * `--lane`, `--lane-label-clearance`, `--lane-label-top`. Settings control
 * --focus-fade, --tile, --scale (slice items / --col only); retile via `emd:retile`.
 */
(function () {
  const FADE_KEY = 'emd-focus-fade';
  const TILE_KEY = 'emd-tile';
  const USR_SPACE_KEY = 'emd-usr-space';
  const MERGED_CONNECTORS_KEY = 'emd-merged-connectors';
  const SCALE_KEY = 'emd-scale';
  const THEME_KEY = 'emd-theme';
  const HOVER_CONNECTORS_KEY = 'emd-hover-connectors';
  const HOVER_VALUES_KEY = 'emd-hover-values';
  const HOVER_CARDS_KEY = 'emd-hover-cards';
  const HOVER_CLIPPED_ENDS_KEY = 'emd-hover-clipped-ends';
  const HOVER_DELAY_KEY = 'emd-hover-delay';
  const THEME_DEFAULT = 'system';
  const FADE_DEFAULT = 0.2;

  function normalizeTheme(mode) {
    return mode === 'light' || mode === 'dark' || mode === 'system' ? mode : THEME_DEFAULT;
  }
  function systemPrefersDark() {
    try {
      return !!(window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches);
    } catch {
      return false;
    }
  }
  function resolveTheme(mode) {
    const m = normalizeTheme(mode);
    if (m === 'light' || m === 'dark') return m;
    return systemPrefersDark() ? 'dark' : 'light';
  }
  function readTheme() {
    try {
      return normalizeTheme(localStorage.getItem(THEME_KEY));
    } catch {
      return THEME_DEFAULT;
    }
  }
  function applyTheme(mode) {
    const norm = normalizeTheme(mode);
    const resolved = resolveTheme(norm);
    const root = document.documentElement;
    root.dataset.theme = norm;
    root.dataset.themeResolved = resolved;
    return norm;
  }
  applyTheme(readTheme());
  const TILE_DEFAULT = 16;
  const TILE_MIN = 4;
  const TILE_MAX = 32;
  const USR_SPACE_DEFAULT = 72;
  const USR_SPACE_MIN = 48;
  const USR_SPACE_MAX = 160;
  const SCALE_DEFAULT = 1;
  const SCALE_MIN = 0.2;
  const SCALE_MAX = 3;
  const HOVER_DELAY_DEFAULT = 0.2;
  const HOVER_DELAY_MIN = 0;
  const HOVER_DELAY_MAX = 5;

  const GEAR_SVG =
    '<svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">' +
    '<path fill="currentColor" d="M19.14 12.94c.04-.31.06-.63.06-.94s-.02-.63-.06-.94l2.03-1.58a.5.5 0 0 0 .12-.64l-1.92-3.32a.5.5 0 0 0-.6-.22l-2.39.96a7.1 7.1 0 0 0-1.63-.94l-.36-2.54A.5.5 0 0 0 13.9 2h-3.8a.5.5 0 0 0-.49.42l-.36 2.54c-.59.22-1.14.53-1.63.94l-2.39-.96a.5.5 0 0 0-.6.22L2.71 8.48a.5.5 0 0 0 .12.64l2.03 1.58c-.04.31-.06.63-.06.94s.02.63.06.94L2.83 14.58a.5.5 0 0 0-.12.64l1.92 3.32c.14.24.43.34.68.22l2.39-.96c.49.41 1.04.72 1.63.94l.36 2.54c.05.24.25.42.49.42h3.8c.24 0 .44-.18.49-.42l.36-2.54c.59-.22 1.14-.53 1.63-.94l2.39.96c.25.12.54.02.68-.22l1.92-3.32a.5.5 0 0 0-.12-.64l-2.03-1.58zM12 15.5A3.5 3.5 0 1 1 12 8.5a3.5 3.5 0 0 1 0 7z"/>' +
    '</svg>';

  function readNum(key, fallback) {
    const raw = localStorage.getItem(key);
    if (raw == null || raw === '') return fallback;
    const n = parseFloat(raw);
    return Number.isFinite(n) ? n : fallback;
  }

  function readBool(key, fallback) {
    const raw = localStorage.getItem(key);
    if (raw == null || raw === '') return fallback;
    if (raw === '0' || raw === 'false') return false;
    if (raw === '1' || raw === 'true') return true;
    return fallback;
  }

  function clamp(n, min, max) {
    return Math.min(max, Math.max(min, n));
  }

  function applyHoverPref(key, datasetKey, on) {
    const v = !!on;
    localStorage.setItem(key, v ? '1' : '0');
    document.documentElement.dataset[datasetKey] = v ? '1' : '0';
    window.dispatchEvent(new Event('emd:hover-prefs'));
    return v;
  }

  function applyFade(value) {
    const v = clamp(value, 0, 1);
    document.documentElement.style.setProperty('--focus-fade', String(v));
    localStorage.setItem(FADE_KEY, String(v));
    return v;
  }

  function applyTile(px, retile) {
    const v = Math.round(clamp(px, TILE_MIN, TILE_MAX));
    document.documentElement.style.setProperty('--tile', v + 'px');
    localStorage.setItem(TILE_KEY, String(v));
    if (retile) window.dispatchEvent(new Event('emd:retile'));
    return v;
  }

  function applyUsrSpace(px, retile) {
    const v = Math.round(clamp(px, USR_SPACE_MIN, USR_SPACE_MAX));
    document.documentElement.style.setProperty('--uba-row-base', v + 'px');
    localStorage.setItem(USR_SPACE_KEY, String(v));
    if (retile) window.dispatchEvent(new Event('emd:retile'));
    return v;
  }

  function applyMergedConnectors(on, retile) {
    const v = !!on;
    localStorage.setItem(MERGED_CONNECTORS_KEY, v ? '1' : '0');
    document.documentElement.dataset.emdMergedConnectors = v ? '1' : '0';
    if (retile) window.dispatchEvent(new Event('emd:retile'));
    return v;
  }

  function applyScale(value, retile) {
    const v = Math.round(clamp(value, SCALE_MIN, SCALE_MAX) * 100) / 100;
    document.documentElement.style.setProperty('--scale', String(v));
    localStorage.setItem(SCALE_KEY, String(v));
    if (retile) window.dispatchEvent(new Event('emd:retile'));
    return v;
  }

  /** Seconds before hover highlight paints; 0 = immediate. */
  function applyHoverDelay(seconds) {
    const v = Math.round(clamp(seconds, HOVER_DELAY_MIN, HOVER_DELAY_MAX) * 10) / 10;
    const ms = Math.round(v * 1000);
    document.documentElement.dataset.emdHoverDelayMs = String(ms);
    localStorage.setItem(HOVER_DELAY_KEY, String(v));
    return v;
  }

  function pct(fade) {
    return Math.round(fade * 100) + '%';
  }

  function delayLabel(seconds) {
    if (seconds <= 0) return 'off';
    return seconds.toFixed(1).replace(/\.0$/, '') + 's';
  }

  function scaleLabel(scale) {
    return Math.round(scale * 100) + '%';
  }

  const BURGER_SVG =
    '<svg viewBox="0 0 20 20" width="16" height="16" aria-hidden="true">' +
    '<rect x="3" y="4.5" width="14" height="2" rx="1" fill="currentColor"/>' +
    '<rect x="3" y="9" width="14" height="2" rx="1" fill="currentColor"/>' +
    '<rect x="3" y="13.5" width="14" height="2" rx="1" fill="currentColor"/>' +
    '</svg>';

  const PIN_SVG =
    '<svg viewBox="0 0 20 20" width="14" height="14" aria-hidden="true">' +
    '<path fill="currentColor" d="M12.5 2.5l5 5-1.4 1.4-1.3-.3-2.6 2.6.5 2.5-1.3 1.3-3-3-3.9 3.9-1-1 3.9-3.9-3-3 1.3-1.3 2.5.5 2.6-2.6-.3-1.3 1.4-1.4z"/>' +
    '</svg>';

  const SEARCH_SVG =
    '<svg viewBox="0 0 20 20" width="15" height="15" aria-hidden="true">' +
    '<circle cx="8.5" cy="8.5" r="5.25" fill="none" stroke="currentColor" stroke-width="1.8"/>' +
    '<path d="M12.5 12.5L16.5 16.5" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>' +
    '</svg>';

  let headerOpen = false;
  let headerPinned = false;
  let headerDismissedTop = false;
  let historyBarActive = false;

  function hasAnyPopoverOpen() {
    return (
      !!document.querySelector('.emd-popover.is-open') ||
      !!document.querySelector('.emd-search-bar.is-open') ||
      historyBarActive
    );
  }

  function applyHeaderClasses() {
    if (!document.body) return;
    const vis = headerOpen || headerPinned || historyBarActive || !!document.querySelector('.emd-popover.is-open');
    document.body.classList.toggle('emd-header-open', vis);
    document.body.classList.toggle('emd-header-pinned', headerPinned);
    const pinBtn = document.getElementById('emd-header-pin');
    if (pinBtn) {
      pinBtn.classList.toggle('is-active', headerPinned);
      pinBtn.setAttribute('aria-pressed', headerPinned ? 'true' : 'false');
    }
    const bar = document.getElementById('emd-header-bar');
    if (bar) {
      bar.classList.toggle('is-visible', vis);
    }
    const normalRow = document.getElementById('emd-header-normal');
    const histSlot = document.getElementById('emd-header-history-slot');
    if (normalRow) normalRow.hidden = historyBarActive;
    if (histSlot) histSlot.hidden = !historyBarActive;
  }

  function setHeaderOpen(open) {
    headerOpen = !!open;
    if (!headerOpen && !headerPinned) {
      closePanels(document);
    }
    applyHeaderClasses();
  }

  function setHeaderPinned(pinned) {
    headerPinned = !!pinned;
    if (headerPinned) headerOpen = true;
    applyHeaderClasses();
  }

  function setHistoryBarActive(active) {
    historyBarActive = !!active;
    if (historyBarActive) headerOpen = true;
    applyHeaderClasses();
  }

  function showToast(msg) {
    if (!document.body) return;
    let toast = document.getElementById('emd-export-toast');
    if (!toast) {
      toast = document.createElement('div');
      toast.id = 'emd-export-toast';
      document.body.appendChild(toast);
    }
    toast.textContent = String(msg || '');
    toast.classList.add('is-visible');
    clearTimeout(toast._timer);
    toast._timer = setTimeout(() => toast.classList.remove('is-visible'), 2600);
  }

  function closePanels(root) {
    const scope = root && typeof root.querySelectorAll === 'function' ? root : document;
    const hadOpen = !!scope.querySelector('.emd-popover.is-open');
    scope.querySelectorAll('.emd-popover.is-open').forEach((el) => {
      el.classList.remove('is-open');
    });
    scope.querySelectorAll('.emd-corner-btn[aria-expanded="true"], #emd-header-bar [aria-expanded="true"]').forEach((btn) => {
      btn.setAttribute('aria-expanded', 'false');
    });
    if (scope === document) {
      applyHeaderClasses();
      if (hadOpen) window.dispatchEvent(new Event('emd:dialog-change'));
    }
  }

  function togglePanel(root, btn, panel) {
    const open = panel.classList.contains('is-open');
    closePanels(document);
    const searchEl = document.getElementById('emd-search-bar');
    if (searchEl && searchEl.classList.contains('is-open')) {
      searchEl.classList.remove('is-open');
      const sBtn = document.getElementById('emd-search-btn');
      if (sBtn) sBtn.setAttribute('aria-expanded', 'false');
    }
    if (!open) {
      headerOpen = true;
      panel.classList.add('is-open');
      btn.setAttribute('aria-expanded', 'true');
      window.dispatchEvent(new Event('emd:dialog-change'));
    }
    applyHeaderClasses();
  }

  /** Wrap SWL plain text / LBA head labels into floating `.lane-label` chips. */
  function mountLaneLabels() {
    document.querySelectorAll('.board > .lane.open').forEach((lane) => {
      if (lane.classList.contains('emd-corner')) return;
      if (lane.querySelector(':scope > .lane-label')) return;
      const head = lane.querySelector(':scope > .lba-head-label');
      if (head) {
        head.classList.add('lane-label');
        return;
      }
      const text = [...lane.childNodes]
        .filter((n) => n.nodeType === Node.TEXT_NODE)
        .map((n) => n.textContent)
        .join('')
        .replace(/\s+/g, ' ')
        .trim();
      if (!text) return;
      [...lane.childNodes].forEach((n) => {
        if (n.nodeType === Node.TEXT_NODE) n.remove();
      });
      const label = document.createElement('div');
      label.className = 'lane-label';
      label.textContent = text;
      lane.appendChild(label);
    });
  }

  /**
   * Size lane CSS vars: `--lane` = compact burger chip (~44px so WFLs reach it);
   * `--lane-label-clearance` = how far SWL chips overhang into slice 1;
   * `--lane-label-top` under the WFL.
   */
  function sizeLaneColumn() {
    const root = document.documentElement;
    const board = document.querySelector('.board');
    if (!board) return;
    const boardLeft = board.getBoundingClientRect().left;
    const corner = document.querySelector('.board > .lane:first-child');
    const tools = corner && corner.querySelector('.emd-corner-tools');

    // Sticky SWL chips must sit below the workflow row.
    let labelTop = 0;
    const wfl = board.querySelector(':scope > .wfl');
    if (wfl) labelTop = Math.max(labelTop, wfl.getBoundingClientRect().height);
    if (corner) labelTop = Math.max(labelTop, corner.getBoundingClientRect().height);
    const topPx = Math.max(56, Math.ceil(labelTop + 4));
    const topNext = topPx + 'px';
    if (root.style.getPropertyValue('--lane-label-top') !== topNext) {
      root.style.setProperty('--lane-label-top', topNext);
    }

    const minPx = 44; /* compact hamburger menu trigger */
    let lanePx = minPx;
    if (tools) {
      const toolsRight = tools.getBoundingClientRect().right - boardLeft;
      if (Number.isFinite(toolsRight) && toolsRight > 0) {
        lanePx = Math.max(minPx, Math.ceil(toolsRight + 6));
      }
    }
    const laneNext = lanePx + 'px';

    let labelRight = 0;
    document.querySelectorAll('.board > .lane.open > .lane-label').forEach((el) => {
      labelRight = Math.max(labelRight, el.getBoundingClientRect().right - boardLeft);
    });
    const clearPx =
      labelRight > 0 ? Math.max(0, Math.ceil(labelRight - lanePx + 8)) : 0;
    const clearNext = clearPx + 'px';

    let changed = false;
    if (root.style.getPropertyValue('--lane') !== laneNext) {
      root.style.setProperty('--lane', laneNext);
      changed = true;
    }
    if (root.style.getPropertyValue('--lane-label-clearance') !== clearNext) {
      root.style.setProperty('--lane-label-clearance', clearNext);
      changed = true;
    }
    if (changed) window.dispatchEvent(new Event('emd:retile'));
  }

  let globalListenersBound = false;

  function getViewPrefs() {
    return {
      theme: readTheme(),
      scale: readNum(SCALE_KEY, SCALE_DEFAULT),
      fade: readNum(FADE_KEY, FADE_DEFAULT),
      tile: readNum(TILE_KEY, TILE_DEFAULT),
      usrSpace: readNum(USR_SPACE_KEY, USR_SPACE_DEFAULT),
      mergedConnectors: readBool(MERGED_CONNECTORS_KEY, false),
      hoverDelay: readNum(HOVER_DELAY_KEY, HOVER_DELAY_DEFAULT),
      hoverConnectors: readBool(HOVER_CONNECTORS_KEY, true),
      hoverValues: readBool(HOVER_VALUES_KEY, true),
      hoverCards: readBool(HOVER_CARDS_KEY, true),
      hoverClippedEnds: readBool(HOVER_CLIPPED_ENDS_KEY, true),
    };
  }

  function syncSettingsUi(prefs) {
    const p = prefs || getViewPrefs();
    const scaleInput = document.getElementById('emd-scale');
    const scaleOut = document.getElementById('emd-scale-out');
    if (scaleInput) scaleInput.value = String(Math.round(p.scale * 100));
    if (scaleOut) scaleOut.textContent = scaleLabel(p.scale);

    const fadeInput = document.getElementById('emd-fade');
    const fadeOut = document.getElementById('emd-fade-out');
    if (fadeInput) fadeInput.value = String(Math.round(p.fade * 100));
    if (fadeOut) fadeOut.textContent = pct(p.fade);

    const tileInput = document.getElementById('emd-tile');
    const tileOut = document.getElementById('emd-tile-out');
    if (tileInput) tileInput.value = String(p.tile);
    if (tileOut) tileOut.textContent = p.tile + 'px';

    const usrSpaceInput = document.getElementById('emd-usr-space');
    const usrSpaceOut = document.getElementById('emd-usr-space-out');
    if (usrSpaceInput) usrSpaceInput.value = String(p.usrSpace);
    if (usrSpaceOut) usrSpaceOut.textContent = p.usrSpace + 'px';

    const mc = document.getElementById('emd-merged-connectors');
    if (mc) mc.checked = p.mergedConnectors;

    const hc = document.getElementById('emd-hover-connectors');
    if (hc) hc.checked = p.hoverConnectors;
    const hv = document.getElementById('emd-hover-values');
    if (hv) hv.checked = p.hoverValues;
    const hcards = document.getElementById('emd-hover-cards');
    if (hcards) hcards.checked = p.hoverCards;
    const hce = document.getElementById('emd-hover-clipped-ends');
    if (hce) hce.checked = p.hoverClippedEnds;

    const hdInput = document.getElementById('emd-hover-delay');
    const hdOut = document.getElementById('emd-hover-delay-out');
    if (hdInput) hdInput.value = String(p.hoverDelay);
    if (hdOut) hdOut.textContent = delayLabel(p.hoverDelay);
    const curTheme = normalizeTheme(p.theme);
    document.querySelectorAll('.emd-theme-btn').forEach((btn) => {
      const active = btn.dataset.theme === curTheme;
      btn.classList.toggle('is-active', active);
      btn.setAttribute('aria-pressed', active ? 'true' : 'false');
    });
  }

  function setViewPrefs(prefs) {
    if (!prefs || typeof prefs !== 'object') return getViewPrefs();
    let needsRetile = false;
    if (typeof prefs.scale === 'number' && Number.isFinite(prefs.scale)) {
      applyScale(prefs.scale, false);
      needsRetile = true;
    }
    if (typeof prefs.fade === 'number' && Number.isFinite(prefs.fade)) {
      applyFade(prefs.fade);
    }
    if (typeof prefs.tile === 'number' && Number.isFinite(prefs.tile)) {
      applyTile(prefs.tile, false);
      needsRetile = true;
    }
    if (typeof prefs.usrSpace === 'number' && Number.isFinite(prefs.usrSpace)) {
      applyUsrSpace(prefs.usrSpace, false);
      needsRetile = true;
    }
    if (typeof prefs.mergedConnectors === 'boolean') {
      applyMergedConnectors(prefs.mergedConnectors, false);
      needsRetile = true;
    }
    if (typeof prefs.hoverDelay === 'number' && Number.isFinite(prefs.hoverDelay)) {
      applyHoverDelay(prefs.hoverDelay);
    }
    if (typeof prefs.hoverConnectors === 'boolean') {
      applyHoverPref(HOVER_CONNECTORS_KEY, 'emdHoverConnectors', prefs.hoverConnectors);
    }
    if (typeof prefs.hoverValues === 'boolean') {
      applyHoverPref(HOVER_VALUES_KEY, 'emdHoverValues', prefs.hoverValues);
    }
    if (typeof prefs.hoverCards === 'boolean') {
      applyHoverPref(HOVER_CARDS_KEY, 'emdHoverCards', prefs.hoverCards);
    }
    if (typeof prefs.hoverClippedEnds === 'boolean') {
      applyHoverPref(HOVER_CLIPPED_ENDS_KEY, 'emdHoverClippedEnds', prefs.hoverClippedEnds);
    }
    if (prefs.theme !== undefined) {
      applyTheme(prefs.theme);
      try { localStorage.setItem(THEME_KEY, normalizeTheme(prefs.theme)); } catch {}
    }
    const next = getViewPrefs();
    syncSettingsUi(next);
    if (needsRetile) window.dispatchEvent(new Event('emd:retile'));
    return next;
  }

  function mount() {
    // Drop abandoned scroll-lerp experiment (fought trackpad momentum).
    try {
      localStorage.removeItem('emd-scroll-lerp');
    } catch (_) {}

    mountLaneLabels();

    const corner = document.querySelector('.board > .lane:first-child');
    if (!corner || corner.querySelector('.emd-corner-tools')) {
      sizeLaneColumn();
      return;
    }

    const fade0 = applyFade(readNum(FADE_KEY, FADE_DEFAULT));
    const tile0 = applyTile(readNum(TILE_KEY, TILE_DEFAULT), false);
    const usrSpace0 = applyUsrSpace(readNum(USR_SPACE_KEY, USR_SPACE_DEFAULT), false);
    const mergedConnectors0 = applyMergedConnectors(readBool(MERGED_CONNECTORS_KEY, false), false);
    const scale0 = applyScale(readNum(SCALE_KEY, SCALE_DEFAULT), false);
    const hoverConnectors0 = applyHoverPref(
      HOVER_CONNECTORS_KEY,
      'emdHoverConnectors',
      readBool(HOVER_CONNECTORS_KEY, true)
    );
    const hoverValues0 = applyHoverPref(
      HOVER_VALUES_KEY,
      'emdHoverValues',
      readBool(HOVER_VALUES_KEY, true)
    );
    const hoverCards0 = applyHoverPref(
      HOVER_CARDS_KEY,
      'emdHoverCards',
      readBool(HOVER_CARDS_KEY, true)
    );
    const hoverClippedEnds0 = applyHoverPref(
      HOVER_CLIPPED_ENDS_KEY,
      'emdHoverClippedEnds',
      readBool(HOVER_CLIPPED_ENDS_KEY, true)
    );
    applyTheme(readTheme());
    try {
      const mql = window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)');
      if (mql) {
        const onChange = () => {
          if (readTheme() === 'system') applyTheme('system');
        };
        if (mql.addEventListener) mql.addEventListener('change', onChange);
        else if (mql.addListener) mql.addListener(onChange);
      }
    } catch {}
    const hoverDelay0 = applyHoverDelay(
      readNum(HOVER_DELAY_KEY, HOVER_DELAY_DEFAULT)
    );

    corner.removeAttribute('aria-hidden');
    corner.classList.add('emd-corner');
    corner.innerHTML =
      '<div class="emd-corner-tools">' +
      '<button type="button" class="emd-corner-btn emd-burger-btn" id="emd-burger-btn" aria-expanded="false" aria-controls="emd-header-bar" data-tooltip="Open menu" title="Open menu">' +
      BURGER_SVG +
      '<span class="visually-hidden">Menu</span>' +
      '</button>' +
      '</div>';

    const collapsedBurger = corner.querySelector('#emd-burger-btn');
    collapsedBurger.addEventListener('click', (e) => {
      e.stopPropagation();
      headerDismissedTop = false;
      setHeaderOpen(true);
    });

    if (!document.getElementById('emd-header-bar')) {
      const headerBar = document.createElement('header');
      headerBar.id = 'emd-header-bar';
      headerBar.className = 'emd-header-bar';
      headerBar.innerHTML =
        '<div id="emd-header-normal" class="emd-header-normal">' +
          '<div id="emd-header-tools" class="emd-header-tools">' +
            '<button type="button" class="emd-corner-btn emd-burger-expanded" id="emd-header-burger" data-tooltip="Collapse menu" title="Collapse menu">' + BURGER_SVG + '</button>' +
            '<button type="button" class="emd-corner-btn" id="emd-settings-btn" aria-expanded="false" aria-controls="emd-settings-pop" data-tooltip="Settings" title="Settings">' +
            GEAR_SVG +
            '<span class="visually-hidden">Settings</span>' +
            '</button>' +
            '<button type="button" class="emd-corner-btn emd-tool-pill" id="emd-header-ast-btn" aria-expanded="false" aria-controls="emd-ast-pop" data-tooltip="View EMD Markdown (AST)" title="View EMD Markdown (AST)">AST</button>' +
            '<button type="button" class="emd-corner-btn" id="emd-search-btn" aria-expanded="false" aria-controls="emd-search-bar" data-tooltip="Find & rename (Ctrl+F)" title="Find & rename (Ctrl+F)">' +
            SEARCH_SVG +
            '<span class="visually-hidden">Find and rename</span>' +
            '</button>' +
            '<button type="button" class="emd-corner-btn" id="emd-help-btn" aria-expanded="false" aria-controls="emd-help-pop" data-tooltip="About this board" title="About this board">?</button>' +
          '</div>' +
          '<span class="emd-header-sep" aria-hidden="true"></span>' +
          '<span id="emd-header-title" class="emd-header-title"></span>' +
          '<button type="button" class="emd-corner-btn emd-header-pin" id="emd-header-pin" aria-pressed="false" data-tooltip="Pin / unpin toolbar" title="Pin / unpin toolbar">' + PIN_SVG + '</button>' +
        '</div>' +
        '<div id="emd-header-history-slot" class="emd-header-history-slot" hidden></div>';

      const settingsPopEl = document.createElement('div');
      settingsPopEl.className = 'emd-popover emd-settings-pop';
      settingsPopEl.id = 'emd-settings-pop';
      settingsPopEl.setAttribute('role', 'dialog');
      settingsPopEl.setAttribute('aria-label', 'Diagram settings');
      settingsPopEl.innerHTML =
        '<h2>Settings</h2>' +
        '<div class="emd-settings-field">' +
          '<span class="emd-settings-label">Theme</span>' +
          '<div class="emd-theme-seg" role="group" aria-label="Theme">' +
            '<button type="button" class="emd-theme-btn" data-theme="system" aria-pressed="true">System</button>' +
            '<button type="button" class="emd-theme-btn" data-theme="light" aria-pressed="false">Light</button>' +
            '<button type="button" class="emd-theme-btn" data-theme="dark" aria-pressed="false">Dark</button>' +
          '</div>' +
        '</div>' +
        '<label class="emd-settings-field">' +
        '<span class="emd-settings-label">Scale items <output id="emd-scale-out">' +
        scaleLabel(scale0) +
        '</output></span>' +
        '<input id="emd-scale" type="range" min="' +
        Math.round(SCALE_MIN * 100) +
        '" max="' +
        Math.round(SCALE_MAX * 100) +
        '" step="5" value="' +
        Math.round(scale0 * 100) +
        '">' +
        '</label>' +
        '<label class="emd-settings-field">' +
        '<span class="emd-settings-label">Fade opacity <output id="emd-fade-out">' +
        pct(fade0) +
        '</output></span>' +
        '<input id="emd-fade" type="range" min="0" max="100" step="1" value="' +
        Math.round(fade0 * 100) +
        '">' +
        '</label>' +
        '<label class="emd-settings-field">' +
        '<span class="emd-settings-label">Connector tiles <output id="emd-tile-out">' +
        tile0 +
        'px</output></span>' +
        '<input id="emd-tile" type="range" min="' +
        TILE_MIN +
        '" max="' +
        TILE_MAX +
        '" step="1" value="' +
        tile0 +
        '">' +
        '</label>' +
        '<label class="emd-settings-field">' +
        '<span class="emd-settings-label">USR lane space <output id="emd-usr-space-out">' +
        usrSpace0 +
        'px</output></span>' +
        '<input id="emd-usr-space" type="range" min="' +
        USR_SPACE_MIN +
        '" max="' +
        USR_SPACE_MAX +
        '" step="4" value="' +
        usrSpace0 +
        '">' +
        '</label>' +
        '<label class="emd-settings-check"><input id="emd-merged-connectors" type="checkbox"' +
        (mergedConnectors0 ? ' checked' : '') +
        '> Merge connectors</label>' +
        '<fieldset class="emd-settings-fieldset">' +
        '<legend>Highlight on hover</legend>' +
        '<label class="emd-settings-check"><input id="emd-hover-connectors" type="checkbox"' +
        (hoverConnectors0 ? ' checked' : '') +
        '> Connectors</label>' +
        '<label class="emd-settings-check"><input id="emd-hover-values" type="checkbox"' +
        (hoverValues0 ? ' checked' : '') +
        '> Values</label>' +
        '<label class="emd-settings-check"><input id="emd-hover-cards" type="checkbox"' +
        (hoverCards0 ? ' checked' : '') +
        '> Cards</label>' +
        '<label class="emd-settings-check"><input id="emd-hover-clipped-ends" type="checkbox"' +
        (hoverClippedEnds0 ? ' checked' : '') +
        '> Off-screen ends</label>' +
        '<label class="emd-settings-field">' +
        '<span class="emd-settings-label">Hover delay <output id="emd-hover-delay-out">' +
        delayLabel(hoverDelay0) +
        '</output></span>' +
        '<input id="emd-hover-delay" type="range" min="0" max="5" step="0.1" value="' +
        hoverDelay0 +
        '">' +
        '</label>' +
        '</fieldset>';

      const helpPopEl = document.createElement('div');
      helpPopEl.className = 'emd-popover emd-help-pop';
      helpPopEl.id = 'emd-help-pop';
      helpPopEl.setAttribute('role', 'dialog');
      helpPopEl.setAttribute('aria-label', 'About this board');
      helpPopEl.innerHTML =
        '<h2>About this board</h2>' +
        '<ul>' +
        '<li><strong>Workflow</strong> (top blue arrow) is the story left to right. Each column is one slice (<strong>SLC</strong>): a command step, a read-model step, or navigation only (<strong>NAV</strong> — screen with no command or read model).</li>' +
        '<li><strong>UBA</strong> — actors and their screens (<strong>SCR</strong>) or automations (<strong>PRO</strong>). A <strong>PRO</strong> is one locked 2-slice unit rendered as two halves of a gear across an <strong>RMO TODO</strong> slice and a <strong>COM</strong> slice (defaulting to <strong>System (Automation)</strong>), and is the only way information flows between different <strong>SVCs</strong> (since each <strong>RMO</strong> projects EVTs from a single <strong>SVC</strong>).</li>' +
        '<li><strong>MBA</strong> — commands (<strong>COM</strong>, blue) and read models (<strong>RMO</strong>, green). Empty in a NAV slice.</li>' +
        '<li><strong>LBA</strong> — events (<strong>EVT</strong>, orange) the system recorded, or an error (<strong>ERR</strong>, red) when a command failed instead. Empty in RMO and NAV slices.</li>' +
        '<li><strong>GWT</strong> (bottom row) — optional given-when-then examples for that slice, as vertical timelines (no Given/When/Then labels). For a <strong>COM</strong>: events above the command are the Given, the command is the When, the event or error under it is the Then; another command of the same type on the same timeline builds on that history. For an <strong>RMO</strong>: read model, then event, then read model, … ending with the read model — so you see how the projection changes as each event arrives (including lookup entries when the read model joins by id). Every read-model snapshot already shows the full shape (table headers or property names); empty means no rows yet, not a bare title. Each MBA <strong>RMO</strong> column carries its <strong>EMD GWT</strong> for the history replayer (full story once; when the same title appears again later, that column’s GWT starts from the prior footprint and lists only the new feeding events — do not re-join earlier events or both cards will show duplicates in the history replayer).</li>' +
        '<li>Arrows are the data flow <strong>only left → right in story time</strong>: screen → command → event (or error), event → a <strong>later</strong> read model → screen, and a read model → a <strong>later</strong> screen when that view first loads (connector band above commands/read models). A column only knows itself and columns to its left — never join a later event back into an earlier read model. Several events into the same read model stay on consecutive connector rows (bundled, not merged). Later screens that show the same values again do so by session or query convention — no second arrow. A <strong>MAP</strong> on an arrow names inputs → outputs when data changes shape.</li>' +
        '<li><strong>SCR highlights</strong> — COM-bound values (and the action button / checked radios that feed the COM) are light blue; RMO-bound values are light green. Radios use the same sketch stroke as other controls. Paint values only — not labels or headers. Shared views appear in every actor swim lane that uses them. An SPA keeps one layout and only the live fields change per slice.</li>' +
        '<li><strong>Lane chrome</strong> — swim-lane names float over slice 1 while the compact burger button keeps the workflow bar open across the top.</li>' +
        '<li><strong>Hover</strong> a card, connector piece (tile/shaft — not empty gap), or property value to keep that path lit. A value isolates that example (same name and value) across COM / EVT / RMO / SCR, including carried-forward screen fields; MAP renames still follow. On a COM slice, lighting the COM→EVT write also lights the SCR↔COM upper shaft in that column. On a horizontal connector, if either end is off-screen, a title chip appears left or right of the pointer (toggle with <strong>Off-screen ends</strong> in Settings).</li>' +
        '<li><strong>Lock</strong> — click the hovered value, card, or MAP. The top-right padlock bar names what is locked; ‹ › centers other instances without changing the label. Release with the padlock, click elsewhere, or Escape. Connectors never lock (click only scrolls clipped ends into view).</li>' +
        '<li><strong>RMO replayer</strong> — hover an MBA RMO for a replay control; click opens a floating EVT tape pinned beside that card. Wheel or drag free-scrolls the tape with momentum under a fixed pin. Click a step or Arrow Up/Down to seek.</li>' +
        '<li><strong>Settings (gear)</strong> — theme (System / Light / Dark), scale, fade, connector tile size, USR lane space, merged connectors, hover delay (0–5s), hover toggles, and modules. <strong>AST</strong> opens the read-only Markdown AST viewer with copy and download.</li>' +
        '<li><strong>Modules</strong> — optional capabilities live in <strong>Settings → Modules</strong>. Click <strong>?</strong> beside any module to see what it does and which modules it requires.</li>' +
        '</ul>';

      document.body.appendChild(headerBar);
      document.body.appendChild(settingsPopEl);
      document.body.appendChild(helpPopEl);

      const searchBarEl = document.createElement('div');
      searchBarEl.className = 'emd-search-bar';
      searchBarEl.id = 'emd-search-bar';
      searchBarEl.setAttribute('role', 'search');
      searchBarEl.setAttribute('aria-label', 'Find and rename in diagram');
      searchBarEl.innerHTML =
        '<div class="emd-search-row">' +
          '<span class="emd-search-icon" aria-hidden="true">' + SEARCH_SVG + '</span>' +
          '<input id="emd-search-input" type="search" placeholder="Find cards, properties, values…" autocomplete="off" spellcheck="false">' +
          '<span id="emd-search-count" class="emd-search-count">0 / 0</span>' +
          '<button type="button" class="emd-search-nav" id="emd-search-prev" title="Previous match (Shift+Enter)" aria-label="Previous match">◀</button>' +
          '<button type="button" class="emd-search-nav" id="emd-search-next" title="Next match (Enter)" aria-label="Next match">▶</button>' +
          '<button type="button" class="emd-search-rename-btn" id="emd-search-rename-btn" hidden>Rename</button>' +
          '<button type="button" class="emd-search-close" id="emd-search-close" title="Close (Escape)" aria-label="Close search">×</button>' +
        '</div>' +
        '<div class="emd-search-match-meta" id="emd-search-meta" hidden></div>' +
        '<div class="emd-search-rename-row" id="emd-search-rename-row" hidden>' +
          '<input id="emd-search-rename-input" type="text" placeholder="New name…" autocomplete="off" spellcheck="false">' +
          '<button type="button" class="emd-search-apply" id="emd-search-rename-apply">Apply</button>' +
          '<button type="button" class="emd-search-cancel" id="emd-search-rename-cancel">Cancel</button>' +
          '<div class="emd-search-rename-hint" id="emd-search-rename-hint"></div>' +
        '</div>';
      document.body.appendChild(searchBarEl);

      headerBar.addEventListener('click', (e) => e.stopPropagation());
      settingsPopEl.addEventListener('click', (e) => e.stopPropagation());
      helpPopEl.addEventListener('click', (e) => e.stopPropagation());
      searchBarEl.addEventListener('click', (e) => e.stopPropagation());

      const hdrBurger = headerBar.querySelector('#emd-header-burger');
      const settingsBtn = headerBar.querySelector('#emd-settings-btn');
      const helpBtn = headerBar.querySelector('#emd-help-btn');
      const astBtn = headerBar.querySelector('#emd-header-ast-btn');
      const searchBtn = headerBar.querySelector('#emd-search-btn');
      const pinBtn = headerBar.querySelector('#emd-header-pin');

      const searchInput = searchBarEl.querySelector('#emd-search-input');
      const searchCountEl = searchBarEl.querySelector('#emd-search-count');
      const searchPrevBtn = searchBarEl.querySelector('#emd-search-prev');
      const searchNextBtn = searchBarEl.querySelector('#emd-search-next');
      const searchCloseBtn = searchBarEl.querySelector('#emd-search-close');
      const searchMetaEl = searchBarEl.querySelector('#emd-search-meta');
      const searchRenameBtn = searchBarEl.querySelector('#emd-search-rename-btn');
      const searchRenameRow = searchBarEl.querySelector('#emd-search-rename-row');
      const searchRenameInput = searchBarEl.querySelector('#emd-search-rename-input');
      const searchRenameApply = searchBarEl.querySelector('#emd-search-rename-apply');
      const searchRenameCancel = searchBarEl.querySelector('#emd-search-rename-cancel');
      const searchRenameHint = searchBarEl.querySelector('#emd-search-rename-hint');

      let searchMatches = [];
      let searchIdx = 0;
      let cachedEventsRaw = '';
      let cachedEventsState = null;

      function getSearchState() {
        if (!window.emdBuilder) return null;
        if (
          window.emdEdit &&
          typeof window.emdEdit.canUsePureEvents === 'function' &&
          window.emdEdit.canUsePureEvents() &&
          typeof window.emdEdit.currentHead === 'function'
        ) {
          const head = window.emdEdit.currentHead();
          if (head && Array.isArray(head.events)) {
            const cur = window.emdEdit.session ? window.emdEdit.session.cursor : head.events.length;
            const evs = head.events.slice(0, cur);
            if (evs.length > 0 && !evs.some((ev) => ev.type === 'BoardSnapshotRecorded')) {
              return window.emdBuilder.projectEvents(evs);
            }
          }
        }
        const evEl = document.getElementById('emd-events');
        if (evEl && evEl.textContent) {
          const raw = evEl.textContent;
          if (raw !== cachedEventsRaw) {
            cachedEventsRaw = raw;
            try {
              const parsed = JSON.parse(raw);
              cachedEventsState = Array.isArray(parsed) && parsed.length ? window.emdBuilder.projectEvents(parsed) : null;
            } catch {
              cachedEventsState = null;
            }
          }
          if (cachedEventsState) return cachedEventsState;
        }
        return null;
      }

      function searchDomFallback(query) {
        const needle = String(query || '').trim().toLowerCase();
        if (!needle) return [];
        const board = document.querySelector('.emd .board, .board');
        if (!board) return [];
        const out = [];
        const slcNumFor = (el) => {
          const cell = el.closest('[data-slc]');
          return cell ? (parseInt(cell.dataset.slc, 10) || 1) : 1;
        };

        board.querySelectorAll('.cell.wfl').forEach((wEl) => {
          const txt = (wEl.textContent || '').trim();
          if (txt && txt.toLowerCase().includes(needle)) {
            const slc = slcNumFor(wEl);
            out.push({
              matchKind: 'workflow',
              slc,
              cardId: null,
              cardTitle: txt,
              label: 'WFL (SLC' + slc + '): ' + txt,
              matchText: txt,
            });
          }
        });
        board.querySelectorAll('.cell:not(.gwt) article[id]').forEach((card) => {
          const cardId = card.id;
          const slc = slcNumFor(card);
          const cardKind = card.classList.contains('evt')
            ? 'evt'
            : card.classList.contains('com')
              ? 'com'
              : card.classList.contains('rmo')
                ? 'rmo'
                : card.classList.contains('pro')
                  ? 'pro'
                  : 'scr';
          const kindU = cardKind.toUpperCase();
          const title = (card.querySelector(':scope > h2, :scope > h3, :scope > h4')?.textContent || cardId).trim();
          if (title.toLowerCase().includes(needle)) {
            out.push({
              matchKind: 'card',
              slc,
              cardId,
              cardKind,
              cardTitle: title,
              label: kindU + ' ' + title + ' (SLC' + slc + ')',
              matchText: title,
            });
          }
          card.querySelectorAll('dl.props dt').forEach((dt) => {
            const pName = (dt.textContent || '').trim();
            const dd = dt.nextElementSibling && dt.nextElementSibling.tagName === 'DD' ? dt.nextElementSibling : null;
            const pVal = dd ? (dd.textContent || '').trim() : '';
            if (pName.toLowerCase().includes(needle) || pVal.toLowerCase().includes(needle)) {
              out.push({
                matchKind: 'prop',
                slc,
                cardId,
                cardKind,
                cardTitle: title,
                prop: pName,
                value: pVal,
                label: pVal ? title + ': ' + pName + ' = ' + pVal + ' · ' + kindU : title + ': ' + pName + ' · ' + kindU,
                matchText: pVal ? pName + ' ' + pVal : pName,
              });
            }
          });
          card.querySelectorAll('[data-prop]').forEach((el) => {
            const pName = (el.getAttribute('data-prop') || '').trim();
            const pVal = (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' ? el.value : el.textContent || '').trim();
            if (pName && (pName.toLowerCase().includes(needle) || pVal.toLowerCase().includes(needle))) {
              out.push({
                matchKind: 'prop',
                slc,
                cardId,
                cardKind,
                cardTitle: title,
                prop: pName,
                value: pVal,
                label: pVal ? title + ': ' + pName + ' = ' + pVal + ' · ' + kindU : title + ': ' + pName + ' · ' + kindU,
                matchText: pVal ? pName + ' ' + pVal : pName,
              });
            }
          });
          card.querySelectorAll('.wire .heading, .wire legend, .wire button').forEach((el) => {
            const txt = (el.textContent || '').trim();
            if (txt && txt.toLowerCase().includes(needle)) {
              out.push({
                matchKind: 'card',
                slc,
                cardId,
                cardKind,
                cardTitle: title,
                label: kindU + ' ' + title + ' (' + txt + ')',
                matchText: txt,
              });
            }
          });
        });
        board.querySelectorAll('.cell.mba .map').forEach((mEl) => {
          const txt = (mEl.textContent || '').trim();
          if (txt && txt.toLowerCase().includes(needle)) {
            const slc = slcNumFor(mEl);
            out.push({
              matchKind: 'map',
              slc,
              cardId: null,
              label: 'MAP (SLC' + slc + '): ' + txt,
              matchText: txt,
            });
          }
        });
        board.querySelectorAll('.cell.gwt').forEach((gEl) => {
          const txt = (gEl.textContent || '').trim();
          if (txt && txt.toLowerCase().includes(needle)) {
            const slc = slcNumFor(gEl);
            out.push({
              matchKind: 'gwt',
              slc,
              cardId: null,
              label: 'GWT (SLC' + slc + '): ' + txt.slice(0, 80),
              matchText: txt,
            });
          }
        });
        return out.slice(0, 200);
      }

      function canRenameMatch(match) {
        if (!match) return false;
        const isEvtCard = match.matchKind === 'card' && String(match.cardKind || '').toLowerCase() === 'evt';
        const isProp = match.matchKind === 'prop' && !!match.prop && !!match.cardId;
        if (!isEvtCard && !isProp) return false;
        return !!(
          window.emdEdit &&
          typeof window.emdEdit.canUsePureEvents === 'function' &&
          window.emdEdit.canUsePureEvents()
        );
      }

      function updateRenameHint() {
        const match = searchMatches[searchIdx];
        if (!match || searchRenameRow.hidden) return;
        const next = (searchRenameInput.value || '').trim();
        if (match.matchKind === 'card' && match.cardKind === 'evt') {
          searchRenameHint.textContent = next && next !== match.cardTitle
            ? 'Renames event "' + match.cardTitle + '" → "' + next + '"'
            : 'Rename event title';
          return;
        }
        const st = getSearchState();
        if (!st || !window.emdBuilder || typeof window.emdBuilder.analyzePropertyRename !== 'function') {
          searchRenameHint.textContent = '';
          return;
        }
        if (!next || next === match.prop) {
          searchRenameHint.textContent = 'Enter a new property name';
          return;
        }
        const plan = window.emdBuilder.analyzePropertyRename(st, match.cardId, match.prop, next);
        searchRenameHint.textContent = plan.propagated
          ? 'Propagates across EMD (' + plan.affectedCards + ' cards, ' + plan.affectedWireframes + ' screens)'
          : plan.reason || 'Local rename only';
      }

      function syncSearchUi() {
        const total = searchMatches.length;
        searchCountEl.textContent = total ? (searchIdx + 1) + ' / ' + total : '0 / 0';
        searchPrevBtn.disabled = total === 0;
        searchNextBtn.disabled = total === 0;
        const match = total ? searchMatches[searchIdx] : null;
        if (match) {
          searchMetaEl.textContent = match.label || match.matchText || match.cardTitle || '';
          searchMetaEl.hidden = false;
        } else {
          searchMetaEl.textContent = '';
          searchMetaEl.hidden = true;
        }
        const editable = canRenameMatch(match);
        searchRenameBtn.hidden = !editable;
        if (!editable) {
          searchRenameRow.hidden = true;
        } else if (!searchRenameRow.hidden) {
          updateRenameHint();
        }
      }

      function focusActiveMatch() {
        syncSearchUi();
        const match = searchMatches[searchIdx];
        if (match && window.emd && typeof window.emd.focusSearchMatch === 'function') {
          window.emd.focusSearchMatch(match);
        } else if (!match && window.emd && typeof window.emd.unlockFocus === 'function') {
          window.emd.unlockFocus();
        }
      }

      function runSearch(keepIdx) {
        const q = searchInput.value || '';
        const trimmed = q.trim();
        if (!trimmed) {
          searchMatches = [];
          searchIdx = 0;
          syncSearchUi();
          if (window.emd && typeof window.emd.unlockFocus === 'function') {
            window.emd.unlockFocus();
          }
          return;
        }
        const st = getSearchState();
        searchMatches =
          st && window.emdBuilder && typeof window.emdBuilder.searchBoardState === 'function'
            ? window.emdBuilder.searchBoardState(st, trimmed, 200)
            : searchDomFallback(trimmed);
        if (!keepIdx || searchIdx >= searchMatches.length) {
          searchIdx = 0;
        }
        focusActiveMatch();
      }

      function openSearchBar() {
        closePanels(document);
        headerOpen = true;
        searchBarEl.classList.add('is-open');
        searchBtn.setAttribute('aria-expanded', 'true');
        applyHeaderClasses();
        searchInput.focus();
        searchInput.select();
        if (searchInput.value.trim()) {
          runSearch(true);
        }
      }

      function closeSearchBar(clearLock) {
        if (!searchBarEl.classList.contains('is-open')) return;
        searchBarEl.classList.remove('is-open');
        searchRenameRow.hidden = true;
        searchBtn.setAttribute('aria-expanded', 'false');
        if (clearLock && window.emd && typeof window.emd.unlockFocus === 'function') {
          window.emd.unlockFocus();
        }
        applyHeaderClasses();
      }

      function applySearchRename() {
        const match = searchMatches[searchIdx];
        if (!canRenameMatch(match)) return;
        const next = (searchRenameInput.value || '').trim();
        if (!next) return;
        if (match.matchKind === 'card' && match.cardKind === 'evt') {
          if (next === match.cardTitle) {
            searchRenameRow.hidden = true;
            return;
          }
          window.emdEdit.appendEvents([
            {
              type: 'EventRenamed',
              cardId: match.cardId,
              oldTitle: match.cardTitle,
              newTitle: next,
              propagate: true,
            },
          ]);
          showToast('Renamed event "' + match.cardTitle + '" → "' + next + '"');
        } else if (match.matchKind === 'prop') {
          if (next === match.prop) {
            searchRenameRow.hidden = true;
            return;
          }
          const st = getSearchState();
          const plan =
            st && window.emdBuilder && typeof window.emdBuilder.analyzePropertyRename === 'function'
              ? window.emdBuilder.analyzePropertyRename(st, match.cardId, match.prop, next)
              : { propagated: false, reason: 'No projected state' };
          window.emdEdit.appendEvents([
            {
              type: 'PropertyRenamed',
              cardId: match.cardId,
              oldName: match.prop,
              newName: next,
              propagated: !!plan.propagated,
            },
          ]);
          showToast(
            plan.propagated
              ? 'Renamed "' + match.prop + '" → "' + next + '" across EMD'
              : 'Renamed "' + match.prop + '" → "' + next + '" locally (' + (plan.reason || 'not unique') + ')'
          );
        }
        searchRenameRow.hidden = true;
        searchInput.value = next;
        runSearch(false);
        searchInput.focus();
      }

      searchBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        if (searchBarEl.classList.contains('is-open')) {
          closeSearchBar(false);
        } else {
          openSearchBar();
        }
      });
      searchCloseBtn.addEventListener('click', () => closeSearchBar(false));
      searchInput.addEventListener('input', () => runSearch(false));
      searchInput.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') {
          e.preventDefault();
          if (!searchMatches.length) return;
          searchIdx = e.shiftKey
            ? (searchIdx + searchMatches.length - 1) % searchMatches.length
            : (searchIdx + 1) % searchMatches.length;
          focusActiveMatch();
        } else if (e.key === 'Escape') {
          e.preventDefault();
          closeSearchBar(true);
        }
      });
      searchPrevBtn.addEventListener('click', () => {
        if (!searchMatches.length) return;
        searchIdx = (searchIdx + searchMatches.length - 1) % searchMatches.length;
        focusActiveMatch();
      });
      searchNextBtn.addEventListener('click', () => {
        if (!searchMatches.length) return;
        searchIdx = (searchIdx + 1) % searchMatches.length;
        focusActiveMatch();
      });
      searchRenameBtn.addEventListener('click', () => {
        const match = searchMatches[searchIdx];
        if (!canRenameMatch(match)) return;
        searchRenameRow.hidden = !searchRenameRow.hidden;
        if (!searchRenameRow.hidden) {
          searchRenameInput.value = match.matchKind === 'card' ? match.cardTitle : match.prop;
          updateRenameHint();
          searchRenameInput.focus();
          searchRenameInput.select();
        }
      });
      searchRenameInput.addEventListener('input', updateRenameHint);
      searchRenameInput.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') {
          e.preventDefault();
          applySearchRename();
        } else if (e.key === 'Escape') {
          e.preventDefault();
          searchRenameRow.hidden = true;
          searchInput.focus();
        }
      });
      searchRenameApply.addEventListener('click', applySearchRename);
      searchRenameCancel.addEventListener('click', () => {
        searchRenameRow.hidden = true;
        searchInput.focus();
      });
      window.emdSearch = {
        open: openSearchBar,
        close: () => closeSearchBar(false),
      };

      hdrBurger.addEventListener('click', (e) => {
        e.stopPropagation();
        headerPinned = false;
        headerOpen = false;
        headerDismissedTop = true;
        if (historyBarActive && window.emdEdit && typeof window.emdEdit.setHistoryOpen === 'function') {
          window.emdEdit.setHistoryOpen(false);
        }
        closePanels(document);
        applyHeaderClasses();
      });

      pinBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        setHeaderPinned(!headerPinned);
      });

      settingsBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        togglePanel(document, settingsBtn, settingsPopEl);
      });
      helpBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        togglePanel(document, helpBtn, helpPopEl);
      });
      astBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        headerOpen = true;
        if (window.emdAst && typeof window.emdAst.toggleViewer === 'function') {
          window.emdAst.toggleViewer(astBtn);
        } else {
          const openLoaded = () => {
            if (window.emdAst && typeof window.emdAst.toggleViewer === 'function') {
              window.emdAst.toggleViewer(astBtn);
            }
          };
          const existing = document.querySelector('script[data-emd-ast], script[src*="ast.js"]');
          if (existing) {
            existing.addEventListener('load', openLoaded, { once: true });
          } else {
            const ref = document.querySelector('script[src*="settings.js"]')?.src;
            if (ref) {
              const s = document.createElement('script');
              s.src = new URL('ast.js?v=mod10', ref).href;
              s.dataset.emdAst = '1';
              s.addEventListener('load', openLoaded, { once: true });
              document.head.appendChild(s);
            }
          }
        }
        applyHeaderClasses();
      });

      headerBar.addEventListener('mouseleave', () => {
        if (!headerPinned && !hasAnyPopoverOpen()) {
          headerOpen = false;
          applyHeaderClasses();
        }
      });

      const scaleInput = settingsPopEl.querySelector('#emd-scale');
      const scaleOut = settingsPopEl.querySelector('#emd-scale-out');
      const fadeInput = settingsPopEl.querySelector('#emd-fade');
      const fadeOut = settingsPopEl.querySelector('#emd-fade-out');
      const tileInput = settingsPopEl.querySelector('#emd-tile');
      const tileOut = settingsPopEl.querySelector('#emd-tile-out');
      const usrSpaceInput = settingsPopEl.querySelector('#emd-usr-space');
      const usrSpaceOut = settingsPopEl.querySelector('#emd-usr-space-out');
      const mergedConnectorsInput = settingsPopEl.querySelector('#emd-merged-connectors');
      const hoverConnectorsInput = settingsPopEl.querySelector('#emd-hover-connectors');
      const hoverValuesInput = settingsPopEl.querySelector('#emd-hover-values');
      const hoverCardsInput = settingsPopEl.querySelector('#emd-hover-cards');
      const hoverClippedEndsInput = settingsPopEl.querySelector('#emd-hover-clipped-ends');
      const hoverDelayInput = settingsPopEl.querySelector('#emd-hover-delay');
      const hoverDelayOut = settingsPopEl.querySelector('#emd-hover-delay-out');

      settingsPopEl.querySelectorAll('.emd-theme-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
          const nextTheme = normalizeTheme(btn.dataset.theme);
          applyTheme(nextTheme);
          try { localStorage.setItem(THEME_KEY, nextTheme); } catch {}
          syncSettingsUi();
        });
      });

      let scaleTimer = 0;
      scaleInput.addEventListener('input', () => {
        const v = applyScale(parseInt(scaleInput.value, 10) / 100, false);
        scaleOut.textContent = scaleLabel(v);
        clearTimeout(scaleTimer);
        scaleTimer = setTimeout(() => window.dispatchEvent(new Event('emd:retile')), 60);
      });

      fadeInput.addEventListener('input', () => {
        fadeOut.textContent = pct(applyFade(parseInt(fadeInput.value, 10) / 100));
      });

      let tileTimer = 0;
      tileInput.addEventListener('input', () => {
        const v = applyTile(parseInt(tileInput.value, 10), false);
        tileOut.textContent = v + 'px';
        clearTimeout(tileTimer);
        tileTimer = setTimeout(() => window.dispatchEvent(new Event('emd:retile')), 60);
      });

      let usrTimer = 0;
      usrSpaceInput.addEventListener('input', () => {
        const v = applyUsrSpace(parseInt(usrSpaceInput.value, 10), false);
        usrSpaceOut.textContent = v + 'px';
        clearTimeout(usrTimer);
        usrTimer = setTimeout(() => window.dispatchEvent(new Event('emd:retile')), 60);
      });

      mergedConnectorsInput.addEventListener('change', () => {
        applyMergedConnectors(mergedConnectorsInput.checked, true);
      });

      hoverConnectorsInput.addEventListener('change', () => {
        applyHoverPref(
          HOVER_CONNECTORS_KEY,
          'emdHoverConnectors',
          hoverConnectorsInput.checked
        );
      });
      hoverValuesInput.addEventListener('change', () => {
        applyHoverPref(HOVER_VALUES_KEY, 'emdHoverValues', hoverValuesInput.checked);
      });
      hoverCardsInput.addEventListener('change', () => {
        applyHoverPref(HOVER_CARDS_KEY, 'emdHoverCards', hoverCardsInput.checked);
      });
      hoverClippedEndsInput.addEventListener('change', () => {
        applyHoverPref(
          HOVER_CLIPPED_ENDS_KEY,
          'emdHoverClippedEnds',
          hoverClippedEndsInput.checked
        );
      });
      hoverDelayInput.addEventListener('input', () => {
        hoverDelayOut.textContent = delayLabel(
          applyHoverDelay(parseFloat(hoverDelayInput.value))
        );
      });
    }

    const titleEl = document.getElementById('emd-header-title');
    if (titleEl) {
      titleEl.textContent = document.title || 'Event Model Diagram';
    }

    if (!globalListenersBound) {
      globalListenersBound = true;
      document.addEventListener('mousemove', (e) => {
        if (e.clientY > 44) headerDismissedTop = false;
        if (!headerOpen && !headerDismissedTop && e.clientY <= 8) {
          headerOpen = true;
          applyHeaderClasses();
        } else if (headerOpen && !headerPinned && !hasAnyPopoverOpen() && e.clientY > 48) {
          headerOpen = false;
          applyHeaderClasses();
        }
      });
      document.addEventListener('click', (e) => {
        const bar = document.getElementById('emd-header-bar');
        if (bar && bar.contains(e.target)) return;
        if (e.target && e.target.closest && e.target.closest('.emd-popover, .emd-search-bar')) return;
        closePanels(document);
        if (!headerPinned && !historyBarActive) {
          headerOpen = false;
        }
        applyHeaderClasses();
      });
      document.addEventListener('keydown', (e) => {
        const key = (e.key || '').toLowerCase();
        if ((e.ctrlKey || e.metaKey) && key === 'f') {
          if (window.emdSearch && typeof window.emdSearch.open === 'function') {
            e.preventDefault();
            window.emdSearch.open();
          }
          return;
        }
        if (
          e.key === '/' &&
          !e.ctrlKey &&
          !e.metaKey &&
          !e.altKey &&
          !(e.target && (e.target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/i.test(e.target.tagName)))
        ) {
          if (window.emdSearch && typeof window.emdSearch.open === 'function') {
            e.preventDefault();
            window.emdSearch.open();
          }
          return;
        }
        if (e.key === 'Escape') {
          closePanels(document);
          if (window.emdSearch && typeof window.emdSearch.close === 'function') {
            window.emdSearch.close();
          }
          if (!headerPinned && !historyBarActive) {
            headerOpen = false;
          }
          applyHeaderClasses();
        }
      });
    }

    syncSettingsUi();
    applyHeaderClasses();
    sizeLaneColumn();
    window.dispatchEvent(
      new CustomEvent('emd:settings-mounted', {
        detail: {
          pop: document.getElementById('emd-settings-pop'),
          tools: document.getElementById('emd-header-tools'),
          headerBar: document.getElementById('emd-header-bar'),
        },
      })
    );
  }

  window.emdSettings = {
    mount,
    sizeLaneColumn,
    getViewPrefs,
    setViewPrefs,
    getHeaderTools: () => document.getElementById('emd-header-tools'),
    getHeaderBar: () => document.getElementById('emd-header-bar'),
    getHistorySlot: () => document.getElementById('emd-header-history-slot'),
    setHeaderOpen,
    setHeaderPinned,
    setHistoryBarActive,
    closePanels: () => closePanels(document),
    showToast,
  };
  window.emd = Object.assign(window.emd || {}, {
    getViewPrefs,
    setViewPrefs,
    exportAst: (opts) => (window.emdAst ? window.emdAst.download(opts) : ''),
  });

  // Sibling shared scripts: event-sourced builder, AST export, compiler, and module host.
  (function loadSiblings() {
    const src = document.currentScript && document.currentScript.src;
    if (!src) return;
    function inject() {
      if (!window.emdBuilder && !document.querySelector('script[data-emd-builder], script[src*="builder.js"]')) {
        const builderScript = document.createElement('script');
        builderScript.src = new URL('builder.js?v=mod10', src).href;
        builderScript.dataset.emdBuilder = '1';
        document.head.appendChild(builderScript);
      }
      if (!window.emdAst && !document.querySelector('script[data-emd-ast], script[src*="ast.js"]')) {
        const astScript = document.createElement('script');
        astScript.src = new URL('ast.js?v=mod10', src).href;
        astScript.dataset.emdAst = '1';
        document.head.appendChild(astScript);
      }
      if (!window.emdCompile && !document.querySelector('script[data-emd-compile], script[src*="compile.js"]')) {
        const compileScript = document.createElement('script');
        compileScript.src = new URL('compile.js?v=mod10', src).href;
        compileScript.dataset.emdCompile = '1';
        document.head.appendChild(compileScript);
      }
      if (!window.emdModules && !document.querySelector('script[data-emd-modules], script[src*="modules.js"]')) {
        const modScript = document.createElement('script');
        modScript.src = new URL('modules.js?v=mod10', src).href;
        modScript.dataset.emdModules = '1';
        document.head.appendChild(modScript);
      }
    }
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', inject, { once: true });
    } else {
      inject();
    }
  })();

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', mount);
  } else {
    mount();
  }
})();
