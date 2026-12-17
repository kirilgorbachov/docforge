/* docforge app — dependency-free progressive enhancement for the default theme. */
(function () {
  "use strict";

  var root = document.documentElement;
  var basePath = root.getAttribute("data-base-path") || "/";
  var isDev = root.getAttribute("data-dev") === "true";
  var reduceMotion = false;
  try { reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches; } catch (_) {}

  function $(sel, scope) { return (scope || document).querySelector(sel); }
  function $$(sel, scope) { return Array.prototype.slice.call((scope || document).querySelectorAll(sel)); }
  function safeDecode(value) {
    try { return decodeURIComponent(value); } catch (_) { return value; }
  }

  var toastTimer = 0;
  function toast(message) {
    var el = $("[data-toast]");
    if (!el) {
      el = document.createElement("a");
      el.className = "toast";
      el.setAttribute("data-toast", "");
      el.setAttribute("role", "status");
      el.setAttribute("aria-live", "polite");
      el.hidden = true;
      document.body.appendChild(el);
    }
    el.textContent = message;
    el.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () { el.hidden = true; }, 1900);
  }

  async function copyText(text) {
    try {
      if (navigator.clipboard && window.isSecureContext) {
        await navigator.clipboard.writeText(text);
        return true;
      }
    } catch (_) {}
    try {
      var area = document.createElement("textarea");
      area.value = text;
      area.setAttribute("readonly", "");
      area.setAttribute("aria-hidden", "true");
      area.style.position = "fixed";
      area.style.top = "-1000px";
      area.style.opacity = "0";
      document.body.appendChild(area);
      area.select();
      area.setSelectionRange(0, area.value.length);
      var ok = document.execCommand("copy");
      area.remove();
      return ok;
    } catch (_) {
      return false;
    }
  }

  /* ------------------------------------------------------------ theme */
  function initTheme() {
    var button = $("[data-theme-toggle]");
    var media = null;
    try { media = window.matchMedia("(prefers-color-scheme: dark)"); } catch (_) {}
    var valid = { light: 1, dark: 1, system: 1 };

    function labelFor(pref) {
      var next = pref === "light" ? "dark" : pref === "dark" ? "system" : "light";
      return next === "system" ? "Use system theme" : "Switch to " + next + " theme";
    }
    function apply(pref, persist) {
      if (!valid[pref]) pref = "system";
      root.setAttribute("data-theme-preference", pref);
      root.setAttribute("data-theme", pref === "system" ? (media && media.matches ? "dark" : "light") : pref);
      if (persist) {
        try { localStorage.setItem("docforge:theme", pref); } catch (_) {}
      }
      if (button) {
        var label = labelFor(pref);
        button.setAttribute("aria-label", label);
        button.setAttribute("title", label);
      }
    }
    if (button) {
      apply(root.getAttribute("data-theme-preference") || "system", false);
      button.addEventListener("click", function () {
        var current = root.getAttribute("data-theme-preference") || "system";
        apply(current === "light" ? "dark" : current === "dark" ? "system" : "light", true);
      });
    }
    if (media) {
      var onChange = function () {
        if ((root.getAttribute("data-theme-preference") || "system") === "system") apply("system", false);
      };
      if (media.addEventListener) media.addEventListener("change", onChange);
      else if (media.addListener) media.addListener(onChange);
    }
  }

  /* -------------------------------------------------------- glass lens */
  function initGlassLens() {
    if (reduceMotion) return;
    var fine = false;
    try { fine = window.matchMedia("(hover: hover) and (pointer: fine)").matches; } catch (_) {}
    if (!fine) return;
    $$(".topbar__inner, .toc--desktop, .search-dialog__panel, [data-sidebar]").forEach(function (el) {
      var pending = false;
      var px = 0;
      var py = 0;
      function paint() {
        pending = false;
        var box = el.getBoundingClientRect();
        if (!box.width || !box.height) return;
        el.style.setProperty("--df-mx", ((px - box.left) / box.width * 100).toFixed(1) + "%");
        el.style.setProperty("--df-my", ((py - box.top) / box.height * 100).toFixed(1) + "%");
      }
      el.addEventListener("pointermove", function (event) {
        px = event.clientX;
        py = event.clientY;
        el.style.setProperty("--df-lens", "calc(var(--df-glass-sheen-opacity) * 1.8)");
        if (!pending) {
          pending = true;
          window.requestAnimationFrame(paint);
        }
      }, { passive: true });
      el.addEventListener("pointerleave", function () {
        el.style.removeProperty("--df-mx");
        el.style.removeProperty("--df-my");
        el.style.removeProperty("--df-lens");
      });
    });
  }

  /* -------------------------------------------------------------- nav */
  function initNav() {
    var toggle = $("[data-nav-toggle]");
    var sidebar = $("[data-sidebar]");
    var backdrop = $("[data-sidebar-backdrop]");
    if (!toggle || !sidebar) return;
    var media = window.matchMedia("(max-width: 1199.98px)");
    var lastFocus = null;

    function isMobile() { return media.matches; }
    function sync() {
      if (isMobile()) {
        var open = root.getAttribute("data-nav-open") === "true";
        toggle.setAttribute("aria-expanded", String(open));
        toggle.setAttribute("aria-label", open ? "Close navigation" : "Open navigation");
      } else {
        var collapsed = root.getAttribute("data-sidebar-collapsed") === "true";
        toggle.setAttribute("aria-expanded", String(!collapsed));
        toggle.setAttribute("aria-label", collapsed ? "Show navigation" : "Hide navigation");
      }
    }
    function setBackdrop(open) { if (backdrop) backdrop.hidden = !open; }
    function openDrawer() {
      lastFocus = document.activeElement;
      root.setAttribute("data-nav-open", "true");
      setBackdrop(true);
      sync();
      var first = sidebar.querySelector("a[href], button, summary");
      if (first) first.focus();
    }
    function closeDrawer(restoreFocus) {
      if (root.getAttribute("data-nav-open") !== "true") return;
      root.setAttribute("data-nav-open", "false");
      setBackdrop(false);
      sync();
      if (restoreFocus !== false && lastFocus && typeof lastFocus.focus === "function") lastFocus.focus();
    }
    try {
      if (localStorage.getItem("docforge:sidebar") === "collapsed") root.setAttribute("data-sidebar-collapsed", "true");
    } catch (_) {}
    setBackdrop(false);
    sync();

    toggle.addEventListener("click", function () {
      if (isMobile()) {
        if (root.getAttribute("data-nav-open") === "true") closeDrawer(true);
        else openDrawer();
        return;
      }
      var collapsed = root.getAttribute("data-sidebar-collapsed") === "true";
      if (collapsed) root.removeAttribute("data-sidebar-collapsed");
      else root.setAttribute("data-sidebar-collapsed", "true");
      try { localStorage.setItem("docforge:sidebar", collapsed ? "expanded" : "collapsed"); } catch (_) {}
      sync();
    });
    if (backdrop) backdrop.addEventListener("click", function () { closeDrawer(true); });
    sidebar.addEventListener("click", function (event) {
      if (isMobile() && event.target.closest("a")) closeDrawer(false);
    });
    document.addEventListener("keydown", function (event) {
      if (!isMobile() || root.getAttribute("data-nav-open") !== "true") return;
      if (event.key === "Escape") {
        event.preventDefault();
        closeDrawer(true);
        return;
      }
      if (event.key !== "Tab") return;
      var items = $$('a[href], button:not([disabled]), summary, [tabindex]:not([tabindex="-1"])', sidebar)
        .filter(function (el) { return el.offsetParent !== null; });
      if (!items.length) return;
      var first = items[0], last = items[items.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    });
    var onMedia = function () {
      closeDrawer(false);
      setBackdrop(false);
      sync();
    };
    if (media.addEventListener) media.addEventListener("change", onMedia);
    else if (media.addListener) media.addListener(onMedia);
  }

  /* ----------------------------------------------------------- search */
  function initSearch() {
    var dialog = $("#search-dialog");
    if (!dialog) return;
    var input = $("#search-input");
    var list = $("#search-results");
    var status = $("#search-status");
    if (!input || !list || !status) return;

    var instance = null;
    var loadPromise = null;
    var items = [];
    var activeIndex = -1;
    var seq = 0;
    var debounce = 0;
    var opener = null;

    function safeResultUrl(raw) {
      if (typeof raw !== "string" || !raw.trim()) return null;
      try {
        var url = new URL(raw, window.location.href);
        if (url.origin !== window.location.origin) return null;
        if (url.protocol !== "http:" && url.protocol !== "https:") return null;
        return url.pathname + url.search + url.hash;
      } catch (_) { return null; }
    }

    function loadSearch() {
      if (instance) return Promise.resolve(instance);
      if (!loadPromise) {
        loadPromise = (async function () {
          var scriptUrl = new URL(basePath + "pagefind/pagefind.js", window.location.href).href;
          var mod = await import(scriptUrl);
          var inst = mod && typeof mod.createInstance === "function"
            ? mod.createInstance({ basePath: basePath + "pagefind/" })
            : mod;
          if (inst && typeof inst.init === "function") await inst.init();
          instance = inst;
          return inst;
        })().catch(function (error) {
          loadPromise = null;
          throw error;
        });
      }
      return loadPromise;
    }

    function clearResults() {
      list.replaceChildren();
      items = [];
      activeIndex = -1;
    }
    function updateActive(scroll) {
      var children = Array.prototype.slice.call(list.children);
      children.forEach(function (child, index) {
        var on = index === activeIndex;
        child.classList.toggle("is-active", on);
        if (on) child.setAttribute("aria-current", "true");
        else child.removeAttribute("aria-current");
      });
      if (activeIndex >= 0 && children[activeIndex] && scroll !== false) {
        children[activeIndex].scrollIntoView({ block: "nearest" });
      }
    }
    function decodeEntities(text) {
      // Pagefind escapes only angle brackets in raw excerpts, then inserts
      // <mark> tags. Decode a safe entity set exactly once so code like
      // Vec<String> displays as written. Text nodes only: never innerHTML.
      return text.replace(/&(?:#x([0-9a-fA-F]+)|#([0-9]+)|(lt|gt|amp|quot|apos));/g, function (all, hex, dec, named) {
        if (named) return { lt: "<", gt: ">", amp: "&", quot: "\"", apos: "'" }[named] || all;
        var cp = hex ? parseInt(hex, 16) : parseInt(dec, 10);
        if (!isFinite(cp) || cp <= 0 || cp > 0x10ffff) return all;
        try { return String.fromCodePoint(cp); } catch (_) { return all; }
      });
    }
    function appendExcerpt(target, raw) {
      // Never use innerHTML for search data. Pagefind inserts only <mark> /
      // </mark>; every other character is appended as a text node and its
      // standard HTML entities are decoded once.
      var parts = String(raw || "").split(/(<\/?mark\s*>)/i);
      var bucket = target;
      parts.forEach(function (part) {
        if (/^<mark\s*>$/i.test(part)) {
          var mark = document.createElement("mark");
          target.appendChild(mark);
          bucket = mark;
        } else if (/^<\/mark\s*>$/i.test(part)) {
          bucket = target;
        } else if (part) {
          bucket.appendChild(document.createTextNode(decodeEntities(part)));
        }
      });
    }
    function normalize(data) {
      if (!data || typeof data !== "object") return null;
      var meta = data.meta && typeof data.meta === "object" ? data.meta : {};
      var url = safeResultUrl(data.url || meta.url);
      if (!url) return null;
      var title = String(meta.title || data.title || url);
      var eyebrow = meta.breadcrumb ? String(meta.breadcrumb) : (meta.section ? String(meta.section) : "");
      var subResults = Array.isArray(data.sub_results) ? data.sub_results : [];
      if (!eyebrow) {
        var section = subResults.find(function (sub) { return sub && sub.title && sub.title !== title; });
        if (section) eyebrow = String(section.title);
      }
      if (!eyebrow) eyebrow = "Documentation";
      var excerpt = typeof data.excerpt === "string" ? data.excerpt : (data.plain_excerpt || "");
      var sections = [];
      var seen = {};
      seen[url] = true;
      subResults.forEach(function (sub) {
        if (!sub || !sub.title) return;
        var subUrl = safeResultUrl(sub.url);
        if (!subUrl || seen[subUrl]) return;
        if (basePath !== "/" && subUrl.charAt(0) === "/" && subUrl.indexOf(basePath) !== 0) {
          subUrl = basePath.replace(/\/$/, "") + subUrl;
        }
        if (subUrl === url || seen[subUrl]) return;
        seen[subUrl] = true;
        sections.push({ title: String(sub.title), url: subUrl });
      });
      return { url: url, title: title, eyebrow: eyebrow, excerpt: excerpt, sections: sections.slice(0, 4) };
    }
    function showError() {
      list.replaceChildren();
      items = [];
      activeIndex = -1;
      status.replaceChildren(document.createTextNode("Search is unavailable right now."));
      var button = document.createElement("button");
      button.type = "button";
      button.className = "search-dialog__retry";
      button.setAttribute("data-search-retry", "");
      button.textContent = "Try again";
      status.appendChild(button);
    }
    function render(query) {
      list.replaceChildren();
      activeIndex = -1;
      if (!items.length) {
        status.textContent = "No results for “" + query + "”. Try fewer or different keywords.";
        return;
      }
      items.forEach(function (item, index) {
        var li = document.createElement("li");
        li.className = "search-result";
        li.id = "search-result-" + index;
        li.tabIndex = -1;

        var link = document.createElement("a");
        link.className = "search-result__link";
        link.href = item.url;
        link.tabIndex = -1;
        link.addEventListener("click", closeSearch);
        var eyebrow = document.createElement("span");
        eyebrow.className = "search-result__eyebrow";
        eyebrow.textContent = item.eyebrow;
        var title = document.createElement("span");
        title.className = "search-result__title";
        title.textContent = item.title;
        var excerpt = document.createElement("span");
        excerpt.className = "search-result__excerpt";
        appendExcerpt(excerpt, item.excerpt);
        link.append(eyebrow, title, excerpt);
        li.appendChild(link);
        if (item.sections && item.sections.length) {
          var sections = document.createElement("div");
          sections.className = "search-result__sections";
          var label = document.createElement("span");
          label.className = "search-result__sections-label";
          label.textContent = "Sections";
          sections.appendChild(label);
          item.sections.forEach(function (section) {
            var sectionLink = document.createElement("a");
            sectionLink.className = "search-result__section";
            sectionLink.href = section.url;
            sectionLink.textContent = section.title;
            sectionLink.addEventListener("click", closeSearch);
            sections.appendChild(sectionLink);
          });
          li.appendChild(sections);
        }
        list.appendChild(li);
      });
      status.textContent = items.length + (items.length === 1 ? " result" : " results") + " for “" + query + "”";
      activeIndex = 0;
      updateActive(false);
    }
    async function run(query, ticket) {
      status.textContent = "Searching…";
      clearResults();
      var inst;
      try {
        inst = await loadSearch();
      } catch (_) {
        if (ticket === seq) showError();
        return;
      }
      if (ticket !== seq) return;
      try {
        var response = await inst.search(query);
        if (ticket !== seq) return;
        var raw = response && Array.isArray(response.results) ? response.results : [];
        var loaded = await Promise.all(raw.slice(0, 8).map(async function (result) {
          try {
            if (!result) return null;
            return typeof result.data === "function" ? await result.data() : result.data;
          } catch (_) { return null; }
        }));
        if (ticket !== seq) return;
        items = loaded.map(normalize).filter(Boolean);
        render(query);
      } catch (_) {
        if (ticket === seq) showError();
      }
    }
    function schedule() {
      var query = input.value.trim();
      var ticket = ++seq;
      clearTimeout(debounce);
      if (!query) {
        status.textContent = "";
        clearResults();
        return;
      }
      status.textContent = "Searching…";
      debounce = setTimeout(function () { run(query, ticket); }, 120);
    }
    function openSearch() {
      if (dialog.open) return;
      opener = document.activeElement;
      var trigger = $("[data-search-open]");
      var focusable = opener && opener !== document.body && typeof opener.focus === "function"
        && typeof opener.matches === "function"
        && opener.matches("a[href], button:not([disabled]), input, select, textarea, summary, [tabindex]:not([tabindex='-1'])");
      if (!focusable) opener = trigger || opener;
      if (typeof dialog.showModal === "function") dialog.showModal();
      else dialog.setAttribute("open", "");
      input.focus();
      if (input.value) input.select();
      if (!input.value.trim()) {
        var initial = true;
        status.textContent = "Search titles, headings and content…";
        loadSearch().then(function () {
          if (initial && dialog.open && !input.value.trim() && !list.children.length) {
            status.textContent = "Type to search documentation.";
          }
        }).catch(function () {
          if (initial && dialog.open && !input.value.trim()) showError();
        });
      } else {
        loadSearch().catch(function () {});
      }
    }
    function closeSearch() {
      if (typeof dialog.close === "function" && dialog.open) dialog.close();
      else dialog.removeAttribute("open");
    }
    function go(url) {
      closeSearch();
      window.location.assign(url);
    }

    $$("[data-search-open]").forEach(function (button) {
      button.addEventListener("click", openSearch);
    });
    var closeButton = $("[data-search-close]", dialog);
    if (closeButton) closeButton.addEventListener("click", closeSearch);
    dialog.addEventListener("close", function () {
      if (opener && typeof opener.focus === "function") opener.focus();
    });
    dialog.addEventListener("cancel", function (event) {
      event.preventDefault();
      closeSearch();
    });
    dialog.addEventListener("click", function (event) {
      if (event.target === dialog) closeSearch();
    });
    input.addEventListener("input", schedule);
    input.addEventListener("keydown", function (event) {
      if (event.key === "ArrowDown") {
        if (!items.length) return;
        event.preventDefault();
        activeIndex = (activeIndex + 1) % items.length;
        updateActive(true);
      } else if (event.key === "ArrowUp") {
        if (!items.length) return;
        event.preventDefault();
        activeIndex = (activeIndex - 1 + items.length) % items.length;
        updateActive(true);
      } else if (event.key === "Enter") {
        if (activeIndex >= 0 && items[activeIndex]) {
          event.preventDefault();
          go(items[activeIndex].url);
        }
      } else if (event.key === "Escape") {
        event.preventDefault();
        closeSearch();
      }
    });
    status.addEventListener("click", function (event) {
      if (!event.target.closest("[data-search-retry]")) return;
      var query = input.value.trim();
      if (query) {
        var ticket = ++seq;
        run(query, ticket);
      } else {
        status.textContent = "Searching…";
        loadSearch().then(function () {
          if (dialog.open && !input.value.trim()) status.textContent = "Type to search documentation.";
        }).catch(function () { if (dialog.open) showError(); });
      }
    });
    var keyHint = $("[data-search-key]");
    if (keyHint && /Mac|iPhone|iPad|iPod/.test(navigator.platform || navigator.userAgent || "")) {
      keyHint.textContent = "⌘ K";
    }
    document.addEventListener("keydown", function (event) {
      var modifier = event.metaKey || event.ctrlKey;
      if (modifier && !event.altKey && event.key.toLowerCase() === "k") {
        event.preventDefault();
        if (dialog.open) closeSearch();
        else openSearch();
        return;
      }
      if (event.key === "/" && !modifier && !event.altKey && !dialog.open) {
        var target = event.target;
        var tag = target && target.tagName ? target.tagName.toLowerCase() : "";
        if (tag === "input" || tag === "textarea" || tag === "select" || (target && target.isContentEditable)) return;
        event.preventDefault();
        openSearch();
      }
    });
  }

  /* ------------------------------------------------------------- copy */
  function initCopy() {
    $$("[data-copy]").forEach(function (button) {
      button.addEventListener("click", async function () {
        var block = button.closest(".code-block");
        var raw = block ? block.querySelector(".code-raw") : null;
        if (!raw) return;
        var ok = await copyText(raw.textContent || "");
        var label = button.querySelector(".copy-button__label");
        var original = label ? label.textContent : "Copy";
        if (label) label.textContent = ok ? "Copied" : "Copy failed";
        toast(ok ? "Code copied to clipboard" : "Could not copy code");
        clearTimeout(button._copyTimer);
        button._copyTimer = setTimeout(function () { if (label) label.textContent = original; }, 1600);
      });
    });
  }

  function initHeadingAnchors() {
    $$(".heading-anchor").forEach(function (anchor) {
      anchor.addEventListener("click", async function (event) {
        event.preventDefault();
        var hash = anchor.getAttribute("href") || "";
        if (!hash) return;
        var absolute = "";
        try { absolute = new URL(hash, window.location.href).href; } catch (_) { absolute = window.location.href; }
        var copied = await copyText(absolute);
        try { window.history.pushState(null, "", absolute); } catch (_) { window.location.hash = hash; }
        var id = safeDecode(hash.charAt(0) === "#" ? hash.slice(1) : hash);
        var target = document.getElementById(id);
        if (target) target.scrollIntoView({ behavior: reduceMotion ? "auto" : "smooth", block: "start" });
        toast(copied ? "Link copied to clipboard" : "Link updated (clipboard unavailable)");
      });
    });
  }

  function initToc() {
    var links = $$(".toc__link");
    if (!links.length) return;
    var byId = {};
    var ids = [];
    links.forEach(function (link) {
      var href = link.getAttribute("href") || "";
      if (href.charAt(0) !== "#") return;
      var id = safeDecode(href.slice(1));
      if (!(id in byId)) { byId[id] = []; ids.push(id); }
      byId[id].push(link);
    });
    var heads = ids.map(function (id) { return document.getElementById(id); }).filter(Boolean);
    if (!heads.length) return;
    var activeId = "";
    var ticking = false;
    function update() {
      ticking = false;
      var rootStyles = window.getComputedStyle(root);
      var topbar = parseFloat(rootStyles.getPropertyValue("--df-topbar-h")) || 64;
      var line = topbar + 96;
      var current = heads[0].id;
      for (var i = 0; i < heads.length; i++) {
        if (heads[i].getBoundingClientRect().top <= line) current = heads[i].id;
        else break;
      }
      if (window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 3) current = heads[heads.length - 1].id;
      if (current === activeId) return;
      activeId = current;
      links.forEach(function (link) {
        var on = safeDecode((link.getAttribute("href") || "").slice(1)) === current;
        link.classList.toggle("is-active", on);
        if (on) link.setAttribute("aria-current", "location");
        else link.removeAttribute("aria-current");
      });
    }
    function request() {
      if (ticking) return;
      ticking = true;
      requestAnimationFrame(update);
    }
    window.addEventListener("scroll", request, { passive: true });
    window.addEventListener("resize", request);
    window.addEventListener("load", request);
    update();
  }

  function initTabs() {
    $$("[data-tabs]").forEach(function (container) {
      var tabs = $$('[role="tab"]', container);
      var panels = $$('[role="tabpanel"]', container);
      if (!tabs.length) return;
      function activate(index, focus) {
        tabs.forEach(function (tab, i) {
          var on = i === index;
          tab.classList.toggle("is-active", on);
          tab.setAttribute("aria-selected", on ? "true" : "false");
          tab.tabIndex = on ? 0 : -1;
          if (panels[i]) {
            panels[i].classList.toggle("is-active", on);
            panels[i].hidden = !on;
          }
        });
        if (focus) tabs[index].focus();
      }
      tabs.forEach(function (tab, index) {
        tab.addEventListener("click", function () { activate(index, false); });
        tab.addEventListener("keydown", function (event) {
          var next = -1;
          if (event.key === "ArrowRight") next = (index + 1) % tabs.length;
          else if (event.key === "ArrowLeft") next = (index - 1 + tabs.length) % tabs.length;
          else if (event.key === "Home") next = 0;
          else if (event.key === "End") next = tabs.length - 1;
          if (next >= 0) {
            event.preventDefault();
            activate(next, true);
          }
        });
      });
      activate(0, false);
    });
  }

  function initMobileToc() {
    $$(".toc-mobile").forEach(function (details) {
      details.addEventListener("click", function (event) {
        if (event.target.closest("a")) details.open = false;
      });
    });
  }

  /* --------------------------------------------------------------- dev */
  function showDiagnostics(payload) {
    var overlay = $("[data-dev-overlay]");
    if (!overlay) {
      overlay = document.createElement("div");
      overlay.className = "dev-overlay";
      overlay.setAttribute("data-dev-overlay", "");
      overlay.setAttribute("role", "alert");
      overlay.setAttribute("aria-live", "assertive");
      document.body.appendChild(overlay);
    }
    overlay.replaceChildren();
    var header = document.createElement("div");
    header.className = "dev-overlay__header";
    var heading = document.createElement("strong");
    heading.textContent = "Build failed — showing the last good preview";
    var dismiss = document.createElement("button");
    dismiss.type = "button";
    dismiss.className = "dev-overlay__dismiss";
    dismiss.textContent = "Dismiss";
    dismiss.addEventListener("click", function () { overlay.hidden = true; });
    header.append(heading, dismiss);
    overlay.appendChild(header);

    var list = document.createElement("ul");
    list.className = "dev-overlay__list";
    var errors = payload && Array.isArray(payload.errors) ? payload.errors : [];
    if (!errors.length) errors = [{ code: "build", message: (payload && payload.message) || "Build failed" }];
    errors.forEach(function (item) {
      var row = document.createElement("li");
      row.className = "dev-overlay__item";
      var code = document.createElement("span");
      code.className = "dev-overlay__code";
      code.textContent = "[" + (item.code || "error") + "]";
      row.appendChild(code);
      row.appendChild(document.createTextNode(" " + String(item.message || "Build failed")));
      if (item.path || item.line) {
        var location = document.createElement("span");
        location.className = "dev-overlay__loc";
        location.textContent = String(item.path || "") + (item.line ? ":" + item.line : "") + (item.column ? ":" + item.column : "");
        row.appendChild(location);
      }
      if (item.hint) {
        var hint = document.createElement("span");
        hint.className = "dev-overlay__loc";
        hint.textContent = "help: " + item.hint;
        row.appendChild(hint);
      }
      list.appendChild(row);
    });
    overlay.appendChild(list);
    overlay.hidden = false;
  }

  function initDev() {
    if (!isDev || typeof EventSource === "undefined") return;
    var source;
    try {
      source = new EventSource(new URL(basePath + "__docforge/events", window.location.href).href);
    } catch (_) { return; }
    source.addEventListener("reload", function () { window.location.reload(); });
    source.addEventListener("diagnostics", function (event) {
      try { showDiagnostics(JSON.parse(event.data)); } catch (_) {}
    });
  }

  function init() {
    initTheme();
    initGlassLens();
    initNav();
    initSearch();
    initCopy();
    initHeadingAnchors();
    initToc();
    initTabs();
    initMobileToc();
    initDev();
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
