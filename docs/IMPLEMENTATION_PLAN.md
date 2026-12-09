# Implementation plan

Status key: **Done** = in this repository with tests. **Next** = designed, not built yet.

## Phase 0. Foundations (Done)

| Step | Result |
|---|---|
| Read GlobalBoost-Y 25.x chain parameters, mining RPCs and paper wallet formats | `docs/ARCHITECTURE.md` section 5, `crates/bsty-chain` |
| Workspace layout: one crate per concern, Tauri app on top | `Cargo.toml`, `crates/*`, `src-tauri` |
| Independent reference encoder for test vectors | `tools/gen_vectors.py` (reproduces Bitcoin's published vectors, then re-encodes with GlobalBoost prefixes) |
| Design tokens with measured contrast; Atkinson Hyperlegible bundled | `src/styles/tokens.css`, `docs/UI_COMPONENTS.md` |

## Phase 1. Wallet core on GlobalBoost Core (Done)

1. **Connection**: local node (cookie), remote node (user/password, Tor), bundled node (start/stop, pruning, Tor proxy). Chain check on connect. *Accept*: wrong network refused with a clear message; onion URL without Tor refused.
2. **Wallets**: list, open, create (standard with password, watch-only, hardware via external signer), encrypt, back up, unlock/lock with timeout.
3. **Receive**: four address types, label, amount, QR with `globalboost:` URI, grouped display.
4. **Coins**: UTXO table, labels, freeze/unfreeze (persistent `lockunspent`), filters.
5. **Send**: multiple recipients, send-all, fee presets/custom, coin control, payment-link parsing.
6. **Transaction editor**: decode/analyze, ownership and change marking, warnings, sign, combine, update, save `.psbt`, BBQr QR, broadcast with `testmempoolaccept` first, RBF fee bump.
7. **Labels**: BIP-329 import/export, address labels mirrored into Core.

## Phase 2. Privacy (Done)

1. Arti-based built-in Tor with SOCKS bridge; external proxy mode; no fallback to direct.
2. UI cannot open network connections (CSP); every request goes through Rust.
3. Tor status in the top bar and Settings; bootstrap progress events.

## Phase 3. Multisig and hardware (Done, with Next items)

* Done: M-of-N wizard (wsh, sh-wsh, Taproot sortedmulti_a), xpub/Zpub/Ypub normalisation, fingerprint/path validation, first-address check, set-up file export, watch-only wallet import, PSBT round trips (file, QR, combine).
* Next:
  1. **HWI direct**: optional bundled HWI so the app can enumerate devices and request address display without configuring `-signer` in Core.
  2. **QR scanning**: camera input (jsQR, Apache-2.0) to read BBQr and UR from air-gapped signers.
  3. **BSMS** (BIP-129) coordinator flow for multisig set-up.
  4. **GlobalBoost device apps**: work with device makers so addresses and amounts display as BSTY.

## Phase 4. GlobalBoost modules (Done, with Next items)

| Module | Done | Next |
|---|---|---|
| Ordinals | Wallet inscriptions, auto-freeze, gallery with filters, detail with owner/satpoint/sat/history, sealed viewer (`ordcontent://` + sandbox), live mempool with projected blocks and fees, inscription transfer planner with padding and double sat-flow check | WebSocket push (`/api/v1/ws`) instead of polling; PSBT sell offers (SIGHASH_SINGLE\|ANYONECANPAY) with buyer-side verification; collections and parent/child browsing; inscribing from the wallet (commit/reveal) |
| Paper wallet | Single, print (3 per page), BIP38, bulk CSV, brain (with strength gate), vanity combine, Shamir split/rebuild, key details with 0.16/0.17 formats | Read BSTY Paper Wallet split shares (secrets.js format); EC-multiply BIP38 decrypt; print layout matching paperwallet.globalboost.ai artwork |
| Private AI Studio | Local discovery, streaming chat, blind compare, loopback guard, opt-in SearxNG search, full Studio in an isolated window | Document chat over wallet-free local files; GlobalBoost-1 and GlobalBoost Builder model presets once published |
| Mining | Solo via Core 25.1 RPC, pool via bundled bsty-miner, live stats, stops with the window | Idle-only mining; per-thread stats (`s` console command via a pipe); `--bench-sweep` helper |

## Phase 5. Hardening and release (Next)

1. **Label and settings encryption** with an optional app password (Argon2id + XChaCha20-Poly1305), so labels at rest are private even without disk encryption.
2. **Reproducible builds** in GitHub Actions for Windows (MSI/NSIS), macOS (universal DMG, notarised) and Linux (AppImage, deb); SHA-256 sums signed with the GlobalBoost release key.
3. **Updater**: Tauri updater with signature verification, opt-in, through Tor when on.
4. **Sidecars**: fetch `bsty-miner` and `globalboostd` release artifacts in CI, verify hashes, place under `src-tauri/binaries/` and enable `tauri.sidecars.conf.json`.
5. **Translations**: the paper wallet already supports 11 languages; extract UI strings into message catalogs.
6. **External audit** of `bsty-ordinals::transfer`, the PSBT flow and the custom URI schemes before a 1.0 release.
7. `freezePrototype`: re-enable once every UI dependency tolerates a frozen `Object.prototype`.

## Phase 6. Light-client back end (Next, optional)

For users who cannot run a node: a native keystore (BIP-39 seed, descriptor wallet in Rust, encrypted at rest) plus a server back end:

1. Add GlobalBoost to ElectrumX (`coins.py` entry with yescrypt header hash and the parameters in ARCHITECTURE.md) or to Electrs/Fulcrum, and run public servers on clearnet and onion.
2. Implement `Backend::Electrum` (TLS + Tor) with header verification, address subscription and fee estimates.
3. Keep the PSBT editor, labels and coin control unchanged: they already work on PSBTs.

## Milestones

| Milestone | Contents | Exit criteria |
|---|---|---|
| M1 Alpha (this repo) | Phases 0 to 4 Done items | All unit tests pass; UI audited with axe (0 violations, both themes); regtest test and a UI send flow verified against GlobalBoost Core 25.1.0 (done) |
| M2 Beta | HWI direct, QR scanning, WebSocket mempool, signed builds | Community testnet campaign; hardware wallet matrix tested (Coldcard, Trezor, Ledger, Jade, Passport) |
| M3 1.0 | Encryption at rest, updater, translations, audit fixes | External audit closed; release notes; support docs on globalboost.ai |
