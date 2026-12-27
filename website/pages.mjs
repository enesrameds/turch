export const pages = [
  {
    id: "home",
    file: "index.html",
    title: "TURCH — One language. Every possibility.",
    nav: "Home",
    group: "Start",
    description:
      "A statically typed, general-purpose programming language in active development. The current source tree is 0.2.0-beta (prepared, not published; last published release is 0.1.0-beta): a tested interpreter written in Rust.",
    home: true,
  },
  {
    id: "getting-started",
    file: "getting-started.html",
    title: "Getting Started",
    nav: "Getting Started",
    group: "Start",
    description:
      "Build TURCH from source, run the CLI, and write your first program.",
  },
  {
    id: "language-tour",
    file: "language-tour.html",
    title: "Language Tour",
    nav: "Language Tour",
    group: "Language",
    description:
      "A practical tour of the language that exists in TURCH 0.2.0-beta.",
  },
  {
    id: "language-reference",
    file: "language-reference.html",
    title: "Language Reference",
    nav: "Language Reference",
    group: "Language",
    description:
      "The complete implemented grammar, type rules, semantics, and diagnostic codes for TURCH 0.2.0-beta.",
  },
  {
    id: "examples",
    file: "examples.html",
    title: "Examples",
    nav: "Examples",
    group: "Language",
    description:
      "Complete, executable TURCH programs with their actual output.",
  },
  {
    id: "compiler-architecture",
    file: "compiler-architecture.html",
    title: "Compiler Architecture",
    nav: "Compiler Architecture",
    group: "Toolchain",
    description:
      "How the lexer, parser, semantic checker, and interpreter fit together.",
  },
  {
    id: "cli",
    file: "cli.html",
    title: "CLI Reference",
    nav: "CLI Reference",
    group: "Toolchain",
    description:
      "Commands, arguments, exit codes, and output behavior for the turch command.",
  },
  {
    id: "roadmap",
    file: "roadmap.html",
    title: "Roadmap",
    nav: "Roadmap",
    group: "Project",
    description:
      "What is implemented, what is planned, and what remains research.",
  },
  {
    id: "contributing",
    file: "contributing.html",
    title: "Contributing",
    nav: "Contributing",
    group: "Project",
    description:
      "Project layout, development setup, testing rules, and contribution guidelines.",
  },
  {
    id: "changelog",
    file: "changelog.html",
    title: "Changelog",
    nav: "Changelog",
    group: "Project",
    description:
      "Version history, breaking changes, known issues, and limitations.",
  },
];

export const groups = ["Start", "Language", "Toolchain", "Project"];

export const topNavigation = [
  { label: "Try", href: "#home--try" },
  { label: "Docs", href: "#getting-started" },
  { label: "Reference", href: "#language-reference" },
  { label: "Examples", href: "#examples" },
  { label: "Roadmap", href: "#roadmap" },
  { label: "Changelog", href: "#changelog" },
];
