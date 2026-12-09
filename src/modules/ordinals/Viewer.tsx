// Safe inscription viewer.
// Images and SVG load as <img> (SVG scripts never run in an image). HTML runs only in
// <iframe sandbox="allow-scripts"> served by the ordcontent:// scheme, whose policy
// blocks every network request except other inscriptions. Text is shown as text.
import { useEffect, useState } from 'react';
import { FileQuestion } from 'lucide-react';
import { isMock, schemeUrl } from '../../lib/api';
import { mockContent } from '../../lib/mockContent';
import { formatBytes } from '../../lib/format';
import type { InscriptionKind } from '../../lib/types';

function useText(id: string, enabled: boolean) {
  const [text, setText] = useState<string | null>(null);
  useEffect(() => {
    if (!enabled) return;
    let live = true;
    if (isMock()) {
      setText(mockContent(id).body);
      return;
    }
    fetch(schemeUrl('ordcontent', `/content/${id}`))
      .then((r) => r.text())
      .then((t) => live && setText(t.slice(0, 200_000)))
      .catch(() => live && setText('(could not load this text)'));
    return () => {
      live = false;
    };
  }, [id, enabled]);
  return text;
}

export function InscriptionContent({ id, kind, number, contentLength, compact }: { id: string; kind: InscriptionKind; number: number; contentLength?: number | null; compact?: boolean }) {
  const isText = kind === 'text' || kind === 'json';
  const text = useText(id, isText);
  const alt = `Inscription number ${number}`;
  const src = isMock()
    ? `data:${mockContent(id).type};charset=utf-8,${encodeURIComponent(mockContent(id).body)}`
    : schemeUrl('ordcontent', `/content/${id}`);

  if (kind === 'image' || kind === 'svg') {
    return <img src={src} alt={alt} loading="lazy" style={{ width: '100%', height: '100%', objectFit: 'contain', imageRendering: 'pixelated' }} />;
  }
  if (isText) {
    let body = text ?? '';
    if (kind === 'json') {
      try { body = JSON.stringify(JSON.parse(body), null, 2); } catch { /* show as is */ }
    }
    return compact ? <pre aria-label={alt}>{body.slice(0, 400)}</pre> : <pre className="ins-text" aria-label={alt}>{body}</pre>;
  }
  if (kind === 'html') {
    if (compact) return <span className="muted" style={{ padding: '1rem', textAlign: 'center' }}>Interactive HTML<br /><small>Open to view safely</small></span>;
    return (
      <iframe
        className="ins-frame"
        title={alt}
        sandbox="allow-scripts"
        referrerPolicy="no-referrer"
        {...(isMock() ? { srcDoc: mockContent(id).body } : { src })}
      />
    );
  }
  if (kind === 'audio') return compact ? <span className="muted">Audio</span> : <audio controls src={src} style={{ width: '100%' }} aria-label={alt} />;
  if (kind === 'video') return compact ? <span className="muted">Video</span> : <video controls src={src} style={{ width: '100%' }} aria-label={alt} />;
  return (
    <div style={{ textAlign: 'center', padding: '1rem' }} className="muted">
      <FileQuestion aria-hidden="true" />
      <div>{kind.toUpperCase()} content is not previewed</div>
      <div className="small">{formatBytes(contentLength)}</div>
    </div>
  );
}
