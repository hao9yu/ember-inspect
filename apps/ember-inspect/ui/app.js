(function () {
  var PAGE = {
    overview: { title: "概览", kicker: "本机" },
    cpu: { title: "处理器", kicker: "硬件对象" },
    gpu: { title: "显卡", kicker: "硬件对象" },
    memory: { title: "内存", kicker: "硬件对象" },
    storage: { title: "存储", kicker: "硬件对象" },
    motherboard: { title: "主板", kicker: "硬件对象" },
    thermal: { title: "温度", kicker: "本次扫描" },
    system: { title: "系统", kicker: "本机" },
  };

  var REASON_ZH = {
    hardware_does_not_expose: "硬件未提供",
    os_api_does_not_expose: "系统接口未提供",
    permission_denied: "权限不足",
    driver_limitation: "驱动限制",
    unsupported_device: "设备不支持",
    temporary_read_failure: "读取失败",
  };

  var ARCH_ZH = { x86: "x86", x64: "x64", arm: "ARM", arm64: "ARM64", unknown: "unknown" };
  var CACHE_KIND_ZH = { unified: "统一", instruction: "指令", data: "数据", trace: "追踪" };
  var MEM_TYPE_ZH = {
    ddr: "DDR", ddr2: "DDR2", ddr2_fb_dimm: "DDR2 FB-DIMM", ddr3: "DDR3", ddr4: "DDR4", ddr5: "DDR5",
    lpddr: "LPDDR", lpddr2: "LPDDR2", lpddr3: "LPDDR3", lpddr4: "LPDDR4", lpddr5: "LPDDR5",
    hbm: "HBM", hbm2: "HBM2", hbm3: "HBM3", other: "Other", unknown: "Unknown",
  };
  var FORM_ZH = { dimm: "DIMM", sodimm: "SO-DIMM", row_of_chips: "Row of chips", other: "Other", unknown: "Unknown" };
  var BUS_ZH = {
    nvme: "NVMe", sata: "SATA", scsi: "SCSI", ata: "ATA", usb: "USB", raid: "RAID", sas: "SAS",
    scsi_iscsi: "iSCSI", virtual: "Virtual", file_backed_virtual: "File-backed", spaces: "Spaces", unknown: "Unknown",
  };
  var MEDIA_ZH = { hdd: "HDD", ssd: "SSD", unspecified: "未指定" };
  var THERMAL_KIND_ZH = { cpu: "处理器", gpu: "显卡", disk: "存储", zone: "系统热区" };
  var THERMAL_SOURCE_ZH = {
    nvidia_nvml: "NVIDIA NVML",
    storage_temperature: "存储温度接口",
    acpi_thermal_zone: "ACPI 热区",
  };

  var GLYPH = {
    cpu: '<rect x="4" y="4" width="8" height="8" rx="0.8"/><path d="M6 2v2M10 2v2M6 12v2M10 12v2M2 6h2M2 10h2M12 6h2M12 10h2"/>',
    gpu: '<rect x="2" y="4" width="12" height="8" rx="0.8"/><path d="M5 12v2M11 12v2M8 4V2"/>',
    ram: '<rect x="2.5" y="4" width="11" height="8" rx="0.8"/><path d="M5 4V3M8 4V3M11 4V3M5 13v-1M8 13v-1M11 13v-1"/>',
    ssd: '<rect x="3" y="4" width="10" height="8" rx="0.6"/><path d="M5 8h6"/>',
    hdd: '<ellipse cx="8" cy="5" rx="5" ry="2"/><path d="M3 5v6c0 1.1 2.2 2 5 2s5-.9 5-2V5"/>',
    board: '<rect x="3" y="3" width="10" height="10" rx="0.6"/><path d="M6 6h4M6 8.5h2.5M6 11h4"/>',
    sys: '<rect x="2.5" y="3" width="11" height="10" rx="0.6"/><path d="M2.5 6h11"/>',
    temp: '<rect x="7" y="2" width="2" height="8.2" rx="1"/><circle cx="8" cy="12.2" r="2.2"/>',
    scan: '<circle cx="7" cy="7" r="3.5"/><path d="M9.6 9.6L13 13"/>',
  };

  var latestSnapshot = null;
  var scanning = false;
  var selected = { gpu: 0, memory: 0, disk: 0 };
  var openedOnce = { overview: false };
  var seenPage = {};
  var barWave = 0;
  var hadSnapshot = false;
  var reduceMotion = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (window.matchMedia) {
    var motionQuery = window.matchMedia("(prefers-reduced-motion: reduce)");
    if (motionQuery.addEventListener) {
      motionQuery.addEventListener("change", function (event) {
        reduceMotion = event.matches;
      });
    }
  }
  var THEME_KEY = "ember-inspect-theme";
  var APP_VERSION = "1.0.0-rc.1";
  var THEMES = { obsidian: "dark", polar: "light", spectrum: "light" };
  var THEME_MS = 1100;
  var themeSeq = 0;

  function currentTheme() {
    var name = document.documentElement.getAttribute("data-theme");
    return THEMES[name] ? name : "obsidian";
  }

  function applyThemeButtons(theme) {
    document.querySelectorAll("[data-theme-pick]").forEach(function (btn) {
      var on = btn.getAttribute("data-theme-pick") === theme;
      btn.classList.toggle("is-active", on);
      btn.setAttribute("aria-pressed", on ? "true" : "false");
    });
  }

  function setWindowTheme(theme) {
    try {
      var win = window.__TAURI__ && window.__TAURI__.window;
      if (win && win.getCurrentWindow) {
        win.getCurrentWindow().setTheme(THEMES[theme]);
      }
    } catch (err) {}
  }

  function applyTheme(theme) {
    document.documentElement.setAttribute("data-theme", theme);
    setWindowTheme(theme);
  }

  function originFromEl(el) {
    if (!el || !el.getBoundingClientRect) return null;
    var box = el.getBoundingClientRect();
    return {
      x: box.left + box.width / 2,
      y: box.top + box.height / 2
    };
  }

  function placeThemeVeil(veil, originEl) {
    var origin = originFromEl(originEl);
    if (!origin) {
      origin = originFromEl(document.querySelector(".theme-switch"));
    }
    var x = origin ? origin.x : 108;
    var y = origin ? origin.y : Math.round(window.innerHeight * 0.62);
    var dx = Math.max(x, window.innerWidth - x);
    var dy = Math.max(y, window.innerHeight - y);
    var radius = Math.ceil(Math.sqrt(dx * dx + dy * dy) + 48);
    veil.style.setProperty("--veil-x", x.toFixed(1) + "px");
    veil.style.setProperty("--veil-y", y.toFixed(1) + "px");
    veil.style.setProperty("--veil-r", radius + "px");
  }

  function setTheme(name, instant, originEl) {
    var theme = THEMES[name] ? name : "obsidian";
    applyThemeButtons(theme);
    try { localStorage.setItem(THEME_KEY, theme); } catch (err) {}
    if (instant || reduceMotion) {
      themeSeq += 1;
      document.documentElement.classList.remove("is-theming");
      var instantVeil = document.querySelector(".theme-veil");
      if (instantVeil) {
        instantVeil.classList.remove("is-play", "is-obsidian", "is-polar", "is-spectrum");
      }
      applyTheme(theme);
      return;
    }
    if (theme === currentTheme() && !document.documentElement.classList.contains("is-theming")) {
      return;
    }
    var veil = document.querySelector(".theme-veil");
    if (!veil) {
      applyTheme(theme);
      return;
    }
    var seq = ++themeSeq;
    document.documentElement.classList.add("is-theming");
    veil.classList.remove("is-play", "is-obsidian", "is-polar", "is-spectrum");
    placeThemeVeil(veil, originEl || document.querySelector('[data-theme-pick="' + theme + '"]'));
    void veil.offsetWidth;
    void document.documentElement.offsetWidth;
    veil.classList.add("is-" + theme, "is-play");
    applyTheme(theme);
    window.setTimeout(function () {
      if (seq !== themeSeq) return;
      document.documentElement.classList.remove("is-theming");
      veil.classList.remove("is-play", "is-obsidian", "is-polar", "is-spectrum");
    }, THEME_MS);
  }

  function playEnter(node) {
    if (!node || reduceMotion) return;
    node.classList.remove("is-enter");
    void node.offsetWidth;
    node.classList.add("is-enter");
  }

  function playSwap(node) {
    if (!node || reduceMotion) return;
    node.classList.remove("is-swap");
    void node.offsetWidth;
    node.classList.add("is-swap");
  }

  function resetBarWave() {
    barWave = 0;
  }

  function growWidth(node, pct) {
    var value = typeof pct === "number" ? pct.toFixed(1) + "%" : String(pct);
    if (!node) return;
    var page = node.closest(".page");
    var hidden = page && !page.classList.contains("is-visible");
    if (reduceMotion || hidden) {
      node.style.transitionDelay = "0ms";
      node.style.width = value;
      return;
    }
    node.style.width = "0%";
    node.style.transitionDelay = Math.min(barWave, 10) * 45 + "ms";
    barWave += 1;
    requestAnimationFrame(function () {
      requestAnimationFrame(function () {
        node.style.width = value;
      });
    });
  }

  function flashRefresh() {
    if (reduceMotion) return;
    var vis = document.querySelector(".page.is-visible");
    if (!vis) return;
    vis.classList.remove("is-refresh");
    void vis.offsetWidth;
    vis.classList.add("is-refresh");
  }

  function countTo(node, text) {
    if (!node) return;
    if (reduceMotion || !text) {
      node.textContent = text || "";
      return;
    }
    var match = String(text).match(/^([\d.]+)(.*)$/);
    if (!match) {
      node.classList.add("num-reveal");
      node.textContent = text;
      return;
    }
    var target = parseFloat(match[1]);
    var suffix = match[2];
    var decimals = (match[1].split(".")[1] || "").length;
    var start = performance.now();
    var dur = 520;
    function frame(now) {
      var t = Math.min(1, (now - start) / dur);
      var eased = 1 - Math.pow(1 - t, 4);
      node.textContent = (target * eased).toFixed(decimals) + suffix;
      if (t < 1) requestAnimationFrame(frame);
      else node.textContent = text;
    }
    requestAnimationFrame(frame);
  }

  function fieldValue(field) {
    if (!field || field.value == null || field.value === "") return null;
    return field.value;
  }

  function inspectField(field) {
    if (!field || typeof field !== "object") {
      return { ok: false, text: "不可用", derived: false, reason: "" };
    }
    var value = fieldValue(field);
    if (value == null) {
      return {
        ok: false,
        text: "不可用",
        derived: false,
        reason: field && field.reason ? REASON_ZH[field.reason] || field.reason : "",
      };
    }
    return {
      ok: true,
      text: String(value),
      raw: value,
      derived: !!(field && field.status === "derived"),
    };
  }

  function el(tag, className, text) {
    var node = document.createElement(tag);
    if (className) node.className = className;
    if (text != null) node.textContent = text;
    return node;
  }

  function glyph(kind) {
    var wrap = el("span", "glyph-wrap");
    var node = el("span", "glyph");
    node.setAttribute("aria-hidden", "true");
    node.innerHTML = '<svg viewBox="0 0 16 16">' + (GLYPH[kind] || GLYPH.cpu) + "</svg>";
    wrap.appendChild(node);
    return wrap;
  }

  function kindMark(kind, label) {
    var row = el("div", "kind-mark");
    if (kind && GLYPH[kind]) row.appendChild(glyph(kind));
    row.appendChild(el("span", "kind-label", label));
    return row;
  }

  function trimNum(n, digits) {
    var s = n.toFixed(digits);
    return s.replace(/\.0+$/, "").replace(/(\.\d*?)0+$/, "$1");
  }

  function formatSi(bytes) {
    if (typeof bytes !== "number" || !isFinite(bytes) || bytes < 0) return null;
    if (bytes >= 1e12) return trimNum(bytes / 1e12, 2) + " TB";
    if (bytes >= 1e9) return trimNum(bytes / 1e9, 1) + " GB";
    if (bytes >= 1e6) return trimNum(bytes / 1e6, 0) + " MB";
    return bytes + " B";
  }

  function formatIec(bytes) {
    if (typeof bytes !== "number" || !isFinite(bytes) || bytes < 0) return null;
    var tib = bytes / Math.pow(1024, 4);
    if (tib >= 1) return trimNum(tib, 2) + " TiB";
    var gib = bytes / Math.pow(1024, 3);
    if (gib >= 1) {
      if (Math.abs(gib - Math.round(gib)) < 0.005) return Math.round(gib) + " GiB";
      return trimNum(gib, 2) + " GiB";
    }
    var mib = bytes / Math.pow(1024, 2);
    if (mib >= 1) return trimNum(mib, 0) + " MiB";
    return bytes + " B";
  }

  function formatPair(bytes) {
    var si = formatSi(bytes);
    var iec = formatIec(bytes);
    if (!si) return iec;
    if (!iec) return si;
    if (si.replace(" ", "") === iec.replace(" ", "")) return si;
    return si + "  ·  " + iec;
  }

  function formatShare(used, total) {
    if (typeof total !== "number" || total <= 0) return null;
    var unit;
    var div;
    var digits;
    if (total >= 1e12) { unit = "TB"; div = 1e12; digits = 2; }
    else if (total >= 1e9) { unit = "GB"; div = 1e9; digits = 1; }
    else if (total >= 1e6) { unit = "MB"; div = 1e6; digits = 0; }
    else { unit = "B"; div = 1; digits = 0; }
    var u = typeof used === "number" ? used : 0;
    return trimNum(u / div, digits) + " / " + trimNum(total / div, digits) + " " + unit;
  }

  function formatHz(hz) {
    if (typeof hz !== "number" || !isFinite(hz) || hz <= 0) return null;
    return (hz / 1e9).toFixed(2) + " GHz";
  }

  function formatCacheBytes(bytes) {
    if (typeof bytes !== "number" || !isFinite(bytes) || bytes < 0) return null;
    if (bytes >= 1024 * 1024 && bytes % (1024 * 1024) === 0) return bytes / (1024 * 1024) + " MB";
    if (bytes >= 1024 && bytes % 1024 === 0) return bytes / 1024 + " KB";
    return bytes + " B";
  }

  function formatUptime(ms) {
    if (typeof ms !== "number" || !isFinite(ms) || ms < 0) return null;
    var sec = Math.floor(ms / 1000);
    var d = Math.floor(sec / 86400);
    var h = Math.floor((sec % 86400) / 3600);
    var m = Math.floor((sec % 3600) / 60);
    if (d > 0) return d + " 天 " + h + " 小时";
    if (h > 0) return h + " 小时 " + m + " 分钟";
    return m + " 分钟";
  }

  function pad2(n) {
    return (n < 10 ? "0" : "") + n;
  }

  function formatScanTime(unix) {
    if (typeof unix !== "number" || !isFinite(unix)) return null;
    var d = new Date(unix * 1000);
    if (isNaN(d.getTime())) return null;
    return d.getFullYear() + "-" + pad2(d.getMonth() + 1) + "-" + pad2(d.getDate()) +
      "  " + pad2(d.getHours()) + ":" + pad2(d.getMinutes()) + ":" + pad2(d.getSeconds());
  }

  function formatDate(unix) {
    if (typeof unix !== "number" || !isFinite(unix)) return null;
    var d = new Date(unix * 1000);
    if (isNaN(d.getTime())) return null;
    return d.getFullYear() + "年" + (d.getMonth() + 1) + "月" + d.getDate() + "日";
  }

  function hex16(n) {
    if (typeof n !== "number" || !isFinite(n)) return "0x0000";
    return "0x" + Number(n).toString(16).toUpperCase().padStart(4, "0");
  }

  function hex32(n) {
    if (typeof n !== "number" || !isFinite(n)) return "0x00000000";
    return "0x" + Number(n).toString(16).toUpperCase().padStart(8, "0");
  }

  function formatDrive(letter) {
    return String(letter).replace(/\\+$/, "");
  }

  function formatDrives(letters) {
    if (!Array.isArray(letters) || !letters.length) return "";
    return letters.map(formatDrive).join(" ");
  }

  function viewHz(field) {
    var view = inspectField(field);
    if (!view.ok) return view;
    var text = formatHz(view.raw);
    if (!text) return { ok: false, text: "不可用", reason: view.reason || "", derived: false };
    return { ok: true, text: text, raw: view.raw, derived: view.derived };
  }

  function viewUptime(field) {
    var view = inspectField(field);
    if (!view.ok) return view;
    var text = formatUptime(view.raw);
    if (!text) return { ok: false, text: "不可用", reason: view.reason || "", derived: false };
    return { ok: true, text: text, raw: view.raw, derived: view.derived };
  }

  function viewUnix(field, mode) {
    var view = inspectField(field);
    if (!view.ok) return view;
    var n = Number(view.raw);
    var text = mode === "date" ? formatDate(n) : formatScanTime(n);
    if (!text) return { ok: false, text: "不可用", reason: view.reason || "", derived: view.derived };
    return { ok: true, text: text, raw: view.raw, derived: view.derived };
  }

  function clampIndex(value, len) {
    var n = Number(value);
    if (!len || !isFinite(n) || n < 0 || n >= len) return 0;
    return n;
  }

  function emptyState(text) {
    return el("p", "status", text || "无可用数据");
  }

  function viewArch(field) {
    var view = inspectField(field);
    if (!view.ok) return view;
    return { ok: true, text: ARCH_ZH[view.raw] || view.text, derived: view.derived };
  }

  function mapLabel(map, field) {
    var view = inspectField(field);
    if (!view.ok) return view;
    return { ok: true, text: map[view.raw] || view.text, derived: view.derived };
  }

  function isField(node) {
    return node && typeof node === "object" && typeof node.status === "string" && Object.prototype.hasOwnProperty.call(node, "value");
  }

  function countFields(node, acc) {
    if (!node || typeof node !== "object") return acc;
    if (isField(node)) {
      if (node.status === "detected") acc.detected += 1;
      else if (node.status === "unavailable") acc.unavailable += 1;
      else if (node.status === "derived") acc.derived += 1;
      return acc;
    }
    if (Array.isArray(node)) {
      node.forEach(function (item) { countFields(item, acc); });
      return acc;
    }
    Object.keys(node).forEach(function (key) { countFields(node[key], acc); });
    return acc;
  }

  function statsOf(node) {
    return countFields(node, { detected: 0, unavailable: 0, derived: 0 });
  }

  function renderValue(view, withReason) {
    view = view || { ok: false, text: "不可用" };
    var wrap = el("div", "field-value" + (view.ok ? "" : " is-empty"));
    wrap.appendChild(el("span", "field-text", view.text));
    if (view.ok && view.derived) wrap.appendChild(el("span", "derived-mark", "Derived / 推导"));
    if (!view.ok && withReason && view.reason) wrap.appendChild(el("span", "field-reason", view.reason));
    return wrap;
  }

  function kvRow(label, view, withReason) {
    var row = el("div", "kv-row");
    row.appendChild(el("div", "kv-label", label));
    row.appendChild(renderValue(view, withReason));
    return row;
  }

  function archive(title, rows, extra) {
    var sec = el("section", "archive pad");
    sec.appendChild(el("h3", "archive-title", title));
    var list = el("div", "kv");
    rows.forEach(function (row) { list.appendChild(kvRow(row[0], row[1], row[2])); });
    sec.appendChild(list);
    if (extra) sec.appendChild(extra);
    return sec;
  }

  function block(title, extraClass) {
    var sec = el("section", "block" + (extraClass ? " " + extraClass : ""));
    if (title) sec.appendChild(el("h3", "block-title", title));
    return sec;
  }

  function fact(label, view, lead) {
    var box = el("div", "fact" + (view && view.ok ? "" : " is-empty") + (lead ? " is-lead" : ""));
    box.appendChild(el("p", "fact-label", label));
    var val = el("div", "fact-value");
    if (view && view.ok) {
      val.appendChild(document.createTextNode(view.text));
      if (view.derived) val.appendChild(el("span", "derived-mark", "Derived / 推导"));
    } else {
      val.appendChild(document.createTextNode("不可用"));
    }
    box.appendChild(val);
    if (view && !view.ok && view.reason) box.appendChild(el("span", "field-reason", view.reason));
    return box;
  }

  function factLane(items) {
    var lane = el("div", "fact-lane");
    items.forEach(function (item) { lane.appendChild(fact(item[0], item[1], item[2])); });
    return lane;
  }

  function unitView(field, suffix) {
    var view = inspectField(field);
    if (!view.ok) return view;
    return { ok: true, text: view.text + (suffix || ""), derived: view.derived };
  }

  function timeLine(items) {
    var wrap = el("div", "time-line");
    items.forEach(function (item) {
      var node = el("div", "time-node" + (item.view && item.view.ok ? "" : " is-empty"));
      var rail = el("div", "time-rail");
      rail.appendChild(el("div", "time-dot"));
      node.appendChild(rail);
      var copy = el("div", "time-copy");
      copy.appendChild(el("div", "time-label", item.label));
      copy.appendChild(renderValue(item.view, true));
      if (item.span) copy.appendChild(el("div", "time-span", item.span));
      node.appendChild(copy);
      wrap.appendChild(node);
    });
    return wrap;
  }

  function renderCacheArch(caches) {
    var wrap = el("div", "cache-arch");
    if (!caches || !caches.length) {
      wrap.appendChild(el("p", "status", "无可用数据"));
      return wrap;
    }
    var groups = [];
    var map = {};
    caches.forEach(function (cache) {
      var key = cache.level;
      if (!map[key]) {
        map[key] = { level: key, items: [] };
        groups.push(map[key]);
      }
      map[key].items.push(cache);
    });
    groups.sort(function (a, b) { return a.level - b.level; });
    groups.forEach(function (group) {
      var level = el("div", "cache-level");
      level.appendChild(el("div", "cache-level-name", "L" + group.level));
      group.items.forEach(function (cache) {
        var row = el("div", "cache-item");
        row.appendChild(el("div", "cache-kind", CACHE_KIND_ZH[cache.kind] || cache.kind));
        var size = inspectField(cache.size_bytes);
        row.appendChild(el("div", "cache-size" + (size.ok ? "" : " is-empty"),
          size.ok ? (formatCacheBytes(size.raw) || size.text) : "不可用"));
        var bits = [];
        var line = inspectField(cache.line_size_bytes);
        var assoc = inspectField(cache.associativity);
        var count = inspectField(cache.instance_count);
        bits.push(line.ok ? "行 " + line.text + " B" : "行不可用");
        bits.push(assoc.ok ? "相联 " + assoc.text : "相联不可用");
        bits.push(count.ok ? "×" + count.text : "数量不可用");
        row.appendChild(el("div", "cache-meta", bits.join("  ·  ")));
        level.appendChild(row);
      });
      wrap.appendChild(level);
    });
    return wrap;
  }

  function identityParts(name, manufacturer) {
    var full = (name || "").trim();
    var man = (manufacturer || "").trim();
    var brands = [
      { key: "NVIDIA", re: /^nvidia\s+/i },
      { key: "AMD", re: /^amd\s+/i },
      { key: "Intel", re: /^intel(r)?\s+/i },
      { key: "Microsoft", re: /^microsoft\s+/i },
    ];
    var i;
    for (i = 0; i < brands.length; i += 1) {
      if (brands[i].re.test(full)) {
        return { maker: brands[i].key, title: full.replace(brands[i].re, "").trim() || full };
      }
    }
    var maker = man;
    if (/micro devices|authenticamd/i.test(man)) maker = "AMD";
    else if (/nvidia/i.test(man)) maker = "NVIDIA";
    else if (/intel/i.test(man)) maker = "Intel";
    else if (/microsoft/i.test(man)) maker = "Microsoft";
    if (maker && full && full.toUpperCase().indexOf(maker.toUpperCase()) === 0) {
      return { maker: maker, title: full.slice(maker.length).replace(/^[\s-]+/, "") || full };
    }
    return { maker: maker, title: full };
  }

  function channelLabel(bank) {
    if (!bank) return "通道未提供";
    var match = String(bank).match(/CHANNEL\s*[A-Z0-9]+/i);
    if (match) return match[0].replace(/\s+/, " ").toUpperCase();
    return String(bank);
  }

  function objHead(cfg) {
    var head = el("header", "obj-head");
    head.appendChild(glyph(cfg.kind));
    var copy = el("div", "obj-copy");
    if (cfg.maker) copy.appendChild(el("p", "obj-maker", cfg.maker));
    var title = el("h2", "obj-name" + (cfg.name ? "" : " empty"), cfg.name || "不可用");
    if (cfg.derived && cfg.name) title.appendChild(el("span", "derived-mark", "Derived / 推导"));
    copy.appendChild(title);
    if (cfg.tags && cfg.tags.length) {
      var tags = el("div", "obj-tags");
      cfg.tags.forEach(function (text) {
        if (!text) return;
        var key = /GiB|TiB|GB|TB|MB/.test(text);
        tags.appendChild(el("span", "obj-tag" + (key ? " is-key" : ""), text));
      });
      copy.appendChild(tags);
    }
    head.appendChild(copy);
    if (cfg.stats) {
      var box = el("div", "obj-stats");
      function statLine(label, value) {
        var row = el("div", "");
        row.appendChild(document.createTextNode(label + "  "));
        row.appendChild(el("b", "", String(value)));
        return row;
      }
      box.appendChild(statLine("检测到", cfg.stats.detected));
      box.appendChild(statLine("不可用", cfg.stats.unavailable));
      if (cfg.stats.derived) box.appendChild(statLine("推导", cfg.stats.derived));
      head.appendChild(box);
    }
    return head;
  }

  function bar(pct) {
    var track = el("div", "bar");
    var fill = el("i", "");
    track.appendChild(fill);
    growWidth(fill, pct);
    return track;
  }

  function gpuKindLabel(gpu) {
    return gpu && gpu.is_software_renderer ? "系统软件适配器" : "硬件 GPU";
  }

  function gpuIndexGroups(gpus) {
    var hw = [];
    var sw = [];
    (gpus || []).forEach(function (item, i) {
      if (item && item.is_software_renderer) sw.push(i);
      else hw.push(i);
    });
    return { hw: hw, sw: sw };
  }

  function primaryGpu(snapshot) {
    var gpus = (snapshot && snapshot.gpus) || [];
    var i;
    for (i = 0; i < gpus.length; i += 1) {
      if (!gpus[i].is_software_renderer) return { gpu: gpus[i], index: i };
    }
    return gpus[0] ? { gpu: gpus[0], index: 0 } : null;
  }

  function storageTotals(snapshot) {
    var disks = (snapshot && snapshot.storage && snapshot.storage.disks) || [];
    var total = 0;
    disks.forEach(function (disk) {
      var bytes = fieldValue(disk.capacity_bytes);
      if (typeof bytes === "number") total += bytes;
    });
    return { count: disks.length, total: total > 0 ? total : null };
  }

  function commonMemType(snapshot) {
    var modules = (snapshot.memory && snapshot.memory.modules) || [];
    var types = [];
    modules.forEach(function (m) {
      var t = fieldValue(m.memory_type);
      if (t && types.indexOf(t) < 0) types.push(t);
    });
    if (!types.length) return null;
    return types.map(function (t) { return MEM_TYPE_ZH[t] || t; }).join(" / ");
  }

  function commonMemSpeed(snapshot) {
    var modules = (snapshot.memory && snapshot.memory.modules) || [];
    var speeds = [];
    modules.forEach(function (m) {
      var s = fieldValue(m.configured_mt_s) || fieldValue(m.rated_mt_s);
      if (s != null && speeds.indexOf(s) < 0) speeds.push(s);
    });
    if (!speeds.length) return null;
    return speeds.map(function (s) { return s + " MT/s"; }).join(" / ");
  }

  function groupModules(modules) {
    var groups = [];
    var map = {};
    modules.forEach(function (mod, index) {
      var bank = fieldValue(mod.bank) || "通道未提供";
      if (!map[bank]) {
        map[bank] = { bank: bank, items: [] };
        groups.push(map[bank]);
      }
      map[bank].items.push({ mod: mod, index: index });
    });
    return groups;
  }

  function viewBox(kicker) {
    var box = el("div", "view");
    if (kicker) box.appendChild(el("p", "view-kicker", kicker));
    return box;
  }

  function thermalSensors(snapshot) {
    return (snapshot && snapshot.thermal && snapshot.thermal.sensors) || [];
  }

  function detectedTemps(sensors) {
    return (sensors || []).filter(function (sensor) {
      return inspectField(sensor.celsius).ok;
    });
  }

  function viewCelsius(field) {
    var view = inspectField(field);
    if (!view.ok) return view;
    return { ok: true, text: view.text + " °C", derived: view.derived, raw: view.raw };
  }

  function viewHeadroom(celsius, limit) {
    if (!celsius.ok || !limit.ok) {
      return {
        ok: false,
        text: "不可用",
        derived: false,
        reason: (limit && !limit.ok && limit.reason) || (celsius && !celsius.ok && celsius.reason) || "",
      };
    }
    var delta = limit.raw - celsius.raw;
    return {
      ok: true,
      text: delta >= 0 ? delta + " °C" : "超过 " + Math.abs(delta) + " °C",
      derived: true,
      raw: delta,
    };
  }

  function hottestSensor(sensors) {
    var hot = null;
    (sensors || []).forEach(function (sensor) {
      var c = inspectField(sensor.celsius);
      if (!c.ok) return;
      if (!hot || c.raw > inspectField(hot.celsius).raw) hot = sensor;
    });
    return hot;
  }

  function matchThermalDisk(snapshot, sensor) {
    var name = (fieldValue(sensor.name) || "").toLowerCase();
    var disks = (snapshot && snapshot.storage && snapshot.storage.disks) || [];
    var i;
    for (i = 0; i < disks.length; i += 1) {
      var model = (fieldValue(disks[i].model) || "").toLowerCase();
      if (model && name && (name.indexOf(model) !== -1 || model.indexOf(name) !== -1)) return disks[i];
    }
    return null;
  }

  function matchThermalGpu(snapshot, sensor) {
    var name = (fieldValue(sensor.name) || "").toLowerCase();
    var gpus = (snapshot && snapshot.gpus) || [];
    var i;
    for (i = 0; i < gpus.length; i += 1) {
      var gpuName = (fieldValue(gpus[i].name) || "").toLowerCase();
      if (gpuName && name && (name.indexOf(gpuName) !== -1 || gpuName.indexOf(name) !== -1)) return gpus[i];
    }
    return null;
  }

  function thermalRelated(snapshot, sensor) {
    var bits = [];
    if (sensor.kind === "cpu" && snapshot && snapshot.cpu) {
      var cpu = snapshot.cpu;
      if (fieldValue(cpu.physical_cores) != null) bits.push(fieldValue(cpu.physical_cores) + " 核");
      if (fieldValue(cpu.logical_processors) != null) bits.push(fieldValue(cpu.logical_processors) + " 线程");
      if (formatHz(fieldValue(cpu.base_clock_hz))) bits.push(formatHz(fieldValue(cpu.base_clock_hz)));
    } else if (sensor.kind === "gpu") {
      var gpu = matchThermalGpu(snapshot, sensor);
      if (gpu) {
        var vram = formatIec(fieldValue(gpu.dedicated_vram_bytes));
        if (vram && !gpu.is_software_renderer) bits.push("专用 " + vram);
        if (fieldValue(gpu.driver_version)) bits.push("驱动 " + fieldValue(gpu.driver_version));
      }
    } else if (sensor.kind === "disk") {
      var disk = matchThermalDisk(snapshot, sensor);
      if (disk) {
        var bus = mapLabel(BUS_ZH, disk.bus);
        var media = mapLabel(MEDIA_ZH, disk.media);
        if (bus.ok) bits.push(bus.text);
        if (media.ok) bits.push(media.text);
        var cap = formatSi(fieldValue(disk.capacity_bytes));
        if (cap) bits.push(cap);
      }
    }
    return bits.join("  ·  ");
  }

  function tempCeiling(celsius, warn, crit) {
    var top = 90;
    var vals = [top];
    if (celsius != null && isFinite(celsius)) vals.push(Number(celsius));
    if (warn != null && isFinite(warn)) vals.push(Number(warn));
    if (crit != null && isFinite(crit)) vals.push(Number(crit));
    var max = Math.max.apply(null, vals);
    if (max <= 60) return 60;
    if (max <= 80) return 80;
    if (max <= 100) return 100;
    return 120;
  }

  function tempMeter(celsius, warning, critical) {
    var wrap = el("div", "temp-meter");
    var fill = el("i", "");
    var ceiling = tempCeiling(celsius, warning, critical);
    wrap.appendChild(fill);
    growWidth(fill, Math.max(0, Math.min(100, (Number(celsius) || 0) / ceiling * 100)));
    function tick(value, className) {
      if (value == null || !isFinite(Number(value))) return;
      var mark = el("b", className || "");
      mark.style.left = Math.max(0, Math.min(100, Number(value) / ceiling * 100)) + "%";
      wrap.appendChild(mark);
    }
    tick(warning, "");
    tick(critical, "is-crit");
    return wrap;
  }

  function tempItem(sensor, snapshot) {
    var c = viewCelsius(sensor.celsius);
    var warn = viewCelsius(sensor.warning_celsius);
    var crit = viewCelsius(sensor.critical_celsius);
    var src = inspectField(sensor.source);
    if (src.ok) src = { ok: true, text: THERMAL_SOURCE_ZH[src.text] || src.text, derived: src.derived };
    var item = el("article", "temp-item" + (c.ok ? "" : " is-empty"));
    var top = el("div", "temp-item-top");
    var ident = el("div", "temp-item-ident");
    ident.appendChild(el("p", "temp-kind", THERMAL_KIND_ZH[sensor.kind] || sensor.kind || "传感器"));
    ident.appendChild(el("h3", "temp-name", fieldValue(sensor.name) || "不可用"));
    var related = thermalRelated(snapshot, sensor);
    if (related) ident.appendChild(el("p", "temp-related", related));
    top.appendChild(ident);
    var value = el("p", "temp-value", c.ok ? c.text : "不可用");
    top.appendChild(value);
    item.appendChild(top);
    if (!c.ok && c.reason) item.appendChild(el("p", "field-reason", c.reason));
    if (c.ok) {
      var facts = el("div", "temp-facts");
      facts.appendChild(fact("警告", warn));
      facts.appendChild(fact("临界", crit));
      facts.appendChild(fact("距警告", viewHeadroom(c, warn)));
      facts.appendChild(fact("来源", src));
      item.appendChild(facts);
      item.appendChild(tempMeter(c.raw, warn.ok ? warn.raw : null, crit.ok ? crit.raw : null));
    }
    return item;
  }

  function renderTempStrip(snapshot) {
    var sensors = thermalSensors(snapshot);
    var detected = detectedTemps(sensors);
    var strip = el("button", "temp-strip" + (detected.length ? "" : " is-empty"));
    strip.type = "button";
    strip.setAttribute("data-go", "thermal");
    strip.appendChild(el("span", "temp-strip-label", "温度"));
    if (!detected.length) {
      var empty = el("span", "temp-chip");
      empty.appendChild(el("b", "", "本次扫描未读到读数"));
      strip.appendChild(empty);
      return strip;
    }
    detected.forEach(function (sensor) {
      var chip = el("span", "temp-chip");
      chip.appendChild(el("span", "", fieldValue(sensor.name) || (THERMAL_KIND_ZH[sensor.kind] || "传感器")));
      chip.appendChild(el("b", "", viewCelsius(sensor.celsius).text));
      var warn = viewCelsius(sensor.warning_celsius);
      if (warn.ok) chip.appendChild(el("em", "", "警告 " + warn.text));
      strip.appendChild(chip);
    });
    var missing = sensors.length - detected.length;
    if (missing > 0) {
      var rest = el("span", "temp-chip is-rest");
      rest.appendChild(el("b", "", "另有 " + missing + " 项不可用"));
      strip.appendChild(rest);
    }
    return strip;
  }

  function appendThermalGroup(root, title, sensors, snapshot) {
    if (!sensors.length) return;
    var sec = block(title);
    var list = el("div", "temp-list");
    sensors.forEach(function (sensor) { list.appendChild(tempItem(sensor, snapshot)); });
    sec.appendChild(list);
    root.appendChild(sec);
  }

  function renderCoreView(cpu) {
    var cores = fieldValue(cpu.physical_cores);
    var threads = fieldValue(cpu.logical_processors);
    if (typeof cores !== "number" || !isFinite(cores) || cores < 1) return null;
    cores = Math.min(128, Math.floor(cores));
    var smt = typeof threads === "number" && threads > cores && threads % cores === 0 ? threads / cores : 0;
    var box = viewBox("核心视图");
    var grid = el("div", "core-grid" + (cores > 24 ? " is-compact" : ""));
    var i;
    for (i = 0; i < cores; i += 1) {
      var cell = el("div", "core-cell");
      cell.style.setProperty("--i", String(i));
      if (cores <= 24) cell.appendChild(el("span", "core-idx", String(i)));
      if (smt >= 2 && smt <= 4) {
        var dots = el("span", "core-threads");
        var t;
        for (t = 0; t < smt; t += 1) dots.appendChild(el("i", ""));
        cell.appendChild(dots);
      }
      grid.appendChild(cell);
    }
    box.appendChild(grid);
    var bits = [cores + " 物理核心"];
    if (typeof threads === "number") bits.push(Math.floor(threads) + " 线程");
    if (smt === 2) bits.push("每核 2 线程");
    box.appendChild(el("p", "view-cap", bits.join("  ·  ")));
    return box;
  }

  function renderVramView(gpu) {
    if (!gpu || gpu.is_software_renderer) return null;
    var dedicated = fieldValue(gpu.dedicated_vram_bytes);
    var shared = fieldValue(gpu.shared_memory_bytes);
    var hasD = typeof dedicated === "number" && dedicated > 0;
    var hasS = typeof shared === "number" && shared > 0;
    if (!hasD && !hasS) return null;
    var total = (hasD ? dedicated : 0) + (hasS ? shared : 0);
    var box = viewBox("显存视图");
    var track = el("div", "split-bar");
    if (hasD) {
      var a = el("i", "is-main");
      growWidth(a, (dedicated / total) * 100);
      track.appendChild(a);
    }
    if (hasS) {
      var b = el("i", "is-alt");
      growWidth(b, (shared / total) * 100);
      track.appendChild(b);
    }
    box.appendChild(track);
    var legend = el("div", "view-legend");
    if (hasD) legend.appendChild(el("span", "", "专用  " + (formatIec(dedicated) || "")));
    if (hasS) legend.appendChild(el("span", "is-alt", "共享  " + (formatIec(shared) || "")));
    box.appendChild(legend);
    return box;
  }

  function renderDimmView(modules, selectedIndex) {
    if (!modules || !modules.length) return null;
    var box = viewBox("插槽视图");
    var board = el("div", "dimm-board");
    groupModules(modules).forEach(function (group) {
      var col = el("div", "dimm-chan");
      col.appendChild(el("div", "dimm-chan-name", channelLabel(group.bank)));
      var sticks = el("div", "dimm-row");
      group.items.forEach(function (item) {
        var btn = el("button", "dimm" + (item.index === selectedIndex ? " is-active" : ""));
        btn.type = "button";
        btn.style.setProperty("--i", String(item.index));
        btn.setAttribute("data-mem", String(item.index));
        btn.title = [
          formatIec(fieldValue(item.mod.capacity_bytes)),
          fieldValue(item.mod.manufacturer),
          channelLabel(fieldValue(item.mod.bank)),
        ].filter(Boolean).join("  ·  ") || "内存模块";
        sticks.appendChild(btn);
      });
      col.appendChild(sticks);
      board.appendChild(col);
    });
    box.appendChild(board);
    return box;
  }

  function renderDiskView(disks, selectedIndex) {
    if (!disks || !disks.length) return null;
    var max = 0;
    disks.forEach(function (disk) {
      var bytes = fieldValue(disk.capacity_bytes);
      if (typeof bytes === "number" && bytes > max) max = bytes;
    });
    var box = viewBox("容量视图");
    disks.forEach(function (disk, i) {
      var bytes = fieldValue(disk.capacity_bytes);
      var btn = el("button", "disk-bar" + (i === selectedIndex ? " is-active" : ""));
      btn.type = "button";
      btn.setAttribute("data-disk", String(i));
      btn.appendChild(el("span", "disk-bar-name", fieldValue(disk.model) || ("磁盘 " + (i + 1))));
      var track = el("span", "disk-bar-track");
      var fill = el("i", "");
      growWidth(fill, max > 0 && typeof bytes === "number" ? Math.max(8, (bytes / max) * 100) : 0);
      track.appendChild(fill);
      btn.appendChild(track);
      btn.appendChild(el("span", "disk-bar-cap", formatSi(bytes) || "不可用"));
      box.appendChild(btn);
    });
    return box;
  }

  function volumesForDisk(snapshot, index) {
    var volumes = (snapshot.storage && snapshot.storage.volumes) || [];
    return volumes.filter(function (vol) {
      var nums = fieldValue(vol.disk_numbers);
      return Array.isArray(nums) && nums.indexOf(index) >= 0;
    });
  }

  function machineLine(snapshot) {
    var parts = [];
    var cpu = fieldValue(snapshot.cpu && snapshot.cpu.name);
    var gpu = primaryGpu(snapshot);
    var gpuName = gpu ? fieldValue(gpu.gpu.name) : null;
    var memory = formatIec(fieldValue(snapshot.memory && snapshot.memory.total_visible_bytes));
    var disks = storageTotals(snapshot);
    if (cpu) parts.push(cpu);
    if (gpuName) parts.push(gpuName);
    if (memory) parts.push(memory);
    if (disks.count) parts.push(disks.count + " 个物理磁盘");
    return parts.join("  ·  ");
  }

  function pciView(pciField) {
    var view = inspectField(pciField);
    if (!view.ok) return view;
    var p = view.raw;
    var parts = [hex16(p.vendor_id) + ":" + hex16(p.device_id)];
    if (p.bus != null && p.device != null && p.function != null) {
      parts.push(p.bus + ":" + p.device + "." + p.function);
    }
    return { ok: true, text: parts.join("  ·  "), derived: false };
  }

  function bytesView(field, iecOnly) {
    var view = inspectField(field);
    if (!view.ok) return view;
    var text = iecOnly ? formatIec(view.raw) : formatPair(view.raw);
    if (!text) return { ok: false, text: "不可用", derived: false };
    return { ok: true, text: text, derived: view.derived };
  }

  function hexView(field, bits) {
    var view = inspectField(field);
    if (!view.ok) return view;
    return { ok: true, text: bits === 32 ? hex32(view.raw) : hex16(view.raw), derived: view.derived };
  }

  function speedView(field) {
    var view = inspectField(field);
    if (!view.ok) return view;
    return { ok: true, text: view.raw + " MT/s", derived: view.derived };
  }

  function renderVolume(vol) {
    var box = el("div", "vol");
    var top = el("div", "vol-top");
    var letters = formatDrives(fieldValue(vol.drive_letters)) || "无盘符";
    var title = el("div", "");
    title.appendChild(el("div", "vol-letter", letters));
    title.appendChild(el("div", "muted", fieldValue(vol.label) || "不可用"));
    top.appendChild(title);
    top.appendChild(el("span", "vol-fs", fieldValue(vol.file_system) || "不可用"));
    box.appendChild(top);
    var total = fieldValue(vol.total_bytes);
    var used = fieldValue(vol.used_bytes);
    var free = fieldValue(vol.free_bytes);
    var pct = total && used != null && total > 0 ? Math.max(0, Math.min(100, (used / total) * 100)) : null;
    if (pct != null) box.appendChild(bar(pct));
    var stats = el("div", "vol-stats");
    var share = formatShare(used, total);
    stats.appendChild(el("span", share ? "" : "empty", share || "不可用"));
    stats.appendChild(el("span", free != null ? "" : "empty", free != null ? "剩余 " + formatPair(free) : "不可用"));
    box.appendChild(stats);
    return box;
  }

  function renderScanDock(snapshot) {
    var dock = document.getElementById("scan-dock");
    if (!dock) return;
    dock.innerHTML = "";
    dock.appendChild(el("p", "scan-kicker", "扫描"));
    if (scanning && !snapshot) {
      dock.appendChild(el("p", "scan-line", "正在扫描…"));
      return;
    }
    if (!snapshot) {
      dock.appendChild(el("p", "scan-line", "尚未扫描"));
      return;
    }
    var stats = statsOf(snapshot);
    var time = formatScanTime(snapshot.meta && snapshot.meta.collected_at_unix);
    var rows = [
      ["上次", time || "不可用"],
      ["状态", scanning ? "正在扫描" : "已完成"],
      ["模式", snapshot.meta && snapshot.meta.elevated ? "已提升" : "标准用户"],
      ["范围", "硬件与温度"],
      ["检测", String(stats.detected) + " 项"],
      ["不可用", String(stats.unavailable) + " 项"],
    ];
    if (stats.derived) rows.push(["推导", String(stats.derived) + " 项"]);
    rows.forEach(function (pair) {
      var row = el("div", "scan-row");
      row.appendChild(el("span", "", pair[0]));
      row.appendChild(el("b", "", pair[1]));
      dock.appendChild(row);
    });
  }

  function renderOverview(snapshot) {
    var root = document.getElementById("overview-root");
    var status = document.getElementById("overview-status");
    if (!root || !status) return;
    resetBarWave();
    root.innerHTML = "";
    var os = snapshot.os || {};
    var cpu = snapshot.cpu || {};
    var gpuHit = primaryGpu(snapshot);
    var gpus = snapshot.gpus || [];
    var mem = snapshot.memory || {};
    var storage = snapshot.storage || { disks: [], volumes: [] };
    var board = snapshot.motherboard || {};
    var stats = statsOf(snapshot);
    var wrap = el("div", "cockpit");

    var identity = el("div", "identity");
    identity.appendChild(kindMark("sys", "这台电脑"));
    identity.appendChild(el("p", "identity-host", fieldValue(os.hostname) || "本机"));
    var sysBits = [];
    if (fieldValue(os.product_name)) sysBits.push(fieldValue(os.product_name));
    if (fieldValue(os.display_version)) sysBits.push(fieldValue(os.display_version));
    if (fieldValue(os.build)) sysBits.push("Build " + fieldValue(os.build));
    var arch = inspectField(os.architecture);
    if (arch.ok) sysBits.push(ARCH_ZH[arch.raw] || arch.text);
    var up = formatUptime(fieldValue(os.uptime_ms));
    if (up) sysBits.push("已运行 " + up);
    identity.appendChild(el("p", "identity-sys", sysBits.join("  ·  ") || "不可用"));
    wrap.appendChild(identity);

    var hero = el("div", "hero");
    var cpuBtn = el("button", "hero-cell");
    cpuBtn.type = "button";
    cpuBtn.setAttribute("data-go", "cpu");
    var cpuTop = el("div", "hero-top");
    cpuTop.appendChild(kindMark("cpu", "处理器"));
    cpuTop.appendChild(el("span", "hero-go", "查看"));
    cpuBtn.appendChild(cpuTop);
    var cpuId = identityParts(fieldValue(cpu.name), fieldValue(cpu.manufacturer));
    cpuBtn.appendChild(el("h2", "hero-name", cpuId.title || "不可用"));
    var cpuSpec = [];
    if (cpuId.maker) cpuSpec.push(cpuId.maker);
    if (fieldValue(cpu.physical_cores) != null) cpuSpec.push(fieldValue(cpu.physical_cores) + " 核");
    if (fieldValue(cpu.logical_processors) != null) cpuSpec.push(fieldValue(cpu.logical_processors) + " 线程");
    if (formatHz(fieldValue(cpu.base_clock_hz))) cpuSpec.push(formatHz(fieldValue(cpu.base_clock_hz)));
    cpuBtn.appendChild(el("p", "hero-spec", cpuSpec.join("  ·  ") || "不可用"));
    hero.appendChild(cpuBtn);

    var gpuBtn = el("button", "hero-cell");
    gpuBtn.type = "button";
    gpuBtn.setAttribute("data-go", "gpu");
    if (gpuHit) gpuBtn.setAttribute("data-go-gpu", String(gpuHit.index));
    var gpuTop = el("div", "hero-top");
    gpuTop.appendChild(kindMark("gpu", "显卡"));
    gpuTop.appendChild(el("span", "hero-go", "查看"));
    gpuBtn.appendChild(gpuTop);
    var gpu = gpuHit && gpuHit.gpu;
    var gpuId = identityParts(gpu ? fieldValue(gpu.name) : "", gpu ? fieldValue(gpu.manufacturer) : "");
    gpuBtn.appendChild(el("h2", "hero-name", gpuId.title || "不可用"));
    var gpuSpec = [];
    if (gpuId.maker) gpuSpec.push(gpuId.maker);
    if (gpu && fieldValue(gpu.dedicated_vram_bytes) > 0) gpuSpec.push(formatIec(fieldValue(gpu.dedicated_vram_bytes)) + " 专用显存");
    if (gpu) gpuSpec.push(gpuKindLabel(gpu));
    gpuBtn.appendChild(el("p", "hero-spec", gpuSpec.join("  ·  ") || "不可用"));
    var gpuGroups = gpuIndexGroups(gpus);
    if (gpus.length > 1 || gpuGroups.sw.length) {
      gpuBtn.appendChild(el("p", "hero-note",
        gpuGroups.hw.length + " 个硬件 GPU" +
        (gpuGroups.sw.length ? "  ·  另有 " + gpuGroups.sw.length + " 个系统软件适配器" : "")));
    }
    hero.appendChild(gpuBtn);
    wrap.appendChild(hero);

    var below = el("div", "below");
    var memPanel = el("div", "panel");
    var memHead = el("div", "panel-title");
    memHead.appendChild(kindMark("ram", "内存"));
    var memGo = el("button", "panel-sum");
    memGo.type = "button";
    memGo.setAttribute("data-go", "memory");
    memGo.textContent = [formatIec(fieldValue(mem.total_visible_bytes)), commonMemType(snapshot), fieldValue(mem.module_count) != null ? fieldValue(mem.module_count) + " 条" : null].filter(Boolean).join("  ·  ") || "打开对象";
    memHead.appendChild(memGo);
    memPanel.appendChild(memHead);
    var modules = mem.modules || [];
    groupModules(modules).forEach(function (group) {
      var chan = el("div", "chan");
      chan.appendChild(el("div", "chan-name", channelLabel(group.bank)));
      group.items.forEach(function (item) {
        var line = el("button", "mod-line");
        line.type = "button";
        line.setAttribute("data-go", "memory");
        line.setAttribute("data-go-mem", String(item.index));
        line.appendChild(el("i", "", "└"));
        var mid = el("span", "");
        var cap = formatIec(fieldValue(item.mod.capacity_bytes));
        mid.appendChild(el("div", "mod-cap", cap || "不可用"));
        var sub = [];
        var speed = fieldValue(item.mod.configured_mt_s) || fieldValue(item.mod.rated_mt_s);
        if (speed != null) sub.push(speed + " MT/s");
        if (fieldValue(item.mod.manufacturer)) sub.push(fieldValue(item.mod.manufacturer));
        mid.appendChild(el("div", "mod-sub", sub.join("  ·  ") || "不可用"));
        line.appendChild(mid);
        chan.appendChild(line);
      });
      memPanel.appendChild(chan);
    });
    if (!modules.length) memPanel.appendChild(el("p", "muted", "无可用数据"));
    below.appendChild(memPanel);

    var stPanel = el("div", "panel");
    var totals = storageTotals(snapshot);
    var stHead = el("div", "panel-title");
    stHead.appendChild(kindMark("ssd", "存储"));
    var stGo = el("button", "panel-sum");
    stGo.type = "button";
    stGo.setAttribute("data-go", "storage");
    stGo.textContent = (totals.count || 0) + " 个磁盘" + (totals.total ? "  ·  " + formatPair(totals.total) : "");
    stHead.appendChild(stGo);
    stPanel.appendChild(stHead);
    var map = el("div", "disk-map");
    (storage.disks || []).forEach(function (disk, i) {
      var chip = el("button", "disk-chip");
      chip.type = "button";
      chip.setAttribute("data-go", "storage");
      chip.setAttribute("data-go-disk", String(i));
      var media = mapLabel(MEDIA_ZH, disk.media);
      chip.appendChild(el("div", "disk-kind", media.ok ? media.text : "磁盘"));
      chip.appendChild(el("div", "disk-model", fieldValue(disk.model) || "不可用"));
      chip.appendChild(el("div", "disk-cap", formatSi(fieldValue(disk.capacity_bytes)) || "不可用"));
      map.appendChild(chip);
    });
    if (!(storage.disks || []).length) stPanel.appendChild(el("p", "muted", "无可用数据"));
    else stPanel.appendChild(map);
    var mini = el("div", "vol-mini");
    (storage.volumes || []).slice(0, 8).forEach(function (vol) {
      var row = el("div", "vol-mini-row");
      row.appendChild(el("span", "", formatDrives(fieldValue(vol.drive_letters)) || "不可用"));
      var total = fieldValue(vol.total_bytes);
      var used = fieldValue(vol.used_bytes);
      var pct = total && used != null && total > 0 ? Math.max(0, Math.min(100, (used / total) * 100)) : null;
      if (pct != null) row.appendChild(bar(pct));
      else row.appendChild(el("span", "empty", "不可用"));
      row.appendChild(el("span", "muted", formatShare(used, total) || ""));
      mini.appendChild(row);
    });
    stPanel.appendChild(mini);
    below.appendChild(stPanel);
    wrap.appendChild(below);
    wrap.appendChild(renderTempStrip(snapshot));

    var foot = el("div", "foot");
    var mb = el("button", "foot-cell");
    mb.type = "button";
    mb.setAttribute("data-go", "motherboard");
    mb.appendChild(kindMark("board", "主板"));
    var mbLine = [fieldValue(board.manufacturer), fieldValue(board.product)].filter(Boolean).join("  ·  ") || "不可用";
    var bios = [];
    if (fieldValue(board.bios_version)) bios.push("BIOS " + fieldValue(board.bios_version));
    if (fieldValue(board.bios_date)) bios.push(fieldValue(board.bios_date));
    mb.appendChild(el("div", "foot-value", mbLine + (bios.length ? "  ·  " + bios.join("  ·  ") : "")));
    foot.appendChild(mb);
    var sys = el("button", "foot-cell");
    sys.type = "button";
    sys.setAttribute("data-go", "system");
    sys.appendChild(kindMark("sys", "系统"));
    sys.appendChild(el("div", "foot-value", sysBits.slice(0, 4).join("  ·  ") || "不可用"));
    foot.appendChild(sys);
    var scan = el("div", "foot-cell");
    scan.appendChild(kindMark("scan", "扫描"));
    scan.appendChild(el("div", "foot-value",
      "检测到 " + stats.detected + "  ·  不可用 " + stats.unavailable + (stats.derived ? "  ·  推导 " + stats.derived : "")));
    foot.appendChild(scan);
    wrap.appendChild(foot);

    if (!openedOnce.overview && !reduceMotion) wrap.classList.add("is-opening");
    root.appendChild(wrap);
    if (!openedOnce.overview) {
      openedOnce.overview = true;
      wrap.querySelectorAll(".disk-cap").forEach(function (node) {
        var text = node.textContent;
        countTo(node, text);
      });
      var host = wrap.querySelector(".identity-host");
      if (host) host.classList.add("num-reveal");
    }
    status.hidden = true;
    root.hidden = false;
  }

  function renderCpu(snapshot) {
    var root = document.getElementById("cpu-root");
    root.innerHTML = "";
    if (!snapshot || !snapshot.cpu) {
      root.appendChild(emptyState("无可用数据"));
      return;
    }
    var cpu = snapshot.cpu;
    var cpuId = identityParts(fieldValue(cpu.name), fieldValue(cpu.manufacturer));
    var tags = [];
    if (fieldValue(cpu.physical_cores) != null) tags.push(fieldValue(cpu.physical_cores) + " 核");
    if (fieldValue(cpu.logical_processors) != null) tags.push(fieldValue(cpu.logical_processors) + " 线程");
    if (formatHz(fieldValue(cpu.base_clock_hz))) tags.push(formatHz(fieldValue(cpu.base_clock_hz)));
    root.appendChild(objHead({
      kind: "cpu",
      maker: cpuId.maker,
      name: cpuId.title || fieldValue(cpu.name),
      tags: tags,
      stats: statsOf(cpu),
    }));
    var coreView = renderCoreView(cpu);
    if (coreView) root.appendChild(coreView);

    var ident = block("身份");
    ident.appendChild(factLane([
      ["型号", inspectField(cpu.name)],
      ["厂商", inspectField(cpu.manufacturer)],
      ["架构", viewArch(cpu.architecture)],
    ]));
    root.appendChild(ident);

    var cores = block("核心结构");
    cores.appendChild(factLane([
      ["物理核心", unitView(cpu.physical_cores, " 核"), true],
      ["逻辑处理器", unitView(cpu.logical_processors, " 线程"), true],
      ["封装", inspectField(cpu.packages)],
    ]));
    root.appendChild(cores);

    var freq = block("频率");
    freq.appendChild(factLane([
      ["基础频率", viewHz(cpu.base_clock_hz), true],
      ["最大频率", viewHz(cpu.max_clock_hz)],
      ["当前频率", viewHz(cpu.current_clock_hz)],
    ]));
    root.appendChild(freq);

    var cache = block("缓存结构");
    cache.appendChild(renderCacheArch(cpu.caches));
    root.appendChild(cache);

    var adv = block("高级", "is-adv");
    adv.appendChild(factLane([
      ["性能核", inspectField(cpu.performance_cores)],
      ["能效核", inspectField(cpu.efficiency_cores)],
    ]));
    root.appendChild(adv);
  }

  function renderGpu(snapshot, animate) {
    var root = document.getElementById("gpu-root");
    root.innerHTML = "";
    var gpus = (snapshot && snapshot.gpus) || [];
    root.classList.toggle("is-empty", !gpus.length);
    if (!gpus.length) {
      root.appendChild(emptyState("无可用数据"));
      return;
    }
    resetBarWave();
    selected.gpu = clampIndex(selected.gpu, gpus.length);
    var gpu = gpus[selected.gpu];
    var groups = gpuIndexGroups(gpus);

    var rail = el("div", "rail");
    var head = el("div", "rail-head");
    head.appendChild(el("div", "num", String(groups.hw.length)));
    head.appendChild(el("p", "", "个硬件 GPU"));
    if (groups.sw.length) {
      head.appendChild(el("p", "", "另有 " + groups.sw.length + " 个系统软件适配器"));
    }
    rail.appendChild(head);

    function addGpuRailItem(i) {
      var item = gpus[i];
      var btn = el("button", "rail-item" + (i === selected.gpu ? " is-active" : ""));
      btn.type = "button";
      btn.setAttribute("data-gpu", String(i));
      var itemId = identityParts(fieldValue(item.name), fieldValue(item.manufacturer));
      btn.appendChild(el("div", "rail-id", gpuKindLabel(item)));
      btn.appendChild(el("div", "rail-name", itemId.title || fieldValue(item.name) || "不可用"));
      var vram = formatIec(fieldValue(item.dedicated_vram_bytes));
      var meta = itemId.maker || "";
      if (vram && !item.is_software_renderer) meta = (meta ? meta + "  ·  " : "") + vram;
      btn.appendChild(el("div", "rail-meta", meta || "不可用"));
      rail.appendChild(btn);
    }

    groups.hw.forEach(addGpuRailItem);
    if (groups.sw.length) {
      rail.appendChild(el("div", "tree-channel", "系统软件适配器"));
      groups.sw.forEach(addGpuRailItem);
    }

    var dossier = el("div", "dossier");
    var gpuId = identityParts(fieldValue(gpu.name), fieldValue(gpu.manufacturer));
    var gpuTags = [];
    if (fieldValue(gpu.dedicated_vram_bytes) > 0) gpuTags.push(formatIec(fieldValue(gpu.dedicated_vram_bytes)) + " 专用显存");
    gpuTags.push(gpuKindLabel(gpu));
    dossier.appendChild(objHead({
      kind: "gpu",
      maker: gpuId.maker,
      name: gpuId.title || fieldValue(gpu.name),
      tags: gpuTags,
      stats: statsOf(gpu),
    }));
    if (gpu.is_software_renderer) {
      var note = el("p", "hero-note");
      note.textContent = "这是系统软件适配器，不是独立或核显硬件。";
      dossier.appendChild(note);
    }
    var vramView = renderVramView(gpu);
    if (vramView) dossier.appendChild(vramView);

    var grid = el("div", "archive-grid");
    grid.appendChild(archive("设备身份", [
      ["名称", inspectField(gpu.name), false],
      ["制造商", inspectField(gpu.manufacturer), false],
      ["Vendor ID", hexView(gpu.vendor_id, 16), true],
      ["Device ID", hexView(gpu.device_id, 16), true],
    ]));
    grid.firstChild.classList.add("mat-solid");
    grid.appendChild(archive("驱动", [
      ["驱动版本", inspectField(gpu.driver_version), true],
      ["驱动日期", inspectField(gpu.driver_date), true],
    ]));
    grid.appendChild(archive("内存", [
      ["专用显存", bytesView(gpu.dedicated_vram_bytes, false), false],
      ["共享内存", bytesView(gpu.shared_memory_bytes, false), false],
    ]));
    var pci = fieldValue(gpu.pci);
    var pciRows = [["PCI", pciView(gpu.pci), true]];
    if (pci) {
      pciRows.push(["Subsystem", { ok: true, text: hex32(pci.subsystem_id) }, true]);
      pciRows.push(["Revision", { ok: true, text: String(pci.revision) }, true]);
      pciRows.push(["Bus", pci.bus != null ? { ok: true, text: String(pci.bus) } : { ok: false, text: "不可用" }, true]);
      pciRows.push(["Device", pci.device != null ? { ok: true, text: String(pci.device) } : { ok: false, text: "不可用" }, true]);
      pciRows.push(["Function", pci.function != null ? { ok: true, text: String(pci.function) } : { ok: false, text: "不可用" }, true]);
    }
    grid.appendChild(archive("PCI", pciRows));
    grid.appendChild(archive("渲染状态", [
      ["软件渲染器", { ok: true, text: gpu.is_software_renderer ? "是" : "否" }, false],
      ["适配器序号", { ok: true, text: String(selected.gpu + 1) + " / " + String(gpus.length) }, false],
    ]));
    dossier.appendChild(grid);

    root.appendChild(rail);
    root.appendChild(dossier);
    if (animate) playEnter(dossier);
  }

  function renderMemory(snapshot, animate) {
    var root = document.getElementById("memory-root");
    root.innerHTML = "";
    var mem = snapshot && snapshot.memory;
    var modules = (mem && mem.modules) || [];
    root.classList.toggle("is-empty", !mem);
    if (!mem) {
      root.appendChild(emptyState("无可用数据"));
      return;
    }
    resetBarWave();
    selected.memory = clampIndex(selected.memory, modules.length || 1);
    if (!modules.length) selected.memory = 0;

    var rail = el("div", "rail");
    var head = el("div", "rail-head");
    head.appendChild(el("div", "num", formatIec(fieldValue(mem.total_visible_bytes)) || "不可用"));
    head.appendChild(el("p", "",
      [commonMemType(snapshot), fieldValue(mem.module_count) != null ? fieldValue(mem.module_count) + " 条模块" : null, commonMemSpeed(snapshot)]
        .filter(Boolean).join("  ·  ") || "内存结构"));
    rail.appendChild(head);

    groupModules(modules).forEach(function (group) {
      rail.appendChild(el("div", "tree-channel", channelLabel(group.bank)));
      group.items.forEach(function (item) {
        var btn = el("button", "rail-item tree-mod" + (item.index === selected.memory ? " is-active" : ""));
        btn.type = "button";
        btn.setAttribute("data-mem", String(item.index));
        btn.appendChild(el("div", "rail-name", formatIec(fieldValue(item.mod.capacity_bytes)) || "不可用"));
        var speed = fieldValue(item.mod.configured_mt_s) || fieldValue(item.mod.rated_mt_s);
        btn.appendChild(el("div", "rail-meta", speed != null ? speed + " MT/s" : "不可用"));
        btn.appendChild(el("div", "rail-maker", fieldValue(item.mod.manufacturer) || "不可用"));
        rail.appendChild(btn);
      });
    });
    if (!modules.length) rail.appendChild(emptyState("无可用数据"));

    var dossier = el("div", "dossier");
    if (!modules.length) {
      dossier.appendChild(emptyState("无可用数据"));
    } else {
      var mod = modules[selected.memory];
      var type = mapLabel(MEM_TYPE_ZH, mod.memory_type);
      var memTags = [];
      if (type.ok) memTags.push(type.text);
      if (fieldValue(mod.configured_mt_s) != null) memTags.push(fieldValue(mod.configured_mt_s) + " MT/s");
      memTags.push(channelLabel(fieldValue(mod.bank)));
      if (fieldValue(mod.slot)) memTags.push(fieldValue(mod.slot));
      dossier.appendChild(objHead({
        kind: "ram",
        maker: fieldValue(mod.manufacturer),
        name: formatIec(fieldValue(mod.capacity_bytes)) || ("模块 " + (selected.memory + 1)),
        tags: memTags,
        stats: statsOf(mod),
      }));
      var dimmView = renderDimmView(modules, selected.memory);
      if (dimmView) dossier.appendChild(dimmView);
      var grid = el("div", "archive-grid");
      grid.appendChild(archive("模块身份", [
        ["容量", bytesView(mod.capacity_bytes, true), false],
        ["类型", type, false],
        ["外形", mapLabel(FORM_ZH, mod.form_factor), false],
      ]));
      grid.firstChild.classList.add("mat-solid");
      var phys = inspectField(mod.physical_clock_mhz);
      grid.appendChild(archive("速度", [
        ["额定速度", speedView(mod.rated_mt_s), false],
        ["当前配置速度", speedView(mod.configured_mt_s), false],
        ["物理时钟", phys.ok ? { ok: true, text: phys.raw + " MHz", derived: phys.derived } : phys, true],
      ]));
      grid.appendChild(archive("槽位与通道", [
        ["槽位", inspectField(mod.slot), false],
        ["通道", inspectField(mod.bank), false],
      ]));
      grid.appendChild(archive("制造商与识别", [
        ["厂商", inspectField(mod.manufacturer), false],
        ["料号", inspectField(mod.part_number), false],
        ["序列号", inspectField(mod.serial), true],
      ]));
      dossier.appendChild(grid);
    }

    root.appendChild(rail);
    root.appendChild(dossier);
    if (animate) {
      playEnter(dossier);
    }
  }

  function mediaGlyph(disk) {
    var media = fieldValue(disk.media);
    return media === "hdd" ? "hdd" : "ssd";
  }

  function renderStorage(snapshot, animate) {
    var root = document.getElementById("storage-root");
    root.innerHTML = "";
    resetBarWave();
    var storage = snapshot && snapshot.storage;
    var disks = (storage && storage.disks) || [];
    selected.disk = clampIndex(selected.disk, disks.length || 1);
    if (!disks.length) selected.disk = 0;
    var wrap = el("div", "st-page");
    var totals = storageTotals(snapshot);

    var mapWrap = el("div", "st-map");
    var mapHead = el("div", "st-map-head");
    mapHead.appendChild(el("h2", "", "物理磁盘"));
    mapHead.appendChild(el("span", "panel-sum",
      (totals.count || 0) + " 个" + (totals.total ? "  ·  " + formatPair(totals.total) : "")));
    mapWrap.appendChild(mapHead);
    var map = el("div", "disk-map");
    disks.forEach(function (disk, i) {
      var chip = el("button", "disk-chip" + (i === selected.disk ? " is-active" : ""));
      chip.type = "button";
      chip.setAttribute("data-disk", String(i));
      var media = mapLabel(MEDIA_ZH, disk.media);
      var bus = mapLabel(BUS_ZH, disk.bus);
      chip.appendChild(el("div", "disk-kind", [media.ok ? media.text : null, bus.ok ? bus.text : null].filter(Boolean).join("  ·  ") || "磁盘"));
      chip.appendChild(el("div", "disk-model", fieldValue(disk.model) || "不可用"));
      chip.appendChild(el("div", "disk-cap", formatSi(fieldValue(disk.capacity_bytes)) || "不可用"));
      var iec = formatIec(fieldValue(disk.capacity_bytes));
      if (iec) chip.appendChild(el("div", "rail-meta", iec));
      map.appendChild(chip);
    });
    if (!disks.length) mapWrap.appendChild(emptyState("无可用数据"));
    else mapWrap.appendChild(map);
    var diskView = renderDiskView(disks, selected.disk);
    if (diskView) mapWrap.appendChild(diskView);
    wrap.appendChild(mapWrap);

    var path = el("p", "st-path");
    path.appendChild(document.createTextNode("物理磁盘"));
    path.appendChild(el("span", ""));
    path.appendChild(document.createTextNode("卷"));
    path.appendChild(el("span", ""));
    path.appendChild(document.createTextNode("盘符"));
    wrap.appendChild(path);

    var body = el("div", "st-body");
    var dossier = el("div", "st-dossier");
    if (!disks.length) {
      dossier.appendChild(emptyState("无可用数据"));
    } else {
      var disk = disks[selected.disk];
      var media = mapLabel(MEDIA_ZH, disk.media);
      var bus = mapLabel(BUS_ZH, disk.bus);
      var capSi = formatSi(fieldValue(disk.capacity_bytes));
      var diskTags = [];
      if (capSi) diskTags.push(capSi);
      if (media.ok) diskTags.push(media.text);
      if (bus.ok) diskTags.push(bus.text);
      var identity = el("div", "st-identity");
      identity.appendChild(objHead({
        kind: mediaGlyph(disk),
        maker: "",
        name: fieldValue(disk.model),
        tags: diskTags,
        stats: statsOf(disk),
      }));
      wrap.insertBefore(identity, path);

      var grid = el("div", "archive-grid");
      grid.appendChild(archive("设备身份", [
        ["型号", inspectField(disk.model), false],
        ["路径", inspectField(disk.path), true],
        ["序列号", inspectField(disk.serial), true],
        ["可移动", inspectField(disk.removable).ok ? { ok: true, text: fieldValue(disk.removable) ? "是" : "否" } : inspectField(disk.removable), true],
      ]));
      grid.appendChild(archive("容量与接口", [
        ["容量", bytesView(disk.capacity_bytes, false), false],
        ["介质", media, false],
        ["总线", bus, false],
        ["固件", inspectField(disk.firmware), true],
      ]));
      grid.firstChild.classList.add("mat-solid");
      dossier.appendChild(grid);
    }

    var vols = el("div", "st-vols");
    var volsHead = el("div", "st-vols-head");
    volsHead.appendChild(el("h3", "archive-title", "此磁盘上的卷"));
    vols.appendChild(volsHead);
    if (!disks.length) {
      vols.appendChild(el("p", "muted", "无可用数据"));
    } else {
      var relatedVols = volumesForDisk(snapshot, fieldValue(disks[selected.disk].index));
      if (!relatedVols.length) vols.appendChild(el("p", "muted", "无可用数据"));
      relatedVols.forEach(function (vol) {
        var node = el("div", "vol-node");
        node.appendChild(el("div", "vol-tag", "卷  →  " + (formatDrives(fieldValue(vol.drive_letters)) || "无盘符")));
        node.appendChild(renderVolume(vol));
        vols.appendChild(node);
      });
    }
    body.appendChild(dossier);
    body.appendChild(vols);
    wrap.appendChild(body);
    root.appendChild(wrap);
    if (animate) {
      var ident = wrap.querySelector(".st-identity");
      if (ident) playEnter(ident);
      playEnter(dossier);
    }
  }

  function renderMotherboard(snapshot) {
    var root = document.getElementById("mb-root");
    root.innerHTML = "";
    var mb = snapshot && snapshot.motherboard;
    if (!mb) {
      root.appendChild(emptyState("无可用数据"));
      return;
    }
    var tags = [];
    if (fieldValue(mb.bios_version)) tags.push("BIOS " + fieldValue(mb.bios_version));
    if (fieldValue(mb.bios_date)) tags.push(fieldValue(mb.bios_date));
    root.appendChild(objHead({
      kind: "board",
      maker: fieldValue(mb.manufacturer),
      name: fieldValue(mb.product),
      tags: tags,
      stats: statsOf(mb),
    }));

    var ident = block("身份");
    ident.appendChild(factLane([
      ["制造商", inspectField(mb.manufacturer)],
      ["型号", inspectField(mb.product), true],
      ["版本", inspectField(mb.version)],
      ["序列号", inspectField(mb.serial)],
    ]));
    root.appendChild(ident);

    var bios = block("BIOS");
    bios.appendChild(factLane([
      ["BIOS 版本", inspectField(mb.bios_version), true],
      ["BIOS 厂商", inspectField(mb.bios_vendor)],
      ["BIOS 日期", inspectField(mb.bios_date)],
    ]));
    root.appendChild(bios);

    var sys = block("系统识别");
    var pair = el("div", "related");
    var boardCol = el("div", "related-col");
    boardCol.appendChild(el("p", "related-kicker", "这块主板"));
    boardCol.appendChild(factLane([
      ["制造商", inspectField(mb.manufacturer)],
      ["型号", inspectField(mb.product)],
      ["版本", inspectField(mb.version)],
      ["序列号", inspectField(mb.serial)],
    ]));
    var sysCol = el("div", "related-col");
    sysCol.appendChild(el("p", "related-kicker", "这台计算机"));
    sysCol.appendChild(factLane([
      ["系统制造商", inspectField(mb.system_manufacturer)],
      ["系统型号", inspectField(mb.system_product)],
      ["系统版本", inspectField(mb.system_version)],
      ["系统序列号", inspectField(mb.system_serial)],
      ["系统家族", inspectField(mb.system_family)],
      ["系统 SKU", inspectField(mb.system_sku)],
    ]));
    pair.appendChild(boardCol);
    pair.appendChild(sysCol);
    sys.appendChild(pair);
    root.appendChild(sys);
  }

  function renderThermal(snapshot) {
    var root = document.getElementById("thermal-root");
    if (!root) return;
    root.innerHTML = "";
    resetBarWave();
    var thermal = snapshot && snapshot.thermal;
    var sensors = thermalSensors(snapshot);
    var detected = detectedTemps(sensors);
    var missing = sensors.length - detected.length;
    var hot = hottestSensor(detected);
    var tags = [sensors.length + " 个传感器"];
    if (detected.length) tags.push(detected.length + " 个读数");
    if (missing) tags.push(missing + " 个不可用");
    if (hot) {
      var hotC = viewCelsius(hot.celsius);
      if (hotC.ok) tags.push("最高 " + hotC.text);
    }
    if (snapshot && snapshot.meta && formatScanTime(snapshot.meta.collected_at_unix)) {
      tags.push(formatScanTime(snapshot.meta.collected_at_unix));
    }
    root.appendChild(objHead({
      kind: "temp",
      maker: "本次扫描",
      name: "本机温度",
      tags: tags,
      stats: statsOf(thermal || {}),
    }));
    root.appendChild(el("p", "derive-note", "温度来自本次扫描快照，不是实时监控。距警告由读数与警告阈值相减得出。Windows 或驱动未暴露的传感器会标成不可用。"));
    var summary = block("摘要");
    var hotView = hot ? viewCelsius(hot.celsius) : { ok: false, text: "不可用", derived: false, reason: "本次扫描未读到读数" };
    summary.appendChild(factLane([
      ["已读到", { ok: true, text: String(detected.length), derived: false }, true],
      ["不可用", { ok: true, text: String(missing), derived: false }],
      ["最高读数", hotView, true],
      ["传感器", { ok: true, text: String(sensors.length), derived: false }],
    ]));
    if (hot && fieldValue(hot.name)) {
      summary.appendChild(el("p", "temp-hot-name", (THERMAL_KIND_ZH[hot.kind] || "传感器") + "  ·  " + fieldValue(hot.name)));
    }
    root.appendChild(summary);
    appendThermalGroup(root, "处理器", sensors.filter(function (s) { return s.kind === "cpu"; }), snapshot);
    appendThermalGroup(root, "显卡", sensors.filter(function (s) { return s.kind === "gpu"; }), snapshot);
    appendThermalGroup(root, "存储", sensors.filter(function (s) { return s.kind === "disk"; }), snapshot);
    appendThermalGroup(root, "系统热区", sensors.filter(function (s) { return s.kind === "zone"; }), snapshot);
  }

  function renderSystem(snapshot) {
    var root = document.getElementById("sys-root");
    root.innerHTML = "";
    var os = snapshot && snapshot.os;
    if (!os) {
      root.appendChild(emptyState("无可用数据"));
      return;
    }
    var family = inspectField(os.family);
    var product = inspectField(os.product_name);
    var title = family.ok ? family.text : (product.ok ? product.text : "");
    var tags = [];
    if (product.ok && product.text !== title) tags.push(product.text);
    if (fieldValue(os.display_version)) tags.push(fieldValue(os.display_version));
    if (fieldValue(os.build)) tags.push("Build " + fieldValue(os.build));
    root.appendChild(objHead({
      kind: "sys",
      maker: fieldValue(os.hostname),
      name: title,
      derived: family.ok && family.derived,
      tags: tags,
      stats: statsOf(os),
    }));
    if (family.ok && family.derived) {
      root.appendChild(el("p", "derive-note", "Windows Family 为系统信息推导结果。"));
    }

    var ident = block("系统身份");
    ident.appendChild(factLane([
      ["家族", family],
      ["产品名称", product, true],
      ["显示版本", inspectField(os.display_version)],
      ["Build", inspectField(os.build)],
      ["UBR", inspectField(os.ubr)],
    ]));
    root.appendChild(ident);

    var device = block("设备");
    device.appendChild(factLane([
      ["主机名", inspectField(os.hostname), true],
      ["架构", viewArch(os.architecture)],
    ]));
    root.appendChild(device);

    var time = block("时间");
    var up = viewUptime(os.uptime_ms);
    time.appendChild(timeLine([
      { label: "安装", view: viewUnix(os.install_date_unix, "date") },
      { label: "启动", view: viewUnix(os.boot_time_unix, "datetime"), span: up.ok ? ("已运行  " + up.text) : null },
      { label: "本次扫描", view: snapshot.meta && formatScanTime(snapshot.meta.collected_at_unix)
        ? { ok: true, text: formatScanTime(snapshot.meta.collected_at_unix) }
        : { ok: false, text: "不可用" } },
    ]));
    root.appendChild(time);

    var scan = block("扫描", "is-adv");
    scan.appendChild(factLane([
      ["应用", { ok: true, text: "Ember Inspect  " + APP_VERSION }],
      ["扫描时间", snapshot.meta && formatScanTime(snapshot.meta.collected_at_unix)
        ? { ok: true, text: formatScanTime(snapshot.meta.collected_at_unix) }
        : { ok: false, text: "不可用" }],
      ["运行环境", { ok: true, text: snapshot.meta && snapshot.meta.elevated ? "已提升" : "标准用户" }],
    ]));
    root.appendChild(scan);
  }

  function toolbarMeta(id) {
    if (scanning) return "正在扫描…";
    if (!latestSnapshot) return "";
    if (id === "overview") {
      var s = statsOf(latestSnapshot);
      return "检测到 " + s.detected + "  ·  不可用 " + s.unavailable;
    }
    if (id === "cpu") return machineLine(latestSnapshot);
    if (id === "gpu") {
      var gpuMeta = gpuIndexGroups(latestSnapshot.gpus || []);
      return gpuMeta.hw.length + " 个硬件 GPU" +
        (gpuMeta.sw.length ? "  ·  " + gpuMeta.sw.length + " 个软件适配器" : "");
    }
    if (id === "memory") {
      var n = fieldValue(latestSnapshot.memory && latestSnapshot.memory.module_count);
      return (n != null ? n + " 条模块" : "") + (commonMemType(latestSnapshot) ? "  ·  " + commonMemType(latestSnapshot) : "");
    }
    if (id === "storage") {
      var t = storageTotals(latestSnapshot);
      return (t.count || 0) + " 个物理磁盘" + (t.total ? "  ·  " + formatPair(t.total) : "");
    }
    if (id === "motherboard") {
      var board = latestSnapshot.motherboard || {};
      return [fieldValue(board.manufacturer), fieldValue(board.product)].filter(Boolean).join("  ·  ");
    }
    if (id === "thermal") {
      var list = thermalSensors(latestSnapshot);
      var n = detectedTemps(list).length;
      var hot = hottestSensor(list);
      var hotC = hot ? viewCelsius(hot.celsius) : { ok: false };
      if (n && hotC.ok) return n + " 个读数  ·  最高 " + hotC.text;
      return n ? n + " 个读数" : "无可用读数";
    }
    if (id === "system") {
      var os = latestSnapshot.os || {};
      return [fieldValue(os.product_name), fieldValue(os.display_version)].filter(Boolean).join("  ·  ");
    }
    return "";
  }

  function currentPageId() {
    var active = document.querySelector(".nav-item.is-active");
    return active ? active.getAttribute("data-page") : "overview";
  }

  function showPage(id) {
    if (!PAGE[id]) id = "overview";
    var copy = PAGE[id];
    var title = document.getElementById("page-title");
    var kicker = document.getElementById("page-kicker");
    var meta = document.getElementById("page-meta");
    if (!title || !kicker || !meta) return;
    var focus = "overview";
    if (id === "cpu" || id === "gpu" || id === "memory" || id === "storage" || id === "motherboard" || id === "thermal" || id === "system") {
      focus = id;
    }
    document.documentElement.setAttribute("data-focus", focus);
    if (title.textContent !== copy.title) {
      playSwap(kicker);
      playSwap(title);
    }
    title.textContent = copy.title;
    kicker.textContent = copy.kicker;
    meta.textContent = toolbarMeta(id);
    document.querySelectorAll(".nav-item").forEach(function (btn) {
      btn.classList.toggle("is-active", btn.getAttribute("data-page") === id);
    });
    document.querySelectorAll(".page").forEach(function (page) {
      var on = page.id === "page-" + id;
      page.classList.toggle("is-visible", on);
      if (on && !seenPage[id]) {
        seenPage[id] = true;
        if (!reduceMotion) {
          page.classList.add("is-first");
          window.setTimeout(function () {
            page.classList.remove("is-first");
          }, 500);
        }
      }
    });
  }

  function safeRender(fn, snapshot, rootId) {
    try {
      fn(snapshot);
    } catch (err) {
      var root = rootId ? document.getElementById(rootId) : null;
      if (root) {
        root.innerHTML = "";
        root.appendChild(emptyState("无可用数据"));
      }
    }
  }

  function renderAll(snapshot) {
    if (!snapshot || typeof snapshot !== "object") return;
    var refresh = hadSnapshot;
    latestSnapshot = snapshot;
    safeRender(renderOverview, snapshot, "overview-root");
    safeRender(renderCpu, snapshot, "cpu-root");
    safeRender(renderGpu, snapshot, "gpu-root");
    safeRender(renderMemory, snapshot, "memory-root");
    safeRender(renderStorage, snapshot, "storage-root");
    safeRender(renderThermal, snapshot, "thermal-root");
    safeRender(renderMotherboard, snapshot, "mb-root");
    safeRender(renderSystem, snapshot, "sys-root");
    renderScanDock(snapshot);
    showPage(currentPageId());
    if (refresh) flashRefresh();
    hadSnapshot = true;
  }

  function setScanning(isScanning) {
    scanning = isScanning;
    var btn = document.getElementById("rescan-btn");
    if (btn) {
      btn.disabled = isScanning;
      btn.classList.toggle("is-busy", isScanning);
      var label = btn.querySelector("span");
      if (label) label.textContent = isScanning ? "正在扫描…" : "重新扫描";
    }
    document.body.classList.toggle("is-scanning", isScanning);
    var meta = document.getElementById("page-meta");
    if (meta) meta.textContent = toolbarMeta(currentPageId());
    renderScanDock(latestSnapshot);
    var status = document.getElementById("overview-status");
    var root = document.getElementById("overview-root");
    if (isScanning && status && root && root.hidden) {
      status.hidden = false;
      status.className = "status";
      status.textContent = "正在扫描…";
    }
  }

  function loadSnapshot() {
    var status = document.getElementById("overview-status");
    if (!window.__TAURI__ || !window.__TAURI__.core || !window.__TAURI__.core.invoke) {
      if (status) {
        status.className = "status is-error";
        status.hidden = false;
        status.textContent = "当前不在应用窗口中运行。";
      }
      renderScanDock(null);
      return;
    }
    setScanning(true);
    window.__TAURI__.core
      .invoke("get_snapshot")
      .then(renderAll)
      .catch(function (err) {
        if (status) {
          status.hidden = false;
          status.className = "status is-error";
          status.textContent = "无法读取硬件信息：" + String(err);
        }
      })
      .then(function () {
        setScanning(false);
      });
  }

  function applyGo(target) {
    var dest = target.getAttribute("data-go");
    if (target.hasAttribute("data-go-gpu")) selected.gpu = clampIndex(target.getAttribute("data-go-gpu"), ((latestSnapshot && latestSnapshot.gpus) || []).length);
    if (target.hasAttribute("data-go-mem")) selected.memory = clampIndex(target.getAttribute("data-go-mem"), ((latestSnapshot && latestSnapshot.memory && latestSnapshot.memory.modules) || []).length);
    if (target.hasAttribute("data-go-disk")) selected.disk = clampIndex(target.getAttribute("data-go-disk"), ((latestSnapshot && latestSnapshot.storage && latestSnapshot.storage.disks) || []).length);
    if (latestSnapshot) {
      if (dest === "gpu") safeRender(function (snap) { renderGpu(snap, true); }, latestSnapshot, "gpu-root");
      else if (dest === "memory") safeRender(function (snap) { renderMemory(snap, true); }, latestSnapshot, "memory-root");
      else if (dest === "storage") safeRender(function (snap) { renderStorage(snap, true); }, latestSnapshot, "storage-root");
    }
    showPage(dest);
  }

  document.getElementById("nav").addEventListener("click", function (event) {
    var btn = event.target.closest(".nav-item");
    if (btn) showPage(btn.getAttribute("data-page"));
  });

  document.getElementById("workspace").addEventListener("click", function (event) {
    var go = event.target.closest("[data-go]");
    if (go) {
      applyGo(go);
      return;
    }
    var gpu = event.target.closest("[data-gpu]");
    if (gpu && latestSnapshot) {
      selected.gpu = clampIndex(gpu.getAttribute("data-gpu"), (latestSnapshot.gpus || []).length);
      safeRender(function (snap) { renderGpu(snap, true); }, latestSnapshot, "gpu-root");
      return;
    }
    var mem = event.target.closest("[data-mem]");
    if (mem && latestSnapshot) {
      selected.memory = clampIndex(mem.getAttribute("data-mem"), ((latestSnapshot.memory && latestSnapshot.memory.modules) || []).length);
      safeRender(function (snap) { renderMemory(snap, true); }, latestSnapshot, "memory-root");
      return;
    }
    var disk = event.target.closest("[data-disk]");
    if (disk && latestSnapshot) {
      selected.disk = clampIndex(disk.getAttribute("data-disk"), ((latestSnapshot.storage && latestSnapshot.storage.disks) || []).length);
      safeRender(function (snap) { renderStorage(snap, true); }, latestSnapshot, "storage-root");
    }
  });

  document.getElementById("rescan-btn").addEventListener("click", function () {
    if (!scanning) loadSnapshot();
  });

  document.querySelector(".theme-switch").addEventListener("click", function (event) {
    var pick = event.target.closest("[data-theme-pick]");
    if (pick) setTheme(pick.getAttribute("data-theme-pick"), false, pick);
  });

  function loadAppVersion() {
    try {
      var app = window.__TAURI__ && window.__TAURI__.app;
      if (!app || typeof app.getVersion !== "function") return;
      var result = app.getVersion();
      if (result && typeof result.then === "function") {
        result.then(function (v) {
          if (v) APP_VERSION = String(v);
          if (latestSnapshot) safeRender(renderSystem, latestSnapshot, "sys-root");
        }).catch(function () {});
      }
    } catch (err) {}
  }

  setTheme(currentTheme(), true);
  showPage("overview");
  loadAppVersion();
  loadSnapshot();
})();
