// BIP38 passphrase-protected private keys (non EC-multiply mode, prefix 0x0142),
// with the address hash computed from the GlobalBoost address, as in the BSTY Paper Wallet.
import { ecb } from '@noble/ciphers/aes';
import { scryptAsync } from '@noble/hashes/scrypt';
import { sha256 } from '@noble/hashes/sha2';
import { equalBytes } from '@noble/ciphers/utils';
import { b58c } from './address';
import { isValidSecret, publicKey, type KeyPair } from './keys';
import { p2pkhAddress } from './address';
import type { ChainParams } from './params';

const SCRYPT = { N: 16384, r: 8, p: 8, dkLen: 64 } as const;

function addressHash(address: string): Uint8Array {
  return sha256(sha256(new TextEncoder().encode(address))).slice(0, 4);
}

function xor(a: Uint8Array, b: Uint8Array): Uint8Array {
  const out = new Uint8Array(a.length);
  for (let i = 0; i < a.length; i++) out[i] = a[i] ^ b[i];
  return out;
}

async function derive(passphrase: string, salt: Uint8Array, onProgress?: (p: number) => void) {
  const pw = new TextEncoder().encode(passphrase.normalize('NFC'));
  return scryptAsync(pw, salt, { ...SCRYPT, onProgress, asyncTick: 50 });
}

export async function bip38Encrypt(k: KeyPair, passphrase: string, p: ChainParams, onProgress?: (p: number) => void): Promise<string> {
  if (!passphrase) throw new Error('Enter a passphrase.');
  const address = p2pkhAddress(publicKey(k), p);
  const salt = addressHash(address);
  const dk = await derive(passphrase, salt, onProgress);
  const half1 = dk.slice(0, 32);
  const half2 = dk.slice(32, 64);
  // ECB encrypts each 16-byte block independently, so both halves go in one call.
  const enc = ecb(half2, { disablePadding: true }).encrypt(xor(k.secret, half1));
  const flag = 0xc0 | (k.compressed ? 0x20 : 0);
  const payload = new Uint8Array(39);
  payload.set([0x01, 0x42, flag], 0);
  payload.set(salt, 3);
  payload.set(enc, 7);
  return b58c.encode(payload);
}

export async function bip38Decrypt(encrypted: string, passphrase: string, p: ChainParams, onProgress?: (p: number) => void): Promise<KeyPair> {
  let data: Uint8Array;
  try {
    data = b58c.decode(encrypted.trim());
  } catch {
    throw new Error('This is not a valid BIP38 key (checksum mismatch).');
  }
  if (data.length !== 39 || data[0] !== 0x01) throw new Error('This is not a BIP38 encrypted key.');
  if (data[1] === 0x43) throw new Error('EC-multiplied BIP38 keys are not supported here yet. Use the BSTY Paper Wallet web page to decrypt this key.');
  if (data[1] !== 0x42) throw new Error('Unknown BIP38 key type.');
  const flag = data[2];
  const compressed = (flag & 0x20) !== 0;
  const salt = data.slice(3, 7);
  const dk = await derive(passphrase, salt, onProgress);
  const half1 = dk.slice(0, 32);
  const half2 = dk.slice(32, 64);
  const secret = xor(ecb(half2, { disablePadding: true }).decrypt(data.slice(7, 39)), half1);
  const k = { secret, compressed };
  if (!isValidSecret(secret) || !equalBytes(addressHash(p2pkhAddress(publicKey(k), p)), salt)) {
    throw new Error('Wrong passphrase.');
  }
  return k;
}
