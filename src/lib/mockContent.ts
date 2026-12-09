// Demo inscription bodies for mock mode (browser preview, screenshots, tests).
// Small and pure; the desktop app only uses it when no backend exists.
import { sha256 } from '@noble/hashes/sha2';
import { bytesToHex } from '@noble/hashes/utils';

const h = (s: string) => sha256(new TextEncoder().encode(s));
export const INSCRIPTION_IDS = ['art', 'note', 'map', 'poem-svg', 'json'].map((s) => bytesToHex(h('txinsc-' + s)) + 'i0');

/** Demo inscription bodies for the safe viewer in mock mode. */
export function mockContent(id: string): { type: string; body: string } {
  const i = INSCRIPTION_IDS.indexOf(id);
  const seed = h(id);
  const c = (k: number) => `hsl(${(seed[k] * 360) / 255} 75% 55%)`;
  const svg = (title: string) =>
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200"><title>${title}</title><rect width="200" height="200" fill="#0b1630"/>` +
    Array.from({ length: 9 }, (_, k) => `<circle cx="${30 + (seed[k] % 140)}" cy="${30 + (seed[k + 9] % 140)}" r="${12 + (seed[k + 18] % 30)}" fill="${c(k)}" fill-opacity="0.75"/>`).join('') +
    `</svg>`;
  switch (i) {
    case 1: return { type: 'text/plain', body: 'Ownership. Liberty. Privacy.\nInscribed on GlobalBoost, a proof-of-work chain mined since 2014.' };
    case 2: return { type: 'text/html', body: `<!doctype html><body style="margin:0;background:#0b1630;color:#fff;font:20px system-ui;display:grid;place-items:center;height:100vh"><div id=x>Block clock</div><script>let n=0;setInterval(()=>{document.getElementById('x').textContent='Recursive demo: tick '+(++n)},1000)</script></body>` };
    case 4: return { type: 'application/json', body: JSON.stringify({ p: 'brc-20', op: 'deploy', tick: 'bsty', max: '21000000', lim: '1000' }, null, 2) };
    default: return { type: 'image/svg+xml', body: svg(`Inscription ${i}`) };
  }
}

