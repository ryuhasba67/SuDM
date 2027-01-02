// Classification values are protocol keys. Translate them only for display.
// Content scripts can be injected again into an existing tab.
var sudmEnglish;
function sudmText(vi, en) {
  return sudmEnglish ? en : vi;
}
function displayKind(kind) {
  if (!sudmEnglish) return kind;
  return ({ "Tất cả": "All", "Ảnh": "Image", "Âm thanh": "Audio", "Tệp": "File", "Trang": "Page" })[kind] || kind;
}
function webUrl(value) {
  try {
    const u = new URL(value);
    if (["https:", "http:"].includes(u.protocol) && !u.username && !u.password && value.length <= 16384) {
      return u;
    }
  } catch {}
}
function siteHost(url) {
  return webUrl(url)?.hostname.replace(/\.$/, "") || "";
}
function suffixes(text = "") {
  return [...new Set(text.toLowerCase().split(/[,\s;]+/).filter(Boolean).map((s) => s.replace(/^\*?\./, "")))];
}
function classify(url, type = "") {
  const parsed = webUrl(url);
  if (!parsed) return;
  const path = parsed.pathname.toLowerCase();
  const mime = type.split(";")[0].toLowerCase();
  if (/\.(m4s|ts|cmfv|cmfa|vtt|srt|mp4a)$/.test(path) || /video\/mp2t/.test(mime)) return;
  if (/\.m3u8$/.test(path) || mime.includes("mpegurl")) return "HLS";
  if (/\.mpd$/.test(path) || mime.includes("dash+xml")) return "DASH";
  if (douyinStream(parsed)) return "Video";
  if (/\.(mp4|m4v|webm|mov|mkv|flv|avi|ogv)$/.test(path) || mime.startsWith("video/")) return "Video";
  if (/\.(mp3|aac|oga|ogg|opus|wav|flac|m4a)$/.test(path) || mime.startsWith("audio/")) return "Âm thanh";
  if (
    /\.(png|jpg|jpeg|webp|avif|gif|heic|bmp|ico)$/.test(path) || /^image\/(jpeg|png|gif|webp|avif|bmp|heic|x-icon|vnd\.microsoft\.icon)/.test(mime)
  ) return "Ảnh";
}
function douyinStream(u) {
  if (!u || !/(^|\.)douyinvod\.com$/i.test(u.hostname)) return false;
  const type = u.searchParams.get("mime_type");
  return type === "video_mp4" || type === "video/mp4";
}
function tiktokMedia(u) {
  return u?.protocol === "https:" && !u.port && /^v\d+-webapp(?:-prime)?\.tiktok\.com$/i.test(u.hostname) &&
    u.pathname.startsWith("/video/tos/");
}
function tiktokTestClip(u) {
  return /(^|\.)ttwstatic\.com$/i.test(u?.hostname) && /\/playback\d+\.mp4$/i.test(u.pathname);
}
function leaf(value) {
  const name = (value || "").split(/[\\/]/).pop().replace(/[\x00-\x1f\u202a-\u202e\u2066-\u2069]/g, "").trim();
  if (name.length <= 255) return name;
  const ext = name.match(/\.[a-z0-9]{1,15}$/i)?.[0] || "";
  return name.slice(0, 255 - ext.length).replace(/[\uD800-\uDBFF]$/, "") + ext;
}
function dispositionFilename(header) {
  // Quoted names can contain semicolons. Prefer RFC 5987 filename* in UTF-8.
  let fallback = "";
  for (const match of header.matchAll(/(?:^|;)\s*filename(\*?)\s*=\s*(?:"((?:[^"\\]|\\.)*)"|([^;]*))/gi)) {
    const raw = (match[2] ?? match[3]).trim().replace(/\\(["\\])/g, "$1");
    if (!match[1]) {
      fallback = leaf(raw);
      continue;
    }
    const encoded = /^utf-8'[^']*'(.*)$/i.exec(raw);
    if (encoded) {
      try {
        const name = leaf(decodeURIComponent(encoded[1]));
        if (name) return name;
      } catch { /* fall back to the plain filename */ }
    }
  }
  return fallback;
}
function item(url, kind, size = 0, filename = "", mime = "") {
  const u = webUrl(url);
  if (!u) return;
  let name = u.pathname.split("/").pop() || u.hostname;
  try {
    name = decodeURIComponent(name);
  } catch {}
  filename = leaf(filename);
  if (!filename) {
    for (const [key, value] of u.searchParams) {
      if (/^response-content-disposition$/i.test(key)) filename = dispositionFilename(value);
      if (/^(filename|file|name|download)$/i.test(key) && /\.[a-z0-9]{1,10}$/i.test(value)) {
        filename = leaf(value);
      }
      if (filename) break;
    }
  }
  kind = kind || classify(url, mime) || "Tệp";
  return {
    url: u.href,
    kind,
    mode: ["HLS", "DASH", "Trang"].includes(kind) ? "media" : "direct",
    filename,
    mime,
    name: filename || leaf(name) || u.hostname,
    size,
  };
}
// Display labels only. Keep the complete URL and suggested filename for SuDM.
function mediaLabel(entry, number) {
  if (entry.caption) return entry.caption;
  if (entry.kind === "Trang") return sudmText("Video từ trang", "Page video");
  const name = entry.filename || entry.name || "";
  const stem = name.replace(/\.[a-z0-9]{1,15}$/i, "");
  const opaque = /^(?:[0-9_-]{8,}|[a-f0-9-]{20,}|[a-z0-9_-]{22,})$/i.test(stem) &&
    (/\d/.test(stem) || /[A-Z].*[a-z]/.test(stem));
  const prefix = displayKind(entry.kind) + " " + number;
  if (!entry.filename && tiktokMedia(webUrl(entry.url))) return prefix;
  if (!stem || opaque || /^(index|master|playlist|videoplayback|download|blob|stream)$/i.test(stem)) {
    return prefix + name.slice(stem.length);
  }
  return prefix + " · " + name;
}
// Only the first flex item can shrink. The extension stays visible at narrow widths.
function mediaTitle(label) {
  const title = document.createElement("span"), stem = document.createElement("span");
  title.className = "media-title";
  const suffix = label.match(/\.[a-z0-9]{1,15}$/i)?.[0] || "";
  stem.textContent = label.slice(0, label.length - suffix.length);
  title.append(stem, suffix);
  return title;
}
function mediaSize(size) {
  if (!Number.isFinite(size) || size <= 0) return "";
  if (size < 1024) return size + " B";
  for (const unit of ["KB", "MB", "GB", "TB", "PB"]) {
    size /= 1024;
    if (size < 1024 || unit === "PB") return size.toFixed(1) + " " + unit;
  }
}
// Shared between the extension popup and the closed shadow root over a player.
// Only a deliberate click asks the paired app to inspect a source.
async function showFormats(panel, entry, select, tabId) {
  panel.textContent = sudmText("Đang dò chất lượng…", "Checking quality…");
  try {
    const result = await chrome.runtime.sendMessage({ action: "formats", entry, tabId });
    if (!result?.ok) {
      panel.textContent = result?.message || sudmText("Không dò được nguồn.", "Source unavailable.");
      return;
    }
    panel.textContent = result.live ? sudmText("Đang phát trực tiếp", "Live stream") : sudmText("Chọn định dạng tải", "Choose download format");
    if (result.unknownAudio) panel.append(sudmText(" · Chưa rõ nguồn có tiếng", " · Audio unknown"));
    for (const { label, output } of result.choices) {
      const b = document.createElement("button");
      b.type = "button";
      b.textContent = label;
      b.onclick = (event) => {
        if (event.isTrusted) select({ ...result.source, mode: "media", output, size: 0 });
      };
      panel.append(b);
    }
  } catch {
    panel.textContent = sudmText("Không liên hệ được SuDM. Hãy thử lại.", "Cannot reach SuDM. Try again.");
  }
}
function videoSite(u) {
  if (/(^|\.)facebook\.com$/i.test(u?.hostname)) return "facebook";
  if (/(^|\.)(?:ies)?douyin\.com$/i.test(u?.hostname)) return "douyin";
}
function videoLink(u) {
  const path = u.pathname;
  const site = videoSite(u);
  if (site === "douyin") {
    const id = u.searchParams.get("modal_id") || u.searchParams.get("aweme_id") ||
      path.match(/\/video\/(\d+)(?:\/|$)/)?.[1];
    if (/^\d+$/.test(id)) return "https://www.douyin.com/video/" + id;
    if (u.hostname === "v.douyin.com" && /^\/[-\w]+\/?$/.test(path)) return u.href;
  }
  if (site === "facebook") {
    const id = path.match(/\/(?:reels?|videos?)(?:\/[^/]+)?\/(\d+)\/?$/)?.[1] ||
      (/^\/(?:watch(?:\/live)?\/?|(?:video\/)?video\.php)$/.test(path) &&
        (u.searchParams.get("v") || u.searchParams.get("video_id")));
    if (/^\d+$/.test(id)) return "https://www.facebook.com/watch/?v=" + id;
    if (/^\/(?:groups\/[^/]+\/(?:permalink|posts)|[^/]+\/posts)\/(?:pfbid\w+|\d+)\/?$/.test(path)) {
      return u.origin + path.replace(/\/$/, "");
    }
    const story = u.searchParams.get("story_fbid");
    if (/^\/(?:story|permalink)\.php$/.test(path) && /^(?:pfbid\w+|\d+)$/.test(story)) {
      const owner = u.searchParams.get("id");
      return u.origin + path + "?story_fbid=" + story + (/^\d+$/.test(owner) ? "&id=" + owner : "");
    }
  }
}
function social(url) {
  const u = webUrl(url);
  if (videoSite(u)) return !!videoLink(u);
  return u &&
    /(^|\.)(youtube\.com|youtu\.be|tiktok\.com|instagram\.com|fb\.watch|vimeo\.com|x\.com)$/i
      .test(u.hostname) &&
    /\/(shorts|videos?|reels?|watch|stories|status|p|live|embed)(\/|$)|youtu\.be|fb\.watch|video\.php/i.test(
      u.href,
    );
}
