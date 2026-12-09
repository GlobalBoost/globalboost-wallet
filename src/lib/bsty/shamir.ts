// Split a private key into shares with Shamir's secret sharing over GF(256).
// Any `threshold` shares rebuild the key; fewer reveal nothing about it.
//
// Share format (one line each): bstyss1-<threshold>-<index>-<hex data>-<checksum>
// where checksum is the first 4 bytes of SHA-256 over the rest, in hex.
import { sha256 } from '@noble/hashes/sha2';
import { bytesToHex, hexToBytes, randomBytes } from '@noble/hashes/utils';

// GF(256) with the AES polynomial x^8 + x^4 + x^3 + x + 1.
const EXP = new Uint8Array(510);
const LOG = new Uint8Array(256);
(() => {
  let x = 1;
  for (let i = 0; i < 255; i++) {
    EXP[i] = x;
    LOG[x] = i;
    x ^= x << 1; // multiply by generator 3
    if (x & 0x100) x ^= 0x11b;
  }
  for (let i = 255; i < 510; i++) EXP[i] = EXP[i - 255];
})();

const mul = (a: number, b: number) => (a === 0 || b === 0 ? 0 : EXP[LOG[a] + LOG[b]]);
const div = (a: number, b: number) => {
  if (b === 0) throw new Error('division by zero');
  return a === 0 ? 0 : EXP[LOG[a] + 255 - LOG[b]];
};

function checksum(body: string): string {
  return bytesToHex(sha256(new TextEncoder().encode(body)).slice(0, 4));
}

export interface Share {
  threshold: number;
  index: number;
  data: Uint8Array;
}

export function formatShare(s: Share): string {
  const body = `bstyss1-${s.threshold}-${s.index}-${bytesToHex(s.data)}`;
  return `${body}-${checksum(body)}`;
}

export function parseShare(text: string): Share {
  const t = text.trim().toLowerCase();
  const m = /^(bstyss1-(\d+)-(\d+)-([0-9a-f]+))-([0-9a-f]{8})$/.exec(t);
  if (!m) throw new Error('This does not look like a BSTY key share.');
  if (checksum(m[1]) !== m[5]) throw new Error('This share has a typing mistake (checksum mismatch).');
  const threshold = Number(m[2]);
  const index = Number(m[3]);
  if (index < 1 || index > 255 || threshold < 2 || threshold > 255) throw new Error('Invalid share numbers.');
  return { threshold, index, data: hexToBytes(m[4]) };
}

export function split(secret: Uint8Array, threshold: number, count: number, rand: (n: number) => Uint8Array = randomBytes): Share[] {
  if (!(threshold >= 2 && count >= threshold && count <= 255)) {
    throw new Error('Choose at least 2 shares needed, and at least as many shares in total (at most 255).');
  }
  const shares: Share[] = Array.from({ length: count }, (_, i) => ({ threshold, index: i + 1, data: new Uint8Array(secret.length) }));
  for (let byte = 0; byte < secret.length; byte++) {
    // Random polynomial of degree threshold-1 with the secret byte as constant term.
    const coeffs = [secret[byte], ...rand(threshold - 1)];
    for (const s of shares) {
      let y = 0;
      for (let c = coeffs.length - 1; c >= 0; c--) y = mul(y, s.index) ^ coeffs[c];
      s.data[byte] = y;
    }
  }
  return shares;
}

export function combine(shares: Share[]): Uint8Array {
  if (shares.length === 0) throw new Error('Enter the shares.');
  const threshold = shares[0].threshold;
  const unique = new Map(shares.map((s) => [s.index, s]));
  if (shares.some((s) => s.threshold !== threshold || s.data.length !== shares[0].data.length)) {
    throw new Error('These shares come from different splits.');
  }
  if (unique.size < threshold) throw new Error(`${threshold} different shares are needed; you entered ${unique.size}.`);
  const use = [...unique.values()].slice(0, threshold);
  const out = new Uint8Array(use[0].data.length);
  for (let byte = 0; byte < out.length; byte++) {
    let acc = 0;
    for (let i = 0; i < use.length; i++) {
      // Lagrange basis at x = 0
      let num = 1;
      let den = 1;
      for (let j = 0; j < use.length; j++) {
        if (i === j) continue;
        num = mul(num, use[j].index);
        den = mul(den, use[j].index ^ use[i].index);
      }
      acc ^= mul(use[i].data[byte], div(num, den));
    }
    out[byte] = acc;
  }
  return out;
}
