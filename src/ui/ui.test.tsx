import { afterEach, describe, expect, it } from 'vitest';
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { useState } from 'react';
import { Button, Chunked, Tabs } from './index';
import { AppProvider } from '../lib/appstate';
import { App } from '../App';

afterEach(() => {
  cleanup();
  // The <html> element outlives each render; reset what the app applies to it.
  document.documentElement.removeAttribute('style');
  document.documentElement.removeAttribute('data-theme');
});

describe('accessible components', () => {
  it('tooltips are linked with aria-describedby and show on focus', () => {
    render(<Button tip="Sends the payment">Send</Button>);
    const btn = screen.getByRole('button', { name: 'Send' });
    const tipId = btn.getAttribute('aria-describedby');
    expect(tipId).toBeTruthy();
    expect(document.getElementById(tipId!)?.textContent).toBe('Sends the payment');
    fireEvent.focus(btn);
    expect(document.getElementById(tipId!)?.className).toContain('open');
  });

  it('tabs move with arrow keys', () => {
    function T() {
      const [v, setV] = useState<'a' | 'b'>('a');
      return <Tabs label="Sections" value={v} onChange={setV} tabs={[{ id: 'a', label: 'First' }, { id: 'b', label: 'Second' }]} />;
    }
    render(<T />);
    const first = screen.getByRole('tab', { name: 'First' });
    fireEvent.keyDown(first, { key: 'ArrowRight' });
    expect(screen.getByRole('tab', { name: 'Second' }).getAttribute('aria-selected')).toBe('true');
  });

  it('addresses are shown in groups but read as one string', () => {
    render(<Chunked value="gb1qw508d6qe" />);
    expect(screen.getByText('gb1qw508d6qe').className).toContain('sr-only');
    expect(screen.getByText('w508')).toBeTruthy();
  });
});

describe('app shell (mock backend)', () => {
  it('starts in dark mode and toggles to light', async () => {
    render(<AppProvider><App /></AppProvider>);
    // Settings load from the (mock) backend, then the saved theme is applied: dark by default.
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe('dark'), { timeout: 5000 });
    const toggle = screen.getByRole('button', { name: /Light mode/ });
    await act(async () => fireEvent.click(toggle));
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe('light'));
  });

  it('text size buttons scale the root font', async () => {
    render(<AppProvider><App /></AppProvider>);
    await waitFor(() => expect(document.documentElement.style.getPropertyValue('--font-scale')).toBe('1'), { timeout: 5000 });
    const bigger = screen.getByRole('button', { name: 'Larger text' });
    await act(async () => fireEvent.click(bigger));
    await waitFor(() => expect(document.documentElement.style.getPropertyValue('--font-scale')).toBe('1.1'));
  });
});

describe('dialog focus', () => {
  it('focuses the first form field, not the close button', async () => {
    const { Dialog } = await import('./index');
    render(
      <Dialog title="Unlock" onClose={() => undefined}>
        <label htmlFor="pw">Password</label>
        <input id="pw" type="password" />
      </Dialog>,
    );
    expect(document.activeElement?.id).toBe('pw');
  });
});
