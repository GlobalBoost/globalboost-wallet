# Releasing GlobalBoost Wallet

Two GitHub Actions workflows live in `.github/workflows/`.

| Workflow | Runs when | What it does |
|---|---|---|
| `ci.yml` | every pull request, every push to `main` | formatting, Clippy and tests on Linux, Windows and macOS; a build with the minimum Rust version; TypeScript typecheck, tests and build; the axe-core accessibility audit; the full wallet flow against GlobalBoost Core in regtest |
| `release.yml` | a pushed version tag, **Run workflow** by hand, or a pull request that changes the packaging setup | installers for Windows, macOS and Linux, `SHA256SUMS.txt`, and (for tags only) a draft GitHub release |

## Cutting a release

1. Make sure CI is green on `main`.
2. Set the same version in all three places, for example `0.2.0`:
   * `package.json` (`"version"`), then run `npm install` so `package-lock.json` follows
   * `Cargo.toml` (`[workspace.package] version`), then run `cargo check` so `Cargo.lock` follows
   * `src-tauri/tauri.conf.json` (`"version"`)
3. Commit (through a pull request) and merge.
4. Tag the merge commit and push the tag:

   ```sh
   git checkout main && git pull
   git tag -a v0.2.0 -m "GlobalBoost Wallet 0.2.0"
   git push origin v0.2.0
   ```

   A tag with a hyphen, such as `v0.2.0-beta.1`, becomes a pre-release.
5. Wait for **Actions > Release** to finish. Windows and Linux take about 10 minutes and
   macOS about 16, plus any wait for a free GitHub runner. It refuses to build if the tag and
   the three version numbers disagree.
6. Open **Releases**. The new release is a **draft**, visible only to maintainers. Check the
   notes, download one installer per system and try it, then press **Publish release**.

To build installers without releasing anything, open **Actions > Release > Run workflow**.
The installers and checksums appear as a downloadable artifact on the run page.

## What gets built

| System | Files | Built on |
|---|---|---|
| Windows 10/11 x64 | NSIS `*-setup.exe`, `*.msi` | `windows-latest` |
| macOS, Apple silicon and Intel | universal `*.dmg` | `macos-latest` |
| Linux x64 | `*.deb`, `*.rpm`, `*.AppImage` (glibc 2.39+) | `ubuntu-24.04` |

Every release also carries `SHA256SUMS.txt`. File names use dashes instead of spaces so they
match the release assets exactly.

## Code signing (optional, recommended before a wide launch)

Without signing the installers work, but Windows SmartScreen and macOS Gatekeeper warn on
first launch. The release notes tell users how to get past the warning.

**macOS.** Add these repository secrets (**Settings > Secrets and variables > Actions**) and the
next release is signed with your Apple Developer ID and notarized:

| Secret | Value |
|---|---|
| `APPLE_CERTIFICATE` | the Developer ID Application certificate exported as `.p12`, base64 encoded |
| `APPLE_CERTIFICATE_PASSWORD` | the password of that `.p12` |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: GlobalBoost (TEAMID)` |
| `APPLE_ID` | Apple ID email used for notarization |
| `APPLE_PASSWORD` | an app-specific password for that Apple ID |
| `APPLE_TEAM_ID` | your 10-character team ID |

Without `APPLE_CERTIFICATE` the app is ad-hoc signed, which lets it run on Apple silicon after
the user approves it once.

**Windows.** Signing needs a code-signing certificate (an EV certificate or Azure Trusted
Signing). Once you have one, add a signing step before **Collect installers** in
`release.yml`, following Tauri's Windows signing guide.

## Bundling bsty-miner and globalboostd

Releases do not bundle the helper programs yet, so pool mining asks users to install
bsty-miner and the built-in node option is unavailable. To bundle them, add a step before
**Build installers** that downloads the matching release binaries, checks their SHA-256 sums
and signatures, and copies them into `src-tauri/binaries/` as described in
[`src-tauri/binaries/README.md`](../src-tauri/binaries/README.md). Then add
`--config src-tauri/tauri.sidecars.conf.json` to the build arguments.

## When a job fails

* **"The job was not acquired by Runner"**: GitHub had no free macOS runner. Nothing is wrong
  with the code. Open the run and choose **Re-run failed jobs**.
* **"Found version mismatched Tauri packages"**: after updating Rust dependencies, move
  `@tauri-apps/api`, `@tauri-apps/cli` and `@tauri-apps/plugin-dialog` in `package.json` to the
  same major.minor versions as `tauri` and `tauri-plugin-dialog` in `Cargo.lock`.
* A Clippy failure after a Rust update usually means a new lint. Fix the code rather than
  turning the lint off, unless the lint is wrong for this code (then add an `#[allow]` with
  a comment saying why).

## Keeping CI current

* The regtest job builds GlobalBoost Core from the tag in `CORE_REF` (now `v25.1.0`) and caches
  the binaries, so only the first run after a change pays the few minutes the build takes. Bump `CORE_REF`
  to test a new Core release.
* The minimum Rust version job reads `rust-version` from `Cargo.toml`. Raise it there when a
  dependency update needs a newer Rust.
