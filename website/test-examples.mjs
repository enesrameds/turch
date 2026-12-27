// Compares the outputs published on the Examples page with real runs.
// Usage: node website/test-examples.mjs   (build the compiler first)
import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const page = readFileSync(join(root, "website", "content", "examples.html"), "utf8");
const binary = join(root, "target", "debug", process.platform === "win32" ? "turch.exe" : "turch");

const decode = (html) =>
  html
    .replace(/<[^>]*>/g, "")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&amp;/g, "&");

const normalize = (text) => text.replace(/\r\n/g, "\n").trimEnd();

let checked = 0;
let skipped = 0;
const failures = [];
const directive = /\{\{example:([a-z0-9-]+)\}\}/g;
for (const match of page.matchAll(directive)) {
  const name = match[1];
  const rest = page.slice(match.index + match[0].length);
  const output = /<pre class="output"><code>([\s\S]*?)<\/code><\/pre>/.exec(rest);
  if (!output) continue;
  let expected = decode(output[1]);

  // A block may be a command transcript: "$ turch run <file> [args...]".
  let args = ["run", join(root, "examples", `${name}.turch`)];
  if (expected.trimStart().startsWith("$ ")) {
    const lines = expected.trim().split("\n");
    const command = lines.shift().replace(/^\$\s+turch\s+/, "");
    expected = lines.join("\n");
    const words = command.split(/\s+/);
    if (words[0] !== "run") {
      console.log(`skip ${name} (unsupported transcript: ${command})`);
      skipped += 1;
      continue;
    }
    args = words.map((word) => (word.startsWith("examples/") ? join(root, word) : word));
  }

  const result = spawnSync(binary, args, { encoding: "utf8" });
  const actual = normalize(result.stdout ?? "");
  if (result.status !== 0) {
    failures.push(`${name}: exited ${result.status}\n${normalize(result.stderr ?? "")}`);
  } else if (actual !== normalize(expected)) {
    failures.push(`${name}: output mismatch\n--- expected\n${normalize(expected)}\n--- actual\n${actual}`);
  } else {
    console.log(`ok   ${name}`);
  }
  checked += 1;
}

if (failures.length > 0) {
  for (const failure of failures) console.error(`FAIL ${failure}`);
  process.exit(1);
}
console.log(`\nExamples: ${checked} checked, all match the page.`);
