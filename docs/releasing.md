# Releasing
`main` is stable. `dev` is the integration branch: feature branches merge into `dev`, and `dev` merges into `main` for a release. CI runs on pushes and pull requests to both.

A release is a tag `v<semver>`. A pre-release part (`0.3.0-beta.1`) makes it a beta; anything else is stable. The tag's commit must be on `dev` (beta) or `main` (stable), and the tag must equal `Cargo.toml` and `Cargo.lock`.

The `plan` job of `.github/workflows/release.yml` checks that first. Then macOS, Windows and Linux build, and `publish` signs the artifacts, creates the GitHub release and updates the update feed. Running the workflow by hand on a branch (`gh workflow run release.yml --ref dev`) is a dry run: it builds and builds the feed item (signed with a throwaway key if the secret is unavailable), and publishes nothing.

## Cutting a release
1. Put the notes under `## Unreleased` in `CHANGELOG.md`.
2. `scripts/set-version.sh 0.3.0-beta.1` on `dev` (a stable: `0.3.0` on `main` after merging `dev`, from code that already shipped as a beta). Commit `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`.
3. `./scripts/preflight.sh`, push, wait for green CI on that commit.
4. Dry run: `gh workflow run release.yml --ref dev`; wait for green.
5. Tag that commit and push the tag: `git tag v0.3.0-beta.1 && git push origin v0.3.0-beta.1`. Watch the run to the end.

## What each destination does with a beta
- **GitHub release:** marked pre-release, never "latest".
- **Update feed:** `https://anisabdellatif.github.io/parabole/updates/beta.json` gets every release; `stable.json` only stables. A stable therefore also reaches beta users once it is newer than their beta.
- **Homebrew cask:** stables only.

## Auto-update
- The app checks its channel's feed on launch (silently) and via the command palette: *Check for updates*, *Install update*, *Switch to beta or stable updates*. Default channel = the installed build's own (a pre-release version is beta). Switching to stable never downgrades: it waits for a stable newer than the installed version.
- The feed item names one asset per platform (`macos-aarch64`, `windows-x86_64`, `linux-x86_64`) with an ed25519 signature over the file's bytes. The app downloads, verifies against `PUBLIC_KEY_HEX` in `crates/core/src/update/mod.rs`, then replaces itself: macOS swaps `Parabole.app` from the dmg, Windows renames the running files aside (`*.old`, deleted on next start) and extracts the zip, Linux replaces the `$APPIMAGE` file. Anything else (dev builds, distro or Flatpak installs) saves the file to Downloads.
- Asset URLs must start with `https://github.com/AnisAbdellatif/parabole/releases/download/`; the app refuses others.
- **Signing key:** private key in repo secret `UPDATE_SIGNING_KEY` (PEM). Keep an offline copy: losing it means installed apps can never verify another update. Rotating needs a bridge release signed with the old key that ships the new `PUBLIC_KEY_HEX`.
- `crates/core/src/update/fixtures/payload.*` is signed by the real key; `verify.rs` tests it, so a mismatched key fails CI.
- The feed carries one item per channel (the latest). Re-running an old tag's publish would roll the feed back; the app never downgrades, it just stops offering.
- Pull a bad release: remove its item by committing the previous good item to `gh-pages` (`updates/<channel>.json`), then ship a fixed higher version. Clients already updated stay on it.

## When a tag fails
A release runs the tag's own workflow, so a failed tag cannot be fixed in place. Never move or replace a published version. Re-run the failed jobs of the tag's run if the cause was transient (`publish` keeps assets already on the release and fails if bytes differ); otherwise fix forward with the next beta. If nothing was published anywhere, the tag and its GitHub release may be deleted. Log the failure in `docs/pre-push-checklist.md`.

## One-time setup
- Secret `UPDATE_SIGNING_KEY`.
- GitHub Pages: source = branch `gh-pages`, root. The first tag run creates the branch.
- Tag ruleset on `v*` (maintainers only), and branch `dev`.
- `TAP_TOKEN` secret for the Homebrew job (already used).
