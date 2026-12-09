// BBQr (https://bbqr.org): split a PSBT across several QR codes for air-gapped
// signers (Coldcard Q, Passport, Keystone and others that read BBQr).
// Header: "B$" + encoding + file type + total (2 base36) + index (2 base36).
// This writer uses encoding "2" (Base32, no compression) and file type "P" (PSBT).
import { base32 } from '@scure/base';

const B36 = (n: number) => n.toString(36).toUpperCase().padStart(2, '0');

export function bbqrParts(data: Uint8Array, maxCharsPerPart = 1200, fileType: 'P' | 'T' = 'P'): string[] {
  const body = base32.encode(data).replace(/=+$/, '');
  // Base32 parts must be multiples of 8 characters so each decodes to whole bytes.
  const per = Math.max(8, Math.floor((maxCharsPerPart - 8) / 8) * 8);
  const count = Math.max(1, Math.ceil(body.length / per));
  if (count > 1295) throw new Error('Too large for BBQr.');
  return Array.from({ length: count }, (_, i) => `B$2${fileType}${B36(count)}${B36(i)}${body.slice(i * per, (i + 1) * per)}`);
}

export function bbqrJoin(parts: string[]): { fileType: string; data: Uint8Array } {
  if (!parts.length) throw new Error('No parts.');
  const parsed = parts.map((p) => {
    const t = p.trim();
    if (!t.startsWith('B$')) throw new Error('Not a BBQr part.');
    return { enc: t[2], type: t[3], total: parseInt(t.slice(4, 6), 36), index: parseInt(t.slice(6, 8), 36), body: t.slice(8) };
  });
  const { enc, type, total } = parsed[0];
  if (enc !== '2') throw new Error('Only uncompressed Base32 BBQr is supported.');
  const byIndex = new Map(parsed.map((p) => [p.index, p.body]));
  if (byIndex.size !== total) throw new Error(`Scanned ${byIndex.size} of ${total} parts.`);
  let body = '';
  for (let i = 0; i < total; i++) body += byIndex.get(i) ?? '';
  const padded = body + '='.repeat((8 - (body.length % 8)) % 8);
  return { fileType: type, data: base32.decode(padded) };
}
