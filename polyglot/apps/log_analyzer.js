// Log analyzer: JavaScript does file I/O and tokenizing, TURCH aggregates.
//
//   LOG_FILE=sample.log turch polyglot run polyglot/apps/log_analyzer.js
//
// Demonstrates host values flowing into TURCH, a TURCH map and loop, and the
// aggregated TURCH bindings flowing back into JavaScript.

import { readFileSync, writeFileSync } from "node:fs";

const path = process.env.LOG_FILE ?? "sample.log";
const content = readFileSync(path, "utf8");
const lines = content.split("\n").filter((line) => line.length > 0);
// Each line is `date time LEVEL message`.
const levels = lines.map((line) => line.split(" ")[2] ?? "UNKNOWN");
const messages = lines.length;

// @turch
let counts = Map["INFO": 0, "WARN": 0, "ERROR": 0]
let other = 0
for level in levels {
    if level == "INFO" {
        counts["INFO"] = counts["INFO"] + 1
    } else if level == "WARN" {
        counts["WARN"] = counts["WARN"] + 1
    } else if level == "ERROR" {
        counts["ERROR"] = counts["ERROR"] + 1
    } else {
        other = other + 1
    }
}
// @endturch

const report = [
    `INFO: ${counts.INFO}`,
    `WARN: ${counts.WARN}`,
    `ERROR: ${counts.ERROR}`,
    `other: ${other}`,
    `total: ${messages}`,
].join("\n");
console.log(report);
writeFileSync(`${path}.report.txt`, report + "\n");
