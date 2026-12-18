# AGENTS.md

Guidance for coding agents working on this repository. User-facing docs are in French (`README.md`, `app/ui/public/aide.md`); code, comments and commit messages are in English.

## What this is

A Tauri 2 desktop app that keeps the accounts of a French neighbourhood association (ASL): budget, calls for payment, bank lines, supplier debts, year closing, PDF letters, XLSX export. Users are volunteer treasurers, not developers: the UI is in French, and a wrong figure is the worst possible bug.

## Layout

- `core/`: the `compta-asl-core` library. It holds everything that computes or writes:
  - `model.rs`: data types, and `association.toml` / `exercice.json` I/O.
  - `compta.rs`: **all accounting rules**. Every number the app shows comes from here.
  - `folder.rs`: the association folder (one sub-folder per year), year cycle (close, reopen, next).
  - `import.rs` (CSV), `suggest.rs` (assignment suggestions), `letters.rs` + `templates/*.typ` (PDF via Typst), `export.rs` (XLSX), `undo.rs` (`.historique/` snapshots).
  - `tests.rs`: the tests.
- `app/`: the Tauri shell.
  - `src/main.rs`: thin `#[tauri::command]` wrappers around `core`, returning JSON.
  - `ui/`: Vue 3 + Quasar (TypeScript, Quasar CLI with Vite, Pinia, vue-router in hash mode). Built to `ui/dist/spa`, which Tauri loads.
    - `src/layouts/MainLayout.vue`: toolbar (undo, documents, help, open) and the left drawer (year selector, year pages, association pages).
    - `src/layouts/YearLayout.vue`: loads the year's summary when `/:year/...` changes; shows the control figure. `AssocLayout.vue`: the year's rules being edited.
    - `src/pages/`: one page per drawer item; `src/components/`: dialogs (bank line, debt, transfer), date input, SVG charts (no chart library).
    - `src/stores/accounts.ts`: folder, years, summary, undo; `write()` runs a command that changes files, then reloads. `src/stores/rules.ts`: association rules.
    - `src/api.ts` (`read`), `src/write.ts` (`run`, `confirm`), `src/format.ts` (money, dates), `src/table.ts` (QTable columns).
    - `public/aide.md`: in-app help.

## Commands

```sh
cd app/ui && npm install                                 # once
cd app && cargo tauri dev                                # run the app (UI hot reload)
cargo test --workspace                                   # tests
cargo clippy --workspace --all-targets -- -D warnings    # must be clean (CI); needs app/ui/dist/spa (npm run build)
cd app/ui && npm run check && npm run build              # UI type check and build (CI)
make patch|minor|major                                   # bump version, commit, tag
```

The code does not follow `rustfmt` defaults (long lines on purpose). Do not reformat files wholesale.

## Rules

### Privacy: the repository is public

- **Never commit `data/`** (git-ignored). It holds real accounts and fixtures.
- **Never put personal data** in code, tests, comments, docs or commit messages. That means names, addresses, IBANs, the association's name or town, and provider names. Tests use made-up members (`small_2026()` etc.).
- Tests that read real accounts take `data/asl/` when it exists and return early otherwise. Keep it that way: CI has no data.

### Accounting

- Money is `rust_decimal::Decimal`, never floats, in Rust. Shares are split with `compta::allocate` so that the parts add up to the total, to the cent.
- New rules go in `compta.rs` with a test. The UI must not compute figures; it displays what the commands return.
- The control figure (bank − owner balances − debts) must stay constant through a year. A change that moves it is a bug unless it is the point of the change.
- Each year has its own rules (`<year>/association.toml`). A closed year is read-only; reopening must keep following years consistent.

### Commands that change files

- Wrap them with `act(dir, "<French label>", |f| …)` in `main.rs`, so that « Annuler » can undo them.
- In the UI, call them through `useAccounts().write()` (or `run()` in `src/write.ts`), which refreshes the summary and the undo button. Read-only commands use `read()` from `src/api.ts`.

### UI

- **French** text and **dd/mm/yyyy** dates everywhere.
- Use Quasar components (QTable, QDialog, Notify…) rather than hand-made widgets. Editing forms open in dialogs (`src/components/*Dialog.vue`).
- The CSP in `app/tauri.conf.json` blocks inline scripts and remote resources: everything (fonts, icons) is bundled.
- Do not add libraries for what a few lines do (charts and the help's Markdown reader are hand-written).
- When a feature changes what users see, update `app/ui/public/aide.md`.

### PDFs

- Layout lives in `core/templates/` (`common.typ` is prepended to each template).
- The layout follows the association's former spreadsheet documents. Fonts are embedded (Carlito, OFL), so the output is identical on every OS.

## Before committing

1. `cargo test --workspace` and `cargo clippy … -D warnings` pass.
2. The diff contains no personal data (see Privacy).
3. Commit messages: short, in English, imperative or descriptive. No co-author or tool attribution trailers.
