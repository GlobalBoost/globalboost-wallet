# Testing

## What runs today

| Suite | Command | Count | Covers |
|---|---|---|---|
| Rust unit tests | `cargo test --workspace` | 79 | Chain parameters and block rewards matching Core (347 BSTY, then 50 halving), addresses (all types, typos, wrong network, Bitcoin rejected), WIF incl. 0.16/0.17, amounts, URIs, xpub/SLIP-132, RPC client against a local HTTP server (cookie auth, wallet routing, error mapping, coin-control request body), miner log parser and supervisor (fake miner process), SOCKS5 bridge, Ordpool types and content allow-list, sat-flow, inscription transfer planner, AI endpoint guard and SSE streaming, settings, BIP-329 labels, multisig descriptors and set-up file, PSBT text forms, Boostr room links (shared vectors; nothing but a clean name can change the link), built-in node arguments (prune, Tor proxy, rebuild, own RPC port per network) and friendly messages for a node that exits, miner earnings estimate and solo miner states |
| Regtest integration | `GBW_REGTEST_DATADIR=… cargo test -p bsty-rpc --test regtest -- --nocapture` | 1 (long) | Real GlobalBoost Core: descriptor wallet with password, every address type parsed and matched to the node's scriptPubKey, yescrypt mining to maturity, coin-controlled PSBT, decode/analyze, locked-wallet error -13, sign, finalize, testmempoolaccept, broadcast, freeze with lockunspent, built-in miner RPC, watch-only 2-of-3 multisig import |
| Built-in node | `GBW_GLOBALBOOSTD=/path/to/globalboostd cargo test -p bsty-node --test managed -- --nocapture` | 1 (long) | The real node the app bundles, on regtest: start, wait until ready, a second manager adopts the running node, a password-locked wallet mines with the built-in miner (`setgenerate`), clean stop, a node stopped behind the wallet's back is reported with a friendly message, restart |
| Node and miner binaries | `tools/sidecars/smoke-test.sh <folder> <target>` | per platform | The exact `globalboostd` and `bsty-miner` that go into the installers: both start, the miner's known-answer self-test passes for the processor's code path, and the node mines regtest blocks with its built-in miner |
| TypeScript unit and component tests | `npm test` | 72 | Address codec vs. the Rust vectors and BIP-86, key derivation (key 1 → `YAhiNWqo…`), WIF formats, brain wallet, vanity combination, **published BIP38 vectors**, Shamir split/rebuild and typo detection, BBQr, amount parsing, tooltips with `aria-describedby`, tab keyboard handling, grouped addresses, theme toggle, text scaling, dialog initial focus, Boostr room names (shared vectors with Rust, random private rooms) and the Boostr flows in the full app: the Receive, Send and History buttons open `boostr.live/join/<address>`, free-form names, the explanation shown before anything opens, locked wallet, "open straight away", turned off in Settings, and the built-in node and miner: Node and Miner in the menu and on Overview, node details, stopping and starting with a "Starting node" pill and automatic reconnect, disk space choice, the first-launch welcome, solo mining to a wallet address with earnings and log while the wallet stays locked, "Another address" validation, pool mining with an address from the wallet |
| Accessibility audit | `python3 tools/e2e/a11y_audit.py` | 38 page checks | axe-core WCAG 2.0/2.1/2.2 A+AA on all 16 screens, Miner in pool mode, the Boostr dialog and the first-launch welcome in dark and light mode (mock backend); also fails on uncaught script errors |
| Screenshot tour | `python3 tools/e2e/screenshots.py '<targets>'` | n/a | Visual review in dark, light, maximum contrast and 150% text |

Every suite above except the screenshot tour runs automatically on each pull request in
GitHub Actions (`.github/workflows/ci.yml`), together with `cargo fmt --check`, Clippy with
warnings as errors on Linux, Windows and macOS, and a build with the minimum Rust version.
The regtest job builds GlobalBoost Core 25.1.0 from source once and caches it, then also
runs the built-in node test and the miner self-test. The node and miner binaries workflow
(`.github/workflows/sidecars.yml`) builds `globalboostd` and `bsty-miner` for Linux, Windows
and both kinds of Mac and runs the smoke test on each. See [RELEASING.md](RELEASING.md).

Start the regtest node for the integration test:

```sh
globalboostd -regtest -datadir=/tmp/gb-regtest -fallbackfee=0.0001 -daemon
GBW_REGTEST_DATADIR=/tmp/gb-regtest cargo test -p bsty-rpc --test regtest -- --nocapture
globalboost-cli -regtest -datadir=/tmp/gb-regtest stop
```

For the UI audits:

```sh
npm run build:mock
npx vite preview --port 4173 &
pip install playwright && python -m playwright install chromium
python3 tools/e2e/a11y_audit.py
```

## Verified against GlobalBoost Core 25.1.0

The regtest integration test above passes against GlobalBoost Core 25.1.0 built from
GlobalBoost-Y (`/GlobalBoostCore:25.1.0/`): 347 BSTY block rewards, every address type
matching the node's scriptPubKey, coin control, locked-wallet handling, broadcast,
freezing, the built-in miner RPC and a 2-of-3 watch-only multisig.

The desktop app itself (debug build, Linux, WebKitGTK) was also driven end to end
against that node: Overview showed the real balance and maturing rewards, Coins and
History listed the wallet's coins and transactions, and a payment was prepared on Send,
reviewed in the editor, signed after the unlock dialog asked for the password, confirmed
and broadcast; the node's mempool and the receiving wallet saw it. This run found and
fixed three bugs: the self-transfer amount in History, the `final_scriptSig` field name
when detecting signed inputs, and the dialog focusing its close button instead of the
password field.

The built-in node and miner were tested the same way in the desktop app on a fresh
install (no settings, no node data, no GlobalBoost Core installed): the first-launch
welcome preselected the built-in node, the app started `globalboostd` by itself with
pruning on, the Node screen showed it running with height, peers, disk use and version,
and solo mining from Miner to an address typed in by hand found blocks, with the
hashrate, blocks found, estimate and miner log updating. Closing the window stopped the
miner and the node cleanly (`Shutdown: done` in the node's log), and the next launch
started the node again with its data and connected without asking.

## Where test vectors come from

* **Addresses**: `tools/gen_vectors.py` is an independent pure-Python Base58Check and
  BIP-173/350 encoder. It first reproduces Bitcoin's published vectors
  (`1BgGZ9tc…`, `bc1qw508…`, `bc1p5cyx…`), then re-encodes the same scripts with
  GlobalBoost prefixes. Rust (`bs58` + `bech32` crates) and TypeScript (`@scure/base`)
  must both match it.
* **BIP38**: the two published BIP38 non-EC-multiply vectors (Bitcoin addresses) prove the
  implementation; GlobalBoost-address round trips prove the address-hash salt is built from
  the `Y…` address.
* **Miner output**: lines copied verbatim from the bsty-miner README.
* **Multisig xpubs**: BIP-32 test vector 1.

## Test outlines still to automate

### Backend integration (regtest)
1. **Tor**: start the built-in client against a local chutney network; assert no direct
   connection is attempted when Tor is on but not ready (`tor_not_ready`).
2. **Inscription transfer end to end**: run `ord-globalboost` in regtest, inscribe, let the
   wallet find it, plan and broadcast a transfer, assert ord reports the new owner and that
   change/padding stayed with the wallet.
3. **Protection**: with protection on, `ord_wallet_inscriptions` locks the outputs; a normal
   `create_psbt` with automatic selection never includes them; coin control including them
   is refused.
4. **Multisig spend**: three regtest wallets hold the private descriptors; PSBT signed by two
   via `walletprocesspsbt`, combined, finalized and broadcast through the editor commands.
5. **Pool mining**: run a mock stratum server (as in bsty-miner's own end-to-end test) and
   assert `PoolSnapshot` shows accepted shares.
6. **Bundled node**: start/stop with pruning; cookie appears; clean shutdown via `stop`.
7. **Fee bump**: unconfirmed RBF send, `bump_fee`, sign, broadcast, original evicted.

### UI end to end (Tauri WebDriver)
1. First run: no node → Settings → connect → create wallet → backup prompt.
2. Send with coin control: select two coins, review shows exactly those inputs, broadcast.
3. Locked wallet: Sign opens the password dialog; wrong password shows the error inline.
4. Inscription safety: attempting to spend an inscribed coin from Coins shows the refusal.
5. Paper wallet print: printed page contains the address and key QR codes; the on-screen
   preview never shows the key.
6. Keyboard-only run of the Send flow; screen reader smoke test with NVDA (Windows) and
   VoiceOver (macOS).
7. Visual regression of the 14 screens in dark, light, maximum contrast and 200% text.

### Security tests
1. Fuzz `decode`/`parse` paths: addresses, WIF, PSBT text normaliser, BIP-329 import,
   SOCKS5 handshake, SSE decoder, miner log parser (cargo-fuzz targets).
2. `ordcontent://` allow-list: path traversal, encoded slashes, non-GET, oversized bodies.
3. CSP regression: a test page in the main window attempting `fetch('https://…')` must fail.
4. Studio window: assert `invoke()` is rejected for every wallet command.
