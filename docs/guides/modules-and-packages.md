# Modules and packages

Short version: **modules are sibling files; packages are manifests that can also supply modules.** All behavior below was verified with the current compiler.

## Modules

```turch
// main.turch
import geometry
import report

let p = geometry.point(0, 0)
print(report.describe(geometry.distance_squared(p, geometry.point(3, 4))))
```

- `import name` loads `name.turch` next to the importing file.
- Calls are qualified: `geometry.point(...)`.
- Imports are transitive: if `report.turch` imports `geometry`, `main.turch` can also use `geometry`.
- Structures and enums declared in a module are **not** visible to the importer; pass values through functions.
- Cycles are `E0240`, a missing file `E0241`, duplicate aliases `E0207`.
- A standard-library name (`math`, `string`, ...) wins over a local file with that name.

Known runtime limitation: a module function cannot call another top-level function, even one in its own module. Keep each module function self-contained, or orchestrate from the entry file.

## Packages

A directory with `turch.pkg` is a package.

```text
name = app
version = 0.1.0
dependency helper = ../helper ^1.0
```

```sh
turch deps          # resolve, write turch.lock
turch deps --check  # verify recorded hashes
```

- A dependency is importable by name: `import helper` loads
  `<helper>/helper.turch` (the package name must equal the module name).
- Constraints (`^`, `~`, `=`, `>=`, `>`, `<=`, `<`) are checked against the dependency's manifest version; a mismatch is an error that names both versions.
- `turch add <name> <path> [constraint]` and `turch remove <name>` edit the manifest and refresh the lock.
- The dependency name is the import name and must be a valid TURCH identifier. `turch add my-lib ../lib` is accepted, but `import my-lib` cannot parse (it reads as `import my`); use `my_lib`. The module file must also be `<dependency dir>/<name>.turch`.
- Paths in the lock are absolute, so regenerate it per machine; do not share it.
- Known limitation: mutual dependency cycles (`app -> a -> b -> a`) are currently accepted and resolved, while a package depending on itself is rejected. Verify a graph before relying on it.
- `deps --check` verifies the entries already in the lock; it does **not** notice a dependency newly added to the manifest. Run `turch deps` after editing the manifest.

## Workspaces

```text
name = workspace
version = 0.1.0
member app = packages/app
member lib = packages/lib
```

`turch deps` at the workspace root resolves every member into one lock file. Constraints declared by the root and by each member are all checked against each resolved package.

Known limitation: a member's source files resolve imports from the nearest `turch.pkg` (their own), so dependencies declared only at the workspace root are not visible to member imports.

## Related

- [Project structure](project-structure.md)
- [Your first project](first-project.md)
- [Advanced: generics and traits](advanced-generics-traits.md)
- [Troubleshooting](troubleshooting.md)
