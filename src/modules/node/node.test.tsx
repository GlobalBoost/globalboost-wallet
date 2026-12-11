// The built-in node, the first-run choice and the Miner screen in the full app, against
// the pretend backend (src/lib/mock.ts), which simulates the node starting and stopping.
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { AppProvider } from '../../lib/appstate';
import { App } from '../../App';
import { invoke, resetMockNode } from '../../lib/mock';
import type { InternalMiner, MinerStatus, Settings, WalletAddress } from '../../lib/types';

beforeEach(async () => {
  resetMockNode();
  await invoke('solo_stop');
  const s = (await invoke('get_settings')) as Settings;
  await invoke('save_settings', { settings: { ...s, first_run_done: true } });
});
afterEach(() => {
  cleanup();
  document.documentElement.removeAttribute('style');
  document.documentElement.removeAttribute('data-theme');
});

const nav = () => document.querySelector('nav.nav') as HTMLElement;

async function startApp() {
  render(<AppProvider><App /></AppProvider>);
  await screen.findByText('Block 470,312', {}, { timeout: 5000 });
}

async function go(label: string) {
  await act(async () => fireEvent.click(within(nav()).getByRole('button', { name: new RegExp(`^${label}$`) })));
  await act(() => new Promise((r) => setTimeout(r, 50)));
}

describe('built-in node', () => {
  it('the menu and Overview lead to Node and Miner', async () => {
    await startApp();
    expect(within(nav()).getByRole('button', { name: /^Node$/ })).toBeTruthy();
    expect(within(nav()).getByRole('button', { name: /^Miner$/ })).toBeTruthy();
    const main = document.getElementById('main')!;
    expect(within(main).getByRole('button', { name: 'Node' })).toBeTruthy();
    await act(async () => fireEvent.click(within(main).getByRole('button', { name: 'Miner' })));
    expect(await screen.findByRole('heading', { level: 1, name: 'Miner' })).toBeTruthy();
  });

  it('Node shows progress, height, peers, disk use and a plain explanation', async () => {
    await startApp();
    await go('Node');
    expect(await screen.findByText('Running')).toBeTruthy();
    expect(screen.getByText('Up to date')).toBeTruthy();
    expect(screen.getByRole('progressbar', { name: 'Blockchain download progress' })).toBeTruthy();
    expect(screen.getByText('470,312')).toBeTruthy();
    expect(screen.getByText('9 peers')).toBeTruthy();
    expect(screen.getByText('Connects through Tor')).toBeTruthy();
    expect(screen.getByText(/1\.\d+ GB/)).toBeTruthy();
    expect(screen.getByText(/It is included with the wallet: there is nothing else to install/)).toBeTruthy();
    expect(screen.getByText('What is a node?')).toBeTruthy();
  });

  it('stop and start: the wallet waits while the node starts, then connects', async () => {
    await startApp();
    await go('Node');
    await screen.findByText('Running');
    await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Stop' })));
    await waitFor(() => expect(screen.getByText('Stopped')).toBeTruthy(), { timeout: 4000 });
    await waitFor(() => expect(screen.getByRole('button', { name: /Node offline/ })).toBeTruthy(), { timeout: 4000 });

    await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Start the node' })));
    // While it loads: "Starting node" at the top, the node's own progress text on the screen.
    expect(await screen.findByRole('button', { name: /Starting node/ }, { timeout: 3000 })).toBeTruthy();
    expect(screen.getAllByText(/Loading block index/).length).toBeGreaterThan(0);
    // Then the wallet connects by itself.
    await screen.findByText('Block 470,312', {}, { timeout: 8000 });
  });

  it('disk space: choosing every block is saved', async () => {
    await startApp();
    await go('Node');
    await screen.findByText('Running');
    const every = screen.getByRole('radio', { name: /Every block/ });
    expect(screen.getByRole('radio', { name: /About 2 GB/ }).getAttribute('aria-checked')).toBe('true');
    await act(async () => fireEvent.click(every));
    await waitFor(async () => expect(((await invoke('get_settings')) as Settings).node.prune_mib).toBe(0));
    await waitFor(() => expect(screen.getByRole('radio', { name: /Every block/ }).getAttribute('aria-checked')).toBe('true'), { timeout: 4000 });
  });

  it('first launch: a welcome with the built-in node chosen, which then starts', async () => {
    const s = (await invoke('get_settings')) as Settings;
    await invoke('save_settings', { settings: { ...s, first_run_done: false, node: { ...s.node, backend: 'local_node' } } });
    render(<AppProvider><App /></AppProvider>);
    const d = await screen.findByRole('dialog', { name: 'Welcome to GlobalBoost Wallet' }, { timeout: 5000 });
    const builtIn = within(d).getByRole('radio', { name: /Built-in node \(recommended\)/ });
    expect(builtIn.getAttribute('aria-checked')).toBe('true');
    expect(d.textContent).toContain('nothing else to install');
    await act(async () => fireEvent.click(within(d).getByRole('button', { name: 'Continue' })));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull(), { timeout: 4000 });
    const saved = (await invoke('get_settings')) as Settings;
    expect(saved.first_run_done).toBe(true);
    expect(saved.node.backend).toBe('bundled_node');
    expect(await screen.findByRole('heading', { level: 1, name: 'Node' })).toBeTruthy();
  });
});

describe('Miner', () => {
  it('solo mining pays to a chosen wallet address and shows earnings and the log', async () => {
    const addresses = (await invoke('list_addresses')) as WalletAddress[];
    expect(addresses[0].label).toBe('Mining');
    await startApp();
    await go('Miner');
    expect(screen.getByText(/The optimized yescrypt miner is included with the wallet: nothing to download/)).toBeTruthy();
    await act(async () => fireEvent.click(screen.getByRole('radio', { name: 'Address in this wallet' })));
    const select = (await screen.findByLabelText('Wallet address')) as HTMLSelectElement;
    await waitFor(() => expect(select.options.length).toBe(addresses.length + 1));
    const pick = addresses[2].address;
    fireEvent.change(select, { target: { value: pick } });
    await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Start solo mining' })));
    await waitFor(async () => expect(((await invoke('miner_status')) as MinerStatus).solo?.address).toBe(pick));
    expect(await screen.findByRole('button', { name: 'Stop mining' }, { timeout: 5000 })).toBeTruthy();
    const perDay = () => screen.getByText('Estimated per day').parentElement!.querySelector('.stat-value')!.textContent;
    await waitFor(() => expect(perDay()).toMatch(/^[\d.,]+ BSTY$/), { timeout: 5000 });
    expect(screen.getByText('Block reward').parentElement!.textContent).toContain('25 BSTY');
    expect(screen.getByText(/found block 469140/)).toBeTruthy();
    // The wallet stayed locked.
    expect(screen.getByRole('button', { name: /^Locked/ })).toBeTruthy();
  });

  it('another address is checked before mining can start', async () => {
    await startApp();
    await go('Miner');
    await act(async () => fireEvent.click(screen.getByRole('radio', { name: 'Another address' })));
    const input = screen.getByLabelText('BSTY address');
    fireEvent.change(input, { target: { value: 'gb1qw508d6qejxtdg4y5r3zarvary0c5xw7k2j3wsv' } });
    expect(screen.getByRole('alert').textContent).toMatch(/typing mistake/);
    expect((screen.getByRole('button', { name: 'Start solo mining' }) as HTMLButtonElement).disabled).toBe(true);
    fireEvent.change(input, { target: { value: 'gb1qw508d6qejxtdg4y5r3zarvary0c5xw7k2j3wsu' } });
    expect(screen.getByText('Valid BSTY address')).toBeTruthy();
    await waitFor(() => expect((screen.getByRole('button', { name: 'Start solo mining' }) as HTMLButtonElement).disabled).toBe(false));
    await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Start solo mining' })));
    await waitFor(async () => expect(((await invoke('miner_status')) as { solo: InternalMiner }).solo.address).toBe('gb1qw508d6qejxtdg4y5r3zarvary0c5xw7k2j3wsu'));
  });

  it('pool mining: one click fills in a wallet address for payouts', async () => {
    await startApp();
    await go('Miner');
    await act(async () => fireEvent.click(screen.getByRole('radio', { name: /Pool/ })));
    const fill = screen.getByRole('button', { name: 'Use an address from this wallet' }) as HTMLButtonElement;
    await waitFor(() => expect(fill.disabled).toBe(false), { timeout: 4000 }); // once the wallet has loaded
    await act(async () => fireEvent.click(fill));
    await waitFor(() => expect((screen.getByLabelText('User name') as HTMLInputElement).value).toMatch(/^gb1q[a-z0-9]+\.wallet$/));
    fireEvent.change(screen.getByLabelText('Pool address'), { target: { value: 'stratum+tcp://pool.example.com:3333' } });
    await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Start pool mining' })));
    expect(await screen.findByText('Connected', {}, { timeout: 4000 })).toBeTruthy();
    expect(screen.getByText('Accepted shares')).toBeTruthy();
    await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Stop mining' })));
  });
});
