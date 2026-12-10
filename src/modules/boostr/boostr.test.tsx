// Boostr rooms in the full app, against the pretend backend (which records the links it
// was asked to open instead of starting a browser). The mock wallet starts locked.
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { AppProvider } from '../../lib/appstate';
import { App } from '../../App';
import { boostrOpened, invoke, resetMockBoostr } from '../../lib/mock';
import type { Settings, Tx } from '../../lib/types';

const JOIN = 'https://boostr.live/join/';

beforeEach(() => resetMockBoostr());
afterEach(() => {
  cleanup();
  document.documentElement.removeAttribute('style');
  document.documentElement.removeAttribute('data-theme');
});

async function startApp() {
  render(<AppProvider><App /></AppProvider>);
  // Wait until settings and the (locked) wallet have loaded.
  await screen.findByRole('button', { name: /^Locked/ }, { timeout: 5000 });
}

async function go(label: string) {
  const nav = document.querySelector('nav.nav') as HTMLElement;
  await act(async () => fireEvent.click(within(nav).getByRole('button', { name: new RegExp(`^${label}`) })));
  // Navigation moves focus to the page heading on the next frame; let that happen first.
  await act(() => new Promise((r) => setTimeout(r, 50)));
}

/** The open explanation dialog, its room link, and a way to confirm it. */
async function dialog() {
  const d = await screen.findByRole('dialog');
  const link = d.querySelector('.meet-link')?.textContent ?? '';
  return {
    d,
    link,
    open: async () => {
      await act(async () => fireEvent.click(within(d).getByRole('button', { name: 'Open in my browser' })));
      await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    },
  };
}

describe('Boostr rooms', () => {
  it('Receive: the Meet button opens the room named after the new address', async () => {
    await startApp();
    await go('Receive');
    await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Get a new address' })));
    const box = await screen.findByText((_, el) => !!el?.classList.contains('addr-box'), {}, { timeout: 3000 });
    const address = box.querySelector('.sr-only')!.textContent!;
    expect(address).toMatch(/^gb1q/);

    await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Meet on Boostr at this address' })));
    const { d, link, open } = await dialog();
    expect(within(d).getByRole('heading', { name: 'Meet on Boostr at this address' })).toBeTruthy();
    expect(link).toBe(JOIN + address);
    await open();
    await waitFor(() => expect(boostrOpened).toEqual([JOIN + address]));
    expect(await screen.findByText(/Boostr room opened in your browser/)).toBeTruthy();
  });

  it('explains what happens before anything opens', async () => {
    await startApp();
    await go('Meet on Boostr');
    fireEvent.change(screen.getByLabelText('BSTY address'), { target: { value: 'gb1qw508d6qejxtdg4y5r3zarvary0c5xw7k2j3wsu' } });
    await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Meet at this address' })));
    const { d } = await dialog();
    // Screen readers read the explanation with the title, and focus starts on the main action.
    expect(document.getElementById(d.getAttribute('aria-describedby')!)?.textContent).toContain('Boostr asks before you join.');
    expect(document.activeElement?.textContent).toBe('Open in my browser');
    const text = d.textContent!;
    expect(text).toContain('You leave the wallet.');
    expect(text).toContain('Boostr is a separate video service');
    expect(text).toContain('Boostr asks before you join.');
    expect(text).toContain('turn on your microphone and audio before it lets you into the room');
    expect(text).toContain('Anyone with the same room link can join');
    expect(text).toContain('The room name is this BSTY address.');
    expect(text).toContain('Only the room name goes to Boostr.');
    expect(text).toContain('Not through Tor.'); // Tor is on in the mock settings
    // Nothing opens until the user confirms.
    expect(boostrOpened).toEqual([]);
    await act(async () => fireEvent.click(within(d).getByRole('button', { name: 'Cancel' })));
    expect(boostrOpened).toEqual([]);
  });

  it('free-form room names are cleaned up, previewed and opened', async () => {
    await startApp();
    await go('Meet on Boostr');
    const input = screen.getByLabelText('Room name or Boostr link');
    fireEvent.change(input, { target: { value: "Bruce's Team Sync!" } });
    expect(screen.getByText(JOIN + 'Bruces-Team-Sync')).toBeTruthy();
    expect(document.getElementById('meet-room-hint')!.textContent).toContain('Capital letters count.');
    await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Join room' })));
    const { d, link, open } = await dialog();
    expect(within(d).getByRole('heading', { name: 'Open a Boostr video room' })).toBeTruthy();
    expect(link).toBe(JOIN + 'Bruces-Team-Sync');
    expect(d.textContent).not.toContain('The room name is this BSTY address.');
    await open();
    await waitFor(() => expect(boostrOpened).toEqual([JOIN + 'Bruces-Team-Sync']));

    // A pasted Boostr link joins the same room.
    fireEvent.change(input, { target: { value: 'https://boostr.live/join/Bruces-Team-Sync' } });
    fireEvent.submit(input.closest('form')!);
    expect((await dialog()).link).toBe(JOIN + 'Bruces-Team-Sync');
  });

  it('rejects names with nothing usable and non-addresses in the address field', async () => {
    await startApp();
    await go('Meet on Boostr');
    fireEvent.change(screen.getByLabelText('Room name or Boostr link'), { target: { value: '!!!' } });
    expect(screen.getByRole('alert').textContent).toContain('at least one letter or number');
    expect((screen.getByRole('button', { name: 'Join room' }) as HTMLButtonElement).disabled).toBe(true);
    fireEvent.change(screen.getByLabelText('BSTY address'), { target: { value: 'hello' } });
    expect(screen.getByText(/This is not a BSTY address/)).toBeTruthy();
    expect((screen.getByRole('button', { name: 'Meet at this address' }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('private rooms get a fresh, hard-to-guess name', async () => {
    await startApp();
    await go('Meet on Boostr');
    await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Start a private room' })));
    const { link, open } = await dialog();
    expect(link).toMatch(/^https:\/\/boostr\.live\/join\/boost-[a-hj-km-np-z2-9]{12}$/);
    await open();
    expect(boostrOpened).toEqual([link]);
    // The room stays on screen to copy or reopen.
    expect(screen.getByRole('button', { name: 'Copy room link' })).toBeTruthy();
    await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Open my room' })));
    expect((await dialog()).link).toBe(link);
  });

  it('History: each transaction opens the room for its address', async () => {
    const txs = (await invoke('list_transactions')) as Tx[];
    const first = txs.find((t) => t.address)!;
    await startApp();
    await go('History');
    const buttons = await screen.findAllByRole('button', { name: /^Meet on Boostr at address/ }, { timeout: 3000 });
    expect(buttons.length).toBe(txs.filter((t) => t.address).length);
    await act(async () => fireEvent.click(buttons[0]));
    const { link, open } = await dialog();
    expect(link).toBe(JOIN + first.address);
    await open();
    expect(boostrOpened).toEqual([JOIN + first.address]);
  });

  it('Send: the address being paid can be called first', async () => {
    await startApp();
    await go('Send');
    fireEvent.change(await screen.findByLabelText('Pay to address'), { target: { value: 'YEttXw73ax47DKexuaa5CB4vSoPWYAcHZB' } });
    await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Call this address on Boostr' })));
    expect((await dialog()).link).toBe(JOIN + 'YEttXw73ax47DKexuaa5CB4vSoPWYAcHZB');
  });

  it('works with the wallet locked and never asks for the password', async () => {
    await startApp();
    await go('Meet on Boostr');
    fireEvent.change(screen.getByLabelText('Room name or Boostr link'), { target: { value: 'locked-test' } });
    await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Join room' })));
    await (await dialog()).open();
    expect(boostrOpened).toEqual([JOIN + 'locked-test']);
    expect(screen.queryByText('Unlock your wallet')).toBeNull();
    expect(screen.getByRole('button', { name: /^Locked/ })).toBeTruthy();
  });

  it('"Open rooms straight away" skips the explanation next time', async () => {
    await startApp();
    await go('Meet on Boostr');
    const input = screen.getByLabelText('Room name or Boostr link');
    fireEvent.change(input, { target: { value: 'first' } });
    fireEvent.submit(input.closest('form')!);
    const { d, open } = await dialog();
    fireEvent.click(within(d).getByRole('checkbox', { name: /Open rooms straight away/ }));
    await open();
    expect(((await invoke('get_settings')) as Settings).boostr.confirm_before_open).toBe(false);

    fireEvent.change(input, { target: { value: 'second' } });
    fireEvent.submit(input.closest('form')!);
    await waitFor(() => expect(boostrOpened).toEqual([JOIN + 'first', JOIN + 'second']));
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('turned off in Settings: no Meet screen in the menu and no buttons', async () => {
    const s = (await invoke('get_settings')) as Settings;
    await invoke('save_settings', { settings: { ...s, boostr: { enabled: false, confirm_before_open: true } } });
    await startApp();
    const nav = document.querySelector('nav.nav') as HTMLElement;
    expect(within(nav).queryByRole('button', { name: /Meet on Boostr/ })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Meet on Boostr' })).toBeNull();
    await go('History');
    await screen.findAllByRole('button', { name: /^Edit label/ }, { timeout: 3000 });
    expect(screen.queryByRole('button', { name: /^Meet on Boostr at address/ })).toBeNull();
    // The backend refuses too.
    await expect(invoke('open_boostr_room', { room: 'x' })).rejects.toMatchObject({ code: 'boostr_off' });
  });
});
