const $ = (id) => document.getElementById(id);
const send = (msg) => chrome.runtime.sendMessage(msg);
let tab, entries = [], active = "Tất cả";
function note(r) {
  $("note").className = r.ok ? "ok" : "warn";
  $("note").textContent = r.message;
}
async function connect(token) {
  const result = await send({ action: "check", token });
  const version = chrome.runtime.getManifest().version;
  const desktop = /^SuDM (\d+\.\d+\.\d+)$/.exec(result.message)?.[1];
  $("status").textContent = result.ok ? "Đã kết nối · Tiện ích " + version : result.message;
  $("mismatch").hidden = !result.ok || desktop === version;
  $("versions").textContent = "SuDM " + (desktop || "bản cũ") + " · Tiện ích " + version;
  $("settings").hidden = result.ok;
  if (token) {
    note(result);
    if (result.ok) {
      await chrome.storage.local.set({ token });
      $("code").value = "";
    }
  }
}
async function submit(entry, button) {
  button.disabled = true;
  try {
    const res = await send({ action: "send", entry, tabId: tab.id });
    note(res);
    if (res.ok) button.innerHTML = icon("check");
    else button.disabled = false;
  } catch {
    button.disabled = false;
    note({ message: "Không thể liên hệ SuDM" });
  }
}
function render() {
  $("tabs").replaceChildren();
  $("entries").replaceChildren();
  for (const name of ["Tất cả", "Video", "Âm thanh", "Ảnh"]) {
    const b = document.createElement("button");
    b.textContent = name;
    b.className = active === name ? "on" : "";
    b.onclick = () => {
      active = name;
      render();
    };
    $("tabs").append(b);
  }
  const counts = new Map();
  for (const entry of entries) {
    if (
      active !== "Tất cả" && active !== entry.kind &&
      !(active === "Video" && ["HLS", "DASH"].includes(entry.kind))
    ) continue;
    const row = document.createElement("div");
    row.className = "row";
    row.innerHTML = icon(
      entry.kind === "Ảnh" ? "image" : entry.kind === "Âm thanh" ? "file-music" : "film",
      21,
    );
    const text = document.createElement("div"),
      meta = document.createElement("small"),
      b = document.createElement("button");
    const number = (counts.get(entry.kind) || 0) + 1;
    counts.set(entry.kind, number);
    text.textContent = mediaLabel(entry, number);
    text.title = entry.name;
    meta.textContent = [new URL(entry.url).hostname, mediaSize(entry.size)].filter(Boolean).join(" · ");
    text.append(meta);
    b.innerHTML = icon("download", 16);
    b.title = "Gửi đến SuDM";
    b.onclick = () => submit(entry, b);
    row.append(text, b);
    $("entries").append(row);
  }
  if (!$("entries").childElementCount) {
    $("entries").innerHTML =
      "<p>Chưa thấy media phù hợp. Hãy phát video hoặc tải lại trang rồi quét lại.</p>";
  }
}
async function scan() {
  [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  $("page").disabled = !webUrl(tab?.url);
  if (!tab) return;
  const getMedia = () => chrome.tabs.sendMessage(tab.id, { action: "scan" }, { frameId: 0 });
  let dom = await getMedia().catch(() => null);
  if (!Array.isArray(dom) && webUrl(tab.url)) {
    try {
      await chrome.scripting.executeScript({ target: { tabId: tab.id }, files: ["detect.js", "overlay.js"] });
      dom = await getMedia();
    } catch {
      note({ message: "Chưa gắn được nút tải. Cho phép SuDM truy cập trang này rồi tải lại tab." });
    }
  }
  const network = await send({ action: "list", tabId: tab.id });
  entries = [
    ...new Map([...(dom || []), ...network].filter((e) => webUrl(e.url)).map((e) => [e.url, e])).values(),
  ];
  entries.sort((a, b) => Number(a.kind === "Ảnh") - Number(b.kind === "Ảnh"));
  render();
}
$("refresh").innerHTML = icon("refresh-cw", 16);
$("refresh").onclick = () => location.reload();
$("reload").onclick = () => chrome.runtime.reload();
$("config").innerHTML = icon("gear", 16);
$("config").onclick = () => {
  $("settings").hidden = !$("settings").hidden;
};
$("page").innerHTML = icon("cloud-download") + "Tải video từ trang này";
$("page").onclick = () => submit(item(tab.url, "Trang"), $("page"));
document.querySelector("form").onsubmit = (e) => {
  e.preventDefault();
  const token = $("code").value.trim();
  if (/^[0-9a-f]{32}$/.test(token)) connect(token);
  else note({ message: "Mã cần có 32 ký tự. Sao chép lại từ SuDM." });
};
$("overlay").onchange = () => chrome.storage.local.set({ overlay: $("overlay").checked });
$("intercept").onchange = () => chrome.storage.local.set({ intercept: $("intercept").checked });
chrome.storage.local.get(["overlay", "intercept"]).then((v) => {
  $("overlay").checked = v.overlay !== false;
  $("intercept").checked = v.intercept !== false;
});
connect();
scan();
