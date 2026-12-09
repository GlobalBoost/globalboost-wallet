import { useEffect, useState } from 'react';
import { Activity, ArrowRight, Gem, Images, RefreshCw, Send as SendIcon, Share2, ShieldCheck, Wallet } from 'lucide-react';
import { useApp } from '../../lib/appstate';
import { api } from '../../lib/api';
import { decodeAddress } from '../../lib/bsty/address';
import { PARAMS } from '../../lib/bsty/params';
import { dateTime, formatAmount, formatBytes, shortId, timeAgo } from '../../lib/format';
import { useLoad } from '../../lib/useLoad';
import type { InscriptionCard, Network, TransferPlan } from '../../lib/types';
import { Button, Callout, Chunked, CopyButton, Dialog, Empty, Field, PageHead, Pill, Segmented, TabPanel, Tabs } from '../../ui';
import { InscriptionContent } from './Viewer';

type Tab = 'mine' | 'gallery' | 'mempool';

function Card({ c, onOpen }: { c: InscriptionCard; onOpen: (c: InscriptionCard) => void }) {
  return (
    <button className="ins-card" onClick={() => onOpen(c)}>
      <div className="ins-thumb"><InscriptionContent id={c.id} kind={c.kind} number={c.number} contentLength={c.contentLength} compact /></div>
      <div className="ins-meta">
        <strong><span className="sr-only">Open inscription </span>#{c.number}</strong>
        <span className="small muted">{c.contentType ?? c.kind}</span>
        {c.genesisTime && <span className="small faint">{timeAgo(c.genesisTime)}</span>}
      </div>
    </button>
  );
}

function SendInscription({ card, onClose }: { card: InscriptionCard; onClose: () => void }) {
  const { settings, openEditor, toast } = useApp();
  const network = (settings?.node.network ?? 'mainnet') as Network;
  const [to, setTo] = useState('');
  const [rate, setRate] = useState('2');
  const [plan, setPlan] = useState<TransferPlan | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  let addrErr: string | null = null;
  let notTaproot = false;
  if (to.trim()) {
    try {
      notTaproot = decodeAddress(to.trim(), PARAMS[network]).kind !== 'p2tr';
    } catch (e) {
      addrErr = (e as Error).message;
    }
  }
  return (
    <Dialog
      title={`Send inscription #${card.number}`}
      onClose={onClose}
      wide
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          {!plan ? (
            <Button variant="primary" busy={busy} disabled={!to.trim() || !!addrErr} icon={<ArrowRight aria-hidden="true" />} onClick={async () => {
              setBusy(true); setErr(null);
              try { setPlan(await api.ordPlanTransfer(card.id, to.trim(), Number(rate) || 1)); } catch (e) { setErr((e as { message: string }).message); } finally { setBusy(false); }
            }}>Prepare transfer</Button>
          ) : (
            <Button variant="primary" busy={busy} icon={<ArrowRight aria-hidden="true" />} onClick={async () => {
              setBusy(true); setErr(null);
              try { const v = await api.ordBuildTransfer(plan); onClose(); toast('info', 'Review and sign the inscription transfer.'); openEditor(v); } catch (e) { setErr((e as { message: string }).message); } finally { setBusy(false); }
            }}>Review and sign</Button>
          )}
        </>
      }
    >
      <div className="grid grid-2">
        <div className="ins-thumb" style={{ borderRadius: 12, border: '1px solid var(--border)', maxHeight: 280 }}><InscriptionContent id={card.id} kind={card.kind} number={card.number} compact /></div>
        <div className="stack">
          <Field label="Recipient address" htmlFor="ins-to" error={addrErr} hint="Use the recipient's Ordinals (Taproot, gb1p...) address.">
            <input id="ins-to" className="input mono" value={to} onChange={(e) => { setTo(e.target.value); setPlan(null); }} />
          </Field>
          {notTaproot && <Callout kind="caution"><p>This is not a Taproot address. Make sure the recipient's wallet understands inscriptions, or it may spend it by accident.</p></Callout>}
          <Field label="Fee rate" htmlFor="ins-fee">
            <div className="input-group" style={{ maxWidth: '14rem' }}><input id="ins-fee" className="input num" value={rate} onChange={(e) => { setRate(e.target.value); setPlan(null); }} /><span className="input-suffix">sat/vB</span></div>
          </Field>
        </div>
      </div>
      {plan && (
        <section aria-label="Transfer plan">
          <h3>How the inscription moves</h3>
          <ol>
            {plan.outputs.map((o, i) => (
              <li key={i} style={{ marginBottom: '0.5rem' }}>
                <strong>{o.role === 'recipient' ? 'Recipient receives the inscription' : o.role === 'padding' ? 'Sats before the inscription come back to you' : 'Change back to you'}</strong>: {formatAmount(o.value, 'BSTY')}
                {o.role === 'recipient' && <div className="small"><Chunked value={o.address} /></div>}
              </li>
            ))}
          </ol>
          <p>Fee: <strong>{formatAmount(plan.fee, 'BSTY')}</strong> for about {plan.vsize} vB. The inscription is the first input, so it lands exactly in the recipient output. The wallet checks this again before you sign.</p>
        </section>
      )}
      {err && <Callout kind="danger" role="alert"><p>{err}</p></Callout>}
    </Dialog>
  );
}

function Detail({ card, mine, onClose }: { card: InscriptionCard; mine: boolean; onClose: () => void }) {
  const { settings } = useApp();
  const d = useLoad(() => api.ordInscription(card.id), [card.id]);
  const t = useLoad(() => api.ordTransfers(card.id), [card.id]);
  const [sending, setSending] = useState(false);
  const link = `${settings?.ordinals.server_url ?? 'https://ordpool.globalboost.ai'}/inscription/${card.id}`;
  if (sending) return <SendInscription card={card} onClose={onClose} />;
  return (
    <Dialog title={`Inscription #${card.number.toLocaleString()}`} onClose={onClose} wide footer={
      <>
        <CopyButton text={link} label="Copy link" />
        {mine && <Button variant="primary" icon={<SendIcon aria-hidden="true" />} onClick={() => setSending(true)}>Send</Button>}
      </>
    }>
      <div className="grid grid-2">
        <div>
          <div style={{ border: '1px solid var(--border)', borderRadius: 12, overflow: 'hidden', background: 'var(--code-bg)', minHeight: 240, display: 'grid', placeItems: 'center' }}>
            <InscriptionContent id={card.id} kind={card.kind} number={card.number} contentLength={card.contentLength} />
          </div>
          <p className="small muted" style={{ marginTop: '0.5rem' }}><ShieldCheck size={16} aria-hidden="true" /> Shown in a sealed viewer: content cannot reach the internet or your wallet.</p>
        </div>
        <dl className="kv">
          <dt>Type</dt><dd>{card.contentType} ({formatBytes(card.contentLength)})</dd>
          <dt>Owner</dt><dd>{d.data?.address ? <Chunked value={d.data.address} /> : '...'}{mine && <> <Pill kind="ok">You</Pill></>}</dd>
          <dt>Sat point</dt><dd className="mono small">{d.data?.location?.satpoint ?? card.location ?? 'lost'}</dd>
          <dt>Sat</dt><dd>{d.data?.sat != null ? String(d.data.sat) : '...'}{d.data?.satInfo?.rarity ? ` (${String(d.data.satInfo.rarity)})` : ''}</dd>
          <dt>Created</dt><dd>{card.genesisTime ? dateTime(card.genesisTime) : '...'}, block {card.genesisHeight?.toLocaleString()}</dd>
          <dt>Postage</dt><dd>{card.outputValue != null ? formatAmount(card.outputValue, 'BSTY') : ''}</dd>
          <dt>Transfers</dt><dd>{d.data?.transferCount ?? '...'}</dd>
          <dt>Id</dt><dd className="mono small" style={{ wordBreak: 'break-all' }}>{card.id}</dd>
        </dl>
      </div>
      <h3>History</h3>
      {t.data ? (
        <ol>
          {t.data.map((x) => (
            <li key={x.txid + x.kind}>
              <strong>{x.kind === 'genesis' ? 'Inscribed' : 'Transferred'}</strong> {x.time ? dateTime(x.time) : ''} to <span className="mono small">{x.address ? shortId(x.address, 8) : 'unknown'}</span>
            </li>
          ))}
        </ol>
      ) : <div className="skeleton" style={{ height: '3rem' }} />}
      {mine && (
        <Callout kind="info" title="Selling or trading">
          <p>Share the link with a buyer and use Send once you have been paid, or have the buyer's wallet create a PSBT offer that you check and sign in the Transaction editor. Trustless one-step offers are on the roadmap.</p>
        </Callout>
      )}
    </Dialog>
  );
}

function Mempool() {
  const { unit } = useApp();
  const m = useLoad(() => api.ordMempool(), []);
  const [live, setLive] = useState(true);
  useEffect(() => {
    if (!live) return;
    const t = setInterval(() => m.reload(), 10_000);
    return () => clearInterval(t);
  }, [live, m.reload]);
  if (m.error) return <Callout kind="caution" title="Could not reach the Ordinals server"><p>{m.error.message}</p></Callout>;
  if (!m.data) return <div className="skeleton" style={{ height: '14rem' }} />;
  const s = m.data.summary;
  return (
    <div className="stack">
      <div className="row">
        <span className="muted">Live from {m.data.server}. Updated {new Date(s.updatedAt).toLocaleTimeString()}.</span>
        <span className="spacer" />
        <label className="check"><input type="checkbox" checked={live} onChange={(e) => setLive(e.target.checked)} /><span>Update every 10 seconds</span></label>
        <Button size="sm" icon={<RefreshCw aria-hidden="true" />} onClick={() => m.reload()}>Refresh now</Button>
      </div>
      <div className="grid grid-3">
        <div className="card stat"><span className="stat-label">Waiting transactions</span><span className="stat-value">{s.count.toLocaleString()}</span></div>
        <div className="card stat"><span className="stat-label">Next-block fee</span><span className="stat-value">{s.recommended.fastestFee} sat/vB</span></div>
        <div className="card stat"><span className="stat-label">Economy fee</span><span className="stat-value">{s.recommended.economyFee} sat/vB</span></div>
      </div>
      <section aria-labelledby="pb-h">
        <h3 id="pb-h">Next blocks (projected)</h3>
        <div className="blocks">
          {s.projectedBlocks.map((b) => (
            <div key={b.index} className="block projected">
              <div className="small muted">Block +{b.index + 1}</div>
              <div className="block-fee">~{b.medianFee.toFixed(1)} sat/vB</div>
              <div className="small">{b.txCount} transactions</div>
              <div className="small muted">{b.feeRange[0]} to {b.feeRange[b.feeRange.length - 1]} sat/vB</div>
            </div>
          ))}
        </div>
      </section>
      <section aria-labelledby="rt-h">
        <h3 id="rt-h">Latest transactions</h3>
        <div className="table-wrap">
          <table className="table">
            <thead><tr><th scope="col">Transaction</th><th scope="col">Fee rate</th><th scope="col">Size</th><th scope="col">Inscriptions</th><th scope="col" className="amount">Value</th></tr></thead>
            <tbody>
              {m.data.recent.map((t) => (
                <tr key={t.txid}>
                  <td className="mono small">{shortId(t.txid, 10)}</td>
                  <td className="num">{t.feeRate.toFixed(1)} sat/vB</td>
                  <td className="num">{t.vsize} vB</td>
                  <td>{t.inscriptions > 0 ? <Pill kind="info" icon={<Gem aria-hidden="true" />}>{t.inscriptions}</Pill> : <span className="faint">None</span>}</td>
                  <td className="amount">{formatAmount(t.value, unit)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  );
}

export function Ordinals() {
  const { navigate, settings, wallet, toast, refreshWallet, bumpData } = useApp();
  const [tab, setTab] = useState<Tab>('mine');
  const [kind, setKind] = useState('');
  const [page, setPage] = useState(0);
  const [open, setOpen] = useState<{ c: InscriptionCard; mine: boolean } | null>(null);
  const mine = useLoad(() => (wallet ? api.ordWalletInscriptions() : Promise.resolve(null)), [wallet?.name]);
  const gallery = useLoad(() => (tab === 'gallery' ? api.ordInscriptions(page, kind || undefined) : Promise.resolve(null)), [tab, page, kind]);

  useEffect(() => {
    if (mine.data?.protected_now) {
      toast('success', `Froze ${mine.data.protected_now} coin(s) holding inscriptions so they are not spent by accident.`);
      refreshWallet();
      bumpData();
    }
  }, [mine.data, toast, refreshWallet, bumpData]);

  if (settings && !settings.ordinals.enabled) {
    return <Empty icon={<Gem size={32} />} title="Ordinals is turned off"><p>Turn it on in Settings to browse inscriptions.</p><Button onClick={() => navigate('settings')}>Settings</Button></Empty>;
  }

  return (
    <>
      <PageHead title="Ordinals" intro="GlobalBoost inscriptions: images, text and more written into individual sats. View them safely, see who owns them, and send yours." helpTopic="ordinals" onHelp={(t) => navigate('help', { helpTopic: t })} />
      <Tabs<Tab>
        label="Ordinals sections"
        value={tab}
        onChange={setTab}
        tabs={[
          { id: 'mine', label: 'My inscriptions', icon: <Wallet aria-hidden="true" /> },
          { id: 'gallery', label: 'Gallery', icon: <Images aria-hidden="true" /> },
          { id: 'mempool', label: 'Live mempool', icon: <Activity aria-hidden="true" /> },
        ]}
      />
      {tab === 'mine' && (
        <TabPanel id="mine">
          {!wallet && <Callout kind="info"><p>Open a wallet to see its inscriptions.</p></Callout>}
          {mine.error && <Callout kind="caution" title="Could not check inscriptions"><p>{mine.error.message}</p></Callout>}
          {mine.loading && !mine.data && wallet && <div className="skeleton" style={{ height: '12rem' }} />}
          {mine.data && (
            <>
              <div className="row" style={{ marginBottom: '1rem' }}>
                <span className="muted">Checked {mine.data.addresses_checked} addresses with coins. {settings?.ordinals.protect_inscriptions ? 'Coins holding inscriptions are frozen automatically.' : ''}</span>
                <span className="spacer" />
                <Button size="sm" icon={<RefreshCw aria-hidden="true" />} onClick={() => mine.reload()}>Check again</Button>
              </div>
              {mine.data.inscriptions.length === 0 ? (
                <Empty icon={<Gem size={32} />} title="No inscriptions in this wallet">Receive inscriptions on a Taproot (gb1p) address from the Receive screen.</Empty>
              ) : (
                <div className="gallery">{mine.data.inscriptions.map((c) => <Card key={c.id} c={c} onOpen={(x) => setOpen({ c: x, mine: true })} />)}</div>
              )}
            </>
          )}
        </TabPanel>
      )}
      {tab === 'gallery' && (
        <TabPanel id="gallery">
          <div className="row" style={{ marginBottom: '1rem' }}>
            <Segmented
              label="Content type"
              value={kind}
              onChange={(k) => { setKind(k); setPage(0); }}
              options={[{ id: '', label: 'All' }, { id: 'image', label: 'Images' }, { id: 'svg', label: 'SVG' }, { id: 'text', label: 'Text' }, { id: 'html', label: 'HTML' }, { id: 'json', label: 'JSON' }]}
            />
          </div>
          {gallery.error && <Callout kind="caution" title="Could not reach the Ordinals server"><p>{gallery.error.message}</p></Callout>}
          {gallery.data && (
            <>
              <p className="muted">{gallery.data.total.toLocaleString()} inscriptions, newest first.</p>
              <div className="gallery">{gallery.data.inscriptions.map((c) => <Card key={c.id} c={c} onOpen={(x) => setOpen({ c: x, mine: (mine.data?.inscriptions ?? []).some((m) => m.id === x.id) })} />)}</div>
              <div className="btn-row" style={{ marginTop: '1rem' }}>
                <Button disabled={page === 0} onClick={() => setPage(page - 1)}>Newer</Button>
                <span>Page {page + 1}</span>
                <Button disabled={(page + 1) * gallery.data.limit >= gallery.data.total} onClick={() => setPage(page + 1)}>Older</Button>
              </div>
            </>
          )}
        </TabPanel>
      )}
      {tab === 'mempool' && <TabPanel id="mempool"><Mempool /></TabPanel>}
      {open && <Detail card={open.c} mine={open.mine} onClose={() => setOpen(null)} />}
      <p className="small muted" style={{ marginTop: '1.5rem' }}><Share2 size={14} aria-hidden="true" /> Data from {settings?.ordinals.server_url}{settings?.tor.mode !== 'off' ? ' over Tor' : ''}. Run your own Ordpool GlobalBoost for full privacy.</p>
    </>
  );
}
