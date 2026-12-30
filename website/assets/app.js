(() => {
  "use strict";

  const root = document.documentElement;
  const searchDataElement = document.getElementById("turch-search-data");
  const pageDataElement = document.getElementById("turch-page-data");
  const searchIndex = searchDataElement
    ? JSON.parse(searchDataElement.textContent || "[]")
    : [];
  const pageMeta = pageDataElement
    ? JSON.parse(pageDataElement.textContent || "[]")
    : [];
  const pageById = new Map(pageMeta.map((page) => [page.id, page]));
  const panels = [...document.querySelectorAll(".page-panel")];
  const defaultPage = "home";
  const descriptionMeta = document.querySelector('meta[name="description"]');

  // Theme ---------------------------------------------------------------

  const themeToggle = document.querySelector("[data-theme-toggle]");
  const themeColor = document.querySelector('meta[name="theme-color"]');
  const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");

  function storedTheme() {
    try {
      const value = localStorage.getItem("turch-theme");
      return value === "light" || value === "dark" ? value : null;
    } catch (_) {
      return null;
    }
  }

  function effectiveTheme() {
    // Dark-first default (see the inline head script in build.mjs);
    // a stored explicit choice always wins over this fallback.
    return root.getAttribute("data-theme") || "dark";
  }

  function syncThemeControl() {
    if (!themeToggle) return;
    const next = effectiveTheme() === "dark" ? "light" : "dark";
    themeToggle.setAttribute("aria-label", `Use ${next} theme`);
    themeToggle.setAttribute("title", `Use ${next} theme`);
    if (themeColor) {
      themeColor.setAttribute("content", effectiveTheme() === "dark" ? "#05070d" : "#f2f5f9");
    }
  }

  function setTheme(theme) {
    root.setAttribute("data-theme", theme);
    try {
      localStorage.setItem("turch-theme", theme);
    } catch (_) {
      // A private or file context may disallow storage; the theme still applies.
    }
    syncThemeControl();
  }

  themeToggle?.addEventListener("click", () => {
    setTheme(effectiveTheme() === "dark" ? "light" : "dark");
  });
  syncThemeControl();
  darkQuery.addEventListener?.("change", () => {
    if (!storedTheme()) syncThemeControl();
  });

  // Single-page router --------------------------------------------------

  if ("scrollRestoration" in history) {
    history.scrollRestoration = "manual";
  }

  let activePage = defaultPage;

  function pageFromHash() {
    const raw = decodeURIComponent(window.location.hash.slice(1));
    if (!raw) return { pageId: defaultPage, target: null };

    const target = document.getElementById(raw);
    if (target) {
      const panel = target.closest(".page-panel");
      if (panel) return { pageId: panel.dataset.page, target };
    }

    if (pageById.has(raw)) {
      return { pageId: raw, target: document.getElementById(raw) };
    }

    return { pageId: defaultPage, target: null };
  }

  function syncSidebar(pageId) {
    document.querySelectorAll(".side-nav a").forEach((link) => {
      if (link.hash === `#${pageId}`) link.setAttribute("aria-current", "page");
      else link.removeAttribute("aria-current");
    });
  }

  function jumpTo(target) {
    if (!target) {
      window.scrollTo({ top: 0, left: 0, behavior: "instant" });
      return;
    }
    // Panels are unhidden before this runs and reading a layout property forces
    // style recalculation, so the measurement is already final here.
    const apply = () => {
      const top = target.getBoundingClientRect().top + window.scrollY - 80;
      window.scrollTo({ top: Math.max(0, top), left: 0, behavior: "instant" });
    };
    apply();
    // A native fragment scroll can run after the hashchange handler. Re-apply
    // once on the next frame so the fixed header offset always wins.
    window.requestAnimationFrame(apply);
  }

  function route({ initial = false } = {}) {
    const { pageId, target } = pageFromHash();
    const page = pageById.get(pageId) || pageById.get(defaultPage);
    const panel = document.getElementById(page.id);
    if (!panel) return;

    const changed = pageId !== activePage;
    activePage = pageId;

    panels.forEach((candidate) => {
      candidate.hidden = candidate !== panel;
    });
    document.body.dataset.view = page.home ? "home" : "docs";

    syncSidebar(page.id);

    const title = page.home ? page.title : `${page.title} · TURCH`;
    if (document.title !== title) document.title = title;
    if (descriptionMeta) descriptionMeta.setAttribute("content", page.description);

    const skipLink = document.querySelector("[data-skip]");
    if (skipLink) skipLink.setAttribute("href", `#${page.id}`);

    const sectionTarget =
      target && target !== panel ? target : null;

    if (sectionTarget) {
      jumpTo(sectionTarget);
    } else if (changed || initial) {
      jumpTo(null);
    }

    updateTocState();
    closeMenu();
  }

  function navigate(hash) {
    if (window.location.hash === hash) {
      route();
      return;
    }
    // pushState avoids the browser's own fragment scroll, which can fight the
    // fixed-header offset and smooth-scrolling CSS.
    history.pushState(null, "", hash);
    route();
  }

  window.addEventListener("hashchange", () => route());
  window.addEventListener("popstate", () => route());

  document.addEventListener("click", (event) => {
    const link = event.target instanceof Element ? event.target.closest("a[href^='#']") : null;
    if (!link) return;

    event.preventDefault();
    navigate(link.hash);
    closeMenu();
  });

  document.querySelector("[data-skip]")?.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    const main = document.querySelector(".page-panel:not([hidden]) main");
    if (main instanceof HTMLElement) {
      main.focus({ preventScroll: true });
      const top = main.getBoundingClientRect().top + window.scrollY - 80;
      window.scrollTo({ top: Math.max(0, top), left: 0, behavior: "instant" });
    }
  });

  // Highlight TURCH code ------------------------------------------------

  const keywords = new Set([
    "let",
    "fn",
    "return",
    "if",
    "else",
    "for",
    "in",
    "while",
    "break",
    "continue",
    "true",
    "false",
    "struct",
  ]);
  const types = new Set(["Int", "Float", "String", "Bool", "Void"]);

  function escapeHtml(text) {
    return text
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;");
  }

  function highlightTurch(code) {
    const pattern =
      /(\/\/[^\n]*|\/\*[\s\S]*?\*\/)|("(?:\\.|[^"\\])*")|(\b\d+(?:\.\d+)?(?:[eE][+-]?\d+)?\b)|([A-Za-z_][A-Za-z0-9_]*)|(->|\.\.|==|!=|<=|>=|&&|\|\||[+\-*/%=<>!])/g;
    let output = "";
    let lastIndex = 0;
    let match;

    while ((match = pattern.exec(code))) {
      output += escapeHtml(code.slice(lastIndex, match.index));
      const [token, comment, string, number, identifier, operator] = match;

      if (comment) {
        output += `<span class="tok-comment">${escapeHtml(token)}</span>`;
      } else if (string) {
        output += `<span class="tok-string">${escapeHtml(token)}</span>`;
      } else if (number) {
        output += `<span class="tok-number">${escapeHtml(token)}</span>`;
      } else if (identifier) {
        let className = "";
        if (keywords.has(identifier)) className = "tok-keyword";
        else if (types.has(identifier)) className = "tok-type";
        else if (identifier === "print") className = "tok-builtin";
        else if (code[match.index + token.length] === "(") className = "tok-function";
        output += className
          ? `<span class="${className}">${escapeHtml(token)}</span>`
          : escapeHtml(token);
      } else if (operator) {
        output += `<span class="tok-operator">${escapeHtml(token)}</span>`;
      } else {
        output += escapeHtml(token);
      }
      lastIndex = match.index + token.length;
    }

    output += escapeHtml(code.slice(lastIndex));
    return output;
  }

  document.querySelectorAll("pre code.language-turch").forEach((code) => {
    code.innerHTML = highlightTurch(code.textContent || "");
  });

  // Copy buttons --------------------------------------------------------

  function fallbackCopy(text) {
    const area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.appendChild(area);
    area.select();
    let copied = false;
    try {
      copied = document.execCommand("copy");
    } catch (_) {
      copied = false;
    }
    area.remove();
    return copied;
  }

  document.querySelectorAll("[data-copy]").forEach((button) => {
    button.addEventListener("click", async () => {
      const figure = button.closest(".code-block");
      const code = figure?.querySelector("code");
      if (!code) return;
      const text = code.textContent || "";
      let copied = false;
      try {
        if (navigator.clipboard?.writeText) {
          await navigator.clipboard.writeText(text);
          copied = true;
        }
      } catch (_) {
        copied = false;
      }
      if (!copied) copied = fallbackCopy(text);
      const original = button.dataset.originalLabel || button.textContent;
      button.dataset.originalLabel = original;
      button.textContent = copied ? "Copied" : "Copy failed";
      button.classList.toggle("is-copied", copied);
      window.clearTimeout(button._copyTimer);
      button._copyTimer = window.setTimeout(() => {
        button.textContent = original;
        button.classList.remove("is-copied");
      }, 1600);
    });
  });

  // Heading anchors -----------------------------------------------------

  document.querySelectorAll(".prose h2[id], .prose h3[id]").forEach((heading) => {
    const link = document.createElement("a");
    link.className = "heading-anchor";
    link.href = `#${heading.id}`;
    link.setAttribute("aria-label", `Link to ${heading.textContent}`);
    link.textContent = "#";
    heading.appendChild(link);
  });

  // Table of contents scroll position ----------------------------------

  let tocTargets = [];
  let queued = false;

  function collectTocTargets() {
    const links = [
      ...document.querySelectorAll(".page-panel:not([hidden]) .toc a[href^='#']"),
    ];
    tocTargets = links
      .map((link) => ({
        link,
        target: document.getElementById(decodeURIComponent(link.hash.slice(1))),
      }))
      .filter((item) => item.target);
  }

  function updateTocState() {
    // Clear stale state from panels that are no longer visible.
    document.querySelectorAll(".toc a.is-active").forEach((link) => {
      if (link.closest(".page-panel")?.hidden) link.classList.remove("is-active");
    });
    collectTocTargets();
    refreshToc();
  }

  function refreshToc() {
    queued = false;
    if (tocTargets.length === 0) return;
    const offset = 124;
    let current = tocTargets[0];
    for (const item of tocTargets) {
      if (item.target.getBoundingClientRect().top <= offset) current = item;
      else break;
    }
    tocTargets.forEach((item) => {
      item.link.classList.toggle("is-active", item === current);
    });
  }

  window.addEventListener(
    "scroll",
    () => {
      if (!queued) {
        queued = true;
        window.requestAnimationFrame(refreshToc);
      }
    },
    { passive: true },
  );

  // Search --------------------------------------------------------------

  const searchDialog = document.getElementById("search-dialog");
  const searchInput = document.getElementById("search-input");
  const searchResults = document.getElementById("search-results");
  const searchOpeners = [...document.querySelectorAll("[data-search-open]")];
  const searchClosers = [...document.querySelectorAll("[data-search-close]")];
  let selectedResult = -1;
  let lastFocused = null;

  function openSearch() {
    if (!searchDialog || !searchInput) return;
    lastFocused = document.activeElement;
    searchDialog.hidden = false;
    document.body.style.overflow = "hidden";
    searchInput.value = "";
    selectedResult = -1;
    renderSearch("");
    searchInput.focus();
  }

  function closeSearch() {
    if (!searchDialog || searchDialog.hidden) return;
    searchDialog.hidden = true;
    document.body.style.overflow = "";
    searchResults?.querySelector(".search-result.is-selected")?.classList.remove("is-selected");
    if (lastFocused instanceof HTMLElement) lastFocused.focus();
  }

  function searchExcerpt(text, terms) {
    const lower = text.toLowerCase();
    let first = -1;
    for (const term of terms) {
      const found = lower.indexOf(term);
      if (found !== -1 && (first === -1 || found < first)) first = found;
    }
    const start = Math.max(0, first - 55);
    const end = Math.min(text.length, start + 235);
    return `${start > 0 ? "…" : ""}${text.slice(start, end)}${end < text.length ? "…" : ""}`;
  }

  function appendHighlighted(container, text, terms) {
    if (terms.length === 0) {
      container.textContent = text;
      return;
    }
    const escaped = terms
      .filter((term) => term.length > 0)
      .sort((a, b) => b.length - a.length)
      .map((term) => term.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
    if (escaped.length === 0) {
      container.textContent = text;
      return;
    }
    const pattern = new RegExp(`(${escaped.join("|")})`, "gi");
    let last = 0;
    let match;
    while ((match = pattern.exec(text))) {
      if (match.index > last) {
        container.appendChild(document.createTextNode(text.slice(last, match.index)));
      }
      const mark = document.createElement("mark");
      mark.textContent = match[0];
      container.appendChild(mark);
      last = match.index + match[0].length;
      if (match[0].length === 0) pattern.lastIndex += 1;
    }
    if (last < text.length) {
      container.appendChild(document.createTextNode(text.slice(last)));
    }
  }

  function searchEntries(query) {
    const rawTerms = query
      .trim()
      .toLowerCase()
      .split(/\s+/)
      .filter(Boolean);
    if (rawTerms.length === 0) return [];

    // A very small amount of English plural folding keeps the search useful
    // without shipping a stemmer or an extra dependency.
    const terms = rawTerms.map((term) =>
      term.length > 3 && term.endsWith("s") && !term.endsWith("ss")
        ? term.slice(0, -1)
        : term,
    );

    return searchIndex
      .map((entry) => {
        const section = String(entry.section || "").toLowerCase();
        const page = String(entry.page || "").toLowerCase();
        const text = String(entry.text || "").toLowerCase();
        const haystack = `${page} ${section} ${text}`;
        if (!terms.every((term) => haystack.includes(term))) return null;

        let score = 0;
        for (const term of terms) {
          if (section === term) score += 80;
          else if (section.startsWith(term)) score += 45;
          else if (section.includes(term)) score += 25;
          if (page.startsWith(term)) score += 20;
          if (text.includes(term)) score += 4;
        }
        if (entry.section === "Introduction" || entry.section === "Overview") score -= 2;
        return { entry, score };
      })
      .filter(Boolean)
      .sort((left, right) => right.score - left.score)
      .slice(0, 12)
      .map((item) => item.entry);
  }

  function renderSearch(query) {
    if (!searchResults) return;
    searchResults.replaceChildren();
    selectedResult = -1;
    searchInput?.removeAttribute("aria-activedescendant");

    if (!query.trim()) {
      const empty = document.createElement("p");
      empty.className = "search-empty";
      empty.textContent =
        "Search variables, functions, diagnostics, CLI commands, and architecture.";
      searchResults.appendChild(empty);
      return;
    }

    // Highlighting uses the folded terms so plural queries still mark matches.
    const terms = query
      .trim()
      .toLowerCase()
      .split(/\s+/)
      .filter(Boolean)
      .map((term) =>
        term.length > 3 && term.endsWith("s") && !term.endsWith("ss")
          ? term.slice(0, -1)
          : term,
      );
    const entries = searchEntries(query);
    if (entries.length === 0) {
      const empty = document.createElement("p");
      empty.className = "search-empty";
      empty.textContent = `No results for “${query.trim()}”.`;
      searchResults.appendChild(empty);
      return;
    }

    entries.forEach((entry, index) => {
      const link = document.createElement("a");
      link.className = "search-result";
      link.href = entry.href;
      link.id = `search-result-${index}`;
      link.setAttribute("role", "option");
      link.setAttribute("aria-selected", "false");

      const context = document.createElement("span");
      context.className = "search-result-context";
      const page = document.createElement("span");
      page.textContent = entry.page;
      const separator = document.createElement("span");
      separator.textContent = "/";
      const section = document.createElement("span");
      section.textContent = entry.section;
      context.append(page, separator, section);

      const title = document.createElement("span");
      title.className = "search-result-title";
      appendHighlighted(title, entry.section, terms);

      const excerpt = document.createElement("span");
      excerpt.className = "search-result-text";
      appendHighlighted(excerpt, searchExcerpt(entry.text || "", terms), terms);

      link.append(context, title, excerpt);
      searchResults.appendChild(link);
    });
  }

  function selectSearchResult(nextIndex) {
    const results = [...(searchResults?.querySelectorAll(".search-result") || [])];
    if (results.length === 0) return;
    selectedResult = Math.max(0, Math.min(nextIndex, results.length - 1));
    results.forEach((result, index) => {
      const selected = index === selectedResult;
      result.classList.toggle("is-selected", selected);
      result.setAttribute("aria-selected", selected ? "true" : "false");
    });
    const selected = results[selectedResult];
    searchInput?.setAttribute("aria-activedescendant", selected.id);
    selected.scrollIntoView({ block: "nearest" });
  }

  searchResults?.addEventListener("click", (event) => {
    const link = event.target instanceof Element ? event.target.closest("a[href^='#']") : null;
    if (!link) return;
    event.preventDefault();
    event.stopPropagation();
    const hash = link.hash;
    closeSearch();
    navigate(hash);
  });

  searchOpeners.forEach((button) => button.addEventListener("click", openSearch));
  searchClosers.forEach((button) => button.addEventListener("click", closeSearch));
  searchInput?.addEventListener("input", () => renderSearch(searchInput.value));
  searchInput?.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      selectSearchResult(selectedResult + 1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      selectSearchResult(selectedResult - 1);
    } else if (event.key === "Enter") {
      const results = [...(searchResults?.querySelectorAll(".search-result") || [])];
      const selected =
        results[selectedResult] ||
        (results.length === 1 || selectedResult === -1 ? results[0] : null);
      if (selected instanceof HTMLAnchorElement) {
        event.preventDefault();
        const hash = selected.hash;
        closeSearch();
        navigate(hash);
      }
    }
  });

  document.addEventListener("keydown", (event) => {
    const target = event.target;
    const typing =
      target instanceof HTMLElement &&
      (target.tagName === "INPUT" ||
        target.tagName === "TEXTAREA" ||
        target.tagName === "SELECT" ||
        target.isContentEditable);

    if (event.key === "Escape") {
      if (searchDialog && !searchDialog.hidden) closeSearch();
      if (mobileLayer && !mobileLayer.hidden) closeMenu();
      return;
    }

    if (event.ctrlKey && event.key.toLowerCase() === "k") {
      event.preventDefault();
      openSearch();
      return;
    }

    if (!typing && event.key === "/" && !event.ctrlKey && !event.altKey) {
      event.preventDefault();
      openSearch();
    }
  });

  // Mobile drawer -------------------------------------------------------

  const mobileLayer = document.getElementById("mobile-drawer");
  const menuOpen = document.querySelector("[data-menu-open]");
  const menuClosers = [...document.querySelectorAll("[data-menu-close]")];
  let menuLastFocused = null;

  function openMenu() {
    if (!mobileLayer) return;
    menuLastFocused = document.activeElement;
    mobileLayer.hidden = false;
    menuOpen?.setAttribute("aria-expanded", "true");
    document.body.style.overflow = "hidden";
    mobileLayer.querySelector("button")?.focus();
  }

  function closeMenu() {
    if (!mobileLayer || mobileLayer.hidden) return;
    mobileLayer.hidden = true;
    menuOpen?.setAttribute("aria-expanded", "false");
    document.body.style.overflow = "";
    if (menuLastFocused instanceof HTMLElement) menuLastFocused.focus();
  }

  menuOpen?.addEventListener("click", openMenu);
  menuClosers.forEach((button) => button.addEventListener("click", closeMenu));

  function trapFocus(event, container) {
    if (event.key !== "Tab" || !container) return;
    const focusable = [
      ...container.querySelectorAll(
        'a[href], button:not([disabled]), input:not([disabled]), [tabindex]:not([tabindex="-1"])',
      ),
    ].filter((element) => element instanceof HTMLElement && element.offsetParent !== null);
    if (focusable.length === 0) return;
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }

  searchDialog?.addEventListener("keydown", (event) => {
    trapFocus(event, searchDialog.querySelector(".search-panel"));
  });
  mobileLayer?.addEventListener("keydown", (event) => {
    trapFocus(event, mobileLayer.querySelector(".mobile-drawer-panel"));
  });

  // Browser playground --------------------------------------------------

  function setupPlayground() {
    const root = document.querySelector("[data-playground]");
    if (!root || !window.TURCH_DEMO) return;

    const source = root.querySelector("[data-demo-source]");
    const output = root.querySelector("[data-demo-output]");
    const selector = root.querySelector("[data-demo-example]");
    const runButton = root.querySelector("[data-demo-run]");
    const resetButton = root.querySelector("[data-demo-reset]");
    const clearButton = root.querySelector("[data-demo-clear]");
    if (!source || !output) return;

    const initialSource = source.value;
    const examples = {
      default: initialSource,
      hello: 'print("Hello, TURCH!")',
      arithmetic: [
        "print(2 + 3 * 4)",
        "print((2 + 3) * 4)",
        "print(17 % 5)",
        'print("one" + " " + "two")',
      ].join("\n"),
      conditions: [
        "let age = 17",
        "if age >= 18 {",
        '    print("adult")',
        "} else if age >= 13 {",
        '    print("teenager")',
        "} else {",
        '    print("child")',
        "}",
      ].join("\n"),
      loops: [
        "let total = 0",
        "for n in 1..6 {",
        "    total = total + n",
        "}",
        'print("Sum:")',
        "print(total)",
      ].join("\n"),
      functions: [
        "fn greet(name: String) -> String {",
        '    return "Hello, " + name',
        "}",
        'print(greet("TURCH"))',
      ].join("\n"),
    };

    function run() {
      const result = window.TURCH_DEMO.run(source.value);
      output.classList.toggle("is-error", Boolean(result.error));
      output.textContent = result.output || "(no output)\n";
      if (result.error) output.textContent += result.error + "\n";
    }

    runButton?.addEventListener("click", run);
    resetButton?.addEventListener("click", () => {
      if (selector) selector.value = "default";
      source.value = initialSource;
      output.classList.remove("is-error");
      output.textContent = "Source reset. Press Run to execute it.";
    });
    clearButton?.addEventListener("click", () => {
      output.classList.remove("is-error");
      output.textContent = "";
    });
    selector?.addEventListener("change", () => {
      source.value = examples[selector.value] ?? initialSource;
      output.classList.remove("is-error");
      output.textContent = "Source loaded. Press Run to execute it.";
    });
    source.addEventListener("keydown", (event) => {
      if (event.ctrlKey && event.key === "Enter") {
        event.preventDefault();
        run();
      }
    });
  }

  setupPlayground();

  // Scroll reveal --------------------------------------------------------
  // Subtle entrance for platform/example cards and home sections.
  // No-JS and reduced-motion users always see content (the hidden state is
  // only applied here, only when animations are welcome).
  (() => {
    if (!window.matchMedia("(prefers-reduced-motion: no-preference)").matches) return;
    if (!("IntersectionObserver" in window)) return;
    const targets = document.querySelectorAll(
      ".platform-card, .example-card, .home-section, .docs-index-group"
    );
    if (!targets.length) return;
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            entry.target.classList.add("is-visible");
            observer.unobserve(entry.target);
          }
        }
      },
      { threshold: 0.08, rootMargin: "0px 0px -6% 0px" }
    );
    targets.forEach((el) => {
      el.classList.add("reveal-init");
      observer.observe(el);
    });
  })();

  // Examples gallery filter ----------------------------------------------
  (() => {
    const buttons = [...document.querySelectorAll(".filter-btn[data-filter]")];
    const cards = [...document.querySelectorAll(".example-card[data-category]")];
    if (!buttons.length || !cards.length) return;
    buttons.forEach((button) => {
      button.addEventListener("click", () => {
        buttons.forEach((b) => {
          const active = b === button;
          b.classList.toggle("is-active", active);
          b.setAttribute("aria-pressed", String(active));
        });
        const filter = button.dataset.filter;
        cards.forEach((card) => {
          card.hidden = filter !== "all" && card.dataset.category !== filter;
        });
      });
    });
  })();

  // Benchmark bars animate once when scrolled into view (CSS-capability
  // guarded; without JS the bars render at full width from inline style).
  (() => {
    const viz = document.querySelector(".bench-viz");
    if (!viz) return;
    if (!window.matchMedia("(prefers-reduced-motion: no-preference)").matches) return;
    if (!("IntersectionObserver" in window)) return;
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            viz.classList.add("is-visible");
            observer.disconnect();
          }
        }
      },
      { threshold: 0.25 }
    );
    observer.observe(viz);
  })();

  // Interactive pipeline diagram -----------------------------------------
  (() => {
    const details = {
      lexer: ["Lexer", "Hand-written scanner producing tokens with byte-accurate spans. Lexical errors are fail-fast diagnostic codes (E000x), never partial token streams."],
      parser: ["Parser", "Recursive-descent parser building the AST. It recovers at statement boundaries (capped at 20 diagnostics) and caps nesting at 32 levels (E0106)."],
      checker: ["Checker", "Static types, scope, traits, and modules. Execution begins only after the checker succeeds — the interpreter is the reference every engine is measured against."],
      interpreter: ["Interpreter", "Tree-walking reference engine: checked arithmetic (E0301/E0302), closures capture by value, call depth capped at 32, Result propagation with ?."],
      vm: ["Bytecode VM", "Validated slot-based bytecode for the scalar core. Unsupported constructs are rejected with E0400 before execution instead of diverging."],
      ir: ["IR \u2192 Native / WASM", "IR prototype with CFG validation lowering to C (gcc) executables and a WASM module for validated subsets. Research prototypes, not production backends."],
      polyglot: ["Polyglot bridge", "JavaScript, TypeScript, and Python hosts embed TURCH blocks sharing one scope through the persistent bridge — callbacks and shared references are opt-in, errors map back to host lines."],
    };
    document.querySelectorAll(".diagram-wrap").forEach((figure) => {
      const panel = figure.querySelector(".diag-detail");
      if (!panel) return;
      const title = panel.querySelector(".diag-detail-title");
      const body = panel.querySelector(".diag-detail-body");
      const nodes = [...figure.querySelectorAll(".diag-node[data-stage]")];
      const activate = (stage, node) => {
        const entry = details[stage];
        if (!entry) return;
        nodes.forEach((n) => {
          const on = n === node;
          n.classList.toggle("is-active", on);
          n.setAttribute("aria-pressed", String(on));
        });
        if (title) title.textContent = entry[0];
        if (body) body.textContent = entry[1];
      };
      nodes.forEach((node) => {
        node.addEventListener("click", () => activate(node.dataset.stage, node));
        node.addEventListener("keydown", (event) => {
          if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            activate(node.dataset.stage, node);
          }
        });
      });
      const checker = nodes.find((n) => n.dataset.stage === "checker");
      if (checker) activate("checker", checker);
    });
  })();

  // Scroll progress bar ---------------------------------------------------
  (() => {
    const bar = document.querySelector(".scroll-progress");
    if (!bar) return;
    let queued = false;
    const update = () => {
      queued = false;
      const max = document.documentElement.scrollHeight - innerHeight;
      const ratio = max > 0 ? Math.min(1, Math.max(0, scrollY / max)) : 0;
      bar.style.transform = `scaleX(${ratio})`;
    };
    addEventListener("scroll", () => {
      if (!queued) { queued = true; requestAnimationFrame(update); }
    }, { passive: true });
    update();
  })();

  // Count-up benchmark stats ----------------------------------------------
  (() => {
    if (!window.matchMedia("(prefers-reduced-motion: no-preference)").matches) return;
    if (!("IntersectionObserver" in window)) return;
    const els = [...document.querySelectorAll(".bench-stat-value")];
    if (!els.length) return;
    const observer = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        observer.unobserve(entry.target);
        const el = entry.target;
        const match = el.textContent.trim().match(/^(.*?)(\d+(?:\.\d+)?)(.*)$/);
        if (!match) continue;
        const [, prefix, num, suffix] = match;
        const target = parseFloat(num);
        const decimals = num.includes(".") ? 1 : 0;
        const start = performance.now();
        const tick = (now) => {
          const p = Math.min(1, (now - start) / 900);
          const eased = 1 - Math.pow(1 - p, 3);
          el.textContent = prefix + (target * eased).toFixed(decimals) + suffix;
          if (p < 1) requestAnimationFrame(tick);
        };
        requestAnimationFrame(tick);
      }
    }, { threshold: 0.4 });
    els.forEach((el) => observer.observe(el));
  })();

  // Card spotlight ---------------------------------------------------------
  (() => {
    if (!window.matchMedia("(prefers-reduced-motion: no-preference)").matches) return;
    document.querySelectorAll(".platform-card, .example-card, .concept-card, .cmd-card").forEach((card) => {
      card.addEventListener("pointermove", (event) => {
        const rect = card.getBoundingClientRect();
        card.style.setProperty("--mx", `${(((event.clientX - rect.left) / rect.width) * 100).toFixed(1)}%`);
        card.style.setProperty("--my", `${(((event.clientY - rect.top) / rect.height) * 100).toFixed(1)}%`);
      });
    });
  })();

  // Live hero demo -------------------------------------------------------
  (() => {
    const rootEl = document.getElementById("hero-demo");
    if (!rootEl) return;
    const codeEl = document.getElementById("hero-demo-code");
    const outEl = document.getElementById("hero-demo-output");
    const labelEl = document.getElementById("hero-demo-label");
    const tabs = [...rootEl.querySelectorAll("[data-demo-index]")];
    const demos = [{"label": "hello.turch", "code": "// The smallest useful TURCH program.\nprint(\"Hello, TURCH!\")", "output": "Hello, TURCH!"}, {"label": "functions.turch", "code": "// Functions, parameters, returns, and bounded recursion.\nfn factorial(n: Int) -> Int {\n    if n <= 1 {\n        return 1\n    }\n    return n * factorial(n - 1)\n}\nfn max(a: Int, b: Int) -> Int {\n    if a > b {\n        return a\n    }\n    return b\n}\nfn greet(name: String) -> String {\n    return \"Hello, \" + name\n}\nprint(greet(\"TURCH\"))\nprint(factorial(6))\nprint(max(17, 42))", "output": "Hello, TURCH\n720\n42"}, {"label": "loops.turch", "code": "// Integer ranges, while loops, break, and continue.\nlet total = 0\nfor number in 1..11 {\n    total = total + number\n}\nprint(\"Sum from 1 to 10:\")\nprint(total)\nlet countdown = 3\nwhile countdown > 0 {\n    print(countdown)\n    countdown = countdown - 1\n}\nprint(\"Liftoff\")\nfor number in 1..20 {\n    if number % 2 == 0 {\n        continue\n    }\n    if number > 9 {\n        break\n    }\n    print(number)\n}", "output": "Sum from 1 to 10:\n55\n3\n2\n1\nLiftoff\n1\n3\n5\n7\n9"}];
    const reduced = !window.matchMedia("(prefers-reduced-motion: no-preference)").matches;
    let timer = null;
    let cycleTimer = null;
    let inView = true;
    function showStatic(index) {
      const demo = demos[index];
      if (labelEl) labelEl.textContent = `TURCH \u00b7 ${demo.label}`;
      if (codeEl) codeEl.innerHTML = highlightTurch(demo.code);
      if (outEl) outEl.textContent = demo.output;
      tabs.forEach((tab, i) => tab.setAttribute("aria-selected", String(i === index)));
    }
    function play(index) {
      window.clearInterval(timer);
      window.clearTimeout(cycleTimer);
      const demo = demos[index];
      if (labelEl) labelEl.textContent = `TURCH \u00b7 ${demo.label}`;
      tabs.forEach((tab, i) => tab.setAttribute("aria-selected", String(i === index)));
      if (outEl) outEl.textContent = "";
      if (reduced || !codeEl) { showStatic(index); return; }
      codeEl.textContent = "";
      let pos = 0;
      const stepMs = demo.code.length > 200 ? 5 : 16;
      timer = window.setInterval(() => {
        if (document.hidden || !inView) return;
        pos += 1;
        codeEl.textContent = demo.code.slice(0, pos);
        if (pos >= demo.code.length) {
          window.clearInterval(timer);
          codeEl.innerHTML = highlightTurch(demo.code);
          if (outEl) outEl.textContent = demo.output;
          cycleTimer = window.setTimeout(() => play((index + 1) % demos.length), 3400);
        }
      }, stepMs);
    }
    tabs.forEach((tab) => {
      tab.addEventListener("click", () => {
        const index = Number(tab.dataset.demoIndex || 0);
        if (reduced) showStatic(index); else play(index);
      });
    });
    if (!reduced && "IntersectionObserver" in window) {
      new IntersectionObserver((entries) => { inView = entries[0].isIntersecting; }, { threshold: 0.2 }).observe(rootEl);
      play(0);
    }
  })();

  // Hero tilt + cursor glow -------------------------------------------------
  (() => {
    if (!window.matchMedia("(prefers-reduced-motion: no-preference)").matches) return;
    if (!window.matchMedia("(pointer: fine)").matches) return;
    const hero = document.querySelector(".hero");
    const demo = document.getElementById("hero-demo");
    if (!hero || !demo) return;
    hero.addEventListener("pointermove", (event) => {
      const rect = hero.getBoundingClientRect();
      hero.style.setProperty("--mx", `${(((event.clientX - rect.left) / rect.width) * 100).toFixed(1)}%`);
      hero.style.setProperty("--my", `${(((event.clientY - rect.top) / rect.height) * 100).toFixed(1)}%`);
    });
    const aside = document.querySelector(".hero-aside");
    if (aside) {
      aside.addEventListener("pointermove", (event) => {
        const rect = aside.getBoundingClientRect();
        const rx = ((event.clientY - rect.top) / rect.height - 0.5) * -5;
        const ry = ((event.clientX - rect.left) / rect.width - 0.5) * 6;
        demo.style.transform = `rotateX(${rx.toFixed(2)}deg) rotateY(${ry.toFixed(2)}deg)`;
      });
      aside.addEventListener("pointerleave", () => { demo.style.transform = ""; });
    }
  })();

  // Benchmark unit toggle ---------------------------------------------------
  (() => {
    const buttons = [...document.querySelectorAll(".bench-toggle [data-unit]")];
    if (!buttons.length) return;
    buttons.forEach((button) => {
      button.addEventListener("click", () => {
        buttons.forEach((b) => {
          const on = b === button;
          b.classList.toggle("is-active", on);
          b.setAttribute("aria-pressed", String(on));
        });
        const unit = button.dataset.unit;
        document.querySelectorAll(".bench-viz .bench-row").forEach((row) => {
          const bar = row.querySelector(".bench-bar");
          const value = row.querySelector(".bench-value");
          if (!bar || !value) return;
          bar.style.animation = "none";
          if (unit === "rel") {
            bar.style.width = `${bar.dataset.rel}%`;
            value.textContent = `${bar.dataset.rel}%`;
          } else {
            bar.style.width = "var(--w)";
            value.textContent = `${bar.dataset.ms} ms`;
          }
        });
      });
    });
  })();

  // Execution trace explorer ----------------------------------------------
  // Simulated step-through of examples/loops.turch (opening loop). The
  // step data is computed from the program semantics here and its final
  // output was verified against `turch run examples/loops.turch`.
  (() => {
    const shell = document.getElementById("trace-shell");
    if (!shell) return;
    const lines = [...shell.querySelectorAll(".trace-line")];
    const varNumber = document.getElementById("trace-var-number");
    const varTotal = document.getElementById("trace-var-total");
    const output = document.getElementById("trace-output");
    const status = document.getElementById("trace-status");
    const stepBtn = document.getElementById("trace-step");
    const playBtn = document.getElementById("trace-play");
    const resetBtn = document.getElementById("trace-reset");
    const reduced = !window.matchMedia("(prefers-reduced-motion: no-preference)").matches;

    const steps = [];
    let total = 0;
    steps.push({ line: 0, number: "\u2014", total: 0, out: "", note: "total starts at 0" });
    for (let n = 1; n <= 10; n += 1) {
      steps.push({ line: 1, number: n, total, out: "", note: `number = ${n} \u2014 inside the exclusive range 1..11` });
      const before = total;
      total += n;
      steps.push({ line: 2, number: n, total, out: "", note: `total = ${before} + ${n} = ${total}` });
    }
    steps.push({ line: 1, number: 11, total, out: "", note: "number reaches 11 \u2014 loop ends (11 is excluded)" });
    steps.push({ line: 4, number: 11, total, out: "Sum from 1 to 10:\n", note: 'print("Sum from 1 to 10:")' });
    steps.push({ line: 5, number: 11, total, out: `Sum from 1 to 10:\n${total}\n`, note: "print(total) \u2014 the verified output" });

    let index = -1;
    let playing = null;
    function render() {
      lines.forEach((line) => {
        line.classList.toggle("is-active", index >= 0 && Number(line.dataset.line) === steps[index].line);
      });
      if (index < 0) {
        if (varNumber) varNumber.textContent = "\u2014";
        if (varTotal) varTotal.textContent = "\u2014";
        if (output) output.textContent = "";
        if (status) status.textContent = "Press Step or Play to begin.";
        return;
      }
      const s = steps[index];
      if (varNumber) varNumber.textContent = String(s.number);
      if (varTotal) varTotal.textContent = String(s.total);
      if (output) output.textContent = s.out;
      if (status) status.textContent = `Step ${index + 1} of ${steps.length} \u2014 ${s.note}`;
    }
    function stopPlay() {
      if (playing !== null) { window.clearInterval(playing); playing = null; }
      if (playBtn) { playBtn.textContent = "Play"; playBtn.setAttribute("aria-pressed", "false"); }
    }
    function advance() {
      if (index < steps.length - 1) index += 1;
      render();
      if (index >= steps.length - 1) stopPlay();
    }
    stepBtn?.addEventListener("click", () => { stopPlay(); advance(); });
    resetBtn?.addEventListener("click", () => { stopPlay(); index = -1; render(); });
    playBtn?.addEventListener("click", () => {
      if (playing !== null) { stopPlay(); return; }
      if (reduced) { advance(); return; }
      if (index >= steps.length - 1) index = -1;
      playBtn.textContent = "Pause";
      playBtn.setAttribute("aria-pressed", "true");
      playing = window.setInterval(advance, 650);
    });
    render();
  })();

  // Initial route -------------------------------------------------------

  route({ initial: true });

  // Browsers may restore a native fragment scroll after the initial route,
  // which can disagree with the fixed header offset. Re-apply it once the
  // document has fully loaded.
  window.addEventListener("load", () => {
    const { target } = pageFromHash();
    if (target) jumpTo(target);
    updateTocState();
  });
})();
