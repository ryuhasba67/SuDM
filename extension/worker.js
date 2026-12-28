importScripts("detect.js");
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
  if (!kind) return;
  const size = Number(d.statusCode === 206 ? header("content-range").split("/")[1] : header("content-length")) || 0;
  if (kind === "Ảnh" && size < 30000) return;
  const entry = item(d.url, kind, size, filename, mime);
  if (!entry || entry.url.length > 4096) return;
  change(d.tabId, async () => {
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
async function send(request, token, tabId) {
  try {
    token = token || (await chrome.storage.local.get("token")).token;
    if (!token) return { ok: false, message: "Mở tiện ích để ghép nối SuDM" };
    const headers = { "X-SuDM-Token": token, "X-SuDM-Version": chrome.runtime.getManifest().version };
    const opts = {
      headers,
      redirect: "error",
      credentials: "omit",
      cache: "no-store",
    };
    if (request) {
      if (tabId != null && request.kind === "Trang" && videoSite(webUrl(request.url)) === "douyin") {
        const url = videoLink(webUrl(request.url));
        request = url && await chrome.tabs.sendMessage(tabId, { action: "douyinVideo", url }, { frameId: 0 })
          .catch(() => null);
        if (!request || request.kind === "Trang") return { ok: false, message: "Chọn nguồn video trong tab Douyin đang phát" };
      }
      const entries = [].concat(request);
      if (!entries.length || entries.length > 128) return { ok: false, message: "Chọn từ 1 đến 128 tệp" };
      if (!entries.some((e) => webUrl(e?.url))) return { ok: false, message: "Liên kết không hợp lệ" };
      headers["Content-Type"] = "application/json";
      opts.method = "POST";
      // Keep the position and name for the batch report. Never forward an unsafe URL.
      const items = entries.map((entry) => !webUrl(entry?.url) ? {
        url: "", filename: leaf(entry?.filename || entry?.name),
      } : {
        url: entry.url,
        mode: entry.mode,
        filename: entry.filename,
        mime: entry.mime,
        size: entry.mode === "direct" && Number.isSafeInteger(entry.size) && entry.size > 0 ? entry.size : 0,
      });
      opts.body = JSON.stringify(items.length === 1 ? items[0] : items);
    }
    opts.signal = AbortSignal.timeout(4500);
    const response = await fetch(base + (request ? "/prompt" : "/status"), opts);
    if (Array.isArray(request) && response.status === 400) {
      return { ok: false, message: "Cập nhật SuDM trên máy tính để tải nhiều tệp cùng lúc" };
    }
    return {
      ok: request ? response.status === 202 : response.ok,
      message: (await response.text()).slice(0, 120),
    };
  } catch {
    return { ok: false, message: "Hãy mở Su Download Manager trên máy tính" };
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
async function takeOver(download) {
  const url = webUrl(download.finalUrl || download.url)?.href;
  if (
    !url || download.incognito || download.byExtensionId || download.paused ||
    download.state !== "in_progress" || (download.danger && download.danger !== "safe")
  ) return;
  const { token, intercept } = await chrome.storage.local.get(["token", "intercept"]);
  if (!token || intercept === false) return;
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
  return (await send(entry, token)).ok;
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
  if (msg.action === "frameHover" || msg.action === "frameLeave") {
    if (!(sender.frameId > 0) || sender.tab?.id == null) return;
    // Only the main document in this tab can host a button outside an embedded player.
    chrome.tabs.sendMessage(sender.tab.id, { ...msg, originFrame: sender.frameId }, { frameId: 0 })
      .then(respond, () => respond(false));
    return true;
  }
  if (msg.action === "list") {
    list(sender.tab?.id ?? msg.tabId).then(respond);
    return true;
  }
  if (msg.action === "send" || msg.action === "check") {
    (async () => {
      if (msg.action === "check") return send(null, msg.token);
      const entries = msg.entries || [msg.entry];
      if (!Array.isArray(entries) || (entries.length === 1 && !entries[0])) return { ok: false, message: "Thiếu nguồn tải" };
      const cache = sender.tab ? await list(sender.tab.id) : [];
      const items = entries.map((entry) => {
        const cached = entry?.mode === "direct" && cache.find((e) => e.url === entry.url);
        return cached ? { ...entry, filename: entry.filename || cached.filename,
          mime: entry.mime || cached.mime, size: entry.size || cached.size } : entry;
      });
      return send(items.length === 1 ? items[0] : items, msg.token, sender.tab ? undefined : msg.tabId);
    })().then(respond, () => respond({ ok: false, message: "Không đọc được danh sách nguồn" }));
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
      title: "Tải bằng SuDM",
      contexts: ["video", "audio", "image", "link"],
    });
  });
  chrome.action.setBadgeBackgroundColor({ color: "#e6b97a" });
});
chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId !== "sudm") return;
  const url = webUrl(info.srcUrl)?.href || info.linkUrl || info.pageUrl;
  const result = await send(item(url, social(url) || url === info.pageUrl ? "Trang" : classify(url)), null, tab.id);
  await chrome.action.setBadgeText({ tabId: tab.id, text: result.ok ? "✓" : "!" });
  await chrome.action.setTitle({ tabId: tab.id, title: result.message });
});
