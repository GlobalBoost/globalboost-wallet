# Bundled programs: the built-in node and miner

Every installer includes two programs next to the wallet:

| File | What it does |
|---|---|
| `globalboostd` | The built-in node. The wallet starts it with its own data folder and RPC port (mainnet 28225), outgoing connections only, pruned to about 2 GB by default, through Tor when Tor is on. Its built-in miner does solo mining with the optimized proof-of-work code. |
| `bsty-miner` | The stratum client for pool mining. |

Both come from GlobalBoost Core (github.com/GlobalBoost/GlobalBoost-Y), whose build produces
them together. `CORE_REF` in this folder holds the Core tag that is bundled and tested.

## Release builds

Nothing to do by hand. The **Node and miner binaries** workflow builds them for Linux x64,
Windows x64, macOS Apple silicon and macOS Intel, checks each on its own system, and the release
workflow bundles them. See [docs/RELEASING.md](../../docs/RELEASING.md).

## Local builds

To build an installer with the programs on your own machine:

1. Build them for your platform from a GlobalBoost-Y checkout at the tag in `CORE_REF`:

   ```sh
   git clone --branch "$(cat src-tauri/binaries/CORE_REF)" --depth 1 https://github.com/GlobalBoost/GlobalBoost-Y core-src
   bash tools/sidecars/build-core.sh core-src "$(rustc -vV | sed -n 's/^host: //p')" src-tauri/binaries
   bash tools/sidecars/smoke-test.sh src-tauri/binaries "$(rustc -vV | sed -n 's/^host: //p')"
   ```

   This needs the usual GlobalBoost Core build tools (see `tools/sidecars/build-core.sh` for the
   list per platform). On Windows, run it from Linux: it cross-compiles a static `.exe`.

2. Build the wallet with them:

   ```sh
   npm run tauri build -- --config src-tauri/tauri.sidecars.conf.json
   ```

The files here are named `<program>-<target triple>[.exe]`, for example
`globalboostd-x86_64-pc-windows-msvc.exe`. Tauri installs them next to the wallet without the
suffix, which is where the wallet looks. For `tauri dev`, copy them next to
`target/debug/globalboost-wallet` as `globalboostd` and `bsty-miner`.

Without them the wallet still works with a GlobalBoost Core you run yourself; the Node screen
then says the built-in node is missing, and pool mining is unavailable. Binaries are never
committed to git.
