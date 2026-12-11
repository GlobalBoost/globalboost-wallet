import { useEffect, useState } from 'react';
import { ArrowRight } from 'lucide-react';
import { useApp } from '../../lib/appstate';
import { api } from '../../lib/api';
import type { LocalNodeProbe, Settings } from '../../lib/types';
import { Button, Dialog } from '../../ui';

type Choice = Settings['node']['backend'];

/** First launch: how the wallet reaches the blockchain. The built-in node is the easy path. */
export function Welcome() {
  const { settings, saveSettings, info, reconnect, navigate, toast } = useApp();
  const [choice, setChoice] = useState<Choice>('bundled_node');
  const [probe, setProbe] = useState<LocalNodeProbe | null>(null);
  const [busy, setBusy] = useState(false);
  const included = info?.node_bundled !== false;

  useEffect(() => {
    if (settings && !settings.first_run_done) api.detectLocalNode().then(setProbe).catch(() => undefined);
  }, [settings?.first_run_done]);
  useEffect(() => {
    if (!included) setChoice('local_node');
  }, [included]);

  if (!settings || settings.first_run_done) return null;

  const options: { id: Choice; title: string; desc: string; note?: string; disabled?: boolean }[] = [
    {
      id: 'bundled_node',
      title: 'Built-in node (recommended)',
      desc: 'Included with the wallet, nothing else to install. It starts when the wallet opens and uses about 2 GB of disk space.',
      note: included ? undefined : 'Not included in this copy of the wallet.',
      disabled: !included,
    },
    {
      id: 'local_node',
      title: 'GlobalBoost Core on this computer',
      desc: 'Use the GlobalBoost-Y app you already run.',
      note: probe?.cookie_found ? 'It is running on this computer right now.' : undefined,
    },
    { id: 'remote_node', title: 'My node elsewhere', desc: 'A node at home or on a server. You enter its address in Settings next.' },
  ];

  const finish = async () => {
    setBusy(true);
    try {
      await saveSettings({ ...settings, first_run_done: true, node: { ...settings.node, backend: choice } });
      if (choice === 'remote_node') {
        navigate('settings');
      } else {
        const st = await reconnect();
        toast('success', choice === 'bundled_node'
          ? (st.starting ? 'The built-in node is starting. The first download of the blockchain takes a while.' : 'Connected to the built-in node.')
          : 'Connected to GlobalBoost Core on this computer.');
        if (choice === 'bundled_node') navigate('node');
      }
    } catch (e) {
      toast('error', (e as { message: string }).message);
      navigate(choice === 'bundled_node' ? 'node' : 'settings');
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog
      title="Welcome to GlobalBoost Wallet"
      wide
      onClose={() => void saveSettings({ ...settings, first_run_done: true })}
      footer={<Button variant="primary" size="lg" icon={<ArrowRight aria-hidden="true" />} busy={busy} onClick={finish} data-autofocus>Continue</Button>}
    >
      <p>The wallet needs a GlobalBoost node: a program that keeps the blockchain and checks every payment. Choose how to connect. You can change this later in Settings.</p>
      <div role="radiogroup" aria-label="How to connect" className="choice-grid" style={{ gridTemplateColumns: '1fr' }}>
        {options.map((o) => (
          <button key={o.id} type="button" role="radio" aria-checked={choice === o.id} className="choice" disabled={o.disabled} onClick={() => setChoice(o.id)}>
            <strong>{o.title}</strong>
            <span>{o.desc}</span>
            {o.note && <span style={{ color: 'var(--text)' }}>{o.note}</span>}
          </button>
        ))}
      </div>
    </Dialog>
  );
}
