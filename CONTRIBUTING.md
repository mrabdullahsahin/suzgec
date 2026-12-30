# Contributing

Bug reports, ideas, translations and code are welcome, in English or Turkish. For anything larger than a small fix, open an issue first so we can agree on the approach.

## Branches

| Branch | Purpose |
| --- | --- |
| `main` | Released code. Pushing here publishes a new version. |
| `dev` | The next version. Pull requests go here. |
| `feature/…`, `fix/…` | One change each, branched from `dev`. |

Commit messages use [Conventional Commits](https://www.conventionalcommits.org), in English: `feat(core): read podcast chapters`. Comments in the code are in Turkish; if you do not speak it, write them in English.

## Setup

You need Node 22, [rustup](https://rustup.rs), which installs the Rust version in `rust-toolchain.toml`, and [Tauri's system dependencies](https://v2.tauri.app/start/prerequisites/). On Ubuntu, `scripts/linux-deps.sh` installs the last.

```sh
npm ci
npm run dev
```

## Code layout

| Path | Contents |
| --- | --- |
| `crates/suzgec-core/` | Everything that does not need a window |
| `…/src/engine.rs`, `net.rs`, `feed.rs` | Refreshing: downloading, reading and storing feeds |
| `…/src/sanitize.rs`, `readable.rs` | Cleaning HTML, and finding the article in a page |
| `…/src/query/` | The query language, from text to SQL |
| `…/src/scrape.rs` | Feeds made from pages and JSON |
| `…/src/db.rs`, `store.rs`, `schema/` | SQLite |
| `…/src/backup.rs`, `profile.rs` | Backups and profiles |
| `…/src/plugin.rs` | WebAssembly plugins, isolated from the computer |
| `src-tauri/` | Window, tray, notifications, file dialogs, updates |
| `src/` | Interface (Svelte, TypeScript) |
| `src/lib/i18n/` | Turkish, English and German texts |
| `site/` | Website, in Turkish and English |
| `e2e/` | End-to-end tests and sample sources |
| `examples/plugin/` | A sample plugin |

One rule keeps users safe: everything that comes from a feed, page, backup or plugin is untrusted, and its HTML goes through `sanitize::clean`.

## Checks

```sh
make check
```

`make` lists the other commands. Without `make`, for example on Windows, run the steps directly:

```sh
npm run check && npm test && npm run test:scripts
npm run build:ui
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --features tauri/custom-protocol
```

The end-to-end tests drive the built app. They run on Linux and need `cargo install tauri-driver` and `webkit2gtk-driver`:

```sh
npm run build:ui && cargo build -p suzgec --features tauri/custom-protocol
scripts/headless.sh npm run test:e2e
```

## Releasing

See [docs/YAYIN.md](docs/YAYIN.md) (Turkish). In short: set the version with `make version V=1.1.0`, describe it in `CHANGELOG.md`, run `make notices` if dependencies changed, and bring `dev` into `main`. The *Release* workflow does the rest.

## License of contributions

By sending a contribution you confirm that you wrote it or may submit it, you license it under the project's [license](LICENSE.md), and you allow Abdullah Sahin to also release it under other terms as part of Süzgeç.
