# Notes for coding agents

Süzgeç is a Tauri 2 desktop app: a Rust core in `crates/suzgec-core`, the shell in `src-tauri`, and a Svelte 5 interface in `src`. Read [CONTRIBUTING.md](CONTRIBUTING.md) for the code layout, branches, checks and release steps. This file adds only what is easy to get wrong.

## Must hold

- Feed content is untrusted. HTML reaches the database only through `sanitize::clean`, and `open_entry` in `engine.rs` cleans it again, because a restored backup or a plugin can bring its own. `Reader.svelte` is the only place that uses `{@html}`; keep it that way.
- Links open only with the schemes that `commands.rs` checks. Addresses come from strangers, so keep that check.
- Plugins get no imports, limited fuel and limited memory (`plugin.rs`). Do not give them files, network or time.
- A refresh can finish after the user has edited the feed, switched profile or restored a backup. Compare `db.generation()` and the feed (`same` in `engine.rs`) before every write that follows a download.
- `Db::read` and `Db::write` return locks. Do not hold one across an `.await`, and do not take the same one twice in one call chain.
- A backup is a foreign file. `backup.rs` compares its schema with a fresh one before using it; do not skip that.
- Never change a released file in `src/schema/`. Add a new one to `MIGRATIONS` in `db.rs`.
- Deeply nested HTML, JSON and queries must not overflow the stack. Use the limits in `depth.rs` and `text::too_deep`.
- Süzgeç contacts only the sources the user added, what those refer to, and GitHub for new versions. Do not add telemetry or other services; the website promises this.
- The core knows nothing about Tauri or the interface. Windows, tray and notifications belong in `src-tauri`.

## Tests

- Tests must not reach the internet. Use `wiremock`, and give example channels a host without a dot, such as `https://ornek/`: a real looking domain makes the icon lookup go online.
- Windows cannot delete an open file. Drop every `Db` before its profile or folder is removed.
- A hidden window gets no animation frames on macOS. Nothing needed for startup may wait only for `requestAnimationFrame`.
- `cargo test -p suzgec` and `cargo build -p suzgec` in CI must use the same features, or Tauri is compiled twice.

## Conventions

- Every text shown to the user goes in `src/lib/i18n/`, in Turkish, English and German. The compiler reports a missing translation.
- The website has a Turkish and an English version (`site/content/`). Change both, and keep facts equal to `README.md` and `README.tr.md`.
- Comments in the code are in Turkish; names and commit messages are in English. Commits follow Conventional Commits, without AI attribution or session lines.
- The Rust code is not formatted with `cargo fmt`. Follow the style around your change and do not reformat files.
- Every dependency makes the build slower. Prefer a few lines of code, turn off default features, and compare `cargo tree` before and after.
- After changing shipped dependencies, run `npm run notices` and commit the result.
- The Rust version is pinned in `rust-toolchain.toml`. Change it on its own, and fix new clippy warnings in the same commit.
- Work on `dev` or a branch from it, not on `main`: pushing `main` publishes a release. Do not push unless asked, and never create tags by hand.
