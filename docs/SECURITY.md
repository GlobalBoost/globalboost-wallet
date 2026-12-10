# Security model

## What protects your coins

| Risk | Protection |
|---|---|
| Keys stolen from disk | Keys live only in GlobalBoost Core's encrypted descriptor wallet (or on hardware devices). The app never writes a private key. The paper wallet generates keys in memory and never stores them. |
| Signing the wrong thing | Every transaction is shown in the editor first: inputs, outputs, own/change marking, exact fee, inscription movement and warnings. Broadcasting asks for confirmation and runs `testmempoolaccept` first. |
| Losing an inscription | Inscribed coins are frozen, refused for normal sends, transfers use an explicit input/output layout, and every PSBT is traced with ord's FIFO rule; a transfer that would pay an inscription to fees is blocked. |
| Network observers | Built-in Tor with no fallback; the UI cannot open network connections (CSP); only Rust does, after applying the Tor policy. |
| Malicious inscription content | Served from a separate scheme with a strict CSP and `nosniff`; HTML only in `sandbox="allow-scripts"` iframes; SVG only as images; size cap 8 MB. |
| AI prompts leaking | Model servers must be on this computer (or the user's LAN when allowed); the Studio window's CSP allows only localhost; web search is opt-in. |
| A compromised web page inside the app | Window capabilities: the Studio window can call no commands; the main window only the listed ones. |
| Leaving the wallet for video calls | Boostr rooms open in the system browser, never inside the wallet window, so camera and microphone permissions stay with the browser. The only command involved builds `https://boostr.live/join/<name>` itself and accepts only names made of letters, digits, `-` and `_`, so the UI cannot use it to open any other site. A dialog explains what Boostr can see before each room opens; rooms can be turned off in Settings. |
| Typos in addresses | Checksums verified as you type; Bitcoin and other-network addresses rejected with clear messages; addresses shown in groups of four. |

## Recommendations for users

* Run GlobalBoost Core on the same computer and use cookie authentication.
* For a remote node, create a dedicated user with `rpcauth` and restrict it with
  `rpcwhitelist` to the wallet and read calls the app uses; reach it over its .onion
  address. Never expose RPC to the internet without Tor or a VPN.
* Encrypt the wallet with a strong password and keep two offline backups.
* Use full-disk encryption: labels and settings are stored unencrypted for now.

## Known limitations

* Labels and settings (including an RPC password, if used) are not encrypted at rest yet
  (see the implementation plan, phase 5).
* Hardware wallets display Bitcoin-style addresses and units for BSTY.
* `freezePrototype` is off because a UI dependency writes to `Object.prototype`;
  re-enable it once dependencies allow.
* Strings holding passwords are not zeroized in the UI's JavaScript memory.
* A Boostr room at an address shows Boostr that address together with your IP address, and
  anyone who knows the address can join. The browser does not use the wallet's Tor setting.
  The app says so before the room opens; private rooms avoid both.

## Reporting a vulnerability

Email Bruce@GlobalBoost.ai with "SECURITY" in the subject. Please do not open a public
issue for security problems. We aim to reply within 72 hours.
