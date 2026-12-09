import { useEffect, useState } from 'react';
import { Cpu, Pickaxe, Play, Square, Users } from 'lucide-react';
import { useApp } from '../../lib/appstate';
import { api, on } from '../../lib/api';
import { formatDuration, formatHashrate } from '../../lib/format';
import type { MinerStatus, PoolSnapshot } from '../../lib/types';
import { Button, Callout, Field, PageHead, Pill, Segmented } from '../../ui';

export function Miner() {
  const { navigate, settings, toast, node } = useApp();
  const [mode, setMode] = useState<'solo' | 'pool'>('solo');
  const [st, setSt] = useState<MinerStatus | null>(null);
  const [threads, setThreads] = useState(settings?.miner.threads ?? 2);
  const [payout, setPayout] = useState('');
  const [pool, setPool] = useState({ url: settings?.miner.pool_url ?? '', user: settings?.miner.pool_user ?? '', password: settings?.miner.pool_password || 'x' });
  const [busy, setBusy] = useState(false);

  const refresh = () => api.minerStatus().then(setSt).catch(() => undefined);
  useEffect(() => {
    refresh();
    const t = setInterval(refresh, 3000);
    const un = on<PoolSnapshot>('pool-miner', (p) => setSt((s) => (s ? { ...s, pool: p } : s)));
    return () => { clearInterval(t); un.then((u) => u()); };
  }, []);

  const solo = st?.solo;
  const soloOn = !!solo?.generate;
  const poolOn = !!st?.pool.running;
  const act = async (fn: () => Promise<unknown>, ok: string) => {
    setBusy(true);
    try { await fn(); toast('success', ok); refresh(); } catch (e) { toast('error', (e as { message: string }).message); } finally { setBusy(false); }
  };

  return (
    <>
      <PageHead title="Mining" intro="Mine BSTY with your computer's processor using the optimized yescrypt miner. Mining uses a lot of power and makes the computer warm; fewer threads keep it cooler and quieter." helpTopic="mining" onHelp={(t) => navigate('help', { helpTopic: t })} />
      <div className="row" style={{ marginBottom: '1rem' }}>
        <Segmented label="Mining mode" value={mode} onChange={setMode} options={[
          { id: 'solo', label: 'Solo (whole blocks to you)', tip: 'Your node builds blocks. You keep the full reward, but finding one can take a long time.' },
          { id: 'pool', label: 'Pool (smaller, steadier payouts)', tip: 'Work with other miners through a pool. Uses the bundled bsty-miner.' },
        ]} />
      </div>
      <div className="grid grid-2">
        <section className="card stack" aria-labelledby="m-set">
          <h2 id="m-set"><Cpu aria-hidden="true" style={{ verticalAlign: '-4px', marginRight: 8 }} />Settings</h2>
          <Field label={`CPU threads: ${threads} of ${st?.cpus ?? '?'}`} htmlFor="m-threads" hint="Using all threads is fastest. Half keeps the computer responsive.">
            <input id="m-threads" type="range" min={1} max={st?.cpus ?? 8} value={threads} onChange={(e) => setThreads(Number(e.target.value))} style={{ width: '100%', minHeight: '2rem' }} />
          </Field>
          {mode === 'solo' ? (
            <>
              {!node?.connected && <Callout kind="caution"><p>Solo mining needs your GlobalBoost node.</p></Callout>}
              {st && !st.solo_supported && node?.connected && <Callout kind="caution" title="Update your node"><p>Solo mining from the wallet needs GlobalBoost Core 25.1 or newer.</p></Callout>}
              <Field label="Payout address (optional)" htmlFor="m-addr" hint="Leave empty to use a new address in this wallet, labelled Mining.">
                <input id="m-addr" className="input mono" value={payout} onChange={(e) => setPayout(e.target.value)} />
              </Field>
              <div className="btn-row">
                {soloOn ? (
                  <Button variant="danger" size="lg" icon={<Square aria-hidden="true" />} busy={busy} onClick={() => act(() => api.soloStop(), 'Mining stopped.')}>Stop mining</Button>
                ) : (
                  <Button variant="primary" size="lg" icon={<Play aria-hidden="true" />} busy={busy} disabled={!st?.solo_supported} onClick={() => act(() => api.soloStart(threads, payout || undefined), 'Solo mining started.')}>Start solo mining</Button>
                )}
              </div>
            </>
          ) : (
            <>
              {st && !st.pool_binary_found && <Callout kind="caution" title="Miner not installed"><p>bsty-miner was not found next to the wallet. Download it from github.com/GlobalBoost/bsty-miner and place it in the wallet's folder.</p></Callout>}
              <Field label="Pool address" htmlFor="m-url" hint="From your pool's getting-started page, e.g. stratum+tcp://pool.example.com:3333"><input id="m-url" className="input mono" value={pool.url} onChange={(e) => setPool({ ...pool, url: e.target.value })} /></Field>
              <Field label="User name" htmlFor="m-user" hint="Usually your BSTY address, optionally followed by .workername"><input id="m-user" className="input mono" value={pool.user} onChange={(e) => setPool({ ...pool, user: e.target.value })} /></Field>
              <Field label="Password" htmlFor="m-pass" hint="Often just x, or pool options."><input id="m-pass" className="input mono" value={pool.password} onChange={(e) => setPool({ ...pool, password: e.target.value })} /></Field>
              {settings?.tor.mode !== 'off' && <Callout kind="info"><p>Pool mining connects directly to the pool, not through Tor. The pool sees your IP address.</p></Callout>}
              <div className="btn-row">
                {poolOn ? (
                  <Button variant="danger" size="lg" icon={<Square aria-hidden="true" />} busy={busy} onClick={() => act(() => api.poolStop(), 'Pool mining stopped.')}>Stop mining</Button>
                ) : (
                  <Button variant="primary" size="lg" icon={<Users aria-hidden="true" />} busy={busy} disabled={!pool.url || !pool.user} onClick={() => act(() => api.poolStart({ ...pool, threads, cpu_priority: 0, tls_verify: true }), 'Connecting to the pool...')}>Start pool mining</Button>
                )}
              </div>
            </>
          )}
        </section>

        <section className="card stack" aria-labelledby="m-stat" aria-live="polite">
          <h2 id="m-stat"><Pickaxe aria-hidden="true" style={{ verticalAlign: '-4px', marginRight: 8 }} />Status</h2>
          {mode === 'solo' ? (
            <>
              <div className="row"><Pill kind={soloOn ? 'ok' : undefined}>{solo?.state ?? 'stopped'}</Pill>{solo?.codepath && <Pill kind="info">{solo.codepath} / {solo.sha256}</Pill>}</div>
              <div className="grid grid-2">
                <div className="stat"><span className="stat-label">Your hashrate</span><span className="stat-value">{formatHashrate(solo?.hashespersec ?? 0)}</span></div>
                <div className="stat"><span className="stat-label">Network hashrate</span><span className="stat-value">{formatHashrate(st?.network_hashrate ?? 0)}</span></div>
                <div className="stat"><span className="stat-label">Blocks found</span><span className="stat-value">{solo?.blocksfound ?? 0}</span></div>
                <div className="stat"><span className="stat-label">Average time to a block</span><span className="stat-value">{st?.expected_block_secs ? formatDuration(st.expected_block_secs) : '...'}</span></div>
              </div>
              <p className="small muted">Solo mining is luck: you may wait a long time, then find several blocks close together. Rewards can be spent after 100 confirmations.</p>
            </>
          ) : (
            <>
              <div className="row"><Pill kind={st?.pool.stats.connected ? 'ok' : poolOn ? 'warn' : undefined}>{st?.pool.stats.connected ? 'Connected' : poolOn ? 'Connecting' : 'Stopped'}</Pill>{st?.pool.stats.code_path && <Pill kind="info">{st.pool.stats.code_path}</Pill>}</div>
              <div className="grid grid-2">
                <div className="stat"><span className="stat-label">Hashrate</span><span className="stat-value">{formatHashrate(st?.pool.stats.hashrate ?? 0)}</span></div>
                <div className="stat"><span className="stat-label">Accepted shares</span><span className="stat-value">{st?.pool.stats.accepted ?? 0} / {st?.pool.stats.submitted ?? 0}</span></div>
                <div className="stat"><span className="stat-label">Efficiency</span><span className="stat-value">{st?.pool.stats.efficiency != null ? `${st.pool.stats.efficiency}%` : '...'}</span></div>
                <div className="stat"><span className="stat-label">Block candidates</span><span className="stat-value">{st?.pool.stats.block_candidates ?? 0}</span></div>
              </div>
              {st?.pool.stats.last_error && <Callout kind="caution"><p>{st.pool.stats.last_error}</p></Callout>}
              <details open={poolOn}><summary>Miner log</summary><pre className="log">{(st?.pool.log_tail ?? []).join('\n') || 'No output yet.'}</pre></details>
            </>
          )}
        </section>
      </div>
    </>
  );
}
