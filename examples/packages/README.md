# Multi-package example

Two local packages: `app` depends on `helper` by path.

```text
packages/
├── app/
│   ├── turch.pkg        name = app; dependency helper = ../helper ^1.0
│   └── main.turch       import helper
└── helper/
    ├── turch.pkg        name = helper; version = 1.0.0
    └── helper.turch     greet(), double()
```

Run from `app/`:

```sh
cd examples/packages/app
turch run main.turch
turch deps          # writes turch.lock
turch deps --check
```

The import name must match the package name, and the module file must be
`<package>/<module>.turch` (`helper/helper.turch`).
