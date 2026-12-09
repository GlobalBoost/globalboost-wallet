import { useState } from 'react';
import { FolderOpen, HardDrive, KeyRound, Lock, Plus, Save, ScanLine, Wallet } from 'lucide-react';
import { useApp } from '../../lib/appstate';
import { api, pickSavePath, isTauri } from '../../lib/api';
import { useLoad } from '../../lib/useLoad';
import { Button, Callout, Field, PageHead } from '../../ui';

type Kind = 'standard' | 'watch_only' | 'hardware';

export function Wallets() {
  const { navigate, toast, refreshWallet, wallet, node, requestUnlock } = useApp();
  const list = useLoad(() => api.listWallets(), [node?.connected]);
  const [name, setName] = useState('');
  const [kind, setKind] = useState<Kind>('standard');
  const [pw, setPw] = useState('');
  const [pw2, setPw2] = useState('');
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [wif, setWif] = useState('');
  const [rescan, setRescan] = useState(true);

  const open = async (n: string) => {
    try {
      await api.openWallet(n);
      await refreshWallet();
      toast('success', `Opened "${n}".`);
      navigate('dashboard');
    } catch (e) {
      toast('error', (e as { message: string }).message);
    }
  };

  const create = async () => {
    setErr(null);
    if (kind === 'standard' && pw !== pw2) return setErr('The two passwords are different.');
    setBusy(true);
    try {
      await api.createWallet(name.trim(), kind, kind === 'standard' ? pw : undefined);
      setPw('');
      setPw2('');
      await refreshWallet();
      list.reload();
      toast('success', `Wallet "${name.trim()}" created. Make a backup now.`);
    } catch (e) {
      setErr((e as { message: string }).message);
    } finally {
      setBusy(false);
    }
  };

  const backup = async () => {
    if (!isTauri()) return toast('info', 'Backups are saved from the desktop app.');
    const path = await pickSavePath(`${wallet?.name ?? 'wallet'}-backup.dat`, [{ name: 'Wallet backup', extensions: ['dat'] }]);
    if (!path) return;
    try {
      await api.backupWallet(path);
      toast('success', 'Backup saved. Keep a copy somewhere safe and offline.');
    } catch (e) {
      toast('error', (e as { message: string }).message);
    }
  };

  const importPaper = async () => {
    try {
      const r = await api.importPaperWallet(wif, rescan);
      setWif('');
      toast('success', `Imported paper wallet ${r.address}${r.rescanning ? '. Searching the blockchain for its coins; this can take a while.' : '.'}`);
      refreshWallet();
    } catch (e) {
      const err = e as { code: string; message: string };
      if (err.code === 'rpc_-13' && (await requestUnlock())) return importPaper();
      toast('error', err.message);
    }
  };

  const names = Array.from(new Set([...(list.data?.loaded ?? []), ...(list.data?.on_disk ?? [])]));

  return (
    <>
      <PageHead title="Wallets" intro="Wallets are kept by your GlobalBoost node. Private keys never leave it and are encrypted with your password." helpTopic="getting-started" onHelp={(t) => navigate('help', { helpTopic: t })} />
      <div className="grid grid-2">
        <section className="card stack" aria-labelledby="w-list">
          <h2 id="w-list">Your wallets</h2>
          {list.error && <Callout kind="caution"><p>{list.error.message}</p></Callout>}
          {names.length === 0 && !list.loading && <p className="muted">No wallets yet. Create one on the right.</p>}
          <ul style={{ listStyle: 'none', padding: 0, margin: 0 }} className="stack">
            {names.map((n) => (
              <li key={n} className="row" style={{ borderBottom: '1px solid var(--border)', paddingBottom: '0.75rem' }}>
                <Wallet aria-hidden="true" />
                <strong>{n || '(default wallet)'}</strong>
                {list.data?.current === n && <span className="pill ok">Open</span>}
                <span className="spacer" />
                {list.data?.current !== n && <Button size="sm" icon={<FolderOpen aria-hidden="true" />} onClick={() => open(n)}>Open</Button>}
              </li>
            ))}
          </ul>
          {wallet && (
            <>
              <hr />
              <h3>Protect "{wallet.name}"</h3>
              <div className="btn-row">
                <Button icon={<Save aria-hidden="true" />} onClick={backup} tip="Save a copy of the wallet file. Restore it in GlobalBoost Core if this computer fails.">Back up wallet</Button>
                {!wallet.encrypted && !wallet.watch_only && (
                  <Button icon={<Lock aria-hidden="true" />} onClick={async () => {
                    const p = window.prompt('Choose a wallet password (at least 8 characters). Write it down: it cannot be recovered.');
                    if (!p) return;
                    try { await api.encryptWallet(p); toast('success', 'Wallet encrypted. The node may restart the wallet.'); refreshWallet(); } catch (e) { toast('error', (e as { message: string }).message); }
                  }}>Encrypt with a password</Button>
                )}
              </div>
            </>
          )}
        </section>

        <section className="card stack" aria-labelledby="w-new">
          <h2 id="w-new">Create a wallet</h2>
          <div role="radiogroup" aria-label="Wallet type" className="choice-grid">
            <button type="button" role="radio" aria-checked={kind === 'standard'} className="choice" onClick={() => setKind('standard')}>
              <strong><KeyRound size={18} aria-hidden="true" /> Standard</strong><span>Keys kept by your node, encrypted with a password.</span>
            </button>
            <button type="button" role="radio" aria-checked={kind === 'hardware'} className="choice" onClick={() => setKind('hardware')}>
              <strong><HardDrive size={18} aria-hidden="true" /> Hardware wallet</strong><span>Keys stay on a USB device. Needs GlobalBoost Core started with -signer (HWI).</span>
            </button>
            <button type="button" role="radio" aria-checked={kind === 'watch_only'} className="choice" onClick={() => setKind('watch_only')}>
              <strong><ScanLine size={18} aria-hidden="true" /> Watch-only</strong><span>No keys. Watch addresses or descriptors; sign elsewhere.</span>
            </button>
          </div>
          <Field label="Wallet name" htmlFor="w-name"><input id="w-name" className="input" value={name} onChange={(e) => setName(e.target.value)} /></Field>
          {kind === 'standard' && (
            <div className="grid grid-2">
              <Field label="Password" htmlFor="w-pw" hint="At least 8 characters. Write it down; it cannot be recovered."><input id="w-pw" type="password" className="input" autoComplete="new-password" value={pw} onChange={(e) => setPw(e.target.value)} /></Field>
              <Field label="Password again" htmlFor="w-pw2"><input id="w-pw2" type="password" className="input" autoComplete="new-password" value={pw2} onChange={(e) => setPw2(e.target.value)} /></Field>
            </div>
          )}
          {kind === 'hardware' && (
            <Callout kind="info" title="Hardware wallets and BSTY">
              <p>Signing works through GlobalBoost Core's external signer support (HWI). Devices in Bitcoin mode display gb1 addresses as bc1 with the same characters after the prefix; the guide explains how to verify. For air-gapped devices use Multisig or the Transaction editor with SD card or QR.</p>
            </Callout>
          )}
          {err && <Callout kind="danger" role="alert"><p>{err}</p></Callout>}
          <div><Button variant="primary" icon={<Plus aria-hidden="true" />} busy={busy} disabled={!name.trim()} onClick={create}>Create wallet</Button></div>
        </section>
      </div>

      <section className="card stack" style={{ marginTop: '1.5rem' }} aria-labelledby="w-paper">
        <h2 id="w-paper">Import a paper wallet</h2>
        <p className="muted">Add a paper wallet's private key to the open wallet so you can spend its coins. Keys from every GlobalBoost version are accepted, including old GlobalBoost-Y 0.16 and 0.17 keys.</p>
        <Callout kind="caution"><p>After importing, send the coins to a new address in this wallet. The paper copy of the key should then be treated as used.</p></Callout>
        <Field label="Private key (WIF)" htmlFor="w-wif" hint="Starts with 5, K, L, 7, 8 or X. It is passed straight to your node.">
          <input id="w-wif" type="password" className="input mono" autoComplete="off" value={wif} onChange={(e) => setWif(e.target.value)} />
        </Field>
        <label className="check"><input type="checkbox" checked={rescan} onChange={(e) => setRescan(e.target.checked)} /><span>Search the blockchain for coins on this key (recommended)</span></label>
        <div><Button variant="primary" disabled={!wif.trim() || !wallet} onClick={importPaper}>Import key</Button></div>
      </section>
    </>
  );
}
