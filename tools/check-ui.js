// Run from the repository root with bin/deno.exe run --allow-read tools/check-ui.js
const { parseHTML } = await import("npm:linkedom@0.18.12");
const read = (name) => Deno.readTextFileSync(name);
function expect(ok, message) {
  if (!ok) throw Error(message);
}
const { classify, social, item } = new Function(
  read("extension/detect.js") + "\nreturn {classify,social,item}",
)();
for (
  const [url, mime, k] of [
    ["v.m3u8?t=1", "", "HLS"],
    ["m.mpd", "", "DASH"],
    ["stream", "video/mp4", "Video"],
    ["v.aac", "", "Âm thanh"],
    ["s.JPG?size=5", "", "Ảnh"],
    ["icon.ico", "", "Ảnh"],
    ["opaque", "image/heic", "Ảnh"],
    ["seg.ts", "video/mp2t", undefined],
    ["v.m4s", "video/mp4", undefined],
  ]
) {
  expect(classify("https://example.org/" + url, mime) === k, url);
}
expect(
  social("https://www.youtube.com/shorts/123") && social("https://www.tiktok.com/@demo/video/123") &&
    social("https://www.facebook.com/reel/123"),
  "Social pages",
);
expect(!item("blob:test") && !item("file:///fake"), "Unsafe URL");
const longName = "Khung cảnh mùa thu ".repeat(18) + ".WEBP";
const longEntry = item("https://example.org/long.webp", "Ảnh", 1234, longName);
expect(longEntry.filename.length <= 255 && longEntry.filename.endsWith(".WEBP"), "Keep long filename suffix");
expect(social("https://v.douyin.com/-Example/") && social("https://www.douyin.com/?modal_id=123"), "Douyin links");
expect(!social("https://www.facebook.com/watch/") && !social("https://notdouyin.com/video/123"), "No feed or lookalike");
const manifest = JSON.parse(read("extension/manifest.json"));
expect(manifest.version === read("Cargo.toml").match(/^version = "([^"]+)"/m)?.[1], "Desktop and extension versions agree");
for (
  const file of [
    ...Object.values(manifest.icons),
    manifest.action.default_popup,
    manifest.background.service_worker,
    ...manifest.content_scripts[0].js,
  ]
) Deno.statSync("extension/" + file);
const { document: popup } = parseHTML(read("extension/popup.html"));
const local = {};
const chrome = {
  runtime: { getManifest: () => manifest, sendMessage: async (m) => m.action === "list" ? [] : { ok: true, message: "SuDM 0.2.9" } },
  tabs: {
    query: async () => [{ id: 1, url: "https://example.org/" }],
    sendMessage: async () => [item("https://example.org/a.mp4", "Video")],
  },
  storage: { local: { get: async () => local, set: async (changes) => Object.assign(local, changes) } },
};
const scan = new Function(
  "chrome",
  "document",
  read("extension/icons.js") + "\n" + read("extension/detect.js") + "\n" + read("extension/popup.js") +
    "\nreturn Object.assign(scan,{connect,mediaSize})",
)(chrome, popup);
await scan();
expect(!popup.getElementById("mismatch").hidden, "Show version mismatch");
chrome.runtime.sendMessage = async () => ({ok:true,message:"SuDM " + manifest.version});
await scan.connect();
expect(popup.getElementById("mismatch").hidden, "Hide mismatch after extension upgrade");
expect(popup.getElementById("entries").textContent.includes("a.mp4"), "Popup list");
expect(manifest.permissions.includes("downloads"), "Missing browser download permission");
expect(popup.getElementById("intercept").checked, "Intercept by default");
const sessionSwitch = popup.getElementById("session");
expect(!popup.getElementById("sessionRow").hidden && !sessionSwitch.checked, "Authenticated downloads require opt-in");
sessionSwitch.checked = true;
await sessionSwitch.onchange();
expect(local.sessionOrigins.join() === "https://example.org", "Scope to the selected HTTPS origin");
sessionSwitch.checked = false;
await sessionSwitch.onchange();
expect(!local.sessionOrigins.length, "Clear site opt-in");
expect(scan.mediaSize(1) === "1 B" && scan.mediaSize(1536) === "1.5 KB" &&
  scan.mediaSize(2147483648) === "2.0 GB", "Consistent file sizes");
const paired = chrome.runtime.sendMessage;
for (const language of ["en", "vi"]) {
  chrome.runtime.sendMessage = async () => ({ok: true, message: "SuDM " + manifest.version, language});
  await scan.connect();
  const english = language === "en";
  expect(local.sudmEnglish === english && popup.documentElement.lang === language, "Sync desktop language");
  expect(popup.getElementById("quality").textContent === (english ? "Quality" : "Chất lượng"), "Quality label");
  expect(popup.getElementById("tabs").textContent.includes(english ? "Audio" : "Âm thanh"), "Tab language");
  expect(popup.getElementById("code").getAttribute("placeholder") === (english ? "Paste pairing code" : "Dán mã ghép nối"), "Pairing hint");
  expect(popup.getElementById("entries").textContent.includes("a.mp4"), "Switching language preserves filenames");
}
chrome.runtime.sendMessage = paired;
chrome.runtime.sendMessage = async () => ({ok:false,pairing:true,message:"Mã không đúng"});
await scan.connect("invalid-test-value");
expect(!local.token && !popup.getElementById("settings").hidden &&
  !popup.getElementById("offline").hidden, "Rejected code is never saved");
chrome.runtime.sendMessage = async () => { throw Error("offline"); };
await scan.connect();
expect(!popup.getElementById("retry").disabled, "Retry enabled after service failure");
let resolveOldCheck;
chrome.runtime.sendMessage = () => new Promise((resolve) => resolveOldCheck = resolve);
const oldCheck = scan.connect();
chrome.runtime.sendMessage = paired;
await popup.getElementById("retry").onclick();
resolveOldCheck({ok:false,pairing:true,message:"stale"});
await oldCheck;
expect(popup.getElementById("offline").hidden && popup.getElementById("settings").hidden &&
  popup.getElementById("status").className === "ok", "Stale checks cannot undo a successful retry");
let resolveOldScan;
chrome.tabs.sendMessage = () => new Promise((resolve) => resolveOldScan = resolve);
const oldScan = scan();
await new Promise((resolve) => setTimeout(resolve,0));
chrome.tabs.sendMessage = async () => [item("https://example.org/a.mp4", "Video")];
await scan();
resolveOldScan([item("https://example.org/stale.mp4", "Video")]);
await oldScan;
expect(!popup.getElementById("entries").textContent.includes("stale.mp4"), "Ignore late scan from previous tab");
chrome.tabs.sendMessage = async () => [longEntry];
await scan();
const title = popup.querySelector("#entries .media-title");
expect(title.lastChild.textContent === ".WEBP" && title.textContent.endsWith(longEntry.filename),
  "Only truncate the filename stem");

// Exercise the actual service worker against fake Chromium events and a local bridge stub.
const noop = { addListener() {} };
let onDownload, onResponse, onWorkerMessage;
const session = {}, prefs = { token: "test-only" }, actions = [];
const api = {
  action: { setBadgeText: async () => {} },
  tabs: { onRemoved: noop, onUpdated: noop },
  contextMenus: { onClicked: noop },
  runtime: {
    id: "sudm",
    getManifest: () => manifest,
    onMessage: {
      addListener(fn) {
        onWorkerMessage = fn;
      },
    },
    onInstalled: noop,
  },
  storage: {
    onChanged: noop,
    session: { get: async () => structuredClone(session), set: async (v) => Object.assign(session, v) },
    local: { get: async () => prefs },
  },
  downloads: {
    onDeterminingFilename: {
      addListener(fn) {
        onDownload = fn;
      },
    },
    cancel: async (id) => actions.push("cancel-" + id),
    erase: async (q) => actions.push("erase-" + q.id + "-" + q.state),
  },
  webRequest: {
    onHeadersReceived: {
      addListener(fn) {
        onResponse = fn;
      },
    },
  },
};
let status = 202, body, sessionFetch;
const bridge = async (url, opts) => {
  if (sessionFetch) return sessionFetch(url, opts);
  expect(opts.headers["X-SuDM-Version"] === manifest.version, "Extension version sent with request");
  actions.push(url.split("/").pop());
  body = JSON.parse(opts.body);
  if (status === 0) throw Error("offline");
  if (url.endsWith("/formats") && status === 200) {
    return { status, json: async () => ({live:true, choices:[
      {label:"720p · 30 fps",output:{height:720}}, {label:"Chuyển sang MP3",output:"mp3"},
    ]}) };
  }
  return { status, text: async () => "ok" };
};
const worker = new Function(
  "chrome",
  "importScripts",
  "fetch", "setTimeout",
  read("extension/detect.js") + "\n" + read("extension/worker.js") + "\nreturn {pending,dispositionFilename}",
);
let expireLink;
const { pending, dispositionFilename } = worker(api, () => {}, bridge, (fn) => expireLink = fn);
const cd = "attachment; filename=\"fallback.mkv\"; filename*=UTF-8''Phim%20th%E1%BB%AD.mkv";
expect(dispositionFilename(cd) === "Phim thử.mkv", "Unicode header");
expect(dispositionFilename('attachment; filename="a;b.mkv"') === "a;b.mkv", "Quoted semicolon");
const url = "https://example.org/901b7fc3-1234-5678";
const download = {
  id: 42,
  url,
  state: "in_progress",
  filename: "C:\\Downloads\\Phim thử.mkv",
  mime: "video/x-matroska",
  danger: "safe",
};
onResponse({
  tabId: 4,
  statusCode: 206,
  url,
  method: "GET",
  responseHeaders: [
    { name: "Content-Disposition", value: cd },
    { name: "Content-Range", value: "bytes 0-1/41000" },
    { name: "Content-Type", value: "application/octet-stream" },
  ],
});
await pending.get(4);
const result = session["tab-4"][0];
expect(
  result.name === "Phim thử.mkv" && result.kind === "Video" && result.size === 41000,
  "Media header and type",
);
chrome.runtime.sendMessage = async (m) => m.action === "list" ? [result] : { ok: true };
await scan();
expect(popup.getElementById("entries").textContent.includes("Phim thử.mkv"), "Popup uses actual name");
async function take(d = download) {
  actions.length = 0;
  await new Promise((resolve) => {
    expect(
      onDownload(d, () => {
        actions.push("suggest");
        resolve();
      }) === true,
      "Async filename handling",
    );
  });
  await new Promise((resolve) => setTimeout(resolve, 0));
  return actions.join(",");
}
expect(
  await take() === "prompt,suggest,cancel-42,erase-42-interrupted",
  "Resolve filename while the approved download ID is still in progress",
);
expect(body.filename === "Phim thử.mkv" && body.url === url, "Filename without local path");
expect(body.size === 41000, "Send full file length rather than partial response size");
await take({ ...download, totalBytes: 81000 });
expect(body.size === 81000, "Prefer current browser transfer size");
await take({ ...download, referrer: "https://example.org/report?id=42#section" });
expect(body.source_page === "https://example.org/report", "Store source page without query or fragment");
await take({ ...download, referrer: "file:///example" });
expect(!body.source_page, "Do not send local page addresses");
const report = { ...download, filename: "Report.xlsx", mime: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" };
for (const url of [
  "https://www.facebook.com/groups/insights/export_page_insights_file/?export_run_id=123",
  "https://reports.example.org/api/export?format=xlsx",
  "https://example.org/download?file=report",
  "https://example.org/report.aspx?format=excel",
]) expect(await take({ ...report, url }) === "suggest", "Let the browser finish session-bound reports");
expect(await take({ ...report, url: "https://example.org/exports/1", finalUrl: "https://cdn.example.org/report.xlsx" }) ===
  "suggest", "Keep the original export even when it redirects to a static filename");
expect(await take({ ...report, url: "https://example.org/report.xlsx" }) ===
  "prompt,suggest,cancel-42,erase-42-interrupted" && body.mode === "direct", "Static document");
const gallery = Array.from({ length: 10 }, (_, n) => item("https://example.org/" + n + ".jpg", "Ảnh"));
function sendGroup(entries) {
  actions.length = 0;
  return new Promise((resolve) => onWorkerMessage({ action: "send", entries }, { id: "sudm", tab: { id: 4 } }, resolve));
}
expect((await sendGroup(gallery)).ok && actions.join() === "prompt" && body.length === 10 &&
  body.every((e, i) => e.url === gallery[i].url && e.mode === "direct"), "One bridge call for ten files");
expect((await sendGroup([gallery[0], { url: "file:///bad", filename: "bad.jpg" }, gallery[1]])).ok &&
  actions.join() === "prompt" && body[0].url === gallery[0].url && body[1].url === "" &&
  body[1].filename === "bad.jpg" && body[2].url === gallery[1].url, "Keep valid files and flag the rejected source");
expect(!(await sendGroup([{ url: "file:///bad" }])).ok && !actions.length, "Reject an unsafe single URL");
expect(!(await sendGroup(Array(129).fill(gallery[0]))).ok && !actions.length, "Reject oversized batch");
status = 400;
expect(!(await sendGroup(gallery)).ok && actions.join() === "prompt", "Old desktop cannot open ten separate dialogs");
for (status of [0, 403, 409, 500]) expect(await take() === "prompt,suggest", "Browser fallback");
prefs.intercept = false;
expect(await take() === "suggest", "Opt-out");
prefs.intercept = true;
expect(await take({ ...download, url: "blob:test" }) === "suggest", "Blob fallback");
expect(await take({ ...download, incognito: true }) === "suggest", "Private window");
expect(await take({ ...download, byExtensionId: "other" }) === "suggest", "Other extension");
// Drive a protected download through the real filename handler. No cookies
// or bridge secrets may be copied into the other side of the transfer.
async function checkSessionDownloads() {
  prefs.sessionOrigins = ["https://example.org"];
  const protectedFile = { ...download, url: "https://example.org/package.zip",
    referrer: "https://example.org/vi/?q=test", filename: "package.zip", mime: "application/zip", totalBytes: 6 };
  const sessionId = "a".repeat(32);
  let scenario, events, chunks, valid;
  sessionFetch = async (url, opts) => {
    valid &&= opts.redirect === "error";
    if (url === protectedFile.url) {
      const probe = !!opts.headers.Range;
      events.push(probe ? "probe" : "file");
      valid &&= opts.credentials === "include" && !JSON.stringify(opts).includes(prefs.token) &&
        !Object.keys(opts.headers).some((h) => /cookie|sudm/i.test(h));
      if (scenario === "redirect") throw Error("login redirect");
      if (probe && scenario === "partial200") return new Response("abcdef", {
        headers: { "Content-Length": "6", "Content-Range": "bytes 0-5/120" },
      });
      if (probe && (scenario === "one" || scenario === "badRange")) {
        return new Response("a", { status: 206, headers: {
          "Content-Range": scenario === "one" ? "bytes 0-0/1" : "bytes 0-1/1", "Content-Length": "1",
        } });
      }
      if (!probe && scenario === "one") return new Response("a", { headers: { "Content-Length": "1" } });
      if (scenario === "html" || (!probe && scenario === "expired")) {
        return new Response("signin", { headers: { "Content-Type": "text/html", "Content-Length": "6" } });
      }
      if (probe) return new Response("ab", { status: 206, headers: {
        "Content-Range": "bytes 0-1/" + (scenario === "mismatch" ? 7 : 6), "Content-Type": "application/zip",
      } });
      return new Response(scenario === "short" ? "abc" : "abcdef", { headers: { "Content-Length": "6" } });
    }
    valid &&= url.startsWith("http://127.0.0.1:47821/browser/") && opts.credentials === "omit"
      && opts.headers["X-SuDM-Token"] === prefs.token;
    const action = url.split("/").pop();
    events.push(action);
    if (action === "prompt") {
      const input = JSON.parse(opts.body);
      valid &&= input.size === (scenario === "one" ? 1 : 6) && input.mode === "direct" && input.source_page === "https://example.org/vi/"
        && input.url === protectedFile.url && !/cookie|test-only/i.test(opts.body);
      return new Response(sessionId, { status: scenario === "old" ? 400 : 202 });
    }
    valid &&= opts.headers["X-SuDM-Session"] === sessionId;
    if (action === "poll") return new Response("b".repeat(32), { status: scenario === "cancel" ? 410 : 200 });
    valid &&= opts.headers["X-SuDM-Attempt"] === "b".repeat(32) && Number(opts.headers["X-SuDM-Offset"]) === chunks.length;
    if (action === "data") chunks += new TextDecoder().decode(opts.body);
    return new Response("");
  };
  for (const [name, order, accepted] of [
    ["redirect", "probe", false], ["html", "probe", false], ["mismatch", "probe", false],
    ["old", "probe,prompt", false], ["cancel", "probe,prompt,poll", true],
    ["expired", "probe,prompt,poll,file,fail", true], ["short", "probe,prompt,poll,file,data,fail", true],
    ["ok", "probe,prompt,poll,file,data,end", true],
    ["badRange", "probe", false], ["one", "probe,prompt,poll,file,data,end", true],
    ["partial200", "probe", false],
  ]) {
    scenario = name;
    events = [];
    chunks = "";
    valid = true;
    const result = await take(["one", "badRange"].includes(name) ? {...protectedFile, totalBytes: 1} : protectedFile);
    expect(result === (accepted ? "suggest,cancel-42,erase-42-interrupted" : "suggest"), "Browser fallback " + name);
    expect(valid && events.join() === order, "Session isolation " + name + " " + events.join());
    if (name === "ok") expect(chunks === "abcdef", "Authenticated bytes preserved");
    if (name === "one") expect(chunks === "a", "One-byte file preserved");
  }
  events = [];
  for (const extra of [{incognito:true}, {url:protectedFile.url + "?id=1"}, {finalUrl:"https://cdn.example.org/a.zip"}]) {
    expect(await take({...protectedFile, ...extra}) === "suggest" && !events.length, "No cross-site or private relay");
  }
  sessionFetch = undefined;
  delete prefs.sessionOrigins;
}
await checkSessionDownloads();
prefs.token = "";
expect(await take() === "suggest", "Unpaired");

// 0.2.15: automatic rules must never apply to explicit sends or override report protection.
status = 202;
Object.assign(prefs, { token: "test-only", minMB: 1, skipTypes: ".txt, TAR.GZ", forceTypes: "*.ZIP, xlsx" });
const file = (filename, totalBytes) => ({
  ...download, filename, totalBytes, mime: "application/octet-stream", url: "https://cdn.example.org/" + filename,
});
const accepted = "prompt,suggest,cancel-42,erase-42-interrupted";
for (const [name, bytes, capture] of [
  ["tiny.iso", 1048575, false], ["limit.iso", 1048576, true], ["unknown.iso", -1, true],
  ["empty.iso", 0, true], ["BIG.Txt", 2345678, false], ["tiny.zip", 1, true],
  ["test.tar.gz", 4500000, false], ["test.gz", 4500000, true], ["a.zip.exe", 5, false],
]) expect(await take(file(name, bytes)) === (capture ? accepted : "suggest"), "Filter " + name);
expect(await take(download) === "suggest", "Use cached full length for unknown download");
expect(await take({ ...report, url: "https://example.org/export/test.xlsx" }) === "suggest", "Export wins over force rule");
expect((await sendGroup([item("https://example.org/test.txt")])).ok, "Manual choice ignores automatic filters");
prefs.excludedSites = ["blocked.example.org"];
const big = file("big.iso", 2000000);
for (const field of ["url", "finalUrl", "referrer"]) {
  expect(await take({ ...big, [field]: "https://BLOCKED.example.org:443/a" }) === "suggest", "Exclude " + field);
}
expect(await take({ ...big, referrer: "https://notblocked.example.org/" }) === accepted, "Exact host matching");
api.tabs.get = async () => ({ url: "https://blocked.example.org/" });
expect(!(await sendGroup(gallery)).ok && !actions.length, "Excluded tab cannot send from child frame");
onResponse({ tabId: 88, url: "https://cdn.example.org/movie.mp4", statusCode: 200, method: "GET" });
await pending.get(88);
expect(!session["tab-88"], "Excluded site has no network list");
const clickLink = () => onWorkerMessage({ action: "browserLink", url: big.url + "#test" },
  { id: "sudm", tab: { id: 4 } }, () => {});
clickLink();
expect(await take(file("different.zip", 30)) === accepted, "Alt does not steal another download");
expect(await take({ ...big, finalUrl: "https://cdn.example.org/different.iso" }) === "suggest", "Alt redirect");
expect(await take(big) === accepted, "Alt is consumed only once");
clickLink();
expireLink();
expect(await take(big) === accepted, "Stale Alt click");
Object.assign(prefs, { excludedSites: [], minMB: 0, skipTypes: "", forceTypes: "" });

const elem = (id) => popup.getElementById(id);
const tick = (el, value) => {
  el.checked = value;
  return el.onchange();
};
const sample = [item("https://example.org/movie.mp4"), item("https://example.org/live.m3u8", "HLS", 123456),
  item("https://example.org/sound.m4a"), ...gallery];
let network = sample, sentBatch, ok = false;
chrome.runtime.sendMessage = async (m) => {
  if (m.action === "list") return network;
  sentBatch = m.entries;
  return { ok, message: ok ? "Đã gửi" : "Lỗi" };
};
chrome.tabs.sendMessage = async () => [sample[0]];
await scan();
const selectTab = (n) => elem("tabs").children[n].onclick();
expect(elem("tabs").children[0].textContent === "Tất cả 13", "Deduplicate media");
selectTab(1);
expect(elem("entries").children.length === 2 && !elem("entries").textContent.includes("121 KB"), "HLS in Video without manifest size");
tick(elem("all"), true);
selectTab(3);
expect(!elem("all").checked && !elem("all").indeterminate, "Tab selection is scoped");
tick(elem("entries").querySelector("input"), true);
expect(elem("all").indeterminate && elem("batch").textContent.includes("3"), "Selection across tabs");
await scan();
expect(elem("batch").textContent.includes("3"), "Refreshing keeps valid selections");
elem("clearSelection").onclick();
expect(elem("batch").disabled && elem("clearSelection").hidden, "Clear selections in all tabs");
selectTab(1);
tick(elem("all"), true);
selectTab(3);
tick(elem("entries").querySelector("input"), true);
await elem("batch").onclick();
expect(sentBatch.length === 3 && !elem("batch").disabled, "Retry after failure");
ok = true;
await elem("batch").onclick();
expect(elem("batch").disabled && elem("entries").querySelector("input").disabled, "Successful send clears selection");
network = Array.from({length: 129}, (_, i) => item("https://example.org/" + i + ".mp4"));
await scan();
selectTab(1);
tick(elem("all"), true);
expect(elem("batch").disabled && elem("note").textContent.includes("128"), "Do not silently truncate");
const submitRules = () => elem("filters").onsubmit({preventDefault() {}});
elem("skipTypes").value = ".TXT, .tar.gz";
elem("forceTypes").value = "txt";
await submitRules();
expect(!local.skipTypes, "Reject conflicting rules");
elem("forceTypes").value = "*.ZIP";
elem("minMB").value = "1.5";
await submitRules();
expect(local.skipTypes === "txt, tar.gz" && local.forceTypes === "zip" && local.minMB === 1.5, "Save rules");
await tick(elem("site"), false);
expect(local.excludedSites.includes("example.org") && elem("media").hidden, "Disable site");
await tick(elem("site"), true);
expect(!local.excludedSites.length && !elem("media").hidden, "Restore site");

// Drive the real popup and worker together, with only Chromium and the desktop bridge stubbed.
chrome.runtime.sendMessage = (m) => new Promise((resolve) => onWorkerMessage(m, {id: api.runtime.id}, resolve));
chrome.tabs.sendMessage = async () => network.slice(0, 120);
session["tab-1"] = network.slice(120, 128);
await scan();
selectTab(0);
tick(elem("all"), true);
actions.length = 0;
await Promise.all([elem("batch").onclick(), elem("batch").onclick()]);
expect(actions.join() === "prompt" && body.length === 128 && body.every((e, i) => e.url === network[i].url),
  "128 items, one POST even on double click, original order");
delete session["tab-1"];
chrome.tabs.sendMessage = async () => gallery.slice(0, 1);
await scan();
actions.length = 0;
await elem("entries").querySelector("button").onclick();
expect(actions.join() === "prompt" && body.url === gallery[0].url && !Array.isArray(body), "Single item keeps old wire format");
const activeVideo = item("https://example.org/current.mp4", "Video");
const alternate = item("https://example.org/other.mp4", "Video");
session["tab-1"] = [{...activeVideo, size: 2097152}];
chrome.tabs.sendMessage = async () => [sample[1], {...activeVideo, playing:true, group:1, details:["1080p"]},
  {...alternate, group:1}];
actions.length = 0;
await scan();
expect(!actions.length, "Scanning should not contact the desktop for formats");
const mediaRows = elem("entries").querySelectorAll(".row");
expect(mediaRows[0].textContent.includes("Đang phát") && mediaRows[0].textContent.includes("1080p") &&
  mediaRows[0].textContent.includes("2.0 MB") && mediaRows[1].textContent.includes("Nhóm 1"), "Merge DOM and network metadata");
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
status = 400;
mediaRows[0].querySelectorAll("button")[1].onclick();
await settle();
expect(elem("choices").textContent.includes("0.2.16") && actions.join() === "formats", "Handle older desktop");
status = 200;
elem("quality").onclick();
await settle();
expect(elem("choices").textContent.includes("720p") && elem("choices").textContent.includes("trực tiếp"), "Live stream picker");
status = 202;
const chooseHeight = elem("choices").querySelector("button");
chooseHeight.onclick({isTrusted:false});
expect(actions.join() === "formats,formats", "Untrusted choice cannot submit");
chooseHeight.onclick({isTrusted:true});
await settle();
expect(actions.join() === "formats,formats,prompt" && body.output.height === 720 && body.mode === "media" &&
  body.url === "https://example.org/" && elem("formats").hidden, "Page quality goes to desktop once");
delete session["tab-1"];

// Two photos beneath an overlay, including a pointer-events:none image.
const { document: doc } = parseHTML(
  '<html><body><div id="album"><img src="https://example.org/left.jpg"><img src="https://example.org/right.jpg"><div id="cover"></div></div></body></html>',
);
const album = doc.querySelector("#album"), cover = doc.querySelector("#cover");
const [left, right] = doc.querySelectorAll("img");
function bounds(x) {
  return () => ({ width: 320, height: 510, left: x, right: x + 320, top: 0, bottom: 510 });
}
left.getBoundingClientRect = bounds(0);
right.getBoundingClientRect = bounds(320);
doc.elementsFromPoint = () => [cover, album, doc.body];
const oldCreate = doc.createElement.bind(doc);
let root, raf, sent, observed, raised = false;
doc.createElement = (name) => {
  const el = oldCreate(name);
  if (name === "div") {
    el.attachShadow = () => {
      root = oldCreate("div");
      Object.defineProperty(root, "innerHTML", {
        set() {
          throw new Error("Trusted Types rejected HTML");
        },
      });
      el.showPopover = () => {
        raised = true;
      };
      el.hidePopover = () => {
        raised = false;
      };
      el.matches = (q) => q === ":popover-open" && raised;
      return root;
    };
  }
  return el;
};
const listeners = {};
const events = { addEventListener: (key, fn) => listeners[key] = fn };
events.top = events;
let onTopMessage, hideCallback, mediaEntries = [], onTabConnect, tabFetch;
const sentItems = [];
let changeOverlay;
const overlayApi = {
  storage: { local: { get: async () => local }, onChanged: {addListener(fn) { changeOverlay = fn; }} },
  runtime: {
    id: api.runtime.id,
    onConnect: {addListener(fn) { onTabConnect = fn; }},
    onMessage: {
      addListener(fn) {
        onTopMessage = fn;
      },
    },
    sendMessage: async (m) => {
      if (m.action === "list") return mediaEntries;
      sent = m.entries || m.entry;
      sentItems.push(sent);
      return { ok: true };
    },
  },
};
const installOverlay = new Function(
  "chrome",
  "window",
  "document",
  "requestAnimationFrame",
  "innerWidth",
  "innerHeight",
  "setTimeout",
  "getComputedStyle",
  "IntersectionObserver",
  "MutationObserver",
  "location",
  "clearTimeout",
  "fetch",
  read("extension/detect.js") + "\n" + read("extension/overlay.js"),
);
const pageLocation = new URL("https://www.youtube.com/watch?v=demo");
let detailId = "123", detailCalls = 0;
installOverlay(
  overlayApi,
  events,
  doc,
  (fn) => {
    raf = fn;
    return 1;
  },
  900,
  700,
  (fn) => {
    hideCallback = fn;
    return 1;
  },
  (el) => el.style,
  class {
    constructor(fn) {
      observed = fn;
    }
    observe() {}
  },
  class {
    observe() {}
  },
  pageLocation,
  (id) => {
    if (id) hideCallback = null;
  },
  async (url, opts) => {
    if (tabFetch) return tabFetch(url, opts);
    detailCalls++;
    expect(new URL(url, pageLocation).searchParams.get("aweme_id") === "123" && opts.mode === "same-origin", "Only request current Douyin video");
    return { json: async () => ({ aweme_detail: {
      aweme_id: detailId, video: { play_addr: { url_list: ["https://example.org/play.mp4"] } },
    } }) };
  },
);
await Promise.resolve();
const updateTop = changeOverlay;
const anchorClick = { isTrusted: true, altKey: true, composedPath: () => [{ localName: "a", href: big.url }] };
const oldSend = overlayApi.runtime.sendMessage;
const clicks = [];
overlayApi.runtime.sendMessage = async (m) => clicks.push(m);
listeners.click({ ...anchorClick, isTrusted: false });
listeners.click({ ...anchorClick, altKey: false });
listeners.click(anchorClick);
expect(clicks.length === 1 && clicks[0].action === "browserLink" && clicks[0].url === big.url, "Only real Alt links");
overlayApi.runtime.sendMessage = oldSend;
local.excludedSites = [pageLocation.hostname];
await updateTop({excludedSites: {}}, "local");
let excludedScan;
onTopMessage({action: "scan"}, {id: "sudm"}, (entries) => excludedScan = entries);
expect(excludedScan?.length === 0, "Disabled page has no DOM entries");
local.excludedSites = [];
await updateTop({excludedSites: {}}, "local");
function hover(x, y = 200) {
  listeners.pointermove({ isTrusted: true, clientX: x, clientY: y, composedPath: () => [cover] });
  raf();
}
observed([{ target: right, isIntersecting: true }]);
hover(100, 485);
const host = doc.documentElement.lastElementChild;
expect(raised, "Top layer");
expect(!root.querySelector(".bar").textContent && host.style.top === "513px", "Icon outside first photo");
expect(root.querySelector("#go").getAttribute("aria-label"), "Accessible download icon");
observed([{ target: right, isIntersecting: false }]);
const clip = doc.createElement("video");
clip.getBoundingClientRect = bounds(0);
album.append(clip);
doc.elementsFromPoint = () => [cover, doc.body];
observed([{ target: clip, isIntersecting: true }]);
listeners.mouseover({ isTrusted: true, clientX: 110, clientY: 120, composedPath: () => [cover] });
raf();
expect(raised && !root.querySelector(".bar").textContent, "Icon on separate overlay over video");
const px = (key) => parseFloat(host.style[key]);
clip.getBoundingClientRect = () => ({ left: 0, top: 0, right: 320, bottom: 700, width: 320, height: 700 });
hover(310);
expect(px("left") > 320, "Use the side when the video touches both viewport edges");
// Simulate a theater player, a 56 px header, logo and search controls.
const logo = doc.createElement("a");
logo.setAttribute("href", "/");
const search = doc.createElement("input");
const photoStack = doc.elementsFromPoint;
doc.elementsFromPoint = (x, y) =>
  y < 56 ? [x < 195 ? logo : x >= 380 && x < 700 ? search : doc.body] : [cover, doc.body];
clip.getBoundingClientRect = () => ({ left: 75, top: 56, right: 890, bottom: 700, width: 815, height: 644 });
hover(810, 68);
expect(
  px("top") + 32 <= 56 && px("left") === 890 - 56,
  "Above the top-right corner of a theater player",
);
const beforeMenu = [px("left"), px("top")];
for (const [x, y] of [[150, 500], [810, 620], [270, 80], [490, 380]]) {
  hover(x, y);
  expect(px("left") === beforeMenu[0] && px("top") === beforeMenu[1], "Video anchor ignores pointer travel");
}
listeners.mousemove({ isTrusted: true, composedPath: () => [host] });
expect(raised, "Moving to the button outside video keeps it visible");
await root.querySelector("#more").onclick({ isTrusted: true });
expect(px("top") === beforeMenu[1] && px("left") === beforeMenu[0], "Menu doesn't move video button");
expect(parseFloat(root.querySelector("section").style.left) === 56 - 264, "Menu grows left");
await root.querySelector("#more").onclick({ isTrusted: true });
doc.elementsFromPoint = (x, y) =>
  y < 56 ? [x < 195 ? logo : x >= 380 ? search : doc.body] : [cover, doc.body];
listeners.resize({});
hover(810, 68);
expect(px("top") === 56 && px("left") === 75 - 56 - 3, "Use the left edge when the header is busy");
doc.elementsFromPoint = photoStack;
clip.getBoundingClientRect = () => ({ left: 0, top: 0, right: 900, bottom: 510, width: 900, height: 510 });
hover(455, 495);
expect(px("top") >= 510, "Below video when there is no room above");
clip.getBoundingClientRect = () => ({ left: 0, top: 0, right: 900, bottom: 700, width: 900, height: 700 });
hover(455);
expect(
  !root.querySelector(".bar").textContent && !root.querySelector("#more").hidden && px("left") === 838 && px("top") === 6,
  "Fullscreen fallback stays in the upper right",
);
observed([{ target: clip, isIntersecting: false }, { target: right, isIntersecting: true }]);

// A full-bleed video in a nested, separate-origin player. Only the outer page has headroom.
const embed = doc.createElement("iframe"), wrapper = { parent: events };
events.frames = events;
events[0] = {};
events[1] = wrapper;
events.length = 2;
Object.defineProperty(embed, "contentWindow", { value: wrapper });
embed.getBoundingClientRect = () => ({ left: 35, top: 65, right: 865, bottom: 665, width: 830, height: 600 });
doc.body.append(embed);
doc.elementsFromPoint = (x, y) => y < 50 && x < 670 ? [logo] : [doc.body];
const { document: childDoc } = parseHTML(
  '<html><body><video src="https://cdn.example.org/movie.mp4"></video></body></html>',
);
const video = childDoc.querySelector("video");
video.currentSrc = video.getAttribute("src");
video.getBoundingClientRect = () => ({ left: 0, top: 0, right: 830, bottom: 600, width: 830, height: 600 });
childDoc.elementsFromPoint = () => [video, childDoc.body];
let childMove, childRaf, calls = 0, reachable = true;
const child = {
  top: events,
  parent: wrapper,
  addEventListener(key, fn) {
    if (key === "pointermove") childMove = fn;
  },
};
api.tabs.sendMessage = async (id, msg, options) => {
  calls++;
  expect(id === 4 && options.frameId === 0 && msg.originFrame === 7, "Only relay to this tab's main frame");
  if (!reachable) throw Error("Missing top script");
  return await new Promise((resolve) => onTopMessage(msg, { id: api.runtime.id }, resolve));
};
const childApi = {
  storage: overlayApi.storage,
  runtime: {
    onMessage: noop,
    sendMessage: (msg) =>
      new Promise((resolve) => {
        expect(
          onWorkerMessage(msg, { id: api.runtime.id, frameId: 7, tab: { id: 4 } }, resolve) === true,
          "Frame routing",
        );
      }),
  },
};
installOverlay(
  childApi,
  child,
  childDoc,
  (fn) => {
    childRaf = fn;
    return 1;
  },
  830,
  600,
  () => 0,
  () => ({}),
  undefined,
  undefined,
  { href: "https://player.example.org/embed/movie" },
  () => {},
);
  await Promise.resolve();
  async function overPlayer(x = 750, y = 24) {
  childMove({ isTrusted: true, clientX: x, clientY: y, composedPath: () => [video] });
  childRaf();
  await new Promise((resolve) => setTimeout(resolve, 0));
}
await overPlayer();
await overPlayer(45, 550);
expect(calls === 1 && !childDoc.querySelector("[data-sudm-hover]"), "Relay once with no second toolbar");
expect(px("top") === 30 && px("left") === 865 - 56 && raised, "Pinned outside the iframe");
expect(!sent, "Hover alone does not download");
childDoc.dispatchEvent(new childDoc.defaultView.Event("mouseleave"));
expect(hideCallback, "Grace period on leaving the iframe");
listeners.mousemove({ isTrusted: true, composedPath: () => [host] });
expect(!hideCallback && raised, "Can cross the gap to the parent toolbar");
await root.querySelector("#more").onclick({ isTrusted: true });
expect(
  root.querySelector("section .choice button").textContent.includes("movie.mp4"),
  "Parent menu uses embedded source",
);
await root.querySelector("#more").onclick({ isTrusted: true });
await overPlayer();
onTopMessage({ action: "frameLeave", originFrame: 7, ticket: 1 }, { id: api.runtime.id }, () => {});
expect(!hideCallback, "Ignore delayed leave from previous hover");
childDoc.dispatchEvent(new childDoc.defaultView.Event("mouseleave"));
hideCallback();
expect(!raised, "Hide when leaving player");
await overPlayer();
root.querySelector("#go").onclick({ isTrusted: true });
await Promise.resolve();
expect(sent?.url === video.currentSrc && sent.kind === "Video", "Click sends the embedded video");
hideCallback();
childDoc.dispatchEvent(new childDoc.defaultView.Event("mouseleave"));
reachable = false;
await overPlayer();
expect(
  childDoc.querySelector("[data-sudm-hover]")?.style.left === "768px",
  "Inside the upper right of a full-frame video when top frame unavailable",
);
doc.elementsFromPoint = photoStack;
hover(455);
expect(px("left") === 643 && px("top") === 4, "Pin outside the upper right of a large photo");
root.querySelector("#go").onclick({ isTrusted: true });
expect(sent.url === "https://example.org/right.jpg", "Selected image only");
await Promise.resolve();
hideCallback();
album.setAttribute("role", "article");
observed([{ target: left, isIntersecting: true }]);
hover(455);
await root.querySelector("#more").onclick({ isTrusted: true });
const photoRows = [...root.querySelectorAll(".choice")];
expect(photoRows.length === 2 && photoRows[0].textContent.includes("Ảnh 1 · left.jpg"), "Photo order");
expect(photoRows[1].textContent.includes("Đang trỏ"), "Highlight hovered photo");
hover(100);
expect(!root.querySelector("section").hidden, "Menu stays put over other media");
const all = root.querySelector("#all input"), batch = root.querySelector("#batch");
expect(!all.checked && !all.indeterminate && batch.disabled, "Start with no selected items");
const first = photoRows[0].querySelector("input");
first.checked = true;
first.onchange();
expect(all.indeterminate && batch.textContent.includes("1 tệp"), "Partial selection");
all.checked = true;
all.onchange();
expect(!all.indeterminate && photoRows.every((r) => r.querySelector("input").checked), "Select all");
all.checked = false;
all.onchange();
expect(batch.disabled && !first.checked && !all.indeterminate, "Clear all");
all.checked = true;
all.onchange();
expect(batch.textContent.includes("2 tệp"), "Count selected files");
const beforeBatch = sentItems.length;
root.querySelector("#batch").onclick({ isTrusted: true });
await new Promise((resolve) => setTimeout(resolve, 0));
expect(sentItems.length === beforeBatch + 1 &&
  sent.map((e) => e.name).join(",") === "left.jpg,right.jpg", "Only one message with selected photos");
hideCallback();
observed([{ target: left, isIntersecting: false }, { target: right, isIntersecting: false }]);
clip.getBoundingClientRect = bounds(0);
observed([{ target: clip, isIntersecting: true }]);
mediaEntries = [2, 1].map((n) => item("https://example.org/AQN24BKsMc1JA7Yze-YRYVMP" + n + ".mp4", "Video", n * 1048576));
hover(100);
await root.querySelector("#more").onclick({ isTrusted: true });
const menuText = root.querySelector("section").textContent;
expect([...root.querySelectorAll(".choice .media-title")].filter((t) => t.lastChild.textContent === ".mp4").length === 2, "Preserve opaque video extension");
expect(!menuText.includes("AQN24") && menuText.includes("Video 1") && menuText.includes("Video 2"), "Number opaque videos");
expect(menuText.indexOf("1.0 MB") < menuText.indexOf("2.0 MB"), "Network sources in detection order");
listeners.keydown({ key: "Escape" });
expect(root.querySelector("section").hidden, "Escape closes expanded menu");
// A scrollable comment modal above a different post. The background video still intersects.
const dialog = doc.createElement("div"), comment = doc.createElement("div");
dialog.setAttribute("role", "dialog");
const photo = doc.createElement("img");
photo.src = "https://example.org/comment.jpg";
photo.getBoundingClientRect = bounds(0);
dialog.append(photo, comment);
doc.body.append(dialog);
observed([{ target: photo, isIntersecting: true }]);
doc.elementsFromPoint = () => [comment, dialog, clip, album, doc.body];
function moveToComment(x, y) {
  listeners.pointermove({ isTrusted: true, clientX: x, clientY: y, composedPath: () => [comment, dialog] });
  raf();
}
moveToComment(100, 495);
expect(raised, "Comment image under separate overlay");
moveToComment(px("left") - 2, px("top") + 12);
expect(raised && hideCallback, "Short grace period only in the gap");
hideCallback();
expect(!raised, "Do not linger if pointer stops outside the image");
moveToComment(100, 200);
photo.getBoundingClientRect = bounds(350);
listeners.scroll({ composedPath: () => [dialog] });
raf();
expect(!raised, "Scrolling a comment away hides the overlay despite a video behind the dialog");
moveToComment(455, 200);
expect(raised, "Find the moved comment image");
moveToComment(110, 200);
expect(!raised && !hideCallback, "No overlay on blank comment area or underlying post");
moveToComment(455, 200);
listeners.mousemove({ isTrusted: true, composedPath: () => [host] });
listeners.scroll({ composedPath: () => [dialog] });
expect(!raised, "Scrolling while over the button clears stale target");
const player = doc.createElement("audio");
player.src = "https://example.org/audio.mp3";
player.getBoundingClientRect = () => ({ top: 130, bottom: 180, left: 200, right: 500, width: 300, height: 50 });
dialog.append(player);
doc.elementsFromPoint = (x, y) => y >= 130 && y < 180 ? [player, dialog] : [dialog];
moveToComment(275, 140);
expect(raised && px("top") + 32 < 130, "Audio uses an outside icon");
root.querySelector("#go").onclick({ isTrusted: true });
expect(sent.url === player.src && sent.kind === "Âm thanh", "Send the audio source");
await Promise.resolve();
hideCallback();
const background = doc.createElement("div");
background.style.backgroundImage = 'url("https://example.org/background.webp")';
background.getBoundingClientRect = bounds(200);
dialog.append(background);
doc.elementsFromPoint = (x, y) => y < 510 ? [background, dialog] : [dialog];
moveToComment(300, 490);
expect(raised && px("left") === 464 && px("top") === 513, "Lower outside corner when both sides are occupied");
root.querySelector("#go").onclick({ isTrusted: true });
expect(sent.url === "https://example.org/background.webp", "Send the background image");
await Promise.resolve();
hideCallback();

// A gallery tile may show only a fraction of a much larger, absolutely positioned image.
album.removeAttribute("role");
const tile = doc.createElement("div"), cropped = doc.createElement("img");
tile.style.overflowX = tile.style.overflowY = "hidden";
tile.getBoundingClientRect = () => ({ left: 410, top: 210, right: 660, bottom: 433, width: 250, height: 223 });
cropped.getBoundingClientRect = () => ({ left: 110, top: -80, right: 850, bottom: 610, width: 740, height: 690 });
cropped.src = "https://example.org/cropped.jpg";
tile.append(cropped);
doc.body.append(tile);
doc.elementsFromPoint = (x, y) =>
  x >= 410 && x < 660 && y >= 210 && y < 433 ? [cropped, tile, doc.body] : [doc.body];
observed([{ target: cropped, isIntersecting: true }]);
hover(644, 330);
for (const [x, y] of [[419, 427], [652, 230], [500, 340], [620, 214], [622, 209], [622, 208]]) {
  hover(x, y);
  expect(raised && px("left") === 604 && px("top") === 175, "Fixed above the visible tile, across the gap");
}
listeners.mousemove({ isTrusted: true, composedPath: () => [host] });
expect(!hideCallback && raised, "Cancel gap timer on icon");
root.querySelector("#go").onclick({ isTrusted: true });
expect(sent.url === cropped.src, "Click after crossing gap downloads the hovered tile");
await Promise.resolve();
hideCallback();
const neighbor = doc.createElement("img");
neighbor.src = "https://example.org/next.jpg";
neighbor.getBoundingClientRect = () => ({ left: 661, top: 210, right: 880, bottom: 433, width: 219, height: 223 });
doc.body.append(neighbor);
observed([{ target: neighbor, isIntersecting: true }]);
const tileStack = doc.elementsFromPoint;
doc.elementsFromPoint = (x, y) => y < 210 && x >= 600 ? [search] : tileStack(x, y);
hover(645, 315);
expect(px("left") === 410 && px("top") === 175, "Use the other top corner when the right is blocked");
listeners.scroll({});
doc.elementsFromPoint = (x, y) =>
  x >= 410 && x < 660 && y >= 210 && y < 433 ? tileStack(x, y) : [search];
for (const [x, y] of [[645, 315], [420, 422], [605, 220], [421, 405]]) {
  hover(x, y);
  expect(px("left") === 598 && px("top") === 216, "All outside corners blocked: stay at the inside corner");
}
doc.elementsFromPoint = tileStack;
hover(705, 310);
root.querySelector("#go").onclick({ isTrusted: true });
expect(sent.url === neighbor.src, "A clipped photo cannot steal the neighboring tile's hover");
await Promise.resolve();
hideCallback();

// Reuse the same player as a feed scrolls between posts.
pageLocation.href = "https://www.facebook.com/";
const post = doc.createElement("article"), link = doc.createElement("a"), duplicate = doc.createElement("a");
post.append(clip, link, duplicate);
doc.body.append(post);
clip.src = "blob:https://www.facebook.com/example";
doc.elementsFromPoint = () => [clip, post, doc.body];
observed([{ target: clip, isIntersecting: true }]);
async function clickVideo() {
  sent = null;
  listeners.pointermove({ isTrusted: true, clientX: 110, clientY: 120, composedPath: () => [clip, post] });
  raf();
  root.querySelector("#go").onclick({ isTrusted: true });
  await new Promise((resolve) => setTimeout(resolve, 0));
  hideCallback();
  return sent;
}
link.href = "https://www.facebook.com/demo/videos/123/?foo=a";
duplicate.href = "https://www.facebook.com/watch/?v=123&foo=b";
expect((await clickVideo()).url === "https://www.facebook.com/watch/?v=123", "Same clip, different post links");
duplicate.href = "https://www.facebook.com/reel/456/";
expect(!await clickVideo(), "Ambiguous links never send the feed");
link.remove();
expect((await clickVideo()).url.endsWith("?v=456"), "Second Facebook post has its own URL");
duplicate.remove();
expect(!await clickVideo(), "Do not submit a Facebook home page for blob players");
link.href = "https://www.facebook.com/demo/posts/pfbidAB12?tracking=1";
post.append(link);
expect((await clickVideo()).url === "https://www.facebook.com/demo/posts/pfbidAB12", "Post permalink");
link.remove();
post.dataset.videoId = "765";
expect((await clickVideo()).url.endsWith("?v=765"), "Video ID on player wrapper");
delete post.dataset.videoId;
pageLocation.href = "https://www.facebook.com/watch/?v=555";
expect((await clickVideo()).url.endsWith("?v=555"), "Standalone video");
pageLocation.href = "https://www.douyin.com/user/abc?modal_id=123";
clip.src = "https://example.org/video/play";
const direct = await clickVideo();
expect(direct.url === clip.src && direct.mode === "direct" && !detailCalls, "Use the playing Douyin source");
clip.src = "blob:https://www.douyin.com/example";
expect((await clickVideo()).url === "https://example.org/play.mp4" && detailCalls === 1, "Blob playback URL");
detailId = "456";
const playing = "https://v.example.douyinvod.com/play?mime_type=video_mp4&aweme_id=123";
expect(classify(playing, "application/octet-stream") === "Video", "Douyin stream without file suffix");
mediaEntries = [item(playing.replace("123", "456")), item(playing, "Video", 1234)];
const fallback = await clickVideo();
expect(fallback.url === playing && fallback.mode === "direct" && fallback.size === 1234, "Match tab media by video ID");
mediaEntries = [item(playing.replace("123", "456"))];
expect(!await clickVideo(), "Do not submit a mismatched clip or send the page back to yt-dlp");
events.performance = { getEntriesByType: () => [{ name: playing }] };
expect((await clickVideo()).url === playing, "Recover playback after reload");
const popupChoice = await new Promise((resolve) => onTopMessage(
  { action: "douyinVideo", url: "https://www.douyin.com/video/123" }, { id: api.runtime.id }, resolve,
));
expect(popupChoice.url === playing, "Popup uses the same active video");
prefs.token = "test-only";
status = 202;
api.tabs.sendMessage = async (id, msg) => id === 4 && msg.action === "douyinVideo" &&
  msg.url === "https://www.douyin.com/video/123" ? popupChoice : null;
const fromPopup = (tabId) => new Promise((resolve) => onWorkerMessage(
  { action: "send", entry: item(pageLocation.href, "Trang"), tabId }, { id: api.runtime.id }, resolve,
));
expect((await fromPopup(4)).ok && body.url === playing && body.mode === "direct", "Resolve the popup page before sending");
expect(!(await fromPopup(5)).ok, "No page fallback in another tab");
events.performance = null;
mediaEntries = [1, 2].map((i) => item("https://v.douyinvod.com/" + i + "?mime_type=video_mp4", "Video", 1048576 * i));
sent = null;
listeners.pointermove({ isTrusted: true, clientX: 110, clientY: 120, composedPath: () => [clip, post] });
raf();
root.querySelector("#go").onclick({ isTrusted: true });
await new Promise((resolve) => setTimeout(resolve, 0));
expect(!sent && !root.querySelector("section").hidden && root.querySelectorAll(".choice").length === 2,
  "Ambiguous preloads require a selection");
listeners.keydown({ key: "Escape" });
await root.querySelector("#more").onclick({ isTrusted: true });
const rows = [...root.querySelectorAll(".choice input")];
rows[0].checked = rows[2].checked = true;
rows[2].onchange();
root.querySelector("#batch").onclick({ isTrusted: true });
await new Promise((resolve) => setTimeout(resolve, 0));
expect(sent.length === 2 && sent[0].url === mediaEntries[1].url && sent[1].url === "",
  "Unresolved Douyin page keeps its new position without blocking the selected video");
hideCallback();
listeners.pointermove({ isTrusted: true, clientX: 110, clientY: 120, composedPath: () => [clip, post] });
raf();
await root.querySelector("#more").onclick({ isTrusted: true });
const allSources = root.querySelector("#all input");
allSources.checked = true;
allSources.onchange();
root.querySelector("#batch").onclick({ isTrusted: true });
await new Promise((resolve) => setTimeout(resolve, 0));
expect(sent.length === 2 && sent.every((e) => e.mode === "direct"), "All Douyin sources without a duplicate page job");
hideCallback();
async function openVideoMenu() {
  listeners.pointermove({ isTrusted: true, clientX: 110, clientY: 120, composedPath: () => [clip, post] });
  raf();
  await root.querySelector("#more").onclick({ isTrusted: true });
  return [...root.querySelectorAll(".choice button")];
}
for (const site of ["www.douyin.com", "www.tiktok.com"]) {
  pageLocation.href = "https://" + site + "/@demo/video/123";
  clip.src = "blob:https://" + site + "/demo";
  const host = site.includes("douyin") ? "v.douyinvod.com" : "v.tiktokcdn.com";
  const base = "https://" + host + "/";
  const flag = site.includes("douyin") ? "wm=0" : "no_watermark=1";
  const clean = base + "clean.mp4?" + flag + "&item_id=123&part=a%2Fb";
  mediaEntries = [
    item(clean), item(base + "play.mp4"), item(base + "unknown.mp4"),
    item(base + "playwm/marked.mp4"), item(base + "marked2.mp4?watermark=1"),
    item(base + "preload.mp4?watermark=0&aweme_id=456"),
  ];
  const buttons = await openVideoMenu();
  expect(buttons.length === mediaEntries.length + 1 && buttons[0].title === "clean.mp4" &&
    buttons[1].title === "play.mp4" && buttons[2].title === "unknown.mp4",
    site + " prefers non-watermarked playback while keeping other choices");
  buttons[0].onclick({ isTrusted: true });
  await new Promise((resolve) => setTimeout(resolve, 0));
  expect(sent.url === clean && sent.mode === "direct", site + " sends the original URL from the first row");
  hideCallback();
}
pageLocation.href = "https://www.douyin.com/video/123";
clip.src = "blob:https://www.douyin.com/demo";
mediaEntries = [item("https://v.douyinvod.com/marked.mp4?wm=1"), item("https://v.douyinvod.com/clean.mp4?watermark=0")];
sent = null;
listeners.pointermove({ isTrusted: true, clientX: 110, clientY: 120, composedPath: () => [clip, post] });
raf();
root.querySelector("#go").onclick({ isTrusted: true });
await new Promise((resolve) => setTimeout(resolve, 0));
expect(!sent && root.querySelectorAll(".choice button").length === 2, "Douyin fallback still asks before sending");
root.querySelector(".choice button").onclick({ isTrusted: true });
await new Promise((resolve) => setTimeout(resolve, 0));
expect(sent.url === mediaEntries[1].url, "Douyin fallback prefers watermark=0");
hideCallback();
// TikTok paints the player through a transparent video below a separate controls layer.
pageLocation.href = "https://www.tiktok.com/@demo/video/123?from=test";
post.dataset.e2e = "recommend-list-item-container";
clip.style.opacity = "0";
clip.src = "blob:https://www.tiktok.com/demo";
doc.elementsFromPoint = () => [cover, clip, post, doc.body];
hover(110, 120);
expect(raised && px("left") >= 0 && px("left") < 320, "TikTok overlay inside the player despite external controls");
const tiktokUrl = "https://v16-webapp-prime.tiktok.com/video/tos/region/bucket/abc/?mime_type=video_mp4&signature=sample";
const otherUrl = tiktokUrl.replace("/abc/", "/xyz/");
const data = doc.createElement("script");
const playbackCheck = doc.createElement("video");
playbackCheck.src = "https://sf16-website-login.neutral.ttwstatic.com/obj/tiktok_web/playback1.mp4";
doc.body.append(playbackCheck);
data.id = "__UNIVERSAL_DATA_FOR_REHYDRATION__";
data.textContent = JSON.stringify({ __DEFAULT_SCOPE__: { "webapp.video-detail": { itemInfo: {
  itemStruct: { id: "123", desc: "Chuyến đi mùa hè", video: { playAddr: tiktokUrl,
    bitrateInfo: [{PlayAddr:{UrlList:[tiktokUrl.replace("/abc/", "/hd/")]}}] } },
} } } });
doc.body.append(data);
mediaEntries = [item(otherUrl, "Video", 400), item(tiktokUrl, "Video", 600), item(playbackCheck.src),
  item(tiktokUrl.replace("/abc/", "/hd/").replace("sample","renewed"), "Video", 900)];
const scanTikTok = () => new Promise((resolve) => onTopMessage(
  {action: "scan"}, {id: "sudm"}, resolve,
));
const ttList = await scanTikTok();
chrome.tabs.query = async () => [{id: 4, url: pageLocation.href}];
chrome.tabs.sendMessage = async () => ttList;
chrome.runtime.sendMessage = async (msg) => msg.action === "list" ? mediaEntries : {ok: true};
await scan();
selectTab(1);
const ttRows = [...popup.querySelectorAll("#entries .row")];
expect(ttRows[0].querySelector(".media-title").textContent.includes("Chuyến đi mùa hè") &&
  ttRows[0].textContent.includes("600 B"), "Title and size for the exact TikTok stream");
expect(ttRows.length === 3 && ttRows[1].textContent.includes("Chuyến đi mùa hè") &&
  ttRows[1].textContent.includes("900 B"), "Match related bitrates and omit TikTok's internal playback check");
expect(!ttRows[2].textContent.includes("Chuyến đi mùa hè") &&
  !ttRows[2].querySelector(".media-title").textContent.includes("tiktok.com"), "No false caption or host as video name");
playbackCheck.remove();
expect((await clickVideo()).url === tiktokUrl, "TikTok player uses its own playback source");
// Compare the actual menu click with a quick click, with competing preloads and a stale playAddr.
const renewed = tiktokUrl.replace("sample", "renewed");
const originalEntries = mediaEntries;
mediaEntries = [item(otherUrl, "Video", 9000), item(renewed + "&item_id=456", "Video", 800),
  item(renewed, "Video", 600, "", "video/mp4")];
const quick = await clickVideo();
expect(quick.url === renewed && quick.caption === "Chuyến đi mùa hè" && quick.size === 600,
  "Quick TikTok download follows the named source with its current signed URL");
const namedRow = (await openVideoMenu()).find((button) => button.title === "Chuyến đi mùa hè");
expect(namedRow && namedRow.textContent.includes("600 B"), "Named menu row carries the same playback size");
namedRow.onclick({isTrusted:true});
await settle();
expect(sent.url === quick.url && sent.caption === quick.caption && sent.size === quick.size,
  "One tap and the titled row send the very same video");
hideCallback();
mediaEntries = [item(otherUrl, "Video", 9000)];
events.performance = {getEntriesByType: () => [{name:renewed}, {name:otherUrl}, {name:tiktokUrl, responseStatus:403}]};
expect((await clickVideo()).url === renewed, "Reloaded extension recovers only the matching resource");
events.performance = null;
clip.src = "https://www.tiktok.com/aweme/v1/play/";
expect((await clickVideo()).url === tiktokUrl, "Temporary player redirect cannot replace the titled MP4");
clip.src = "blob:https://www.tiktok.com/demo";
mediaEntries = originalEntries;
// The first click can arrive before TikTok inserts the caption and playback details.
data.remove();
hover(110, 120);
sent = null;
const earlyClick = root.querySelector("#go").onclick({ isTrusted: true });
await settle();
expect(!sent, "Do not send the page URL while the named source is still loading");
doc.body.append(data);
hideCallback();
await earlyClick;
expect(sent?.url === tiktokUrl && sent.caption === "Chuyến đi mùa hè", "Wait for the named row on the first click");
hideCallback();
const normalSend = overlayApi.runtime.sendMessage;
let finishList;
overlayApi.runtime.sendMessage = (msg) => msg.action === "list" ?
  new Promise((resolve) => finishList = resolve) : normalSend(msg);
hover(110, 120);
sent = null;
const pendingClick = root.querySelector("#go").onclick({isTrusted:true});
pageLocation.href = "https://www.tiktok.com/@demo/video/456";
finishList(mediaEntries);
await pendingClick;
expect(!sent, "A quick click cannot target the next TikTok post after navigation");
pageLocation.href = "https://www.tiktok.com/@demo/video/123?from=test";
overlayApi.runtime.sendMessage = normalSend;
const tabPage = pageLocation.href;
api.tabs.get = async (id) => ({id, url: pageLocation.href});
api.tabs.connect = (id, { name, frameId }) => {
  expect(id === 4 && frameId === 0, "Use only the selected main frame");
  const ports = [0,1].map((index) => ({
    name, sender: {id: "sudm"},
    onMessage: {addListener(fn) {this.receive = fn;}},
    onDisconnect: {addListener(fn) {this.close = fn;}},
    postMessage(msg) {queueMicrotask(() => ports[1-index].onMessage.receive(structuredClone(msg)));},
    disconnect() {queueMicrotask(() => ports[1-index].onDisconnect.close?.());},
  }));
  onTabConnect(ports[1]);
  return ports[0];
};
const sendTikTok = (entry) => new Promise((resolve) => onWorkerMessage(
  {action:"send", entries:[entry], tabId:4, sourcePage:tabPage},
  {id:"sudm", url:"chrome-extension://sudm/popup.html", tab:{id:8,url:"chrome-extension://sudm/popup.html"}}, resolve,
));
const selectedVideo = {...ttList.find((e) => e.url === tiktokUrl), size:6};
expect((await sendTikTok(selectedVideo)).ok && body.url === tiktokUrl, "Ordinary send with no site opt-in");
prefs.sessionOrigins = [pageLocation.origin];
let flow = [], received = "", prompt;
tabFetch = async (url, opts) => {
  expect(url === tiktokUrl && opts.credentials === "include" && opts.redirect === "error" &&
    !JSON.stringify(opts).includes(prefs.token), "Only the selected stream in its page context");
  flow.push(opts.method);
  return new Response(opts.method === "HEAD" ? null : "abcdef",
    {headers: {"Content-Type":"video/mp4", "Content-Length":"6"}});
};
sessionFetch = async (url, opts) => {
  const action = url.split("/").pop();
  flow.push(action);
  if (action === "prompt") {
    prompt = JSON.parse(opts.body);
    return new Response("a".repeat(32), {status:202});
  }
  if (action === "poll") return new Response("b".repeat(32));
  if (action === "data") received += new TextDecoder().decode(opts.body);
  return new Response("");
};
expect((await sendTikTok(selectedVideo)).ok, "Accept selected TikTok video");
await settle();
expect(flow.join() === "HEAD,prompt,poll,GET,data,end" && received === "abcdef", "TikTok video transferred by the tab");
expect(prompt.filename === "Chuyến đi mùa hè.mp4" && prompt.size === 6 &&
  !JSON.stringify(prompt).includes("?"), "Title with no signed query sent to desktop");
const transferVideo = tabFetch;
tabFetch = async (url, opts) => {
  const result = await transferVideo(url, opts);
  if (opts.method === "GET") {
    prefs.sessionOrigins = [];
    await updateTop({sessionOrigins:{newValue:[]}}, "local");
  }
  return result;
};
flow = [];
expect((await sendTikTok(selectedVideo)).ok, "Start TikTok transfer before opt-out");
await settle();
expect(flow.join() === "HEAD,prompt,poll,GET,fail", "Stop the file when the site opt-in is revoked");
prefs.sessionOrigins = [pageLocation.origin];
tabFetch = transferVideo;
flow = [];
api.tabs.get = async (id) => ({id, url:tabPage, incognito:true});
expect(!(await sendTikTok(selectedVideo)).ok && !flow.length, "No TikTok transfer from a private tab");
api.tabs.get = async (id) => ({id, url:tabPage.replace("123","456")});
expect(!(await sendTikTok(selectedVideo)).ok && !flow.length, "Reject a stale popup after the tab changes");
api.tabs.get = async (id) => ({id, url:tabPage});
expect(!(await sendTikTok({...selectedVideo, size:7})).ok && flow.join() === "HEAD", "Check selected video length");
flow = [];
tabFetch = async () => new Response(null, {status:403});
expect(!(await sendTikTok(selectedVideo)).ok && !flow.length, "Rejected tab probe never queues a broken direct link");
tabFetch = sessionFetch = undefined;
delete prefs.sessionOrigins;
pageLocation.href = "https://www.tiktok.com/@demo/video/456";
expect(!(await scanTikTok()).some((e) => e.url === tiktokUrl), "Ignore stale detail data after navigation");
data.remove();
clip.style.opacity = "";
delete post.dataset.e2e;
doc.elementsFromPoint = () => [clip, post, doc.body];
pageLocation.href = "https://nottiktok.com/video/123";
clip.src = "https://example.org/current.mp4?wm=1";
expect((await openVideoMenu())[0].title === "current.mp4", "Unrelated sites keep the hovered item first");
status = 200;
actions.length = 0;
overlayApi.runtime.sendMessage = (m) => new Promise((resolve) =>
  onWorkerMessage(m, {id: api.runtime.id, tab:{id:4}}, resolve));
await root.querySelector("#quality").onclick({isTrusted:true});
expect(actions.join() === "formats" && body.url === clip.src, "Inspect the hovered source");
status = 202;
root.querySelectorAll(".formats button")[1].onclick({isTrusted:true});
await settle();
expect(actions.join() === "formats,prompt" && body.mode === "media" && body.output === "mp3" &&
  body.url === clip.src && body.size === 0, "Overlay audio selection");
clip.paused = false;
clip.readyState = 3;
clip.videoHeight = 720;
clip.duration = Infinity;
const childSource = doc.createElement("source");
childSource.src = alternate.url;
clip.append(childSource);
let scanned;
onTopMessage({action:"scan"}, {id:"sudm"}, (list) => scanned = list);
const scannedVideo = scanned.find((e) => e.url === clip.src);
expect(scannedVideo.playing && scannedVideo.details.join() === "720p,Trực tiếp" &&
  scanned.some((e) => e.url === alternate.url && e.group === scannedVideo.group), "Actual video scan and sibling sources");
const canvasCreate = doc.createElement;
let denied = false;
doc.createElement = (tag) => tag !== "canvas" ? canvasCreate(tag) : {
  getContext: () => ({ drawImage() {} }),
  toDataURL: () => {
    if (denied) throw new Error("Cross origin frame");
    return "data:image/jpeg;base64,AA==";
  },
};
for (let i = 0; i < 125; i++) {
  const photo = doc.createElement("img");
  photo.src = "https://example.org/picture-" + i + ".jpg";
  photo.getBoundingClientRect = bounds(0);
  doc.body.prepend(photo);
}
const preloaded = doc.createElement("video");
preloaded.paused = true;
preloaded.src = "https://example.org/next.mp4";
doc.body.prepend(preloaded);
clip.videoWidth = 1280;
onTopMessage({action:"scan"}, {id:"sudm"}, (list) => scanned = list);
expect(scanned.length === 120 && scanned[0].url === clip.src && scanned[0].thumbnail?.startsWith("data:image/jpeg"),
  "Playing video and local thumbnail survive a large gallery and preloaded video");
denied = true;
onTopMessage({action:"scan"}, {id:"sudm"}, (list) => scanned = list);
expect(scanned[0].playing && !scanned[0].thumbnail, "Cross-origin frame keeps playable source without thumbnail");
console.log("Extension, filenames, download takeover, fallback, hover and media format checks passed");
