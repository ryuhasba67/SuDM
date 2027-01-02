importScripts("detect.js");
chrome.storage.local.get("sudmEnglish").then((prefs) => {
  sudmEnglish = prefs.sudmEnglish === true;
});
const base = "http://127.0.0.1:47821";
const pending = new Map();
const storage = chrome.storage.session;
const key = (id) => "tab-" + id;
async function list(id) {
  return (await storage.get(key(id)))[key(id)] || [];
}
function change(id, fn) {
  const next = (pending.get(id) || Promise.resolve()).then(fn).catch(() => {});
  pending.set(id, next);
  next.finally(() => {
    if (pending.get(id) === next) pending.delete(id);
  });
}
function clearTab(id) {
  change(id, async () => {
    await storage.remove(key(id));
    await chrome.action.setBadgeText({ tabId: id, text: "" });
  });
}
async function excludedTab(id, sites) {
  if (!sites?.length) return false;
  const tab = await chrome.tabs.get(id);
  return sites.includes(siteHost(tab.url));
}
chrome.storage.onChanged.addListener(async (changes, area) => {
  if (area === "local" && changes.sudmEnglish) {
    sudmEnglish = changes.sudmEnglish.newValue === true;
    chrome.contextMenus.update("sudm", { title: sudmText("Tải bằng SuDM", "Download with SuDM") });
  }
  const sites = changes.excludedSites?.newValue;
  if (area !== "local" || !sites?.length) return;
  for (const tab of await chrome.tabs.query({ url: ["http://*/*", "https://*/*"] })) {
    if (sites.includes(siteHost(tab.url))) clearTab(tab.id);
  }
});
chrome.tabs.onRemoved.addListener(clearTab);
chrome.tabs.onUpdated.addListener((id, update) => {
  if (update.url || update.status === "loading") clearTab(id);
});
chrome.webRequest.onHeadersReceived.addListener((d) => {
  if (d.tabId < 0 || d.statusCode < 200 || d.statusCode >= 300 || d.method !== "GET") return;
  const header = (name) => d.responseHeaders?.find((h) => h.name.toLowerCase() === name)?.value || "";
  const mime = header("content-type").split(";")[0].trim().toLowerCase();
  const filename = dispositionFilename(header("content-disposition"));
  const kind = classify(d.url, mime) ||
    (filename && classify("https://file.invalid/" + encodeURIComponent(filename)));
  if (!kind || (kind === "Video" && tiktokTestClip(webUrl(d.url)))) return;
  const size = Number(d.statusCode === 206 ? header("content-range").split("/")[1] : header("content-length")) || 0;
  if (kind === "Ảnh" && size < 30000) return;
  const entry = item(d.url, kind, size, filename, mime);
  if (!entry || entry.url.length > 4096) return;
  change(d.tabId, async () => {
    const { excludedSites } = await chrome.storage.local.get("excludedSites");
    if (await excludedTab(d.tabId, excludedSites)) return;
    let entries = await list(d.tabId);
    const prior = entries.find((e) => e.url === entry.url);
    if (prior && (!entry.filename || prior.filename === entry.filename) && prior.size >= entry.size) return;
    if (prior) {
      if (!entry.filename && prior.filename) entry.name = entry.filename = prior.filename;
      entry.size = Math.max(entry.size, prior.size);
      entries = entries.filter((e) => e !== prior);
    }
    entries.unshift(entry);
    entries = entries.filter((e, i, a) =>
      e.kind !== "Ảnh" || a.slice(0, i).filter((x) => x.kind === "Ảnh").length < 32
    ).slice(0, 65);
    await storage.set({ [key(d.tabId)]: entries });
    const count = entries.filter((e) => e.kind !== "Ảnh").length;
    await chrome.action.setBadgeText({ tabId: d.tabId, text: count ? String(count) : "" });
  });
}, {
  urls: ["http://*/*", "https://*/*"],
  types: ["media", "xmlhttprequest", "image", "other", "main_frame"],
}, ["responseHeaders"]);
function sourcePage(value) {
  const url = webUrl(value);
  if (!url) return;
  url.search = "";
  url.hash = "";
  if (url.href.length <= 2048) return url.href;
}
async function send(request, token, tabId, probe = false, page) {
  try {
    token = token || (await chrome.storage.local.get("token")).token;
    if (!token) return { ok: false, pairing: true, message: sudmText("Sao chép mã từ mục Tiện ích trình duyệt trong SuDM.", "Copy the code from Browser extension in SuDM.") };
    const headers = { "X-SuDM-Token": token, "X-SuDM-Version": chrome.runtime.getManifest().version };
    const opts = {
      headers,
      redirect: "error",
      credentials: "omit",
      cache: "no-store",
    };
    if (request) {
      if (tabId != null && request.kind === "Trang" && videoSite(webUrl(request.url)) === "douyin") {
        const output = request.output;
        const url = videoLink(webUrl(request.url));
        request = url && await chrome.tabs.sendMessage(tabId, { action: "douyinVideo", url }, { frameId: 0 })
          .catch(() => null);
        if (!request || request.kind === "Trang") return { ok: false, message: sudmText("Chọn nguồn video trong tab Douyin đang phát", "Select a video source in the active Douyin tab") };
        if (output) request = { ...request, output, mode: "media" };
      }
      const entries = [].concat(request);
      if (!entries.length || entries.length > 128) return { ok: false, message: sudmText("Chọn từ 1 đến 128 tệp", "Select 1 to 128 files") };
      if (!entries.some((e) => webUrl(e?.url))) return { ok: false, message: sudmText("Liên kết không hợp lệ", "Invalid link") };
      headers["Content-Type"] = "application/json";
      opts.method = "POST";
      // Keep the position and name for the batch report. Never forward an unsafe URL.
      const items = entries.map((entry) => !webUrl(entry?.url) ? {
        url: "", filename: leaf(entry?.filename || entry?.name),
      } : {
        url: entry.url,
        source_page: probe ? undefined : sourcePage(page),
        mode: entry.mode,
        output: entry.output,
        filename: entry.filename,
        mime: entry.mime,
        size: entry.mode === "direct" && Number.isSafeInteger(entry.size) && entry.size > 0 ? entry.size : 0,
      });
      opts.body = JSON.stringify(items.length === 1 ? items[0] : items);
    }
    if (probe) {
      opts.signal = AbortSignal.timeout(24000);
      const response = await fetch(base + "/formats", opts);
      if (response.status === 400) return { ok: false, message: sudmText("Cần SuDM từ 0.2.16 để chọn chất lượng.", "Quality selection requires SuDM 0.2.16 or later.") };
      if (response.status !== 200) return { ok: false, message: (await response.text()).slice(0, 120) };
      return { ok: true, ...(await response.json()), source: request };
    }
    opts.signal = AbortSignal.timeout(4500);
    const response = await fetch(base + (request ? "/prompt" : "/status"), opts);
    if (Array.isArray(request) && response.status === 400) {
      return { ok: false, message: sudmText("Cập nhật SuDM trên máy tính để tải nhiều tệp cùng lúc", "Update the SuDM desktop app to download multiple files.") };
    }
    return {
      ok: request ? response.status === 202 : response.ok,
      language: !request && response.ok ? response.headers?.get("Content-Language") : undefined,
      pairing: response.status === 403,
      message: (await response.text()).slice(0, 120),
    };
  } catch {
    return { ok: false, offline: true, message: sudmText("Hãy mở Su Download Manager trên máy tính rồi thử lại.", "Open Su Download Manager on your PC and try again.") };
  }
}
function browserExport(u, name, mime) {
  // Keep the browser's authenticated request for generated reports and exports.
  if (/(?:^|[/_-])exports?(?:[/_.-]|$)/i.test(u.pathname) ||
    [...u.searchParams.keys()].some((k) => /^export(?:[_-]|$)/i.test(k))) return true;
  const suffix = /\.(?:xlsx?|xlsm|ods|csv|tsv|docx?|pptx?|pdf|rtf|odt)$/i;
  const document = suffix.test(name) ||
    /spreadsheet|ms-excel|officedocument|text\/csv|application\/pdf/i.test(mime);
  return document && !suffix.test(u.pathname.replace(/\/$/, ""));
}
// A trusted link click can precede a download with no referrer. Never bypass
// another URL merely because its download started around the same time.
const bypass = new Map();
function linkKey(value) {
  const url = webUrl(value);
  if (!url) return;
  url.hash = "";
  return url.href;
}
function rememberLink(value) {
  const url = linkKey(value);
  if (!url) return;
  const expires = Date.now() + 15000;
  bypass.set(url, expires);
  setTimeout(() => {
    if (bypass.get(url) === expires) bypass.delete(url);
  }, 15000);
}
function automatic(entry, prefs) {
  const name = entry.name.toLowerCase();
  const matches = (rules) => suffixes(rules).some((suffix) => name.endsWith("." + suffix));
  if (matches(prefs.skipTypes)) return false;
  if (matches(prefs.forceTypes)) return true;
  return !(entry.size > 0 && entry.size < prefs.minMB * 1048576);
}
// This path is reachable only from Chrome's actual download event. The desktop
// can acknowledge the file, but cannot supply another URL or request headers.
async function browserFile(url, probe, signal) {
  const response = await fetch(url, {
    credentials: "include", redirect: "error", cache: "no-store", signal,
    headers: probe ? { Range: "bytes=0-1" } : {},
  });
  const type = response.headers.get("content-type") || "";
  const length = response.headers.get("content-length");
  const range = response.headers.get("content-range")?.match(/^bytes 0-([01])\/(\d+)$/);
  let size = response.status === 200 && !response.headers.has("content-range") ? Number(length) : 0;
  if (probe && response.status === 206 && range) {
    const count = Number(range[1]) + 1;
    const total = Number(range[2]);
    if (count === Math.min(2, total) && (length === null || Number(length) === count)) size = total;
  }
  const encoding = response.headers.get("content-encoding");
  const valid = response.body && !response.redirected && !/html|mpegurl|dash\+xml|json/i.test(type)
    && (!encoding || encoding === "identity") && Number.isSafeInteger(size) && size > 0;
  if (probe || !valid) await response.body?.cancel();
  return valid ? { size, reader: probe ? undefined : response.body.getReader() } : null;
}
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
// Request one chunk at a time, so a slow desktop never buffers a complete video in the extension.
async function tabFile(tab, url, probe, signal) {
  const port = chrome.tabs.connect(tab.id, { name: "sudm-tiktok", frameId: 0 });
  let pendingRead, closed = false;
  function close() {
    if (closed) return;
    closed = true;
    pendingRead?.reject(Error());
    port.disconnect();
  }
  signal.addEventListener("abort", close, { once: true });
  port.onDisconnect.addListener(close);
  port.onMessage.addListener((msg) => pendingRead.resolve(msg));
  function request(msg) {
    if (closed) throw Error();
    pendingRead = Promise.withResolvers();
    port.postMessage(msg);
    return pendingRead.promise;
  }
  const { size } = await request({ url, probe, path: new URL(tab.url).pathname });
  if (probe) close();
  async function read() {
    const { done, bytes } = await request({});
    return done ? { done } : { value: Uint8Array.fromBase64(bytes) };
  }
  return { size, reader: { read } };
}
async function relayFile(url, size, token, session, tab) {
  const headers = { "X-SuDM-Token": token, "X-SuDM-Session": session };
  const local = (action, body) => fetch(base + "/browser/" + action, {
    method: "POST", headers, body, redirect: "error", credentials: "omit", cache: "no-store",
    signal: AbortSignal.timeout(5000),
  });
  const origin = new URL(tab?.url || url).origin;
  const check = async () => {
    const prefs = await chrome.storage.local.get(["token", "sessionOrigins", "excludedSites"]);
    if (prefs.token !== token || !prefs.sessionOrigins?.includes(origin)
      || prefs.excludedSites?.includes(siteHost(url)) || prefs.excludedSites?.includes(siteHost(origin))) throw Error();
  };
  // Recheck the pairing and per-site opt-in while waiting for a queue slot.
  // A resumed job gets a fresh attempt ID and restarts at byte zero.
  let idle = 0;
  for (;;) {
    await check();
    const status = await local("poll");
    if (status.status === 200) {
      const attempt = await status.text();
      if (attempt !== headers["X-SuDM-Attempt"]) {
        headers["X-SuDM-Attempt"] = attempt;
        await uploadFile(url, size, local, headers, check, tab);
        idle = 0;
      }
    } else if (status.status !== 202) return;
    await delay(++idle < 20 ? 750 : 5000);
  }
}
async function uploadFile(url, size, local, headers, check, tab) {
  const abort = new AbortController();
  let offset = 0;
  let timer;
  const timeout = () => setTimeout(() => abort.abort(), 25000);
  try {
    let checked = Date.now();
    timer = timeout();
    const file = tab ? await tabFile(tab, url, false, abort.signal) : await browserFile(url, false, abort.signal);
    clearTimeout(timer);
    if (file?.size !== size) throw Error();
    const sendChunk = async (action, bytes) => {
      headers["X-SuDM-Offset"] = String(offset);
      for (;;) {
        if (Date.now() - checked > 10000) {
          await check();
          checked = Date.now();
        }
        const result = await local(action, bytes);
        if (result.status === 200) return;
        if (result.status !== 429) throw Error();
        await delay(100);
      }
    };
    const reader = file.reader;
    for (;;) {
      timer = timeout();
      const { done, value } = await reader.read();
      clearTimeout(timer);
      if (done) break;
      if (offset + value.length > size) throw Error();
      for (let i = 0; i < value.length; i += 524288) {
        const bytes = value.subarray(i, i + 524288);
        await sendChunk("data", bytes);
        offset += bytes.length;
      }
    }
    if (offset !== size) throw Error();
    await sendChunk("end");
  } catch {
    headers["X-SuDM-Offset"] = String(offset);
    await local("fail").catch(() => {});
  } finally {
    clearTimeout(timer);
    abort.abort();
  }
}
async function sessionDownload(entry, download, token, tab) {
  const url = webUrl(entry.url);
  if (entry.mode !== "direct" || url.protocol !== "https:") return false;
  if (tab) {
    if (!tiktokMedia(url) || tab.incognito || webUrl(tab.url)?.origin !== "https://www.tiktok.com") return false;
  } else if (url.search || webUrl(download.url)?.origin !== url.origin) return false;
  const signal = AbortSignal.timeout(4500);
  const probe = tab ? await tabFile(tab, url.href, true, signal) : await browserFile(url.href, true, signal);
  if (!probe || (download.totalBytes > 0 && probe.size !== download.totalBytes)) return false;
  const filename = entry.filename || (tab ? leaf((entry.caption || "TikTok").replace(/[\\/:*?"<>|]/g, " ") + ".mp4") : entry.name);
  const response = await fetch(base + "/browser/prompt", {
    method: "POST", redirect: "error", credentials: "omit", cache: "no-store", signal,
    headers: { "X-SuDM-Token": token, "X-SuDM-Version": chrome.runtime.getManifest().version,
      "Content-Type": "application/json" },
    body: JSON.stringify({ url: tab ? url.origin + url.pathname : url.href, source_page: sourcePage(download.referrer),
      mode: "direct", filename, mime: entry.mime, size: probe.size }),
  });
  if (response.status !== 202) return false;
  const session = await response.text();
  if (!/^[a-f0-9]{32}$/.test(session)) return false;
  relayFile(url.href, probe.size, token, session, tab).catch(() => {});
  return true;
}
async function takeOver(download) {
  const url = webUrl(download.finalUrl || download.url)?.href;
  if (
    !url || download.incognito || download.byExtensionId || download.paused ||
    download.state !== "in_progress" || (download.danger && download.danger !== "safe")
  ) return;
  const prefs = await chrome.storage.local.get(["token", "intercept", "minMB", "skipTypes", "forceTypes", "excludedSites", "sessionOrigins"]);
  const { token, intercept, excludedSites } = prefs;
  for (const key of [download.url, download.finalUrl].map(linkKey)) {
    const expires = bypass.get(key);
    if (bypass.delete(key) && expires > Date.now()) return;
  }
  if (!token || intercept === false || [download.referrer, download.url, download.finalUrl]
    .some((u) => excludedSites?.includes(siteHost(u)))) return;
  const name = leaf(download.filename);
  if ([download.url, download.finalUrl].map(webUrl).some((u) => u && browserExport(u, name, download.mime))) return;
  const entry = item(url, classify(url, download.mime), download.totalBytes, name, download.mime);
  {
    // DownloadItem has no tabId. Only enrich existing exact URL matches.
    const cache = await storage.get(null);
    for (const [k, entries] of Object.entries(cache)) {
      if (!k.startsWith("tab-") || !Array.isArray(entries) || !entries.some((e) => e.url === url)) continue;
      const stored = entries.find((e) => e.url === url);
      if (!(entry.size > 0)) entry.size = stored.size;
      if (stored.filename) {
        entry.filename = stored.filename;
        entry.name = stored.filename;
      }
      if (!name || stored.filename) continue;
      const id = Number(k.slice(4));
      change(id, async () => {
        const items = await list(id);
        const match = items.find((e) => e.url === url);
        if (match && !match.filename) {
          match.name = match.filename = name;
          await storage.set({ [k]: items });
        }
      });
    }
  }
  if (!automatic(entry, prefs)) return;
  if (prefs.sessionOrigins?.includes(new URL(url).origin)) return sessionDownload(entry, download, token);
  if (prefs.sessionOrigins?.includes(webUrl(download.referrer)?.origin) ||
    prefs.sessionOrigins?.includes(webUrl(download.url)?.origin)) return false;
  return (await send(entry, token, undefined, false, download.referrer)).ok;
}
// Hold filename selection while the local app acknowledges the pre-filled dialog.
// Always release Chrome on missing pairing, offline app or unsupported download.
chrome.downloads.onDeterminingFilename.addListener((download, suggest) => {
  takeOver(download).catch(() => false).then(async (accepted) => {
    // Chrome requires a live, in-progress ID when responding to the filename event.
    suggest();
    if (!accepted) return;
    await chrome.downloads.cancel(download.id);
    await chrome.downloads.erase({ id: download.id, state: "interrupted" });
  }).catch(() => { /* The user may have cancelled or removed the item. */ });
  return true;
});
chrome.runtime.onMessage.addListener((msg, sender, respond) => {
  if (sender.id !== chrome.runtime.id) return;
  if (msg.action === "browserLink" && sender.tab) {
    rememberLink(msg.url);
    respond(true);
    return;
  }
  if (msg.action === "frameHover" || msg.action === "frameLeave") {
    if (!(sender.frameId > 0) || sender.tab?.id == null) return;
    // Only the main document in this tab can host a button outside an embedded player.
    chrome.tabs.sendMessage(sender.tab.id, { ...msg, originFrame: sender.frameId }, { frameId: 0 })
      .then(respond, () => respond(false));
    return true;
  }
  // When the extension popup is itself hosted in a tab, it still targets the scanned page.
  const sourceTab = sender.url === "chrome-extension://" + chrome.runtime.id + "/popup.html" ? undefined : sender.tab;
  const tabId = sourceTab?.id ?? msg.tabId;
  if (msg.action === "list") {
    list(tabId).then(respond);
    return true;
  }
  if (["send", "check", "formats"].includes(msg.action)) {
    (async () => {
      if (msg.action === "check") return send(null, msg.token);
      const { excludedSites, sessionOrigins, token } = await chrome.storage.local.get(["excludedSites", "sessionOrigins", "token"]);
      if (await excludedTab(tabId, excludedSites)) {
        return { ok: false, message: sudmText("SuDM đang tắt trên trang này", "SuDM is turned off for this site") };
      }
      const entries = msg.entries || [msg.entry];
      if (msg.action === "formats" && (entries.length !== 1 || !webUrl(entries[0]?.url))) {
        return { ok: false, message: sudmText("Chọn một nguồn video hoặc âm thanh", "Select a video or audio source") };
      }
      if (!Array.isArray(entries) || (entries.length === 1 && !entries[0])) return { ok: false, message: sudmText("Thiếu nguồn tải", "Missing download source") };
      const cache = sourceTab ? await list(tabId) : [];
      const items = entries.map((entry) => {
        const cached = entry?.mode === "direct" && cache.find((e) => e.url === entry.url);
        return cached ? { ...entry, filename: entry.filename || cached.filename,
          mime: entry.mime || cached.mime, size: entry.size || cached.size } : entry;
      });
      const page = sourceTab?.url || msg.sourcePage;
      const origin = webUrl(page)?.origin;
      const video = items[0];
      if (msg.action === "send" && items.length === 1 && video?.kind === "Video" && video.mode === "direct" &&
        tiktokMedia(webUrl(video.url)) && origin === "https://www.tiktok.com" && sessionOrigins?.includes(origin) && token) {
        const tab = await chrome.tabs.get(tabId);
        if (sourcePage(tab.url) === sourcePage(page) && !excludedSites?.includes(siteHost(video.url)) &&
          await sessionDownload(video, {referrer:page, totalBytes:video.size}, token, tab).catch(() => false)) {
          return {ok:true};
        }
        return {ok:false, message:sudmText("Không chuyển được video. Giữ tab TikTok mở, phát lại và quét lại.",
          "Cannot transfer video. Keep TikTok open, play again and rescan.")};
      }
      return send(items.length === 1 ? items[0] : items, msg.token, sourceTab ? undefined : msg.tabId,
        msg.action === "formats", page);
    })().then(respond, () => respond({ ok: false, message: sudmText("Không đọc được danh sách nguồn", "Could not read the source list") }));
    return true;
  }
});
chrome.runtime.onInstalled.addListener(() => {
  // Existing tabs don't rerun declarative content scripts after an extension update.
  chrome.tabs.query({ url: ["http://*/*", "https://*/*"] }).then((tabs) => {
    for (const tab of tabs) {
      if (tab.discarded || tab.incognito || !tab.id) continue;
      chrome.scripting.executeScript({
        target: { tabId: tab.id, allFrames: true },
        files: ["detect.js", "overlay.js"],
      }).catch(() => {});
    }
  });
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create({
      id: "sudm",
      title: sudmText("Tải bằng SuDM", "Download with SuDM"),
      contexts: ["video", "audio", "image", "link"],
    });
  });
  chrome.action.setBadgeBackgroundColor({ color: "#e6b97a" });
});
chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId !== "sudm") return;
  const { excludedSites } = await chrome.storage.local.get("excludedSites");
  if (excludedSites?.includes(siteHost(tab.url || info.pageUrl))) return;
  const url = webUrl(info.srcUrl)?.href || info.linkUrl || info.pageUrl;
  const result = await send(item(url, social(url) || url === info.pageUrl ? "Trang" : classify(url)), null, tab.id, false, info.pageUrl);
  await chrome.action.setBadgeText({ tabId: tab.id, text: result.ok ? "✓" : "!" });
  await chrome.action.setTitle({ tabId: tab.id, title: result.message });
});
