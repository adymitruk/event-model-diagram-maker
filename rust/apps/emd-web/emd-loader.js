/**
 * Shared EMD payload encoder/decoder for eventmodeling.ai and /emd/.
 * Supports:
 *   - Raw EMD.md Markdown (via window.emdCompile / diagram/compile.js)
 *   - Events / History JSON ([...], { events }, { heads })
 *   - Standalone .emd.html (<script id="emd-events">)
 *   - URL hash / query payloads: #emd-gz=, #events-gz=, #emd=, #events=, ?url=
 *
 * Dual-mode: browser global (`window.emdLoader`) and Node.js (`module.exports`).
 */
(function (rootScope) {
  function resolveCompileApi(explicit) {
    if (explicit && typeof explicit.emdToEvents === "function") return explicit;
    if (typeof window !== "undefined" && window.emdCompile && typeof window.emdCompile.emdToEvents === "function") {
      return window.emdCompile;
    }
    if (rootScope && rootScope.emdCompile && typeof rootScope.emdCompile.emdToEvents === "function") {
      return rootScope.emdCompile;
    }
    if (typeof require === "function") {
      return require("../../../diagram/compile.js");
    }
    throw new Error("EMD compiler (compile.js) is not loaded");
  }

  function bytesToBase64Url(bytes) {
    let b64;
    if (typeof Buffer !== "undefined" && Buffer.from) {
      b64 = Buffer.from(bytes).toString("base64");
    } else {
      let binary = "";
      const chunk = 0x8000;
      for (let i = 0; i < bytes.length; i += chunk) {
        const sub = bytes.subarray(i, Math.min(i + chunk, bytes.length));
        binary += String.fromCharCode.apply(null, sub);
      }
      b64 = btoa(binary);
    }
    return b64.replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
  }

  function base64UrlToBytes(input) {
    const cleaned = String(input || "")
      .trim()
      .replace(/-/g, "+")
      .replace(/_/g, "/")
      .replace(/\s+/g, "");
    if (!cleaned) return new Uint8Array(0);
    const padLen = (4 - (cleaned.length % 4)) % 4;
    const padded = cleaned + "=".repeat(padLen);
    if (typeof Buffer !== "undefined" && Buffer.from) {
      return new Uint8Array(Buffer.from(padded, "base64"));
    }
    const binary = atob(padded);
    const out = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i += 1) {
      out[i] = binary.charCodeAt(i);
    }
    return out;
  }

  async function runStreamTransform(bytes, StreamCtor) {
    const stream = new StreamCtor("gzip");
    const reader = stream.readable.getReader();
    const writer = stream.writable.getWriter();
    const writePromise = writer.write(bytes).then(() => writer.close());
    const readAll = async () => {
      const chunks = [];
      let total = 0;
      for (;;) {
        const { value, done } = await reader.read();
        if (done) break;
        if (value && value.byteLength) {
          chunks.push(value);
          total += value.byteLength;
        }
      }
      const out = new Uint8Array(total);
      let offset = 0;
      for (const c of chunks) {
        out.set(c, offset);
        offset += c.byteLength;
      }
      return out;
    };
    try {
      const [, out] = await Promise.all([writePromise, readAll()]);
      return out;
    } catch (err) {
      const detail = err && err.message ? err.message : String(err);
      throw new Error(`Invalid or corrupted gzip EMD payload (${detail})`);
    }
  }

  async function gzipBytes(bytes) {
    if (typeof CompressionStream !== "undefined") {
      return await runStreamTransform(bytes, CompressionStream);
    }
    if (typeof require === "function") {
      const zlib = require("node:zlib");
      return new Uint8Array(zlib.gzipSync(bytes));
    }
    throw new Error("Browser does not support gzip CompressionStream");
  }

  async function gunzipBytes(bytes) {
    if (typeof DecompressionStream !== "undefined") {
      return await runStreamTransform(bytes, DecompressionStream);
    }
    if (typeof require === "function") {
      const zlib = require("node:zlib");
      return new Uint8Array(zlib.gunzipSync(bytes));
    }
    throw new Error("Browser does not support gzip DecompressionStream");
  }

  function utf8ToBytes(text) {
    return new TextEncoder().encode(String(text || ""));
  }

  function bytesToUtf8(bytes) {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  }

  function titleFromParsedJson(parsed) {
    if (!parsed) return "";
    if (typeof parsed === "object" && !Array.isArray(parsed) && typeof parsed.title === "string") {
      return parsed.title.trim();
    }
    const resolveHeadsEvents = (headsObj, headId) => {
      if (Array.isArray(headsObj)) {
        const active = headId ? headsObj.find((h) => h && h.id === headId) : null;
        const head = active || headsObj[0];
        return head && Array.isArray(head.events) ? head.events : [];
      }
      if (headsObj && typeof headsObj === "object") {
        const key = headId && headsObj[headId] ? headId : Object.keys(headsObj)[0];
        const head = key ? headsObj[key] : null;
        return head && Array.isArray(head.events) ? head.events : [];
      }
      return [];
    };
    const events = Array.isArray(parsed)
      ? parsed
      : Array.isArray(parsed.events)
        ? parsed.events
        : parsed.history && typeof parsed.history === "object" && parsed.history.heads
          ? resolveHeadsEvents(parsed.history.heads, parsed.history.head_id || parsed.history.activeHead)
          : parsed.heads
            ? resolveHeadsEvents(parsed.heads, parsed.activeHead || parsed.head_id)
            : [];
    for (let i = 0; i < events.length; i += 1) {
      const ev = events[i];
      if (ev && ev.type === "BoardTitleSet" && typeof ev.title === "string") {
        return ev.title.trim();
      }
    }
    return "";
  }

  function isValidBoardJson(parsed) {
    if (Array.isArray(parsed)) return true;
    if (!parsed || typeof parsed !== "object") return false;
    if (Array.isArray(parsed.events)) return true;
    if (Array.isArray(parsed.heads) || (parsed.heads && typeof parsed.heads === "object")) return true;
    if (
      parsed.history &&
      typeof parsed.history === "object" &&
      (Array.isArray(parsed.history.heads) || (parsed.history.heads && typeof parsed.history.heads === "object"))
    ) {
      return true;
    }
    return false;
  }

  function parseEmdInput(rawText, compileApi) {
    const cleaned = String(rawText || "").replace(/^\uFEFF/, "").trim();
    if (!cleaned) {
      throw new Error("Empty EMD input");
    }

    if (cleaned.startsWith("[") || cleaned.startsWith("{")) {
      const parsed = JSON.parse(cleaned);
      if (!isValidBoardJson(parsed)) {
        throw new Error("Unsupported JSON board format (expected events array or v2 history JSON)");
      }
      return {
        json: JSON.stringify(parsed),
        format: "events",
        title: titleFromParsedJson(parsed),
      };
    }

    const htmlMatch = cleaned.match(/<script[^>]*\bid=["']emd-events["'][^>]*>([\s\S]*?)<\/script>/i);
    if (htmlMatch) {
      const parsed = JSON.parse(htmlMatch[1].trim());
      if (!isValidBoardJson(parsed)) {
        throw new Error("Embedded #emd-events JSON in HTML is invalid");
      }
      return {
        json: JSON.stringify(parsed),
        format: "html",
        title: titleFromParsedJson(parsed),
      };
    }

    const compiler = resolveCompileApi(compileApi);
    const events = compiler.emdToEvents(cleaned);
    if (!Array.isArray(events) || events.length === 0) {
      throw new Error("Could not parse any Event Model elements from Markdown input");
    }
    return {
      json: JSON.stringify(events),
      format: "emd",
      title: titleFromParsedJson(events),
    };
  }

  async function encodeEmdGzHash(markdown) {
    const gz = await gzipBytes(utf8ToBytes(String(markdown || "")));
    return `#emd-gz=${bytesToBase64Url(gz)}`;
  }

  async function encodeEventsGzHash(jsonText) {
    const gz = await gzipBytes(utf8ToBytes(String(jsonText || "")));
    return `#events-gz=${bytesToBase64Url(gz)}`;
  }

  function decodeRawOrBase64Url(raw, looksPlainFn) {
    const s = String(raw || "");
    if (looksPlainFn(s)) return s;
    try {
      const decoded = bytesToUtf8(base64UrlToBytes(s));
      if (decoded.trim()) return decoded;
    } catch (_) {}
    return s;
  }

  async function decodePayloadFromLocation(loc, opts) {
    const options = opts || {};
    const hash = String((loc && loc.hash) || "");
    const search = String((loc && loc.search) || "");
    const hashParams = new URLSearchParams(hash.startsWith("#") ? hash.slice(1) : hash);
    const searchParams = new URLSearchParams(search.startsWith("?") ? search.slice(1) : search);
    const getParam = (k) => {
      const hv = hashParams.get(k);
      if (hv !== null && hv !== "") return hv;
      const sv = searchParams.get(k);
      if (sv !== null && sv !== "") return sv;
      return null;
    };

    const customLabel = getParam("label");
    const emdGz = getParam("emd-gz") || getParam("emd_gz");
    if (emdGz) {
      const md = bytesToUtf8(await gunzipBytes(base64UrlToBytes(emdGz)));
      const parsed = parseEmdInput(md, options.compileApi);
      return {
        ...parsed,
        source: "hash:emd-gz",
        rawText: md,
        label: customLabel || parsed.title || "EMD link",
      };
    }

    const eventsGz = getParam("events-gz") || getParam("events_gz");
    if (eventsGz) {
      const jsonText = bytesToUtf8(await gunzipBytes(base64UrlToBytes(eventsGz)));
      const parsed = parseEmdInput(jsonText, options.compileApi);
      return {
        ...parsed,
        source: "hash:events-gz",
        rawText: jsonText,
        label: customLabel || parsed.title || "Events link",
      };
    }

    const emdRaw = getParam("emd");
    if (emdRaw) {
      const md = decodeRawOrBase64Url(emdRaw, (s) => /(^|\n)\s*#\s+EMD:|^\s*#|\*\*USRs:/i.test(s));
      const parsed = parseEmdInput(md, options.compileApi);
      return {
        ...parsed,
        source: "hash:emd",
        rawText: md,
        label: customLabel || parsed.title || "EMD link",
      };
    }

    const eventsRaw = getParam("events");
    if (eventsRaw) {
      const jsonText = decodeRawOrBase64Url(eventsRaw, (s) => {
        const t = s.trim();
        return t.startsWith("[") || t.startsWith("{");
      });
      const parsed = parseEmdInput(jsonText, options.compileApi);
      return {
        ...parsed,
        source: "hash:events",
        rawText: jsonText,
        label: customLabel || parsed.title || "Events link",
      };
    }

    const remoteUrl = getParam("url");
    if (remoteUrl) {
      const trimmedUrl = remoteUrl.trim();
      const baseHref = (loc && loc.href) || "http://localhost/";
      const resolved = new URL(trimmedUrl, baseHref);
      if (!["http:", "https:"].includes(resolved.protocol)) {
        throw new Error(`Unsupported URL protocol "${resolved.protocol}" for ?url= (only http and https are allowed)`);
      }
      const fetchFn = options.fetchImpl || (typeof fetch === "function" ? fetch.bind(globalThis) : null);
      if (!fetchFn) {
        throw new Error("fetch() is unavailable in this environment");
      }
      let resp;
      try {
        resp = await fetchFn(resolved.href, { cache: "no-cache" });
      } catch (err) {
        const msg = err && err.message ? err.message : String(err);
        throw new Error(
          `Could not fetch EMD from ${resolved.href}: ${msg}. If loading from another origin or local server, enable Access-Control-Allow-Origin: * or encode the file into #emd-gz=.`
        );
      }
      if (!resp.ok) {
        throw new Error(`HTTP ${resp.status} loading EMD from ${resolved.href}`);
      }
      const text = await resp.text();
      const parsed = parseEmdInput(text, options.compileApi);
      const filePart = decodeURIComponent(resolved.pathname.split("/").filter(Boolean).pop() || "");
      return {
        ...parsed,
        source: `url:${resolved.href}`,
        rawText: text,
        label: customLabel || parsed.title || filePart || resolved.hostname,
      };
    }

    return null;
  }

  function installTouchPinchZoom(onPinchZoom, shouldIgnoreTouch) {
    if (typeof window === "undefined" || typeof onPinchZoom !== "function") {
      return () => {};
    }
    let activePinch = null;
    const measure = (touches) => {
      const a = touches[0];
      const b = touches[1];
      const dx = b.clientX - a.clientX;
      const dy = b.clientY - a.clientY;
      return {
        dist: Math.hypot(dx, dy),
        midX: (a.clientX + b.clientX) * 0.5,
        midY: (a.clientY + b.clientY) * 0.5,
      };
    };
    const onStart = (ev) => {
      if (typeof shouldIgnoreTouch === "function" && shouldIgnoreTouch(ev.target, ev)) {
        activePinch = null;
        return;
      }
      if (ev.touches && ev.touches.length === 2) {
        activePinch = measure(ev.touches);
        if (ev.cancelable) ev.preventDefault();
      } else {
        activePinch = null;
      }
    };
    const onMove = (ev) => {
      if (!ev.touches || ev.touches.length !== 2) {
        activePinch = null;
        return;
      }
      if (typeof shouldIgnoreTouch === "function" && shouldIgnoreTouch(ev.target, ev)) {
        return;
      }
      if (ev.cancelable) ev.preventDefault();
      const cur = measure(ev.touches);
      if (!activePinch || activePinch.dist < 8 || cur.dist < 8) {
        activePinch = cur;
        return;
      }
      const factor = cur.dist / activePinch.dist;
      const panDx = activePinch.midX - cur.midX;
      const panDy = activePinch.midY - cur.midY;
      activePinch = cur;
      if (Number.isFinite(factor) && factor > 0.2 && factor < 5.0) {
        onPinchZoom(factor, cur.midX, cur.midY, panDx, panDy);
      }
    };
    const onEnd = (ev) => {
      if (!ev.touches || ev.touches.length < 2) {
        activePinch = null;
      }
    };
    window.addEventListener("touchstart", onStart, { capture: true, passive: false });
    window.addEventListener("touchmove", onMove, { capture: true, passive: false });
    window.addEventListener("touchend", onEnd, { capture: true, passive: true });
    window.addEventListener("touchcancel", onEnd, { capture: true, passive: true });
    return () => {
      window.removeEventListener("touchstart", onStart, { capture: true });
      window.removeEventListener("touchmove", onMove, { capture: true });
      window.removeEventListener("touchend", onEnd, { capture: true });
      window.removeEventListener("touchcancel", onEnd, { capture: true });
    };
  }

  const api = {
    bytesToBase64Url,
    base64UrlToBytes,
    gzipBytes,
    gunzipBytes,
    parseEmdInput,
    encodeEmdGzHash,
    encodeEventsGzHash,
    decodePayloadFromLocation,
    installTouchPinchZoom,
  };

  if (typeof window !== "undefined") {
    window.emdLoader = api;
  }
  if (typeof module !== "undefined" && module.exports) {
    module.exports = api;
  }
})(typeof globalThis !== "undefined" ? globalThis : this);
