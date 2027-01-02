(() => {
  if (window.__sudmOverlayInstalled) return;
  let current, hideTimer, locked = false, enabled = false;
  let remote, relay, ticket = 0, overHost = false;
  const isPicture = (el) => el && !["video", "audio"].includes(el.localName);
  const dialogSelector = 'dialog[open],[role="dialog"],[aria-modal="true"]';
  const postSelector = 'article,[role="article"]';
  const tiktok = () => location.origin === "https://www.tiktok.com";
  const tiktokPlayer = (el) => el?.localName === "video" && tiktok() &&
    el.closest('[data-e2e="feed-video"],[data-e2e="recommend-list-item-container"],.tiktok-web-player');
  function source(el) {
    if (!el) return;
    if (el.localName === "image") {
      const href = el.href?.baseVal || el.getAttribute("href") || el.getAttribute("xlink:href");
      if (href) {
        try {
          return new URL(href, document.baseURI).href;
        } catch {
          return;
        }
      }
    }
    if (["img", "video", "audio", "source"].includes(el.localName)) {
      for (const url of [el.currentSrc, el.src, el.dataset?.src, el.dataset?.original]) {
        if (webUrl(url)) return url;
      }
      if (!isPicture(el)) {
        for (const child of el.querySelectorAll("source[src]")) {
          if (webUrl(child.src)) return child.src;
        }
      }
      return;
    }
    return getComputedStyle(el).backgroundImage?.match(/url\(["']?(https?:\/\/[^"']+?)["']?\)/i)?.[1];
  }
  const host = document.createElement("div");
  host.setAttribute("data-sudm-hover", "1");
  host.style.cssText =
    "all:initial!important;position:fixed!important;inset:auto!important;margin:0!important;padding:0!important;border:0!important;background:transparent!important;overflow:visible!important;width:max-content!important;height:max-content!important;z-index:2147483647!important;pointer-events:auto!important;visibility:visible!important;opacity:1!important;display:none!important;";
  const root = host.attachShadow({ mode: "closed" });
  // Construct nodes without an HTML injection sink, even on Trusted Types pages.
  const make = (tag, parent, id) => {
    const el = document.createElement(tag);
    if (id) el.id = id;
    parent.append(el);
    return el;
  };
  const css = make("style", root);
  css.textContent = `
    .bar,section{--sudm-gold:#e6b97a}
    *{box-sizing:border-box;font:600 12px/1.4 "Segoe UI",sans-serif;color:#f2f2f2}
    [hidden]{display:none!important}
    .bar,section,#status{background:#191919;border:1px solid #624f38;border-radius:10px;box-shadow:0 4px 16px #0006}
    .bar{display:flex;width:max-content;overflow:hidden}
    button{display:flex;align-items:center;justify-content:center;background:none;border:0;padding:0;cursor:pointer}
    button:hover,.choice:hover,#all:hover,#more[aria-expanded=true]{background:#423525}
    button:focus-visible,input:focus-visible{outline:2px solid var(--sudm-gold);outline-offset:-2px}
    #go,#more{color:var(--sudm-gold);height:30px;width:33px}
    #go svg,#go path{color:inherit}
    #more{width:21px;border-left:1px solid #ffffff24}
    #more::before{content:"";width:5px;height:5px;border:solid currentColor;border-width:0 1.5px 1.5px 0;transform:translateY(-1px) rotate(45deg)}
    #more[aria-expanded=true]::before{transform:translateY(1px) rotate(225deg)}
    section,#status{position:absolute;width:264px;max-width:calc(100vw - 8px);padding:5px;overflow:auto;overscroll-behavior:contain;scrollbar-width:thin;color-scheme:dark}
    #status{padding:9px 12px;width:max-content;max-width:min(264px,100vw - 8px);overflow-wrap:anywhere}
    .choice,#all{display:flex;align-items:center;border-radius:6px;padding:0 8px;gap:8px}
    #all{position:sticky;top:0;background:#282521;cursor:pointer;padding-block:8px}
    section input{appearance:none;display:grid;place-content:center;margin:0;padding:0;cursor:pointer;width:17px;height:17px;flex:none;background:#191919;border:1px solid #81796d;border-radius:5px}
    section input:focus-visible{outline-offset:2px}
    :is(.choice,#all):hover input{border-color:var(--sudm-gold)}
    section input:is(:checked,:indeterminate){background:var(--sudm-gold);border-color:var(--sudm-gold)}
    section input:checked::before{content:"";width:8px;height:4px;border:solid #281c0c;border-width:0 0 2px 2px;transform:translateY(-1px) rotate(-45deg)}
    section input:indeterminate::before{content:"";width:9px;height:2px;border-radius:1px;background:#281c0c}
    .choice:has(input:checked){background:#352c20;box-shadow:inset 0 0 0 1px #705533}
    @media (forced-colors:active){section input{appearance:auto}section input::before{display:none}}
    .choice button{flex:1;min-width:0;display:block;text-align:left;padding:7px 0;background:none}
    .choice .media-title{display:flex;white-space:nowrap}
    .media-title>span,.choice small{display:block;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
    .choice small{font-size:11px;font-weight:400;color:#bdbdbd}
    .choice[aria-current=true] span{color:var(--sudm-gold)}
    .formats, #quality{width:100%;color:var(--sudm-gold);padding:7px;background:#2a251e;border-radius:6px}
    .formats button{display:block;width:100%;text-align:left;padding:7px;white-space:normal;border-top:1px solid #ffffff16}
    #batch{position:sticky;bottom:0;width:100%;border-radius:6px;padding:8px;background:var(--sudm-gold);color:#201a0c}
    #batch:disabled{background:#303030;color:#aaa;cursor:default}
  `;
  const bar = make("div", root);
  bar.className = "bar";
  const go = make("button", bar, "go");
  go.type = "button";
  go.title = sudmText("Tải bằng SuDM", "Download with SuDM");
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  for (
    const [key, val] of Object.entries({
      width: 16,
      height: 16,
      viewBox: "0 0 24 24",
      stroke: "currentColor",
      fill: "none",
      "stroke-width": 2.5,
      "stroke-linecap": "round",
      "stroke-linejoin": "round",
    })
  ) svg.setAttribute(key, val);
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", "M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4");
  svg.append(path);
  go.append(svg);
  go.setAttribute("aria-label", go.title);
  const more = make("button", bar, "more");
  more.type = "button";
  more.title = sudmText("Chọn thêm tệp và nguồn tải", "More files and sources");
  more.setAttribute("aria-label", more.title);
  const menu = make("section", root);
  const feedback = make("div", root, "status");
  feedback.setAttribute("role", "status");
  feedback.hidden = true;
  let menuRequest = 0;
  function closeMenu() {
    menuRequest++;
    menu.hidden = true;
    more.setAttribute("aria-expanded", "false");
  }
  closeMenu();
  const topLayer = typeof host.showPopover === "function";
  if (topLayer) host.setAttribute("popover", "manual");
  function show(on) {
    if (!on && topLayer && host.matches(":popover-open")) host.hidePopover();
    host.style.setProperty("display", on ? "block" : "none", "important");
    if (on && topLayer && !host.matches(":popover-open")) {
      try {
        host.showPopover();
      } catch { /* fixed positioning remains available */ }
    }
  }
  function hide() {
    clearTimeout(hideTimer);
    hideTimer = 0;
    remote = null;
    overHost = false;
    current = null;
    placement = null;
    show(false);
    closeMenu();
    feedback.hidden = true;
  }
  const clamp = (n, limit) => Math.max(4, Math.min(limit - 4, n));
  const controls =
    'a[href],button,input,textarea,select,[role="button"],[role="search"],[role="searchbox"],[contenteditable="true"],#logo,yt-searchbox,ytd-searchbox,video,audio,img,image,[role="img"],[style*="background-image"],iframe,frame';
  function clearSpace(x, y, w, h, dialog) {
    // Pointer-transparent neighbours in a gallery can be absent from elementsFromPoint.
    for (const el of visible) {
      if (el === current || !el.isConnected) continue;
      const raw = el.getBoundingClientRect();
      if (x >= raw.right || x + w <= raw.left || y >= raw.bottom || y + h <= raw.top) continue;
      const r = visibleRect(el, raw);
      if (x < r.right && x + w > r.left && y < r.bottom && y + h > r.top &&
        el.closest(dialogSelector) === dialog) return false;
    }
    // Check the page underneath the popover, including sticky site navigation.
    for (const dy of [3, h / 2, h - 3]) {
      for (const dx of [3, w * 0.25, w * 0.5, w * 0.75, w - 3]) {
        for (const el of document.elementsFromPoint(x + dx, y + dy)) {
          if (el === host) continue;
          if (el.closest(dialogSelector) !== dialog) break;
          if (el.closest(controls)) return false;
        }
      }
    }
    return true;
  }
  // Use the same clipped area for hit testing and positioning, including cropped gallery tiles.
  function visibleRect(el, r = el.getBoundingClientRect()) {
    let left = Math.max(0, r.left), right = Math.min(innerWidth, r.right);
    let top = Math.max(0, r.top), bottom = Math.min(innerHeight, r.bottom);
    for (let parent = el.parentElement; parent && parent !== document.body; parent = parent.parentElement) {
      const { overflowX, overflowY } = getComputedStyle(parent);
      const cropX = overflowX && overflowX !== "visible";
      const cropY = overflowY && overflowY !== "visible";
      if (!cropX && !cropY) continue;
      const clip = parent.getBoundingClientRect();
      if (cropX) {
        left = Math.max(left, clip.left);
        right = Math.min(right, clip.right);
      }
      if (cropY) {
        top = Math.max(top, clip.top);
        bottom = Math.min(bottom, clip.bottom);
      }
    }
    return { left, right, top, bottom };
  }
  const gap = 3;
  function position(r, w, h) {
    const dialog = current.closest(dialogSelector);
    if (tiktokPlayer(current)) {
      // Keep the button on the video, clear of TikTok's top-right menu.
      return { x: clamp(r.left + 8, innerWidth - w), y: clamp(r.top + 8, innerHeight - h), outside: false };
    }
    const right = clamp(r.right - w, innerWidth - w);
    const left = clamp(r.left, innerWidth - w);
    const top = clamp(r.top, innerHeight - h);
    const bottom = clamp(r.bottom - h, innerHeight - h);
    const above = r.top - h - gap, below = r.bottom + gap;
    const after = r.right + gap, before = r.left - w - gap;
    // Only corners are eligible. Keep the bar adjacent to the visible portion of this tile.
    const corners = [
      [right, above], [left, above],
      [after, top], [before, top],
      [right, below], [left, below],
      [after, bottom], [before, bottom],
    ];
    for (const [x, y] of corners) {
      if (x < 4 || x + w > innerWidth - 4 || y < 4 || y + h > innerHeight - 4) continue;
      if (clearSpace(x, y, w, h, dialog)) return { x, y, outside: true };
    }
    return {
      x: clamp(Math.max(r.left, r.right - w - 6), innerWidth - w),
      y: clamp(Math.min(r.top + 6, r.bottom - h), innerHeight - h),
      outside: false,
    };
  }
  let placement;
  function place() {
    if (!current?.isConnected) return hide();
    const r = visibleRect(current);
    if (r.right - r.left < 24 || r.bottom - r.top < 20) return hide();
    const key = [r.left, r.top, r.right, r.bottom, innerWidth, innerHeight].join("|");
    const h = bar.offsetHeight || 32;
    const w = bar.offsetWidth || 56;
    if (placement?.el !== current || placement.key !== key) {
      const pos = position(r, w, h);
      placement = { el: current, key, w, h, rect: r, ...pos };
      host.style.setProperty("left", pos.x + "px", "important");
      host.style.setProperty("top", pos.y + "px", "important");
    }
    const panel = menu.hidden ? feedback : menu;
    if (panel.hidden) return;
    const { x, y } = placement;
    const above = y - 8, below = innerHeight - y - h - 8;
    const up = (y + h <= r.top && above >= 130) || (below < 230 && above > below);
    panel.style.top = up ? "auto" : "calc(100% + 4px)";
    panel.style.bottom = up ? "calc(100% + 4px)" : "auto";
    const width = panel.offsetWidth || 264;
    panel.style.left = (clamp(x + w - width, innerWidth - width) - x) + "px";
    panel.style.maxHeight = Math.min(290, up ? above : below) + "px";
  }

  function playerPage(el, url, site) {
    const facebook = site === "facebook";
    const group = el.closest(
      postSelector + ',[data-pagelet^="FeedUnit"],[data-e2e="feed-active-video"],[data-e2e="feed-video"]',
    );
    const article = el.closest(postSelector);
    // Stop before a sibling player. Feeds often preload the next videos in the same tab.
    let post;
    for (let box = el; box && box !== document.body; box = box.parentElement) {
      if (box.matches('[role="feed"],main,[role="main"]') || box.querySelectorAll("video").length > 1) break;
      const id = facebook ? box.dataset.videoId : box.dataset.awemeId;
      if (/^\d+$/.test(id)) {
        return facebook ? "https://www.facebook.com/watch/?v=" + id : "https://www.douyin.com/video/" + id;
      }
      const links = new Set();
      for (const a of box.matches("a[href]") ? [box] : box.querySelectorAll("a[href]")) {
        if (a.closest(postSelector) !== article) continue;
        const target = webUrl(a.href);
        if (facebook && target?.hostname === "fb.watch" && target.pathname.length > 1) {
          links.add(target.origin + target.pathname);
          continue;
        }
        if (videoSite(target) !== site) continue;
        const link = videoLink(target);
        if (link) links.add(link);
      }
      const videos = [...links].filter((s) => !facebook || s.includes("/watch/?v=") || s.includes("://fb.watch/"));
      if (videos.length) return videos.length === 1 ? videos[0] : undefined;
      if (links.size === 1) post = [...links][0];
      if (box === group || box.matches(dialogSelector)) break;
    }
    const players = document.querySelectorAll("video");
    const active = players.length === 1 ||
      el.closest('[data-e2e="feed-active-video"]') || el.closest(dialogSelector) ||
      (!facebook && !el.paused && [...players].filter((v) => !v.paused).length === 1);
    return (active && videoLink(url)) || post;
  }
  function page(el = current) {
    if (remote && el === current) return remote.page;
    const url = webUrl(location.href);
    const site = videoSite(url);
    if (site && el?.localName === "video") return item(playerPage(el, url, site), "Trang");
    const link = el?.closest("a[href]")?.href;
    if (social(link)) return item(link, "Trang");
    const post = el?.closest(postSelector);
    if (post && el?.localName === "video" && post.querySelectorAll("video").length === 1) {
      const links = [...post.querySelectorAll("a[href]")].map((a) => a.href).filter(social);
      if (new Set(links).size === 1) return item(links[0], "Trang");
    }
    return item(location.href, "Trang");
  }
  function tiktokSource(el) {
    if (!tiktokPlayer(el)) return;
    const post = el.closest(postSelector);
    const link = post?.querySelector('a[href*="/video/"]');
    const permalink = webUrl(link?.href);
    const id = (permalink?.origin === location.origin ? permalink : location).pathname
      .match(/^\/@[^/]+\/video\/(\d+)\/?$/)?.[1];
    const src = source(el);
    let detail;
    // The initial JSON remains in the document when TikTok switches posts.
    if (id && (link || playing(el) || document.querySelectorAll('article video').length === 1)) {
      const script = document.getElementById("__UNIVERSAL_DATA_FOR_REHYDRATION__");
      if (script) {
        try {
          const scope = JSON.parse(script.textContent)?.__DEFAULT_SCOPE__;
          const data = scope?.["webapp.video-detail"]?.itemInfo?.itemStruct;
          if (data?.id === id) detail = data;
        } catch { /* Use the live player while the document is loading. */ }
      }
    }
    const url = tiktokMedia(webUrl(src)) ? src : detail?.video?.playAddr;
    if (!tiktokMedia(webUrl(url))) return;
    const entry = item(url, "Video", 0, "", "video/mp4");
    entry.postId = id;
    const desc = post?.querySelector('[data-e2e="video-desc"],[data-e2e="browse-video-desc"]')?.textContent ||
      detail?.desc;
    if (typeof desc === "string") {
      entry.caption = desc.replace(/\s+/g, " ").replace(/[\u202a-\u202e\u2066-\u2069]/g, "").trim().slice(0, 240);
    }
    if (detail) {
      const video = detail.video;
      const variants = [video?.playAddr, video?.downloadAddr, ...(video?.PlayAddrStruct?.UrlList || [])];
      for (const rate of video?.bitrateInfo || []) variants.push(...(rate.PlayAddr?.UrlList || []));
      entry.paths = [...new Set(variants.map(webUrl).filter(tiktokMedia).map((u) => u.pathname))];
    }
    return entry;
  }
  function primary(el = current) {
    if (remote && el === current) return remote.primary;
    const tik = tiktokSource(el);
    if (tik) return tik;
    const src = source(el);
    if (isPicture(el)) return item(src, "Ảnh");
    const site = videoSite(webUrl(location.href));
    if (site === "douyin" && el.localName === "video" && src) {
      const kind = classify(src);
      return item(src, kind || "Video", 0, "", kind ? "" : "video/mp4");
    }
    if (site === "facebook" && el.localName === "video") return page(el) || item(src, classify(src) || "Video");
    if (el?.localName === "video" && (social(el.closest("a[href]")?.href) ||
      (social(location.href) && document.querySelectorAll("video").length === 1))) {
      return page(el);
    }
    return item(src, classify(src) || (el?.tagName === "AUDIO" ? "Âm thanh" : "Video")) || page(el);
  }
  function playing(el) {
    return el?.localName === "video" && !el.paused && !el.ended && el.readyState >= 2;
  }
  function videoDetails(el) {
    const tags = [];
    if (el.videoHeight) tags.push(el.videoHeight + "p");
    if (el.duration === Infinity) tags.push(sudmText("Trực tiếp", "Live"));
    if (el.audioTracks?.length || el.webkitAudioDecodedByteCount > 0) tags.push(sudmText("Có tiếng", "With audio"));
    return tags;
  }
  function thumbnail(el) {
    if (!el.videoWidth || !el.videoHeight || el.readyState < 2) return;
    try {
      const canvas = document.createElement("canvas");
      canvas.width = 96;
      canvas.height = 54;
      const scale = Math.max(96 / el.videoWidth, 54 / el.videoHeight);
      const w = el.videoWidth * scale, h = el.videoHeight * scale;
      canvas.getContext("2d").drawImage(el, (96 - w) / 2, (54 - h) / 2, w, h);
      return canvas.toDataURL("image/jpeg", 0.75);
    } catch { /* Cross-origin frames cannot be read. */ }
  }
  async function douyinPlayback(entry) {
    const id = entry.url.match(/^https:\/\/www\.douyin\.com\/video\/(\d+)$/)?.[1];
    if (!id || location.origin !== "https://www.douyin.com") return [];
    const filename = "Douyin-" + id + ".mp4";
    try {
      const response = await fetch("/aweme/v1/web/aweme/detail/?device_platform=webapp&aid=6383&aweme_id=" + id, {
        mode: "same-origin", redirect: "error", signal: AbortSignal.timeout(4000),
      });
      const { aweme_detail: detail } = await response.json();
      if (detail?.aweme_id === id) {
        const video = detail.video;
        for (const addr of [video.play_addr, video.play_addr_h264, ...(video.bit_rate || []).map((b) => b.play_addr)]) {
          const src = addr?.url_list?.find((s) => webUrl(s)?.protocol === "https:");
          if (src) return [item(src, "Video", 0, filename, "video/mp4")];
        }
      }
    } catch { /* A blob player may already have fetched the file in this tab. */ }
    const network = await chrome.runtime.sendMessage({ action: "list" }) || [];
    const candidates = new Map();
    function add(url, size) {
      const u = webUrl(url);
      if (!u || candidates.has(url) || /\.(?:m4s|ts|cmfv|cmfa)$/i.test(u.pathname)) return;
      const videoId = u.searchParams.get("video_id");
      const owner = u.searchParams.get("aweme_id") || u.searchParams.get("item_id") ||
        (/^\d+$/.test(videoId) ? videoId : null);
      if (owner && owner !== id) return;
      if (!/(^|\.)douyinvod\.com$/i.test(u.hostname) || /^audio/i.test(u.searchParams.get("mime_type"))) return;
      candidates.set(url, item(url, "Video", size, filename, "video/mp4"));
    }
    for (const e of network) {
      if (e.kind === "Video" && !e.mime?.startsWith("audio/")) add(e.url, e.size);
    }
    // Resource timing also covers playback started before the extension was reloaded.
    for (const r of window.performance?.getEntriesByType("resource") || []) {
      if (douyinStream(webUrl(r.name))) add(r.name, 0);
    }
    const sources = [...candidates.values()];
    const matched = sources.filter((e) => {
      const u = new URL(e.url);
      return ["aweme_id", "item_id", "video_id"].some((k) => u.searchParams.get(k) === id);
    });
    return matched.length ? matched.slice(0, 1) : sources;
  }
  async function download(entries) {
    if (locked || !entries.length) return;
    locked = true;
    closeMenu();
    clearTimeout(hideTimer);
    feedback.hidden = false;
    feedback.textContent = sudmText("Đang gửi…", "Sending…");
    place();
    let error = "";
    try {
      const sources = [];
      for (const entry of entries) {
        if (!entry) {
          if (entries.length === 1) error = sudmText("Chưa tìm thấy link riêng. Mở video hoặc chọn nguồn bằng mũi tên.", "No direct link found. Open the video or use the arrow to select a source.");
          sources.push({ url: "" });
          continue;
        }
        if (entry.kind === "Trang" && videoSite(webUrl(entry.url)) === "douyin") {
          const choices = await douyinPlayback(entry).catch(() => []);
          if (choices.length > 1 && choices.every((c) => entries.some((e) => e.url === c.url))) continue;
          if (choices.length !== 1) {
            if (choices.length && entries.length === 1 && current?.isConnected) {
              locked = false;
              feedback.hidden = true;
              menu.hidden = false;
              more.setAttribute("aria-expanded", "true");
              renderMenu(choices.map((source, i) => ({
                entry: { ...source, filename: source.filename.replace(".mp4", "-" + (i + 1) + ".mp4") },
                meta: [mediaSize(source.size), new URL(source.url).hostname].filter(Boolean),
              })), sudmText("Douyin đã tải trước nhiều video. Chọn nguồn cần tải.", "Douyin preloaded several videos. Choose a source."));
              return;
            }
            if (entries.length === 1) error = sudmText("Chưa xác định được nguồn phát Douyin. Chọn tệp video trong danh sách nguồn.", "Cannot identify the Douyin stream. Select a video from the source list.");
            sources.push({ url: "", filename: "Video Douyin " + entry.name });
            continue;
          }
          sources.push(entry.output ? { ...choices[0], mode: "media", output: entry.output } : choices[0]);
        } else {
          sources.push(entry);
        }
      }
      if (!error) {
        const unique = [...new Map(sources.map((e, i) => [e.url || i, e])).values()];
        const result = await chrome.runtime.sendMessage(unique.length === 1
          ? { action: "send", entry: unique[0] } : { action: "send", entries: unique });
        if (!result.ok) error = result.message || sudmText("Không thể gửi đến SuDM", "Could not send to SuDM");
      }
    } catch {
      error = sudmText("Tải lại trang để kết nối", "Reload the page to connect");
    }
    feedback.textContent = error || sudmText("Đã gửi SuDM", "Sent to SuDM");
    place();
    setTimeout(() => {
      locked = false;
      hide();
    }, error ? 3200 : 950);
  }
  function videoOwner(u) {
    return ["aweme_id", "item_id", "video_id"].map((key) => u.searchParams.get(key))
      .find((value) => /^\d+$/.test(value));
  }
  // TikTok can replace the signed address between loading the post and playing it.
  // Match only the same media path. Other MP4s in the tab can belong to the next posts.
  function tiktokPlayback(active, entries) {
    const target = webUrl(active?.url);
    if (!tiktokMedia(target) || !active.caption) return active;
    function matches(url) {
      const u = webUrl(url);
      if (!tiktokMedia(u) || u.pathname !== target.pathname || /^audio/i.test(u.searchParams.get("mime_type"))) return false;
      const owner = videoOwner(u);
      return !owner || !active.postId || owner === active.postId;
    }
    const cached = entries.find((e) => e.kind === "Video" && e.mode === "direct" &&
      !e.mime?.startsWith("audio/") && matches(e.url));
    if (cached) return { ...active, ...cached, caption: active.caption };
    // Playback may predate the extension's network cache after a reload.
    const resources = window.performance?.getEntriesByType("resource");
    const recent = resources?.findLast((r) => (!r.responseStatus || r.responseStatus < 300) && matches(r.name));
    return recent ? { ...active, url: recent.name } : active;
  }
  async function loadChoices(waitForTitle = false) {
    const request = ++menuRequest;
    const path = location.pathname;
    let entries;
    try {
      entries = await chrome.runtime.sendMessage({ action: "list" });
    } catch { /* Direct sources are still available. */ }
    // A newly mounted player can expose only the page URL for a few frames.
    for (let attempt = 0; request === menuRequest && current?.isConnected; attempt++) {
      if (location.pathname !== path) return hide();
      const active = primary();
      if (!waitForTitle || active?.caption || attempt === 8) {
        return options(entries || [], active);
      }
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  }
  go.onclick = async (e) => {
    if (!e.isTrusted || locked || !current?.isConnected) return;
    if (!tiktokPlayer(current)) return download([primary()]);
    const choices = await loadChoices(true);
    if (!choices) return;
    // Only the current row belongs to this player, regardless of the menu's sort order.
    return download([choices.find((choice) => choice.current)?.entry]);
  };
  function options(entries, sourceEntry) {
    const picture = !remote && isPicture(current);
    const active = tiktokPlayer(current) ? tiktokPlayback(sourceEntry, entries) : sourceEntry;
    const network = new Map(entries.map((entry) => [entry.url, entry]));
    const choices = new Map();
    function add(entry, el) {
      if (!entry || choices.has(entry.url)) return;
      const cached = network.get(entry.url);
      const width = el?.naturalWidth || el?.videoWidth;
      const height = el?.naturalHeight || el?.videoHeight;
      const dimensions = width && height ? width + " × " + height : "";
      const meta = [
        entry.url === active?.url ? sudmText("Đang trỏ", "Current") : "",
        dimensions,
        entry.mode === "direct" && mediaSize(cached?.size),
        playing(el) && sudmText("Đang phát", "Playing"),
        entry.name.match(/\.([a-z0-9]{2,5})$/i)?.[1].toUpperCase(),
      ].filter(Boolean);
      choices.set(entry.url, { entry, current: entry.url === active?.url, filename: cached?.filename || entry.filename, meta });
    }
    if (!picture) add(active, current);
    if (!remote && current.localName === "video") {
      for (const child of current.querySelectorAll("source[src]")) {
        add(item(child.src, classify(child.src) || "Video"));
      }
    }
    if (!remote) {
      const post = current.closest(postSelector);
      const dialog = current.closest(dialogSelector);
      const elements = post ? post.querySelectorAll(selector) : visible;
      const nearby = [];
      for (const el of elements) {
        if (el === current || picture !== isPicture(el)) continue;
        if (el.closest(postSelector) !== post || el.closest(dialogSelector) !== dialog) continue;
        const r = el.getBoundingClientRect();
        if (r.width < 48 || r.height < (el.localName === "audio" ? 1 : 48)) continue;
        if (getComputedStyle(el).visibility === "hidden" || !webUrl(source(el))) continue;
        nearby.push({ el, r });
      }
      nearby.push({ el: current, r: current.getBoundingClientRect() });
      nearby.sort((a, b) => a.r.top - b.r.top || a.r.left - b.r.left);
      for (const { el } of nearby) {
        add(el === current ? active : item(source(el), picture ? "Ảnh" : classify(source(el))), el);
      }
    }
    if (!picture) {
      add(remote ? remote.direct : item(source(current)), current);
      if (remote || current.localName === "video") add(page());
      // The worker stores the most recently detected URL first.
      for (const entry of [...entries].reverse()) {
        if (entry.kind !== "Ảnh") add(entry);
      }
    }
    return [...choices.values()];
  }
  // Sorting the menu never changes the quick download target.
  function videoMenuOrder(choices) {
    const here = webUrl(location.href);
    if (!here || (current?.localName !== "video" && !remote) ||
      !(videoSite(here) === "douyin" || /(^|\.)tiktok\.com$/i.test(here.hostname))) return choices;
    const pageUrl = choices.find(({ entry }) => entry.kind === "Trang")?.entry.url;
    const id = (pageUrl || here.href).match(/\/video\/(\d+)(?:[/?#]|$)/)?.[1] ||
      here.searchParams.get("modal_id") || here.searchParams.get("aweme_id");
    const groups = { clean: [], playback: [], video: [], download: [], other: [], marked: [], unrelated: [] };
    function group({ entry, filename }) {
      const u = webUrl(entry.url);
      if (!u || entry.kind !== "Video") return groups.other;
      const owner = videoOwner(u);
      if (id && owner && owner !== id) return groups.unrelated;
      const name = u.pathname + "/" + (filename || entry.filename || "");
      let clean = false;
      for (const [key, value] of u.searchParams) {
        if (!/^(?:(?:is|no|without)_?)?(?:wm|water_?mark(?:ed)?)$/i.test(key)) continue;
        if (!/^(?:0|1|yes|no|true|false)$/i.test(value)) continue;
        const enabled = /^(?:1|yes|true)$/i.test(value);
        if (enabled !== /^(?:no|without)/i.test(key)) return groups.marked;
        clean = true;
      }
      if (/(?:^|[\/_.-])playwm(?:[\/_.-]|$)/i.test(name)) return groups.marked;
      if (clean || /(?:^|[\/_.-])(?:no|without)[_-]?(?:wm|watermark)(?:[\/_.-]|$)/i.test(name)) return groups.clean;
      if (/(?:^|[\/_.-])watermark(?:ed)?(?:[\/_.-]|$)/i.test(name)) return groups.marked;
      if (/(?:^|[\/_.-])download(?:_?addr)?(?:[\/_.-]|$)/i.test(name)) return groups.download;
      if (/(?:^|[\/_.-])play(?:_?addr)?(?:[\/_.-]|$)/i.test(name) ||
        u.searchParams.get("is_play_url") === "1") return groups.playback;
      return groups.video;
    }
    for (const choice of choices) group(choice).push(choice);
    return Object.values(groups).flat();
  }
  function renderMenu(choices, hint) {
    choices = videoMenuOrder(choices);
    menu.replaceChildren();
    if (hint) make("div", menu).textContent = hint;
    const target = choices.find((choice) => choice.current)?.entry || choices[0]?.entry;
    if (target && target.kind !== "Ảnh") {
      const quality = make("button", menu, "quality");
      quality.type = "button";
      quality.textContent = sudmText("Chất lượng và âm thanh", "Quality and audio");
      quality.onclick = async (event) => {
        if (!event.isTrusted || !current?.isConnected || locked) return;
        const panel = document.createElement("div");
        panel.className = "formats";
        quality.replaceWith(panel);
        const request = menuRequest;
        await showFormats(panel, target, (entry) => {
          if (request === menuRequest && current?.isConnected && !menu.hidden) download([entry]);
        });
        if (request === menuRequest && !menu.hidden) place();
      };
    }
    if (!choices.length) menu.textContent = sudmText("Chưa tìm thấy nguồn. Hãy mở riêng video rồi thử lại.", "No source found. Open the video separately and try again.");
    const counts = new Map();
    const checks = [];
    const selected = () => choices.filter((_, i) => checks[i].checked);
    let all;
    const batch = document.createElement("button");
    batch.id = "batch";
    batch.type = "button";
    function updateBatch() {
      const count = selected().length;
      all.checked = count === choices.length;
      all.indeterminate = count > 0 && !all.checked;
      batch.disabled = !count;
      batch.textContent = count ? sudmText("Tải ", "Download ") + count + sudmText(" tệp đã chọn", " selected") : sudmText("Chọn nhiều tệp", "Select files");
    }
    if (choices.length > 1) {
      const label = make("label", menu, "all");
      all = make("input", label);
      all.type = "checkbox";
      label.append(sudmText("Chọn tất cả (", "Select all (") + choices.length + ")");
      all.onchange = () => {
        for (const check of checks) check.checked = all.checked;
        updateBatch();
      };
    }
    for (const { entry, filename, meta, current: isCurrent } of choices) {
      const number = (counts.get(entry.kind) || 0) + 1;
      counts.set(entry.kind, number);
      const name = mediaLabel({ ...entry, filename }, number);
      const row = make("div", menu);
      row.className = "choice";
      if (isCurrent) row.setAttribute("aria-current", "true");
      if (choices.length > 1) {
        const check = make("input", row);
        check.type = "checkbox";
        check.setAttribute("aria-label", sudmText("Chọn ", "Select ") + name);
        checks.push(check);
        check.onchange = updateBatch;
      }
      const button = make("button", row);
      button.type = "button";
      button.append(mediaTitle(name));
      if (meta.length) make("small", button).textContent = meta.join(" · ");
      button.title = entry.caption || filename || entry.name;
      button.onclick = (event) => {
        if (event.isTrusted) download([entry]);
      };
    }
    if (choices.length > 1) {
      updateBatch();
      batch.onclick = (event) => {
        if (event.isTrusted) download(selected().map(({ entry }) => entry));
      };
      menu.append(batch);
    }
    menu.scrollTop = 0;
    place();
  }
  more.onclick = async (e) => {
    if (!e.isTrusted || locked || !current) return;
    if (!menu.hidden) return closeMenu();
    menu.textContent = sudmText("Đang tìm nguồn…", "Finding sources…");
    menu.hidden = false;
    more.setAttribute("aria-expanded", "true");
    place();
    const choices = await loadChoices();
    if (choices && !menu.hidden) renderMenu(choices);
  };
  window.addEventListener("pointerdown", (event) => {
    if (current && !locked && !event.composedPath().includes(host)) reset();
  }, true);
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !menu.hidden) closeMenu();
  }, true);
  const selector = 'video,audio,img,image,[role="img"],[style*="background-image"]';
  const visible = new Set();
  // Under a separate overlay the image may not be part of the hit-test tree at all.
  // Keep a small set of media currently in the viewport rather than walking a feed per frame.
  if (typeof IntersectionObserver === "function") {
    const observer = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) visible.add(entry.target);
        else visible.delete(entry.target);
      }
    });
    const watch = (node) => {
      if (node.nodeType !== 1) return;
      if (node.matches(selector)) observer.observe(node);
      for (const el of node.querySelectorAll(selector)) observer.observe(el);
    };
    if (document.documentElement) watch(document.documentElement);
    new MutationObserver((records) => {
      if (current && !current.isConnected) hide();
      for (const record of records) {
        for (const node of record.addedNodes) watch(node);
        for (const node of record.removedNodes) {
          if (node.nodeType !== 1 || node.isConnected) continue;
          observer.unobserve(node);
          visible.delete(node);
          for (const child of node.querySelectorAll(selector)) {
            observer.unobserve(child);
            visible.delete(child);
          }
        }
      }
    }).observe(document, { childList: true, subtree: true });
  }
  function mediaAt(x, y, path = []) {
    const stack = [
      ...new Set([...path.filter((el) => el?.nodeType === 1), ...document.elementsFromPoint(x, y)]),
    ];
    const top = stack.find((el) => el !== host && el.isConnected);
    if (!top || top.closest('textarea,input,[contenteditable="true"],[role="textbox"]')) return;
    const dialog = top.closest(dialogSelector);
    const post = top.closest(postSelector);
    const checked = new Set();
    function hit(el) {
      if (!el || checked.has(el) || !el.isConnected) return false;
      checked.add(el);
      const r = el.getBoundingClientRect();
      if (r.left > x || r.right < x || r.top > y || r.bottom < y || r.width <= 0 || r.height <= 0) {
        return false;
      }
      // elementsFromPoint also returns the feed underneath Facebook's comment dialog.
      const playerLayer = tiktokPlayer(el) && r.width >= 96 && r.height >= 96;
      if (el.closest(dialogSelector) !== dialog || ((post || !playerLayer) && el.closest(postSelector) !== post)) return false;
      if (el.closest("[inert]")) return false;
      if (!path.includes(el) && el.closest('[aria-hidden="true"]') !== top.closest('[aria-hidden="true"]')) return false;
      const style = getComputedStyle(el);
      if (style.visibility === "hidden" || (style.opacity === "0" && !playerLayer)) return false;
      const player = el.localName === "video" || el.localName === "audio";
      if (!player && (r.width < 48 || r.height < 48 || !webUrl(source(el)))) return false;
      const clip = visibleRect(el, r);
      return x >= clip.left && x < clip.right && y >= clip.top && y < clip.bottom;
    }
    if (tiktok()) {
      const player = stack.find((el) => tiktokPlayer(el) && hit(el));
      if (player) return player;
    }
    for (const el of stack) {
      if (["video", "audio", "img", "image"].includes(el.localName) && hit(el)) return el;
    }
    for (const el of stack.slice(0, 10)) {
      if (el === document.body || el === document.documentElement || el === host) break;
      if (el.matches('[role="feed"],main,[role="main"]')) break;
      if (hit(el)) return el;
      if (el.childElementCount > 40) break;
      for (const child of el.querySelectorAll(selector)) {
        if (hit(child)) return child;
        if (checked.size >= 48) break;
      }
      if (checked.size >= 48) break;
    }
    let nearest, area = Infinity;
    for (const el of visible) {
      if (!hit(el)) continue;
      const r = el.getBoundingClientRect();
      if (r.width * r.height < area) {
        nearest = el;
        area = r.width * r.height;
      }
    }
    return nearest;
  }
  let frame = 0, pointer;
  function deferHide(delay = 700) {
    if (current && menu.hidden && !hideTimer && !overHost && !locked) {
      hideTimer = setTimeout(hide, delay);
    }
  }
  function display(el, info = null) {
    clearTimeout(hideTimer);
    hideTimer = 0;
    if (el !== current || remote !== info) {
      current = el;
      remote = info;
      overHost = false;
      closeMenu();
    }
    const container = document.fullscreenElement || el.closest("dialog[open]") || document.documentElement;
    if (!container) return;
    if (host.parentNode !== container) container.append(host);
    show(true);
    place();
  }
  // WindowProxy identity and frame indices work across origins without reading another site's DOM.
  function outerFrameIndex() {
    try {
      let child = window;
      while (child.parent !== window.top) {
        if (!child.parent || child.parent === child) return -1;
        child = child.parent;
      }
      for (let i = 0; i < window.top.length; i++) {
        if (window.top[i] === child) return i;
      }
    } catch { /* detached frame */ }
    return -1;
  }
  function stopRelay() {
    const old = relay;
    relay = null;
    if (old && !old.local) {
      chrome.runtime.sendMessage({ action: "frameLeave", ticket: old.ticket }).catch(() => {});
    }
  }
  function forward(el) {
    if (
      el?.localName !== "video" || window === window.top || document.fullscreenElement ||
      el.getBoundingClientRect().top >= 44
    ) return false;
    const src = el.currentSrc || el.src;
    if (relay?.el === el && relay.src === src) return !relay.local;
    stopRelay();
    const index = outerFrameIndex();
    if (index < 0) return false;
    if (current) hide();
    const request = relay = { el, src, ticket: ++ticket };
    const fallback = () => {
      if (relay !== request) return;
      request.local = true;
      display(el);
    };
    chrome.runtime.sendMessage({
      action: "frameHover",
      index,
      ticket: request.ticket,
      primary: primary(el),
      page: page(el),
      direct: item(source(el)),
    }).then((shown) => {
      if (!shown) fallback();
    }, fallback);
    return true;
  }
  function update() {
    frame = 0;
    if (!pointer || !enabled || locked || !menu.hidden) return;
    if (remote && pointer.path.includes(current)) return;
    if (placement?.outside && pointer.path.length) {
      const { x, y, w, h } = placement;
      // Bridge the narrow gap without switching to the next tile.
      const margin = gap + 2;
      const r = placement.rect;
      const outside = pointer.x < r.left || pointer.x >= r.right || pointer.y < r.top || pointer.y >= r.bottom;
      if (outside && pointer.x >= x - margin && pointer.x <= x + w + margin &&
        pointer.y >= y - margin && pointer.y <= y + h + margin) return deferHide(350);
    }
    const el = mediaAt(pointer.x, pointer.y, pointer.path);
    if (forward(el)) return;
    if (relay && (relay.el !== el || !relay.local)) stopRelay();
    if (!el) {
      if (current) hide();
      return;
    }
    display(el);
  }
  function track(e) {
    if (!enabled || locked || !e.isTrusted) return;
    const path = e.composedPath();
    overHost = path.includes(host);
    if (overHost) {
      pointer = null;
      clearTimeout(hideTimer);
      hideTimer = 0;
      return;
    }
    pointer = { x: e.clientX, y: e.clientY, path };
    if (!frame) frame = requestAnimationFrame(update);
  }
  for (const type of ["pointermove", "pointerover", "mousemove", "mouseover"]) {
    window.addEventListener(type, track, true);
  }
  function viewportChanged(event) {
    if (event.composedPath?.().includes(host)) return;
    placement = null;
    if (locked) return;
    if (pointer && menu.hidden) {
      pointer.path = [];
      if (!frame) frame = requestAnimationFrame(update);
    } else if (current) hide();
  }
  window.addEventListener("scroll", viewportChanged, true);
  window.addEventListener("resize", viewportChanged);
  function reset() {
    pointer = null;
    stopRelay();
    hide();
  }
  window.addEventListener("pagehide", reset);
  window.addEventListener("blur", reset);
  document.addEventListener("fullscreenchange", reset);
  document.addEventListener("mouseleave", () => {
    pointer = null;
    stopRelay();
    if (!locked && !remote && menu.hidden) hide();
  });

  let excluded = false;
  const parents = location.ancestorOrigins;
  const topHost = siteHost(parents?.length ? parents[parents.length - 1] : location.href);
  async function preferences() {
    const { overlay, excludedSites, sudmEnglish: english } = await chrome.storage.local.get(["overlay", "excludedSites", "sudmEnglish"]);
    sudmEnglish = english === true;
    go.title = sudmText("Tải bằng SuDM", "Download with SuDM");
    more.title = sudmText("Chọn thêm tệp và nguồn tải", "More files and sources");
    go.setAttribute("aria-label", go.title);
    more.setAttribute("aria-label", more.title);
    excluded = excludedSites?.includes(topHost) || false;
    enabled = overlay !== false && !excluded;
    if (!enabled) reset();
  }
  preferences();
  const transfers = new Set();
  chrome.storage.onChanged.addListener((changes, area) => {
    if (area === "local" && (changes.token || changes.excludedSites?.newValue?.includes(topHost) ||
      (changes.sessionOrigins && !changes.sessionOrigins.newValue?.includes(location.origin)))) {
      for (const stop of transfers) stop();
    }
    if (area === "local" && (changes.overlay || changes.excludedSites || changes.sudmEnglish)) return preferences();
  });
  window.addEventListener("click", (event) => {
    if (!event.isTrusted || !(event.altKey || excluded) || !chrome.runtime.id) return;
    const link = event.composedPath().find((el) => el.localName === "a" && webUrl(el.href));
    if (link) chrome.runtime.sendMessage({ action: "browserLink", url: link.href }).catch(() => {});
  }, true);
  // Only this tab has the player's request context. The worker keeps all bridge credentials.
  chrome.runtime.onConnect?.addListener((port) => {
    if (port.name !== "sudm-tiktok" || port.sender?.id !== chrome.runtime.id ||
      window !== window.top || !tiktok() || excluded) return port.disconnect();
    const abort = new AbortController();
    function stop() {
      if (!transfers.delete(stop)) return;
      abort.abort();
      port.disconnect();
    }
    transfers.add(stop);
    port.onDisconnect.addListener(stop);
    let reader;
    port.onMessage.addListener(async ({ url, probe, path }) => {
      try {
        if (excluded) throw Error();
        if (!reader) {
          if (!tiktokMedia(webUrl(url)) || location.pathname !== path) throw Error();
          const response = await fetch(url, {
            method: probe ? "HEAD" : "GET", credentials: "include", redirect: "error",
            cache: "no-store", signal: abort.signal,
          });
          const size = Number(response.headers.get("content-length"));
          if (abort.signal.aborted || response.status !== 200 || response.redirected || !Number.isSafeInteger(size) || size <= 0 ||
            !/^video\/mp4(?:;|$)/i.test(response.headers.get("content-type"))) throw Error();
          if (!probe) reader = response.body.getReader();
          port.postMessage({ size });
          return;
        }
        const { value, done } = await reader.read();
        port.postMessage(done ? { done } : { bytes: value.toBase64() });
      } catch {
        stop();
      }
    });
  });
  chrome.runtime.onMessage.addListener((msg, sender, respond) => {
    if (excluded) return respond(msg.action === "scan" ? [] : false);
    if (msg.action === "frameHover" || msg.action === "frameLeave") {
      if (sender.id !== chrome.runtime.id || window !== window.top || !msg.originFrame) return;
      if (msg.action === "frameLeave") {
        if (remote?.originFrame === msg.originFrame && remote.ticket === msg.ticket) deferHide();
        return respond(true);
      }
      if (!enabled || locked || !menu.hidden || document.fullscreenElement) return respond(false);
      const win = window.frames[msg.index];
      const anchor = win &&
        [...document.querySelectorAll("iframe,frame")].find((f) => f.contentWindow === win);
      if (!anchor) return respond(false);
      pointer = null;
      display(anchor, msg);
      return respond(current === anchor);
    }
    if (msg.action === "douyinVideo" && sender.id === chrome.runtime.id) {
      const here = webUrl(location.href);
      if (videoSite(here) !== "douyin" || videoLink(here) !== msg.url) return respond(null);
      const players = [...document.querySelectorAll("video")];
      const player = players.length === 1 ? players[0] : players.find((v) => !v.paused && page(v)?.url === msg.url);
      const direct = player && primary(player);
      if (direct?.kind && direct.kind !== "Trang") return respond(direct);
      douyinPlayback(item(msg.url, "Trang")).then((sources) => {
        respond(sources.length === 1 ? sources[0] : null);
      }, () => respond(null));
      return true;
    }
    if (msg.action !== "scan") return;
    const list = [];
    const players = [...document.querySelectorAll("video")];
    const groups = new Map(players.map((el, i) => [el, i + 1]));
    let thumbnails = 0;
    const elements = [...document.querySelectorAll(
      'video,audio,img,image,source,[role="img"],[style*="background-image"]',
    )];
    // A long gallery should never push the playing video beyond the scan limit.
    const priority = (el) => playing(el) ? 0 : ["video", "audio", "source"].includes(el.localName) ? 1 : 2;
    elements.sort((a, b) => priority(a) - priority(b));
    for (const el of elements) {
      const picture = isPicture(el) && el.localName !== "source";
      if (picture) {
        const r = el.getBoundingClientRect();
        if (Math.max(el.naturalWidth || 0, r.width) < 96 || Math.max(el.naturalHeight || 0, r.height) < 84) {
          continue;
        }
      }
      if (el.localName === "source" && !["audio", "video"].includes(el.parentElement?.localName)) continue;
      const src = source(el);
      if (tiktok() && tiktokTestClip(webUrl(src))) continue;
      const player = el.localName === "video" ? el : el.parentElement;
      const entry = tiktokSource(el) || item(
        src,
        classify(src) || (picture ? "Ảnh" : el.tagName === "AUDIO" || player?.localName === "audio" ? "Âm thanh" : "Video"),
      ) || (el.localName === "video" && (players.length === 1 || social(el.closest("a[href]")?.href)) ? primary(el) : null);
      if (!entry) continue;
      if (groups.has(player)) {
        entry.group = groups.get(player);
        if (player === el) {
          entry.playing = playing(el);
          entry.details = videoDetails(el);
          if (thumbnails < 6 && (entry.playing || players.length <= 6)) {
            entry.thumbnail = thumbnail(el);
            thumbnails++;
          }
        }
      }
      list.push(entry);
      if (list.length >= 120) break;
    }
    respond(list);
  });
  window.__sudmOverlayInstalled = true;
})();
