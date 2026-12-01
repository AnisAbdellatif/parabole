# Pre-push checklist (agents: go through this before every `git push` to `main` or a tag)

CI runs macOS, Linux and Windows. Anything you can fail locally, fail locally. Do not push on a red step.

## 1. Run the script
`./scripts/preflight.sh` (add the tag, e.g. `./scripts/preflight.sh v0.1.2`, when about to tag). Commit first: it requires a clean tree. It runs, in order:
- the five CI cargo commands (fmt, clippy and test, all `--workspace`, each with default features and `--no-default-features`);
- `scripts/check-packaging.sh` (release scripts: syntax under their shebang shell, shellcheck, executable bits, referenced files exist) and `actionlint`;
- `scripts/check-version.sh` (Cargo.toml == Cargo.lock), clean working tree, secrets grep on the diff;
- with a tag: tag == `Cargo.toml` version, HEAD message has no `[skip ci]`, tag not already on origin, green CI on HEAD.

If `ci.yml` gained a step the script doesn't run, add it to the script, not just here.

## 2. What the script cannot check: read the diff for these
Windows and Linux can't be built from the dev Mac (C dependencies such as aws-lc fail to cross-compile), so CI is the first real test of anything platform-specific.
- Every `#[cfg(target_os = ...)]` / `#[cfg(windows)]` block: does the other-platform build still compile (no unused imports/vars, no missing fallback fn)? Windows- and Linux-only clippy warnings have broken CI before.
- Tests touching files, paths or URLs must pass on Windows: no hardcoded `/tmp/...` or `/` separators in expectations (use `cfg(windows)` variants or `Path`), and drop every open DB/file handle before deleting its directory.
- New dependency: gated to the right target in `Cargo.toml`?
- New build-time tool or file (build.rs, icons, scripts): does the CI runner have it, and is it in git (`git ls-files <path>`), not only on disk?
- Release scripts and `release.yml` only run on a tag: `check-packaging.sh` is static only. A new tool installed by a script, a new runner dependency, or a changed `linuxdeploy`/`iconutil` argument needs a read-through against `release.yml`.
- **Windows-only / Linux-only code you cannot compile here** (confirmed: `cargo clippy --target x86_64-pc-windows-msvc` dies in aws-lc's C build on the Mac): for every call in a `#[cfg(windows)]`/`#[cfg(target_os = "linux")]` file, open the crate's docs.rs page for the exact version and check the signature and return type (`zip` 9: `ZipFile::name()` returns a `Result`). Then ask of every shared helper: is it used on every OS, or `cfg`-gated like the code that uses it? (`save_download` was dead code on Windows; clippy `-D warnings` fails on dead code.)
- **Byte-exact fixtures** (signed, hashed or compared by checksum): add `path -text` to `.gitattributes`. Windows checkouts convert LF to CRLF and the signature check fails.
- **A change CI will not run** (only docs, `.md`, `.gitattributes`, `graphify-out` paths): `paths-ignore` skips CI for it. Test it with `gh workflow run ci.yml --ref <branch>`.
- **Palette actions or other UI strings:** a longer title or new row changes `tests/fixtures/slint-snapshots/palette-*.png`; run `cargo test --workspace` (the snapshot test is part of it), keep titles short, or regenerate the golden on purpose.
- **Changed a `.slint` file:** the golden for every screen it draws goes stale. macOS and Linux still pass inside the 0.3% tolerance, Windows renders text slightly differently and tips over. Regenerate: `UPDATE_SNAPSHOTS=1 cargo test -p parabole --test slint_snapshots`, `git checkout` the unrelated goldens it rewrites, commit the affected ones.
- `/bin/sh` is dash on Linux runners: no arrays, `[[`, or `local` surprises in `#!/bin/sh` scripts.

## 3. Pushing and tagging rules
- Never put `[skip ci]` on a commit that will be tagged: it also skips the release run. `ci.yml` already ignores docs-only pushes via `paths-ignore`.
- Tag only a commit whose CI run is green (the script checks). A tag whose release run failed before publishing may be moved (delete the remote tag, retag a fixed commit). Never move a tag once its release is published.
- `TAP_TOKEN` (secret) lets the `tap` job in `release.yml` bump `Casks/parabole.rb` in AnisAbdellatif/homebrew-tap; it needs contents:write there.
- Changing `Cargo.toml` profiles or `Cargo.lock` invalidates the cargo cache: the first CI run after is slow (~2x). That is not a regression; compare the second run.

## 4. After pushing
- Wait for the run to finish, then read the result: `until [ "$(gh run view <id> --json status -q .status)" = completed ]; do sleep 15; done; gh run view <id> --json conclusion,jobs -q '.conclusion,(.jobs[]|[.name,.conclusion]|join(" "))'`. Don't pipe `gh run watch` into `tail`: that hides its exit code.
- Do not report "done" until every job is green. After a release run, also confirm the release has its four assets and the tap got a `parabole <version>` commit.
- On failure: `gh run view <id> --log-failed`, fix the root cause, then add the missed check to `scripts/preflight.sh` (preferred) or this list, and push again.

## 5. Release path
Betas are cut from `dev`, stables from `main`; steps in `docs/releasing.md`. Before tagging, dry-run the release (`gh workflow run release.yml --ref dev`) so build, signing and feed generation have run on that commit.

Artifacts that build green can still not work. After any change to `packaging/` or `release.yml`, dry-run the release, then download its artifacts (`gh run download <id>`) and test them:
- **`.deb`:** install in a clean `docker run --platform linux/amd64 ubuntu:22.04` (an arm64 container refuses an amd64 deb), then `ldd /opt/parabole/usr/bin/parabole | grep "not found"` must print nothing. Missing `Depends:` for host libs (libasound2, libharfbuzz0b, ...) shows up only there. Pre-release versions use `~` (`dpkg --compare-versions 0.3.0~beta.1 lt 0.3.0`; `linux.sh` asserts it).
- **`.tar.gz` and AppImage:** extract/run on a clean Linux the same way; they rely on the same host libraries.
- **Windows `setup.exe` and `.zip`:** both must be in the `windows` artifact; `AppId` in `installer.iss` never changes; the file version is `X.Y.Z.slot` with every field <= 65535. Install and update it on the Windows VM when the installer changed (`scripts/vm`).
- **macOS `.dmg`:** `stapler validate` passes (the script runs it) and `packaging/verify-macos.sh` is green; unsigned dry runs are ad-hoc signed and will not pass Gatekeeper, only a tag run with the Apple secrets does.
- **Update feed:** `feed item for <v> written` appears in the `publish` log with a platform key for each of macOS, Windows and Linux AppImage. A signature fixture test in `crates/core/src/update/verify.rs` fails CI if the embedded `PUBLIC_KEY_HEX` and the signing key ever diverge.

## Failure log
Add a row for every red CI or release run (and a checklist item if none would have caught it).

| Date | Run | What failed | Missed check |
|---|---|---|---|
| 2026-11-30 | ci 46337424065 | windows clippy: `zip::ZipFile::name()` returns a Result in zip 9 (Windows-only code) | none: Windows-only code can't compile on the Mac; check the crate's docs.rs signature for every call in a `cfg(windows)` file |
| 2026-11-30 | ci (fix commit) | windows clippy: `save_download` dead code (only non-Windows installers use it) | none: after writing per-OS modules, check each shared helper is used on every OS or `cfg`-gated |
| 2026-11-30 | ci 46338921671 | windows test: signed fixture got CRLF line endings on checkout, signature mismatch | none: byte-exact fixtures need `-text` in `.gitattributes`; add a checklist line for new fixtures that are hashed or signed |
| 2026-11-30 | (no run) | push touching only `.gitattributes`/docs skipped CI via paths-ignore | none: `ci.yml` now has `workflow_dispatch`; run `gh workflow run ci.yml --ref <branch>` to test such a change |
| 2026-11-30 | release dry run 46372894081 (found by hand) | the new `.deb` lacked `Depends:` for libs linuxdeploy leaves out (libasound2, libharfbuzz0b, ...): installed but would not start on a clean system | the ldd-in-clean-container check, now in the checklist |
| 2026-12-01 | ci 46741771548 | windows test: `player-live` snapshot 0.306% > 0.3% (golden stale after player-surface/overlay `.slint` changes; mac/linux passed within tolerance) | none: Windows text rendering can't run here; checklist item added to regenerate goldens after `.slint` changes |
