## Download

| System | File |
|---|---|
| Windows 10 and 11 (64-bit) | `*_x64-setup.exe` (recommended) or `*_x64_en-US.msi` |
| macOS (Apple silicon and Intel) | `*_universal.dmg` |
| Ubuntu, Debian, Linux Mint | `*_amd64.deb` |
| Fedora, openSUSE | `*.x86_64.rpm` |
| Any other Linux | `*_amd64.AppImage` |

Linux packages need Ubuntu 24.04, Debian 13, Fedora 40 or newer.

## Check your download

This is wallet software, so confirm the file is exactly the one GitHub built before you run it.
Compare its SHA-256 with the line in `SHA256SUMS.txt`:

- Windows (PowerShell): `Get-FileHash .\<file>`
- macOS: `shasum -a 256 <file>`
- Linux: `sha256sum -c SHA256SUMS.txt --ignore-missing`

## First launch

Unless this release says it is signed, the installers are not code signed yet:

- **Windows** may show "Windows protected your PC". Choose **More info**, then **Run anyway**.
- **macOS** may say the app cannot be checked for malicious software. Open
  **System Settings > Privacy & Security** and choose **Open Anyway** next to GlobalBoost Wallet.

## Everything included

The wallet is self-contained. It includes its own GlobalBoost node (`globalboostd`) and the
optimized miner (`bsty-miner`), built from GlobalBoost Core and checked on each system before
release. On first launch, choose **Built-in node** and the wallet starts it by itself; the first
download of the blockchain takes a while. You can still use GlobalBoost Core you run yourself.

**Windows:** Windows Security flags CPU miners as "potentially unwanted apps". If the node or
pool mining does not start, allow them in **Windows Security > Protection history**.
