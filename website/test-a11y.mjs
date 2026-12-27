// Dependency-free accessibility and anchor checks for the generated site.
// Usage: node website/test-a11y.mjs   (run node website/build.mjs first)
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const html = readFileSync(join(root, "docs", "index.html"), "utf8");

const failures = [];
function check(name, condition, detail = "") {
  if (condition) {
    console.log(`ok   ${name}`);
  } else {
    console.log(`FAIL ${name}${detail ? `: ${detail}` : ""}`);
    failures.push(name);
  }
}

check("html lang attribute", /<html[^>]*\blang="[a-z-]+"/i.test(html));
check("skip link", /class="skip-link"/.test(html));

const allIds = [...html.matchAll(/\bid="([^"]+)"/g)].map((m) => m[1]);
const ids = new Set(allIds);
check("unique element ids", ids.size === allIds.length, `${allIds.length - ids.size} duplicate(s)`);

const anchors = [...new Set([...html.matchAll(/href="#([^"]+)"/g)].map((m) => m[1]))];
const broken = anchors.filter((anchor) => !ids.has(anchor));
check("internal anchors resolve", broken.length === 0, broken.slice(0, 5).join(", "));

const labelTargets = new Set(
  [...html.matchAll(/<label[^>]*\bfor="([^"]+)"/g)].map((m) => m[1]),
);
const unlabeled = [];
for (const match of html.matchAll(/<(input|textarea)\b[^>]*>/g)) {
  const tag = match[0];
  const id = /\bid="([^"]+)"/.exec(tag)?.[1];
  const named =
    /\baria-label=/.test(tag) ||
    /\baria-labelledby=/.test(tag) ||
    (id && labelTargets.has(id));
  if (!named) unlabeled.push(tag.slice(0, 60));
}
check("form controls have accessible names", unlabeled.length === 0, unlabeled.join(" | "));

const unnamedButtons = [];
for (const match of html.matchAll(/<button\b[^>]*>([\s\S]*?)<\/button>/g)) {
  const opening = match[0].slice(0, match[0].indexOf(">") + 1);
  const text = match[1].replace(/<[^>]*>/g, "").trim();
  if (!text && !/\baria-label=/.test(opening)) unnamedButtons.push(opening.slice(0, 60));
}
check("buttons have accessible names", unnamedButtons.length === 0, unnamedButtons.join(" | "));

const dialogs = [...html.matchAll(/<div[^>]*\brole="dialog"[^>]*>/g)].map((m) => m[0]);
const unlabelledDialogs = dialogs.filter((tag) => {
  if (/\baria-label=/.test(tag)) return false;
  const labelledBy = /\baria-labelledby="([^"]+)"/.exec(tag)?.[1];
  return !(labelledBy && ids.has(labelledBy));
});
check(
  "dialogs are modal and labelled",
  dialogs.length > 0 &&
    dialogs.every((tag) => /aria-modal="true"/.test(tag)) &&
    unlabelledDialogs.length === 0,
  `${dialogs.length} dialog(s), ${unlabelledDialogs.length} unlabelled`,
);

if (failures.length > 0) {
  console.error(`\n${failures.length} accessibility check(s) failed.`);
  process.exit(1);
}
console.log("\nAccessibility checks passed.");
