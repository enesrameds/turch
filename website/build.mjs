import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { groups, pages, topNavigation } from "./pages.mjs";

const websiteRoot = path.dirname(fileURLToPath(import.meta.url));
const projectRoot = path.resolve(websiteRoot, "..");
const contentRoot = path.join(websiteRoot, "content");
const snippetsRoot = path.join(websiteRoot, "snippets");
const examplesRoot = path.join(projectRoot, "examples");
const outputFile = path.join(projectRoot, "docs", "index.html");
const assetsRoot = path.join(websiteRoot, "assets");
const version = "0.2.0-beta";

const usedSnippets = new Set();
const usedExamples = new Set();
const pageById = new Map(pages.map((page) => [page.id, page]));
const pageByFile = new Map(pages.map((page) => [page.file, page]));

function fail(message) {
  throw new Error(message);
}

function readRequired(file) {
  if (!fs.existsSync(file)) {
    fail(`Missing required file: ${path.relative(projectRoot, file)}`);
  }
  return fs.readFileSync(file, "utf8");
}

function escapeHtml(text) {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function decodeEntities(text) {
  return text
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&quot;", '"')
    .replaceAll("&#39;", "'")
    .replaceAll("&nbsp;", " ")
    .replaceAll("&amp;", "&");
}

function stripTags(html) {
  return decodeEntities(
    html
      .replace(/<script\b[\s\S]*?<\/script>/gi, " ")
      .replace(/<style\b[\s\S]*?<\/style>/gi, " ")
      .replace(/<[^>]+>/g, " "),
  )
    .replace(/\s+/g, " ")
    .trim();
}

function codeFigure(source, language = "TURCH") {
  return `<figure class="code-block">
  <div class="code-header">
    <span class="code-language">${escapeHtml(language)}</span>
    <button class="copy-button" type="button" data-copy>Copy</button>
  </div>
  <pre><code class="language-turch">${escapeHtml(source)}</code></pre>
</figure>`;
}

function expandDirectives(content, pageId) {
  return content.replace(/\{\{(example|code):([a-zA-Z0-9_-]+)\}\}/g, (_, kind, name) => {
    if (kind === "example") {
      if (!/^[a-z0-9-]+$/.test(name)) fail(`Unsafe example name in ${pageId}: ${name}`);
      const file = path.join(examplesRoot, `${name}.turch`);
      usedExamples.add(name);
      return codeFigure(readRequired(file), "TURCH");
    }
    if (!/^[a-z0-9-]+$/.test(name)) fail(`Unsafe snippet name in ${pageId}: ${name}`);
    const file = path.join(snippetsRoot, `${name}.turch`);
    usedSnippets.add(name);
    return codeFigure(readRequired(file), "TURCH");
  });
}

function namespaceHeadings(content, pageId) {
  return content.replace(
    /<h([2-4])\s+id="([^"]+)"([^>]*)>/g,
    (_, level, id, rest) => {
      if (!/^[a-z0-9-]+$/.test(id)) fail(`Heading id must be kebab-case: ${id}`);
      return `<h${level} id="${pageId}--${id}"${rest}>`;
    },
  );
}

function rewriteLinks(content, pageId) {
  return content.replace(/href="([^"]+)"/g, (match, href) => {
    if (
      href.startsWith("http://") ||
      href.startsWith("https://") ||
      href.startsWith("mailto:")
    ) {
      return match;
    }

    if (href.startsWith("#")) {
      const anchor = href.slice(1);
      if (!anchor) return match;
      return `href="#${pageId}--${anchor}"`;
    }

    if (href.startsWith(".html")) {
      // Defensive: no relative non-page assets are expected in content.
      fail(`Unexpected relative link "${href}" in ${pageId}`);
    }

    const [file, anchor] = href.split("#");
    const target = pageByFile.get(file);
    if (!target) {
      fail(`Unknown page link "${href}" in ${pageId}`);
    }
    if (!anchor) {
      return `href="#${target.id}"`;
    }
    return `href="#${target.id}--${anchor}"`;
  });
}

function extractHeadings(content) {
  const headings = [];
  const seen = new Set();
  const headingPattern = /<h([23])\s+id="([^"]+)"[^>]*>([\s\S]*?)<\/h\1>/g;
  let match;
  while ((match = headingPattern.exec(content))) {
    const [, level, id, rawTitle] = match;
    if (seen.has(id)) fail(`Duplicate heading id: ${id}`);
    seen.add(id);
    headings.push({ level: Number(level), id, title: stripTags(rawTitle) });
  }
  return headings;
}

function renderSidebar(activeId) {
  return groups
    .map((group) => {
      const items = pages.filter((page) => page.group === group);
      if (items.length === 0) return "";
      const links = items
        .map((page) => {
          const current = page.id === activeId;
          return `<li><a href="#${page.id}"${current ? ' aria-current="page"' : ""}>${escapeHtml(page.nav)}</a></li>`;
        })
        .join("\n          ");
      return `<div class="side-group">
        <p class="side-label">${escapeHtml(group)}</p>
        <ul>
          ${links}
        </ul>
      </div>`;
    })
    .join("\n      ");
}

function renderToc(headings) {
  if (headings.length === 0) return "";
  const links = headings
    .map(
      (heading) =>
        `<li class="toc-level-${heading.level}"><a href="#${heading.id}">${escapeHtml(heading.title)}</a></li>`,
    )
    .join("\n          ");
  return `<aside class="toc" aria-label="On this page">
        <div class="toc-inner">
          <p class="toc-label">On this page</p>
          <ul>
          ${links}
          </ul>
        </div>
      </aside>`;
}

function renderPager(pageId) {
  const docs = pages.filter((page) => !page.home);
  const index = docs.findIndex((page) => page.id === pageId);
  if (index === -1) return "";
  const previous = index > 0 ? docs[index - 1] : pageById.get("home");
  const next = index < docs.length - 1 ? docs[index + 1] : null;
  const previousMarkup = `<a class="pager-link pager-previous" href="#${previous.id}">
        <span class="pager-direction">Previous</span>
        <span class="pager-title">${escapeHtml(previous.nav)}</span>
      </a>`;
  const nextMarkup = next
    ? `<a class="pager-link pager-next" href="#${next.id}">
        <span class="pager-direction">Next</span>
        <span class="pager-title">${escapeHtml(next.nav)}</span>
      </a>`
    : "<span></span>";
  return `<nav class="pager" aria-label="Documentation pages">
      ${previousMarkup}
      ${nextMarkup}
    </nav>`;
}

function icon(name) {
  switch (name) {
    case "search":
      return `<svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="8.5" cy="8.5" r="5.25"></circle><path d="m12.5 12.5 4 4"></path></svg>`;
    case "menu":
      return `<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M3 5h14M3 10h14M3 15h14"></path></svg>`;
    case "close":
      return `<svg viewBox="0 0 20 20" aria-hidden="true"><path d="m5 5 10 10M15 5 5 15"></path></svg>`;
    case "sun":
      return `<svg class="theme-icon theme-icon-sun" viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="3.5"></circle><path d="M10 1.5v2M10 16.5v2M1.5 10h2M16.5 10h2M4 4l1.4 1.4M14.6 14.6 16 16M16 4l-1.4 1.4M5.4 14.6 4 16"></path></svg>`;
    case "moon":
      return `<svg class="theme-icon theme-icon-moon" viewBox="0 0 20 20" aria-hidden="true"><path d="M16.5 12.2A6.7 6.7 0 0 1 7.8 3.5a6.8 6.8 0 1 0 8.7 8.7Z"></path></svg>`;
    default:
      return "";
  }
}

function renderHeader() {
  const topLinks = topNavigation
    .map((item) => `<a href="${item.href}">${escapeHtml(item.label)}</a>`)
    .join("\n        ");
  return `<a class="skip-link" href="#home" data-skip>Skip to content</a>
  <div class="scroll-progress" aria-hidden="true"></div>
  <header class="site-header">
    <div class="header-inner">
      <a class="brand" href="#home" aria-label="TURCH home">
        <span class="brand-symbol" aria-hidden="true">T</span>
        <span class="brand-name">TURCH</span>
        <span class="version-badge">${version}</span>
      </a>

      <nav class="top-nav" aria-label="Primary">
        ${topLinks}
      </nav>

      <div class="header-actions">
        <button class="search-trigger" type="button" data-search-open aria-label="Search documentation">
          <span class="search-trigger-icon">${icon("search")}</span>
          <span class="search-trigger-label">Search</span>
          <kbd>/</kbd>
        </button>
        <button class="icon-button theme-toggle" type="button" data-theme-toggle aria-label="Toggle color theme">
          ${icon("sun")}
          ${icon("moon")}
        </button>
        <button class="icon-button menu-button" type="button" data-menu-open aria-label="Open navigation" aria-expanded="false" aria-controls="mobile-drawer">
          ${icon("menu")}
        </button>
      </div>
    </div>
  </header>`;
}

function renderSidebarBlock() {
  return `<aside class="sidebar" aria-label="Documentation navigation">
      <nav class="side-nav">
        ${renderSidebar("home")}
      </nav>
      <div class="sidebar-note">
        <span class="status-dot"></span>
        <span>${version} · Early development (published 2026-12-28)</span>
      </div>
    </aside>`;
}

function renderMobileDrawer() {
  return `<div class="mobile-layer" id="mobile-drawer" hidden>
    <button class="drawer-backdrop" type="button" data-menu-close aria-label="Close navigation"></button>
    <div class="mobile-drawer-panel" role="dialog" aria-modal="true" aria-label="Documentation navigation">
      <div class="drawer-header">
        <span class="drawer-title">Documentation</span>
        <button class="icon-button" type="button" data-menu-close aria-label="Close navigation">
          ${icon("close")}
        </button>
      </div>
      <nav class="side-nav" aria-label="Mobile documentation navigation" data-mobile-nav>
        ${renderSidebar("home")}
      </nav>
      <p class="drawer-version">TURCH ${version} · Early development</p>
    </div>
  </div>`;
}

function renderSearchDialog() {
  return `<div class="search-dialog" id="search-dialog" hidden>
    <button class="search-backdrop" type="button" data-search-close aria-label="Close search"></button>
    <div class="search-panel" role="dialog" aria-modal="true" aria-labelledby="search-title">
      <h2 class="visually-hidden" id="search-title">Search documentation</h2>
      <div class="search-field">
        <span class="search-field-icon">${icon("search")}</span>
        <input id="search-input" type="search" placeholder="Search the documentation" aria-label="Search the documentation" autocomplete="off" spellcheck="false" aria-controls="search-results" aria-autocomplete="list">
        <kbd>Esc</kbd>
      </div>
      <div class="search-results" id="search-results" role="listbox" aria-label="Search results">
        <p class="search-empty">Type to search variables, functions, diagnostics, and commands.</p>
      </div>
      <div class="search-footer">
        <span><kbd>↑</kbd><kbd>↓</kbd> navigate</span>
        <span><kbd>Enter</kbd> open</span>
        <span><kbd>Esc</kbd> close</span>
      </div>
    </div>
  </div>`;
}

function renderFooter() {
  return `<footer class="site-footer">
    <div class="footer-inner">
      <div class="footer-identity">
        <span class="brand-symbol small" aria-hidden="true">T</span>
        <span class="footer-brand-text">
          <strong>TURCH</strong> ${version}
          <span class="footer-tagline">One language. Multiple possibilities.</span>
        </span>
      </div>
      <nav class="footer-col" aria-label="Language">
        <span class="footer-col-title">Language</span>
        <a href="#language-tour">Language Tour</a>
        <a href="#language-reference">Language Reference</a>
        <a href="#compiler-architecture--polyglot">Polyglot</a>
      </nav>
      <nav class="footer-col" aria-label="Documentation">
        <span class="footer-col-title">Documentation</span>
        <a href="#getting-started">Getting Started</a>
        <a href="#compiler-architecture">Compiler Architecture</a>
        <a href="#cli">CLI Reference</a>
      </nav>
      <nav class="footer-col" aria-label="Ecosystem">
        <span class="footer-col-title">Ecosystem</span>
        <a href="#examples">Examples</a>
        <a href="#roadmap">Roadmap</a>
        <a href="#roadmap--benchmarks">Benchmarks</a>
      </nav>
      <nav class="footer-col" aria-label="Project">
        <span class="footer-col-title">Project</span>
        <a href="#contributing">Contributing</a>
        <a href="#changelog">Changelog</a>
        <a href="#home--try">Browser demo</a>
      </nav>
    </div>
    <div class="footer-bottom">
      <span>MIT licensed. Built with Rust. This site is a single offline HTML file.</span>
      <span>TURCH is not a sandbox and is not production-ready.</span>
    </div>
  </footer>`;
}

function renderPanel(page, content, headings) {
  if (page.home) {
    return `<section class="page-panel home-panel" id="${page.id}" data-page="${page.id}">
      <main class="home-main" id="main-${page.id}" tabindex="-1">
        ${content}
      </main>
    </section>`;
  }

  return `<section class="page-panel" id="${page.id}" data-page="${page.id}" hidden>
      <div class="docs-grid">
        <main class="docs-main" id="main-${page.id}" tabindex="-1">
          <div class="page-header">
            <p class="eyebrow">${escapeHtml(page.group)} / Documentation</p>
            <h1>${escapeHtml(page.title)}</h1>
            <p class="lede">${escapeHtml(page.description)}</p>
          </div>
          <article class="prose">
            ${content}
          </article>
          ${renderPager(page.id)}
        </main>
        ${renderToc(headings)}
      </div>
    </section>`;
}

function buildSearchIndex(renderedContent) {
  const entries = [];
  for (const page of pages) {
    const content = renderedContent.get(page.id);
    const headings = extractHeadings(content);
    entries.push({
      page: page.title,
      section: page.home ? "Overview" : "Introduction",
      href: `#${page.id}`,
      text: stripTags(content).slice(0, 1800),
    });
    for (let index = 0; index < headings.length; index += 1) {
      const heading = headings[index];
      const start = content.indexOf(`id="${heading.id}"`);
      const next = headings[index + 1];
      const nextStart = next ? content.indexOf(`id="${next.id}"`) : -1;
      const sectionText = stripTags(
        content.slice(start, nextStart === -1 ? undefined : nextStart),
      ).slice(0, 1400);
      entries.push({
        page: page.title,
        section: heading.title,
        href: `#${heading.id}`,
        text: sectionText,
      });
    }
  }
  return entries;
}

function collectIds(content) {
  const ids = new Set();
  const pattern = /\sid="([^"]+)"/g;
  let match;
  while ((match = pattern.exec(content))) ids.add(match[1]);
  return ids;
}

function validateLinks(renderedContent) {
  const pageIds = new Set(pages.map((page) => page.id));
  const idsByPage = new Map(
    [...renderedContent.entries()].map(([pageId, content]) => [
      pageId,
      collectIds(content),
    ]),
  );

  for (const page of pages) {
    const html = renderedContent.get(page.id);
    const pattern = /href="([^"]+)"/g;
    let match;
    while ((match = pattern.exec(html))) {
      const href = match[1];
      if (href.startsWith("http://") || href.startsWith("https://") || href.startsWith("mailto:")) {
        continue;
      }
      if (href.endsWith(".html") || href.includes(".html#")) {
        fail(`Unrewritten page link ${href} on ${page.id}`);
      }
      if (!href.startsWith("#")) {
        fail(`Unexpected link target ${href} on ${page.id}`);
      }
      const target = href.slice(1);
      if (pageIds.has(target)) continue;
      const separator = target.indexOf("--");
      if (separator === -1) fail(`Broken link ${href} on ${page.id}`);
      const targetPage = target.slice(0, separator);
      if (!idsByPage.get(targetPage)?.has(target)) {
        fail(`Broken anchor ${href} on ${page.id}`);
      }
    }
  }
}

function renderDocument(renderedContent) {
  const panels = pages
    .map((page) =>
      renderPanel(
        page,
        renderedContent.get(page.id),
        extractHeadings(renderedContent.get(page.id)),
      ),
    )
    .join("\n");

  const searchEntries = buildSearchIndex(renderedContent);
  const pageMeta = pages.map((page) => ({
    id: page.id,
    title: page.title,
    description: page.description,
    nav: page.nav,
    group: page.group,
    home: Boolean(page.home),
  }));

  const searchData = JSON.stringify(searchEntries).replaceAll("<", "\\u003c");
  const pageData = JSON.stringify(pageMeta).replaceAll("<", "\\u003c");
  const css = readRequired(path.join(assetsRoot, "style.css"));
  const demoJs = readRequired(path.join(assetsRoot, "turch-demo.js")).replace(/<\/script/gi, "<\\/script");
  const js = readRequired(path.join(assetsRoot, "app.js")).replace(/<\/script/gi, "<\\/script");
  const faviconSvg = readRequired(path.join(assetsRoot, "favicon.svg"));
  const favicon = `data:image/svg+xml;base64,${Buffer.from(faviconSvg).toString("base64")}`;

  return `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="description" content="${escapeHtml(pages[0].description)}">
  <meta name="color-scheme" content="light dark">
  <meta name="theme-color" content="#05070d">
  <meta name="turch-version" content="${version}">
  <title>TURCH — One language. Multiple possibilities.</title>
  <link rel="icon" href="${favicon}" type="image/svg+xml">
  <script>
    (function () {
      try {
        var theme = localStorage.getItem("turch-theme");
        if (theme === "light" || theme === "dark") {
          document.documentElement.setAttribute("data-theme", theme);
        } else {
          // Dark-first default; an explicit stored choice always wins.
          document.documentElement.setAttribute("data-theme", "dark");
        }
      } catch (_) {}
    })();
  </script>
  <style>
${css}
  </style>
  <noscript>
    <style>
      .page-panel[hidden] { display: block !important; }
      .page-panel { border-top: 1px solid var(--border); padding-top: 30px; margin-top: 30px; }
      .page-panel:first-child { border-top: 0; margin-top: 0; }
      .search-trigger, .theme-toggle, .menu-button { display: none !important; }
      .sidebar { display: block !important; position: static; max-height: none; }
      .docs-shell { display: block !important; width: min(100% - 40px, 1160px) !important; }
      .docs-grid { display: block; }
      .toc { display: none; }
      .noscript-note { display: block; }
    </style>
  </noscript>
</head>
<body data-view="home">
  ${renderHeader()}
  ${renderMobileDrawer()}
  ${renderSearchDialog()}
  <div class="docs-shell" id="docs-shell">
    ${renderSidebarBlock()}
    <div class="page-stack">
${panels}
    </div>
  </div>
  ${renderFooter()}
  <p class="noscript-note" hidden>JavaScript is disabled. Every documentation page is shown in sequence and anchor links still work; search, themes, and the browser demo are unavailable.</p>
  <script id="turch-search-data" type="application/json">${searchData}</script>
  <script id="turch-page-data" type="application/json">${pageData}</script>
  <script>
${demoJs}
  </script>
  <script>
${js}
  </script>
</body>
</html>
`;
}

function main() {
  fs.mkdirSync(path.dirname(outputFile), { recursive: true });

  const rendered = new Map();
  for (const page of pages) {
    const contentFile = page.home
      ? path.join(contentRoot, "home.html")
      : path.join(contentRoot, `${page.id}.html`);
    const raw = readRequired(contentFile);
    if (!page.home && /<h1[\s>]/i.test(raw)) {
      fail(`${page.id} content must not contain an h1; the layout supplies it.`);
    }
    const expanded = expandDirectives(raw, page.id);
    const rewritten = rewriteLinks(namespaceHeadings(expanded, page.id), page.id);
    rendered.set(page.id, rewritten);
  }

  validateLinks(rendered);

  const allSnippets = fs
    .readdirSync(snippetsRoot)
    .filter((file) => file.endsWith(".turch"))
    .map((file) => file.replace(/\.turch$/, ""));
  const unused = allSnippets.filter((name) => !usedSnippets.has(name));
  if (unused.length > 0) {
    console.warn(`Warning: unused snippets: ${unused.join(", ")}`);
  }

  const html = renderDocument(rendered);
  fs.writeFileSync(outputFile, html);

  const bytes = fs.statSync(outputFile).size;
  console.log(`Built single-file documentation site: ${path.relative(projectRoot, outputFile)}`);
  console.log(`Pages: ${pages.length} · snippets used: ${usedSnippets.size}/${allSnippets.length} · examples: ${usedExamples.size}`);
  console.log(`Size: ${(bytes / 1024).toFixed(1)} KiB`);
}

main();
