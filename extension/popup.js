const $ = (id) => document.getElementById(id);
const send = (msg) => chrome.runtime.sendMessage(msg);
// Capture only bundled text before user input and media names are rendered.
const translations = {
  "Cài đặt": "Settings",
  "Gửi đến SuDM": "Send to SuDM",
  "Quét lại": "Scan again",
  "Dán mã ghép nối": "Paste pairing code",
  "Ví dụ  json, txt, svg": "e.g. json, txt, svg",
  "Ví dụ  zip, rar, iso": "e.g. zip, rar, iso",
  "Chất lượng và âm thanh từ trang": "Page quality and audio",
  "Đóng": "Close",
  "Loại nội dung": "Media type",
  "Đang kết nối…": "Connecting…",
  "Thử lại": "Retry",
  "Nếu phiên bản vẫn khác nhau, nạp đúng thư mục extension từ SuDM.": "If the versions still differ, load the extension folder from SuDM.",
  "Tải lại tiện ích": "Reload extension",
  "Mã ghép nối từ SuDM → Tiện ích trình duyệt": "Pairing code from SuDM → Browser extension",
  "Kết nối": "Connect",
  "Bộ lọc bắt lượt tải": "Download filters",
  "Bỏ qua tệp nhỏ hơn (MB)": "Skip files smaller than (MB)",
  "Để trình duyệt tải": "Download in browser",
  "Vẫn bắt dù tệp nhỏ": "Always capture even if small",
  "Nhập đuôi tệp cách nhau bằng dấu phẩy. Tệp chưa rõ dung lượng vẫn được bắt. Chọn 0 để bỏ giới hạn.": "Separate extensions with commas. Files of unknown size are still captured. Use 0 for no limit.",
  "Lưu bộ lọc": "Save filters",
  "Chất lượng": "Quality",
  "Chọn tất cả": "Select all",
  "Bỏ chọn": "Deselect",
  "Bắt lượt tải từ trình duyệt": "Capture browser downloads",
  "Hiện nút tải nổi": "Show floating download button",
  "Dùng SuDM trên": "Use SuDM on",
  "Tải tệp cần đăng nhập": "Downloads requiring sign-in",
  "Chỉ cho trang này. Giữ trình duyệt mở để chuyển tệp cho SuDM. Cookie ở lại trong trình duyệt.": "For this site only. Keep your browser open while sending files to SuDM. Cookies stay in your browser.",
  "Giữ Alt khi nhấp vào liên kết để tải bằng trình duyệt.": "Hold Alt while clicking a link to download in your browser."
};
const labels = [];
for (const el of document.body.querySelectorAll("*")) {
  for (const node of el.childNodes) {
    if (node.nodeType !== 3) continue;
    const key = node.textContent.trim();
    if (!Object.hasOwn(translations, key)) continue;
    const vi = node.textContent;
    labels.push(() => node.textContent = sudmText(vi, vi.replace(key, translations[key])));
  }
  for (const attr of ["title", "placeholder", "aria-label"]) {
    const key = el.getAttribute(attr);
    if (Object.hasOwn(translations, key)) labels.push(() => el.setAttribute(attr, sudmText(key, translations[key])));
  }
}
let hint = $("note").textContent;
function applyLanguage(english) {
  if (sudmEnglish === english) return;
  sudmEnglish = english;
  document.documentElement.lang = english ? "en" : "vi";
  for (const update of labels) update();
  hint = sudmText("Giữ Alt khi nhấp vào liên kết để tải bằng trình duyệt.", "Hold Alt while clicking a link to download in your browser.");
  if (!$("note").className) $("note").textContent = hint;
  $("page").innerHTML = pageSent ? icon("check") + sudmText("Đã gửi trang đến SuDM", "Page sent to SuDM")
    : icon("cloud-download") + sudmText("Tải video từ trang này", "Download page video");
  render();
}
const selected = new Set(), sent = new Set();
let tab, entries = [], active = "Tất cả", busy = false, pageSent = false;
let checkId = 0, scanId = 0;
function note(r) {
  $("note").className = r.ok ? "ok" : "warn";
  $("note").textContent = r.message;
}
function settings(open) {
  $("settings").hidden = !open;
  $("config").setAttribute("aria-expanded", String(open));
  $("config").setAttribute("aria-label", open ? sudmText("Đóng cài đặt", "Close settings") : sudmText("Cài đặt", "Settings"));
  $("config").innerHTML = icon(open ? "x" : "settings", 16);
  $("media").hidden = open || !$("site").checked || !webUrl(tab?.url);
}
function disconnected(result) {
  $("status").textContent = result.pairing ? sudmText("Cần ghép nối", "Pairing required") : sudmText("Chưa kết nối", "Disconnected");
  $("status").className = "warn";
  $("mismatch").hidden = true;
  $("offline").hidden = false;
  $("reason").textContent = result.message;
  if (result.pairing) settings(true);
}
async function connect(token) {
  const id = ++checkId;
  $("retry").disabled = true;
  let result;
  try {
    result = await send({ action: "check", token });
    if (id !== checkId) return;
    if (!result?.ok) {
      disconnected(result || { message: sudmText("Không nhận được phản hồi từ SuDM.", "No response from SuDM.") });
      if (token) settings(true);
      return;
    }
    if (token) await chrome.storage.local.set({ token });
  } catch {
    if (id === checkId) disconnected({ message: sudmText("Không thể kết nối. Hãy tải lại tiện ích.", "Cannot connect. Reload the extension.") });
    return;
  } finally {
    if (id === checkId) $("retry").disabled = false;
  }
  if (id !== checkId) return;
  if (result.language === "en" || result.language === "vi") {
    const english = result.language === "en";
    if (sudmEnglish !== english) {
      applyLanguage(english);
      await chrome.storage.local.set({ sudmEnglish: english });
      if (id !== checkId) return;
    }
  }
  const version = chrome.runtime.getManifest().version;
  const desktop = /^SuDM (\d+\.\d+\.\d+)$/.exec(result.message)?.[1];
  $("status").textContent = sudmText("Đã kết nối · Tiện ích ", "Connected · Extension ") + version;
  $("status").className = "ok";
  $("offline").hidden = true;
  if ($("note").className === "warn") {
    $("note").className = "";
    $("note").textContent = hint;
  }
  $("mismatch").hidden = desktop === version;
  $("versions").textContent = "SuDM " + (desktop || sudmText("bản cũ", "older version")) + sudmText(" · Tiện ích ", " · Extension ") + version;
  settings(false);
  if (token) {
    note({ ok: true, message: sudmText("Đã ghép nối với SuDM trên máy tính.", "Paired with SuDM on your PC.") });
    $("code").value = "";
  }
}
function matches(entry, name) {
  return name === "Tất cả" || name === entry.kind ||
    (name === "Video" && ["Trang", "HLS", "DASH"].includes(entry.kind));
}
function visible() {
  return entries.filter((e) => matches(e, active) && !sent.has(e.url));
}
function selection() {
  const available = visible();
  const count = available.filter((e) => selected.has(e.url)).length;
  $("all").checked = count > 0 && count === available.length;
  $("all").indeterminate = count > 0 && count < available.length;
  $("all").disabled = busy || !available.length;
  $("batch").disabled = busy || !selected.size;
  $("batch").className = selected.size ? "gold" : "";
  $("clearSelection").hidden = !selected.size;
  $("clearSelection").disabled = busy;
  $("batch").textContent = busy ? sudmText("Đang gửi…", "Sending…") : selected.size ? sudmText("Gửi ", "Send ") + selected.size + sudmText(" mục", " selected") : sudmText("Gửi đến SuDM", "Send to SuDM");
}
async function submit(items, page = false) {
  if (busy || !items.length || !$("site").checked) return;
  busy = true;
  $("refresh").disabled = true;
  $("site").disabled = true;
  $("page").disabled = true;
  render();
  try {
    const result = await send({ action: "send", entries: items, tabId: tab.id, sourcePage: tab.url });
    if (result.offline || result.pairing) disconnected(result);
    note(result.ok ? { ok: true, message: sudmText("Đã gửi đến SuDM. Xác nhận trong cửa sổ tải xuống.", "Sent to SuDM. Confirm in the download dialog.") } : result);
    if (result.ok) {
      if (!$("offline").hidden) await connect();
      if (page) {
        pageSent = true;
        $("page").innerHTML = icon("check") + sudmText("Đã gửi trang đến SuDM", "Page sent to SuDM");
      }
      for (const e of items) {
        if (page || e.output) continue;
        sent.add(e.url);
        selected.delete(e.url);
      }
      closeFormats();
    }
  } catch {
    disconnected({ message: sudmText("Không thể liên hệ SuDM. Hãy mở ứng dụng rồi thử lại.", "Cannot reach SuDM. Open the app and try again.") });
    note({ message: sudmText("Không thể liên hệ SuDM. Giữ Alt và nhấp lại liên kết để tải bằng trình duyệt.", "Cannot reach SuDM. Hold Alt and click the link again to download in your browser.") });
  } finally {
    busy = false;
    $("refresh").disabled = false;
    $("site").disabled = false;
    $("page").disabled = pageSent || !webUrl(tab?.url);
    render();
  }
}
function closeFormats() {
  $("formats").hidden = true;
  $("sources").hidden = false;
  $("choices").replaceChildren();
}
function formats(entry) {
  if (busy || !entry || !$("site").checked) return;
  $("sources").hidden = true;
  $("formats").hidden = false;
  $("source").replaceChildren(mediaTitle(mediaLabel(entry, entries.indexOf(entry) + 1)));
  const panel = document.createElement("div");
  $("choices").replaceChildren(panel);
  showFormats(panel, entry, (choice) => submit([choice]), tab.id);
}
function choose(items, checked) {
  const next = new Set(selected);
  for (const entry of items) {
    if (checked) next.add(entry.url);
    else next.delete(entry.url);
  }
  if (next.size > 128) {
    note({ message: sudmText("Mỗi lần gửi tối đa 128 mục. Hãy chia nhỏ danh sách.", "Send up to 128 items at once. Split the list.") });
    return false;
  }
  selected.clear();
  for (const url of next) selected.add(url);
  return true;
}
function render() {
  $("tabs").replaceChildren();
  $("entries").replaceChildren();
  for (const name of ["Tất cả", "Video", "Âm thanh", "Ảnh"]) {
    const b = document.createElement("button");
    b.textContent = displayKind(name) + " " + entries.filter((e) => matches(e, name)).length;
    b.className = active === name ? "on" : "";
    b.setAttribute("aria-pressed", String(active === name));
    b.onclick = () => {
      active = name;
      $("entries").scrollTop = 0;
      render();
    };
    $("tabs").append(b);
  }
  const counts = new Map();
  for (const entry of entries) {
    if (!matches(entry, active)) continue;
    const row = document.createElement("div"), label = document.createElement("label");
    row.className = entry.playing ? "row playing" : "row";
    const box = document.createElement("input"), symbol = document.createElement("span");
    box.type = "checkbox";
    box.checked = selected.has(entry.url);
    box.disabled = busy || sent.has(entry.url);
    box.onchange = () => {
      if (!choose([entry], box.checked)) box.checked = false;
      selection();
    };
    symbol.innerHTML = icon(entry.kind === "Ảnh" ? "image" : entry.kind === "Âm thanh" ? "file-music" : "film");
    if (entry.thumbnail?.startsWith("data:image/jpeg;base64,")) {
      const img = document.createElement("img");
      img.width = 48;
      img.height = 27;
      img.alt = "";
      img.src = entry.thumbnail;
      symbol.replaceChildren(img);
    }
    const text = document.createElement("div"), meta = document.createElement("small");
    const number = (counts.get(entry.kind) || 0) + 1;
    counts.set(entry.kind, number);
    text.append(mediaTitle(mediaLabel(entry, number)));
    if (entry.caption) text.className = "caption";
    text.title = entry.caption || entry.name;
    const size = entry.mode === "direct" && entry.size > 0 ? mediaSize(entry.size) : "";
    meta.textContent = [entry.playing && sudmText("Đang phát", "Playing"), entry.group && entry.variants > 1 && sudmText("Nhóm ", "Group ") + entry.group,
      size, ...(entry.details || []), tiktokMedia(webUrl(entry.url)) ? "TikTok" : siteHost(entry.url)].filter(Boolean).join(" · ");
    text.append(meta);
    label.append(box, symbol, text);
    const b = document.createElement("button");
    b.innerHTML = icon(sent.has(entry.url) ? "check" : "download", 16);
    b.title = sent.has(entry.url) ? sudmText("Đã gửi", "Sent") : sudmText("Gửi đến SuDM", "Send to SuDM");
    b.setAttribute("aria-label", b.title + " · " + mediaLabel(entry, number));
    b.disabled = box.disabled;
    b.onclick = () => submit([entry]);
    row.append(label, b);
    if (entry.kind !== "Ảnh") {
      const pick = document.createElement("button");
      pick.title = sudmText("Chất lượng và âm thanh", "Quality and audio");
      pick.setAttribute("aria-label", pick.title + " · " + mediaLabel(entry, number));
      pick.innerHTML = icon("settings", 16);
      pick.onclick = () => formats(entry);
      row.append(pick);
    }
    $("entries").append(row);
  }
  $("selection").hidden = !$("entries").childElementCount && !selected.size;
  if (!$("entries").childElementCount) {
    $("entries").innerHTML = sudmText("<p>Chưa thấy nội dung phù hợp. Hãy phát video rồi quét lại.</p>", "<p>No media found. Play a video and scan again.</p>");
  }
  selection();
}
async function scan() {
  const id = ++scanId;
  const [current] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (id !== scanId) return;
  if (current?.id !== tab?.id || current?.url !== tab?.url) {
    selected.clear();
    sent.clear();
    pageSent = false;
    active = "Tất cả";
    entries = [];
    $("page").innerHTML = icon("cloud-download") + sudmText("Tải video từ trang này", "Download page video");
    closeFormats();
    render();
  }
  tab = current;
  const host = siteHost(tab?.url);
  $("host").textContent = host;
  $("siteRow").hidden = !host;
  const { excludedSites = [], sessionOrigins = [] } = await chrome.storage.local.get(["excludedSites", "sessionOrigins"]);
  if (id !== scanId) return;
  $("site").checked = !excludedSites.includes(host);
  const origin = webUrl(tab?.url);
  $("sessionRow").hidden = origin?.protocol !== "https:" || tab?.incognito || !$("site").checked;
  $("session").checked = sessionOrigins.includes(origin?.origin);
  $("media").hidden = !$("settings").hidden || !$("site").checked;
  $("page").disabled = pageSent || !host;
  if (!$("site").checked || !host) {
    $("media").hidden = true;
    return note({ ok: true, message: host ? sudmText("Trình duyệt sẽ tải tệp trên trang này.", "Your browser will download files on this site.") : sudmText("Hãy mở một trang HTTP hoặc HTTPS.", "Open an HTTP or HTTPS page.") });
  }
  const getMedia = () => chrome.tabs.sendMessage(tab.id, { action: "scan" }, { frameId: 0 });
  let dom = await getMedia().catch(() => null);
  if (id !== scanId) return;
  if (!Array.isArray(dom)) {
    try {
      await chrome.scripting.executeScript({ target: { tabId: tab.id }, files: ["detect.js", "overlay.js"] });
      if (id !== scanId) return;
      dom = await getMedia();
    } catch {
      if (id !== scanId) return;
      note({ message: sudmText("Hãy cho phép SuDM truy cập trang này rồi tải lại tab.", "Allow SuDM to access this site and reload the tab.") });
    }
  }
  if (id !== scanId) return;
  const network = await send({ action: "list", tabId: tab.id }).catch(() => []);
  if (id !== scanId) return;
  const sources = new Map();
  for (const e of Array.isArray(dom) ? dom : []) {
    if (!webUrl(e.url)) continue;
    const previous = sources.get(e.url);
    if (!previous || (e.playing && !previous.playing)) sources.set(e.url, e);
  }
  for (const e of Array.isArray(network) ? network : []) {
    const u = webUrl(e.url);
    if (!u || tiktokTestClip(u)) continue;
    const merged = { ...sources.get(e.url), ...e };
    if (!merged.caption && e.kind === "Video" && tiktokMedia(u)) {
      const player = [...sources.values()].find((v) => v.paths?.includes(u.pathname));
      if (player) {
        merged.caption = player.caption;
        merged.group = player.group;
      }
    }
    sources.set(e.url, merged);
  }
  entries = [...sources.values()];
  for (const url of selected) if (!sources.has(url)) selected.delete(url);
  const players = new Set(entries.filter((e) => e.playing).map((e) => e.group));
  const rank = (e) => e.kind === "Ảnh" ? 2 : e.group && players.has(e.group) ? 0 : 1;
  const counts = new Map();
  for (const e of entries) {
    if (e.group) counts.set(e.group, (counts.get(e.group) || 0) + 1);
  }
  for (const e of entries) e.variants = counts.get(e.group);
  entries.sort((a, b) => rank(a) - rank(b) || (a.group || 999) - (b.group || 999) ||
    Number(!!b.playing) - Number(!!a.playing));
  render();
}
$("refresh").innerHTML = icon("refresh-cw", 16);
$("refresh").onclick = async () => {
  if (busy) return;
  closeFormats();
  await Promise.all([connect(), scan()]);
};
$("retry").onclick = () => connect();
$("clearSelection").onclick = () => {
  selected.clear();
  render();
};
$("reload").onclick = () => chrome.runtime.reload();
$("config").onclick = () => settings($("settings").hidden);
$("page").innerHTML = icon("cloud-download") + sudmText("Tải video từ trang này", "Download page video");
$("page").onclick = () => submit([item(tab.url, "Trang")], true);
$("quality").onclick = () => formats(item(tab.url, "Trang"));
$("closeFormats").innerHTML = icon("x", 16);
$("closeFormats").onclick = closeFormats;
$("all").onchange = () => {
  choose(visible(), $("all").checked);
  render();
};
$("batch").onclick = () => submit(entries.filter((e) => selected.has(e.url)));
$("pair").onsubmit = (e) => {
  e.preventDefault();
  const token = $("code").value.trim();
  if (/^[0-9a-f]{32}$/.test(token)) connect(token);
  else note({ message: sudmText("Mã cần có 32 ký tự. Sao chép lại từ SuDM.", "Enter a 32-character code. Copy it from SuDM.") });
};
$("filters").onsubmit = async (e) => {
  e.preventDefault();
  const skip = suffixes($("skipTypes").value), force = suffixes($("forceTypes").value);
  if ([...skip, ...force].some((s) => !/^[a-z0-9_-]+(\.[a-z0-9_-]+)*$/.test(s))) {
    return note({ message: sudmText("Đuôi tệp không hợp lệ. Ví dụ hợp lệ là zip, .mp4, tar.gz.", "Invalid file extension. Examples include zip, .mp4 and tar.gz.") });
  }
  if (force.some((s) => skip.includes(s))) return note({ message: sudmText("Mỗi đuôi tệp chỉ được nằm trong một danh sách.", "Each extension can only appear in one list.") });
  await chrome.storage.local.set({ minMB: Number($("minMB").value), skipTypes: skip.join(", "), forceTypes: force.join(", ") });
  settings(false);
  note({ ok: true, message: sudmText("Đã lưu bộ lọc bắt lượt tải.", "Download filters saved.") });
};
for (const id of ["overlay", "intercept"]) {
  $(id).onchange = () => chrome.storage.local.set({ [id]: $(id).checked });
}
$("session").onchange = async () => {
  const url = webUrl(tab?.url);
  if (url?.protocol !== "https:" || tab.incognito) return;
  const enabled = $("session").checked;
  const { sessionOrigins = [] } = await chrome.storage.local.get("sessionOrigins");
  const origins = new Set(sessionOrigins);
  if (enabled) origins.add(url.origin);
  else origins.delete(url.origin);
  await chrome.storage.local.set({ sessionOrigins: [...origins] });
  note({ ok: true, message: enabled ? sudmText("Bấm tải tệp trên trang rồi xác nhận trong SuDM.", "Click download on the page and confirm in SuDM.") : sudmText("Đã tắt tải tệp cần đăng nhập trên trang này.", "Authenticated downloads turned off for this site.") });
};
$("site").onchange = async () => {
  const host = siteHost(tab?.url);
  if (!host) return;
  const { excludedSites = [] } = await chrome.storage.local.get("excludedSites");
  const sites = new Set(excludedSites);
  if ($("site").checked) sites.delete(host);
  else sites.add(host);
  await chrome.storage.local.set({ excludedSites: [...sites] });
  closeFormats();
  selected.clear();
  sent.clear();
  $("note").textContent = hint;
  await scan();
};
chrome.storage.local.get(["overlay", "intercept", "minMB", "skipTypes", "forceTypes", "sudmEnglish"]).then((v) => {
  if (sudmEnglish === undefined) applyLanguage(v.sudmEnglish === true);
  $("overlay").checked = v.overlay !== false;
  $("intercept").checked = v.intercept !== false;
  $("minMB").value = v.minMB ?? 0;
  $("skipTypes").value = v.skipTypes || "";
  $("forceTypes").value = v.forceTypes || "";
});
settings(false);
connect();
scan();
