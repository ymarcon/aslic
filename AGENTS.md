# AGENTS.md

Guidance for coding agents working on this repository. User-facing docs are in French (`README.md`, `app/ui/aide.md`); code, comments and commit messages are in English.

## What this is

A Tauri 2 desktop app that keeps the accounts of a French neighbourhood association (ASL): budget, calls for payment, bank lines, supplier debts, year closing, PDF letters, XLSX export. Users are volunteer treasurers, not developers: the UI is in French, and a wrong figure is the worst possible bug.

## Layout

- `core/`: the `aslic-core` library. It holds everything that computes or writes:
  - `model.rs`: data types, and `association.toml` / `exercice.json` I/O.
  - `compta.rs`: **all accounting rules**. Every number the app shows comes from here.
  - `folder.rs`: the association folder (one sub-folder per year), year cycle (close, reopen, next).
  - `import.rs` (CSV), `suggest.rs` (assignment suggestions), `letters.rs` + `templates/*.typ` (PDF via Typst), `export.rs` (XLSX), `undo.rs` (`.historique/` snapshots).
  - `tests.rs`: the tests.
- `app/`: the Tauri shell.
  - `src/main.rs`: thin `#[tauri::command]` wrappers around `core`, returning JSON.
  - `ui/`: plain HTML/CSS/JS, **no build step, no npm, no framework**.
    - `main.js`: main screen.
    - `edit.js`: editing.
    - `settings.js`: Association page.
    - `charts.js`: SVG charts.
    - `help.js` + `aide.md`: in-app help.
    - `sort.js`: table sorting.

## Commands

```sh
cargo run -p aslic                                       # run the app
cargo test --workspace                                   # tests
cargo clippy --workspace --all-targets -- -D warnings    # must be clean (CI)
for f in app/ui/*.js; do node --check "$f"; done         # UI syntax (CI)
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
- Read-only commands must be listed in `READS` at the top of `app/ui/main.js`.

### UI

- **French** text and **dd/mm/yyyy** dates everywhere.
- The CSP (`default-src 'self'`) blocks inline handlers and inline scripts. Use delegated listeners (`addEventListener` on `$("main")` or `document`).
- Keep the plain-JS approach: no libraries, no bundler.
- When a feature changes what users see, update `app/ui/aide.md`.

### PDFs

- Layout lives in `core/templates/` (`common.typ` is prepended to each template).
- The layout follows the association's former spreadsheet documents. Fonts are embedded (Carlito, OFL), so the output is identical on every OS.

## Before committing

1. `cargo test --workspace` and `cargo clippy … -D warnings` pass.
2. The diff contains no personal data (see Privacy).
3. Commit messages: short, in English, imperative or descriptive. No co-author or tool attribution trailers.
