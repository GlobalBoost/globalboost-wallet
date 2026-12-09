// Private keys for the offline paper wallet. Keys are generated with the operating
// system's random number generator (crypto.getRandomValues) and never leave this page.
import { secp256k1 } from '@noble/curves/secp256k1';
import { sha256 } from '@noble/hashes/sha2';
import { bytesToHex, hexToBytes } from '@noble/hashes/utils';
import { b58c, p2pkhAddress } from './address';
import type { ChainParams } from './params';

export const CURVE_ORDER = secp256k1.CURVE.n;

export interface KeyPair {
  secret: Uint8Array;
  compressed: boolean;
}

export interface WalletKeys {
  address: string;
  wif: string;
  /** Hex of the 32-byte secret. Shown only in the Details tab. */
  hex: string;
  publicKey: string;
  compressed: boolean;
}

export function bytesToBigInt(b: Uint8Array): bigint {
  return BigInt('0x' + (bytesToHex(b) || '0'));
}

export function bigIntTo32(n: bigint): Uint8Array {
  return hexToBytes(n.toString(16).padStart(64, '0'));
}

export function isValidSecret(secret: Uint8Array): boolean {
  if (secret.length !== 32) return false;
  const n = bytesToBigInt(secret);
  return n > 0n && n < CURVE_ORDER;
}

export function randomSecret(): Uint8Array {
  // randomPrivateKey uses crypto.getRandomValues and rejects out-of-range values.
  return secp256k1.utils.randomPrivateKey();
}

export function generateKeyPair(compressed = true): KeyPair {
  return { secret: randomSecret(), compressed };
}

export function publicKey(k: KeyPair): Uint8Array {
  return secp256k1.getPublicKey(k.secret, k.compressed);
}

export function encodeWif(k: KeyPair, p: ChainParams, version = p.wif): string {
  const body = new Uint8Array(k.compressed ? 34 : 33);
  body[0] = version;
  body.set(k.secret, 1);
  if (k.compressed) body[33] = 0x01;
  return b58c.encode(body);
}

export interface DecodedWif extends KeyPair {
  version: number;
  legacy: boolean;
}

/** Read a WIF key in the current format or the GlobalBoost-Y 0.16/0.17 formats. */
export function decodeWif(wif: string, p: ChainParams): DecodedWif {
  let data: Uint8Array;
  try {
    data = b58c.decode(wif.trim());
  } catch {
    throw new Error('This is not a valid private key (checksum mismatch).');
  }
  const version = data[0];
  const body = data.slice(1);
  let compressed: boolean;
  if (body.length === 32) compressed = false;
  else if (body.length === 33 && body[32] === 0x01) compressed = true;
  else throw new Error('Unexpected private key length.');
  const legacy = p.legacyWif.includes(version);
  if (version !== p.wif && !legacy) throw new Error(`Private key version ${version} is not a GlobalBoost format for this network.`);
  const secret = body.slice(0, 32);
  if (!isValidSecret(secret)) throw new Error('This private key is out of range.');
  return { secret, compressed, version, legacy };
}

export function walletFromKey(k: KeyPair, p: ChainParams): WalletKeys {
  const pub = publicKey(k);
  return {
    address: p2pkhAddress(pub, p),
    wif: encodeWif(k, p),
    hex: bytesToHex(k.secret),
    publicKey: bytesToHex(pub),
    compressed: k.compressed,
  };
}

/**
 * Brain wallet: SHA-256 of the passphrase. Shown only with a strong warning, because
 * human-chosen phrases are routinely guessed by attackers.
 */
export function brainWalletKey(passphrase: string): KeyPair {
  const secret = sha256(new TextEncoder().encode(passphrase.normalize('NFC')));
  if (!isValidSecret(secret)) throw new Error('This passphrase cannot be used. Choose another.');
  return { secret, compressed: true };
}

/** Rough strength estimate in bits (character classes x length). Conservative. */
export function passphraseBits(s: string): number {
  if (!s) return 0;
  let pool = 0;
  if (/[a-z]/.test(s)) pool += 26;
  if (/[A-Z]/.test(s)) pool += 26;
  if (/[0-9]/.test(s)) pool += 10;
  if (/[^a-zA-Z0-9]/.test(s)) pool += 33;
  const unique = new Set(s).size;
  return Math.round(Math.log2(pool) * Math.min(s.length, unique * 2));
}

/**
 * Vanity wallet: combine your private key part with a solved part from a vanity pool.
 * `mode` is 'add' (the usual split-key vanity method) or 'multiply'.
 */
export function combineKeyParts(a: Uint8Array, b: Uint8Array, mode: 'add' | 'multiply'): Uint8Array {
  const x = bytesToBigInt(a);
  const y = bytesToBigInt(b);
  const n = CURVE_ORDER;
  const r = mode === 'add' ? (x + y) % n : (x * y) % n;
  if (r === 0n) throw new Error('These key parts cannot be combined.');
  return bigIntTo32(r);
}
