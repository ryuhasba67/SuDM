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
expect(social("https://v.douyin.com/-Example/") && social("https://www.douyin.com/?modal_id=123"), "Douyin links");
expect(!social("https://www.facebook.com/watch/") && !social("https://notdouyin.com/video/123"), "No feed or lookalike");
const manifest = JSON.parse(read("extension/manifest.json"));
for (
  const file of [
    ...Object.values(manifest.icons),
    manifest.action.default_popup,
    manifest.background.service_worker,
    ...manifest.content_scripts[0].js,
  ]
) Deno.statSync("extension/" + file);
const { document: popup } = parseHTML(read("extension/popup.html"));
const chrome = {
  runtime: { getManifest: () => manifest, sendMessage: async (m) => m.action === "list" ? [] : { ok: true, message: "SuDM 0.2.9" } },
  tabs: {
    query: async () => [{ id: 1, url: "https://example.org/" }],
    sendMessage: async () => [item("https://example.org/a.mp4", "Video")],
  },
  storage: { local: { get: async () => ({}) } },
};
const scan = new Function(
  "chrome",
  "document",
  read("extension/icons.js") + "\n" + read("extension/detect.js") + "\n" + read("extension/popup.js") +
    "\nreturn Object.assign(scan,{connect})",
)(chrome, popup);
await scan();
expect(!popup.getElementById("mismatch").hidden, "Show version mismatch");
chrome.runtime.sendMessage = async () => ({ok:true,message:"SuDM " + manifest.version});
await scan.connect();
expect(popup.getElementById("mismatch").hidden, "Hide mismatch after extension upgrade");
expect(popup.getElementById("entries").textContent.includes("a.mp4"), "Popup list");
expect(manifest.permissions.includes("downloads"), "Missing browser download permission");
expect(popup.getElementById("intercept").checked, "Intercept by default");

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
let status = 202, body;
const bridge = async (url, opts) => {
  expect(opts.headers["X-SuDM-Version"] === manifest.version, "Extension version sent with request");
  actions.push(url.split("/").pop());
  body = JSON.parse(opts.body);
  if (status === 0) throw Error("offline");
  return { status, text: async () => "ok" };
};
const worker = new Function(
  "chrome",
  "importScripts",
  "fetch",
  read("extension/detect.js") + "\n" + read("extension/worker.js") + "\nreturn {pending,dispositionFilename}",
);
const { pending, dispositionFilename } = worker(api, () => {}, bridge);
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
prefs.token = "";
expect(await take() === "suggest", "Unpaired");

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
let onTopMessage, hideCallback, mediaEntries = [];
const sentItems = [];
const overlayApi = {
  storage: { local: { get: async () => ({}) }, onChanged: noop },
  runtime: {
    id: api.runtime.id,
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
    detailCalls++;
    expect(new URL(url, pageLocation).searchParams.get("aweme_id") === "123" && opts.mode === "same-origin", "Only request current Douyin video");
    return { json: async () => ({ aweme_detail: {
      aweme_id: detailId, video: { play_addr: { url_list: ["https://example.org/play.mp4"] } },
    } }) };
  },
);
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
  root.querySelector("section button").textContent.includes("movie.mp4"),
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
pageLocation.href = "https://nottiktok.com/video/123";
clip.src = "https://example.org/current.mp4?wm=1";
expect((await openVideoMenu())[0].title === "current.mp4", "Unrelated sites keep the hovered item first");
console.log("Extension, filenames, download takeover, fallback and hover checks passed");
