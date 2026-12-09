"""Independent reference encoder for GlobalBoost addresses.

Re-encodes output scripts from Bitcoin Core's key_io_valid.json with GlobalBoost
mainnet prefixes (P2PKH 77, P2SH 139, bech32 HRP "gb"). Used to produce the test
vectors in crates/bsty-chain and src/lib/bsty. Pure Python, no dependencies.
"""
import hashlib, json, sys

B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"

def b58check(payload: bytes) -> str:
    data = payload + hashlib.sha256(hashlib.sha256(payload).digest()).digest()[:4]
    n = int.from_bytes(data, "big")
    out = ""
    while n:
        n, r = divmod(n, 58)
        out = B58[r] + out
    pad = len(data) - len(data.lstrip(b"\0"))
    return "1" * pad + out

CHARSET = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"
def polymod(values):
    gen = [0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3]
    chk = 1
    for v in values:
        b = chk >> 25
        chk = (chk & 0x1ffffff) << 5 ^ v
        for i in range(5):
            chk ^= gen[i] if ((b >> i) & 1) else 0
    return chk
def hrp_expand(hrp):
    return [ord(x) >> 5 for x in hrp] + [0] + [ord(x) & 31 for x in hrp]
def convertbits(data, frombits, tobits):
    acc = bits = 0; ret = []; maxv = (1 << tobits) - 1
    for v in data:
        acc = (acc << frombits) | v; bits += frombits
        while bits >= tobits:
            bits -= tobits; ret.append((acc >> bits) & maxv)
    if bits: ret.append((acc << (tobits - bits)) & maxv)
    return ret
def segwit_encode(hrp, ver, prog):
    const = 1 if ver == 0 else 0x2bc830a3
    data = [ver] + convertbits(prog, 8, 5)
    pm = polymod(hrp_expand(hrp) + data + [0]*6) ^ const
    chk = [(pm >> 5 * (5 - i)) & 31 for i in range(6)]
    return hrp + "1" + "".join(CHARSET[d] for d in data + chk)

def encode(script_hex, p2pkh=77, p2sh=139, hrp="gb"):
    s = bytes.fromhex(script_hex)
    if len(s) == 25 and s[:3] == b"\x76\xa9\x14" and s[23:] == b"\x88\xac":
        return b58check(bytes([p2pkh]) + s[3:23])
    if len(s) == 23 and s[:2] == b"\xa9\x14" and s[22] == 0x87:
        return b58check(bytes([p2sh]) + s[2:22])
    if s[0] == 0 or 0x51 <= s[0] <= 0x60:
        ver = 0 if s[0] == 0 else s[0] - 0x50
        return segwit_encode(hrp, ver, s[2:])
    return None

if __name__ == "__main__":
    scripts = sys.argv[1:] or [
        "76a914a31c06bd463e3923bc1aadbde48b16976c08071788ac",
        "a914373b819a068f32b7a6b38b6b38729647cfde01c287",
        "0014751e76e8199196d454941c45d1b3a323f1433bd6",
        "5120a60869f0dbcf1dc659c9cecbaf8050135ea9e8cdc487053f1dc6880949dc684c",
    ]
    print(json.dumps([[encode(x), x] for x in scripts], indent=2))
