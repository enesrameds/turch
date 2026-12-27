// Checks relative links in docs/guides/*.md, ignoring code spans and blocks.
// Usage: node website/test-guides.mjs
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const guides = join(root, "docs", "guides");

let checked = 0;
const broken = [];
for (const name of readdirSync(guides).filter((entry) => entry.endsWith(".md"))) {
  const path = join(guides, name);
  // Drop fenced blocks, then inline code spans, then look for links.
  const text = readFileSync(path, "utf8")
    .replace(/^```[\s\S]*?^```/gm, "")
    .replace(/`[^`\n]*`/g, "");
  for (const match of text.matchAll(/\[[^\]]*\]\(([^)\s]+)\)/g)) {
    const target = match[1];
    if (/^[a-z]+:/i.test(target) || target.startsWith("#")) continue;
    const filePart = target.split("#")[0];
    if (filePart === "") continue;
    checked += 1;
    if (!existsSync(resolve(guides, filePart))) {
      broken.push(`${name} -> ${target}`);
    }
  }
}

if (broken.length > 0) {
  for (const entry of broken) console.error(`FAIL ${entry}`);
  process.exit(1);
}
console.log(`Guides: ${checked} relative links checked, all resolve.`);
