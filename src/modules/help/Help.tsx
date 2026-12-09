import { useEffect, useMemo, useState } from 'react';
import { useApp } from '../../lib/appstate';
import { PageHead } from '../../ui';
import { ARTICLES } from './content';

export function Help() {
  const { helpTopic } = useApp();
  const [id, setId] = useState(helpTopic ?? ARTICLES[0].id);
  const [q, setQ] = useState('');
  useEffect(() => { if (helpTopic) setId(helpTopic); }, [helpTopic]);
  const list = useMemo(() => ARTICLES.filter((a) => !q || (a.title + ' ' + a.summary).toLowerCase().includes(q.toLowerCase())), [q]);
  const art = ARTICLES.find((a) => a.id === id) ?? ARTICLES[0];
  return (
    <>
      <PageHead title="Help and guides" intro="Short guides for every part of the wallet. Each screen also has a Guide button that opens the right page." />
      <div className="help-layout">
        <nav className="help-toc" aria-label="Guides">
          <label htmlFor="help-q" className="sr-only">Search guides</label>
          <input id="help-q" type="search" className="input" placeholder="Search guides" value={q} onChange={(e) => setQ(e.target.value)} style={{ marginBottom: '0.75rem' }} />
          {list.map((a) => (
            <button key={a.id} className="nav-item" aria-current={a.id === art.id ? 'page' : undefined} onClick={() => setId(a.id)} style={{ fontWeight: a.id === art.id ? 700 : 400 }}>
              {a.title}
            </button>
          ))}
        </nav>
        <article className="card help-article" aria-labelledby="art-title">
          <h2 id="art-title" style={{ marginTop: 0 }}>{art.title}</h2>
          <p className="muted">{art.summary}</p>
          {art.body}
        </article>
      </div>
    </>
  );
}
