import { describe, expect, it } from 'vitest';
import { BOOSTR_JOIN_BASE, cleanRoomName, randomRoomName, roomUrl } from './boostr';
import shared from './boostr-vectors.json';

describe('Boostr room names', () => {
  // The same vectors the Rust command is tested with.
  it.each(shared.vectors)('$input', ({ input, room, address }) => {
    const r = cleanRoomName(input);
    if (room === null) {
      expect(r.ok).toBe(false);
    } else {
      expect(r).toEqual({ ok: true, room, address });
      expect(roomUrl(room)).toBe(`https://boostr.live/join/${room}`);
    }
  });

  it('every clean name is URL-safe and survives encoding unchanged', () => {
    for (const { input } of shared.vectors) {
      const r = cleanRoomName(input);
      if (!r.ok) continue;
      expect(r.room).toMatch(/^[A-Za-z0-9_-]{1,80}$/);
      expect(encodeURIComponent(r.room)).toBe(r.room);
      expect(new URL(roomUrl(r.room)).pathname).toBe(`/join/${r.room}`);
    }
  });

  it('cleaning twice changes nothing', () => {
    for (const { input } of shared.vectors) {
      const r = cleanRoomName(input);
      if (r.ok) expect(cleanRoomName(r.room)).toEqual(r);
    }
  });

  it('random private rooms are clean, readable and different every time', () => {
    const names = new Set(Array.from({ length: 200 }, () => randomRoomName()));
    expect(names.size).toBe(200);
    for (const n of names) {
      expect(n).toMatch(/^boost-[a-hj-km-np-z2-9]{12}$/);
      expect(cleanRoomName(n)).toEqual({ ok: true, room: n, address: false });
    }
    expect(roomUrl('x').startsWith(BOOSTR_JOIN_BASE)).toBe(true);
  });
});
