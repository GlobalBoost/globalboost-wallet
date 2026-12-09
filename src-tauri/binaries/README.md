# Bundled programs (sidecars)

The wallet can ship two helper programs next to its executable:

| File | From | Used for |
|---|---|---|
| `bsty-miner-<target-triple>[.exe]` | github.com/GlobalBoost/bsty-miner releases | Pool mining |
| `globalboostd-<target-triple>[.exe]` | github.com/GlobalBoost/GlobalBoost-Y releases | Built-in node |

`<target-triple>` is what `rustc -vV` prints as `host`, for example
`x86_64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`, `aarch64-apple-darwin`.

1. Download the release archives, **verify their SHA-256 sums and signatures**, and copy
   the binaries here with the names above.
2. Build with the sidecar configuration:

   ```sh
   npm run tauri build -- --config src-tauri/tauri.sidecars.conf.json
   ```

Tauri installs them next to the wallet executable without the target suffix, which is
where the wallet looks (`bsty-miner`, `globalboostd`). Without them the wallet still
works: pool mining asks the user to install bsty-miner, and the built-in node option is
unavailable. Binaries are never committed to git.
