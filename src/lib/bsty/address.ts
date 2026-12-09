// GlobalBoost address encoding in the browser (used by the offline paper wallet and
// for instant input validation). Base58Check for legacy/P2SH, bech32/bech32m for gb1...
import { sha256 } from '@noble/hashes/sha2';
import { ripemd160 } from '@noble/hashes/legacy';
import { base58check as base58checkFactory, bech32, bech32m } from '@scure/base';
import type { ChainParams } from './params';

export const b58c = base58checkFactory(sha256);

export type AddressKind = 'p2pkh' | 'p2sh' | 'p2wpkh' | 'p2wsh' | 'p2tr' | 'witness_unknown';

export interface DecodedAddress {
  kind: AddressKind;
  /** Hash (P2PKH/P2SH) or witness program. */
  payload: Uint8Array;
  witnessVersion?: number;
}

export const KIND_LABEL: Record<AddressKind, string> = {
  p2pkh: 'Legacy (P2PKH)',
  p2sh: 'Script hash (P2SH)',
  p2wpkh: 'Native SegWit (P2WPKH)',
  p2wsh: 'SegWit script (P2WSH)',
  p2tr: 'Taproot (P2TR)',
  witness_unknown: 'Future witness version',
};

export function hash160(data: Uint8Array): Uint8Array {
  return ripemd160(sha256(data));
}

export function encodeBase58Address(version: number, hash: Uint8Array): string {
  if (hash.length !== 20) throw new Error('hash must be 20 bytes');
  const v = new Uint8Array(21);
  v[0] = version;
  v.set(hash, 1);
  return b58c.encode(v);
}

export function encodeSegwit(hrp: string, version: number, program: Uint8Array): string {
  const words = [version, ...bech32.toWords(program)];
  return version === 0 ? bech32.encode(hrp, words) : bech32m.encode(hrp, words);
}

export function p2pkhAddress(pubkey: Uint8Array, p: ChainParams): string {
  return encodeBase58Address(p.p2pkh, hash160(pubkey));
}

export class AddressError extends Error {}

/** Decode and validate an address for the given chain. Throws AddressError with plain wording. */
export function decodeAddress(input: string, p: ChainParams): DecodedAddress {
  const s = input.trim();
  if (!s) throw new AddressError('Enter an address.');
  const lower = s.toLowerCase();
  const sep = lower.lastIndexOf('1');
  if (sep > 0 && ['gb', 'tb', 'gbrt', 'bc'].includes(lower.slice(0, sep))) {
    const hrp = lower.slice(0, sep);
    if (hrp === 'bc') throw new AddressError('This is a Bitcoin address, not a GlobalBoost address.');
    if (hrp !== p.hrp) throw new AddressError(`This address is for another GlobalBoost network (${hrp}1...).`);
    let decoded: { words: number[] };
    let isM = false;
    try {
      decoded = bech32.decode(s as `${string}1${string}`, 90);
    } catch {
      try {
        decoded = bech32m.decode(s as `${string}1${string}`, 90);
        isM = true;
      } catch {
        throw new AddressError('The address checksum does not match. Check for a typing mistake.');
      }
    }
    const [version, ...rest] = decoded.words;
    const program = Uint8Array.from(bech32.fromWords(rest));
    if (version === 0 && isM) throw new AddressError('Invalid SegWit v0 address (wrong checksum type).');
    if (version > 0 && !isM) throw new AddressError('Invalid Taproot address (wrong checksum type).');
    if (version === 0 && program.length === 20) return { kind: 'p2wpkh', payload: program, witnessVersion: 0 };
    if (version === 0 && program.length === 32) return { kind: 'p2wsh', payload: program, witnessVersion: 0 };
    if (version === 1 && program.length === 32) return { kind: 'p2tr', payload: program, witnessVersion: 1 };
    if (version >= 1 && version <= 16 && program.length >= 2 && program.length <= 40) {
      return { kind: 'witness_unknown', payload: program, witnessVersion: version };
    }
    throw new AddressError('Invalid witness program length.');
  }
  let data: Uint8Array;
  try {
    data = b58c.decode(s);
  } catch {
    if (/^[1-9A-HJ-NP-Za-km-z]{25,40}$/.test(s)) throw new AddressError('The address checksum does not match. Check for a typing mistake.');
    throw new AddressError('This is not a valid GlobalBoost address.');
  }
  if (data.length !== 21) throw new AddressError('This is not a valid GlobalBoost address.');
  const version = data[0];
  if (version === p.p2pkh) return { kind: 'p2pkh', payload: data.slice(1) };
  if (version === p.p2sh) return { kind: 'p2sh', payload: data.slice(1) };
  if (version === 0 || version === 5) throw new AddressError('This is a Bitcoin address, not a GlobalBoost address.');
  throw new AddressError('This address is for a different network or coin.');
}

export function isValidAddress(s: string, p: ChainParams): boolean {
  try {
    decodeAddress(s, p);
    return true;
  } catch {
    return false;
  }
}

export function scriptPubKey(d: DecodedAddress): Uint8Array {
  switch (d.kind) {
    case 'p2pkh':
      return Uint8Array.from([0x76, 0xa9, 0x14, ...d.payload, 0x88, 0xac]);
    case 'p2sh':
      return Uint8Array.from([0xa9, 0x14, ...d.payload, 0x87]);
    default: {
      const v = d.witnessVersion ?? 0;
      return Uint8Array.from([v === 0 ? 0 : 0x50 + v, d.payload.length, ...d.payload]);
    }
  }
}
