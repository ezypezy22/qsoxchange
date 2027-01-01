# QSOXchange: notes for Claude

A ham radio logger for desktop (Windows, macOS, Linux) and Android: Tauri 2, a Svelte 5 (runes) front end in `src/`,
Rust commands in `src-tauri/src/`, Kotlin plugins for Android. The maintainer is ezypezy22 (VK2YI).

## Checking work

- Rust: `cd src-tauri && cargo test --lib` (and `cargo clippy --lib --tests`).
- Front end: `npx svelte-check --threshold error`; JS tests with `npm test` (node --test), not `npx vitest`.
- Android builds need the Android toolchain (`npx tauri android build --apk --debug --target aarch64`).
- Say what was tested and how; a change isn't done until the tests pass.

## Conventions

- Match the surrounding code: its naming, comment density and plain-English comments.
- Contests are TOML files in `src-tauri/contests/`, built in through the `BUILTIN` list in `src-tauri/src/contest/mod.rs`.
  Each starts with a comment giving the rules' URL and a summary of them; anything the rules don't say (a Cabrillo name)
  or that isn't counted is said so there. Each new contest gets a scoring test in `src-tauri/src/contest/big_tests.rs`.
  Work from the organisers' current rules, not memory.
- Changes go in `CHANGELOG.md` under `## [Unreleased]` (Added / Fixed), crediting whoever reported or asked for it
  ("thanks to VK5IR").
- Addresses of QSOXchange's own servers are never in the source: release builds get them from GitHub secrets
  (`QSOX_STRIKES_URL`, `QSOX_TELEMETRY_URL`, in `.github/workflows/release.yml`) through `option_env!`.

## Pull requests and issues

- One PR per change, on its own branch from `main`. The maintainer merges them (squash, `--admin`).
- **Issues stay open**: write "For #N (the issue stays open)", never "Closes", "Fixes" or "Resolves #N", which close
  the issue on merge. If a merge closes one, reopen it. The maintainer closes issues.
- Commits and PR bodies end with the attribution lines the session asks for.

## Releases

Versions are **YY.M.N** from January 2027: the two-digit year, the month, and the release number in that month from 1
(27.1.1, 27.1.2, then 27.2.1). A release, when the maintainer asks for one:

1. `CHANGELOG.md`: `## [Unreleased]` becomes `## [YY.M.N] - date`, with an entry for everything merged since the last tag.
2. A new empty `## [Unreleased]` above it, for the next changes.
3. The version in `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `Cargo.lock` and `tauri.conf.json`, and the
   example version in `.github/ISSUE_TEMPLATE/bug.yml`; a PR, merged.
4. A signed tag, `git tag -s vYY.M.N -m "Version YY.M.N"`, pushed: this builds Windows, Linux, the Store MSIX and the
   Android APK onto a draft release.
5. Straight after: `gh workflow run release.yml --ref vYY.M.N -f platforms=macos` for the DMG (it isn't automatic).
   If GitHub cancels it for want of a Mac, `mac-retry.yml` reruns it; check the DMG and `latest.json` after.
6. In the release notes, a `### Thanks` section naming contributors (`git log --format=%an vPREV..vNEW`) and the people
   whose reports led to fixes. Don't assume anyone's pronouns.
7. The maintainer publishes the draft; then update the wiki (`https://github.com/ezypezy22/qsoxchange.wiki.git`).

The winget workflow fails until a first version is in winget-pkgs: that's expected.
