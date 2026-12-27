import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const code = fs.readFileSync(path.join(root, "website", "assets", "turch-demo.js"), "utf8");
const sandbox = {};
vm.createContext(sandbox);
vm.runInContext(code, sandbox);
const run = sandbox.TURCH_DEMO.run;

const cases = [
  {
    name: "hello",
    source: 'print("Hello from the demo")',
    output: "Hello from the demo\n",
  },
  {
    name: "arithmetic",
    source: [
      "print(2 + 3 * 4)",
      "print((2 + 3) * 4)",
      "print(17 % 5)",
      "print(2.5 * 4.0)",
    ].join("\n"),
    output: "14\n20\n2\n10.0\n",
  },
  {
    name: "variables and scope",
    source: [
      "let message = \"outer\"",
      "if true {",
      "    let message = \"inner\"",
      "    print(message)",
      "}",
      "print(message)",
    ].join("\n"),
    output: "inner\nouter\n",
  },
  {
    name: "conditions",
    source: [
      "let age = 17",
      "if age >= 18 {",
      "    print(\"adult\")",
      "} else if age >= 13 {",
      "    print(\"teenager\")",
      "} else {",
      "    print(\"child\")",
      "}",
    ].join("\n"),
    output: "teenager\n",
  },
  {
    name: "loops",
    source: [
      "let total = 0",
      "for n in 1..6 {",
      "    if n == 2 { continue }",
      "    if n == 5 { break }",
      "    total = total + n",
      "}",
      "print(total)",
    ].join("\n"),
    output: "8\n",
  },
  {
    name: "functions and recursion",
    source: [
      "fn factorial(n: Int) -> Int {",
      "    if n <= 1 { return 1 }",
      "    return n * factorial(n - 1)",
      "}",
      "print(factorial(6))",
    ].join("\n"),
    output: "720\n",
  },
];

let failures = 0;
for (const testCase of cases) {
  const result = run(testCase.source);
  if (result.error || result.output !== testCase.output) {
    failures += 1;
    console.error("FAIL", testCase.name, JSON.stringify(result));
  } else {
    console.log("ok  ", testCase.name);
  }
}

const bad = run('print(missing)');
if (!bad.error || !bad.error.includes("demo.turch:1:7")) {
  failures += 1;
  console.error("FAIL error location", JSON.stringify(bad));
} else {
  console.log("ok   error location");
}

if (failures > 0) process.exitCode = 1;
else console.log("Browser demo: all checks passed");
