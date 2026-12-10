// Boostr pieces used across the wallet: the explanation dialog shown before a room
// opens, and the Meet buttons placed next to addresses.
import { useState } from 'react';
import { ExternalLink, Info, KeyRound, Mic, Shield, Users, Video } from 'lucide-react';
import { useApp } from '../../lib/appstate';
import { roomUrl } from '../../lib/boostr';
import { Button, Chunked, CopyButton, Dialog } from '../../ui';

/** The plain-language facts, shared by the dialog and the Meet screen. */
export function MeetPoints({ address, torOn, id }: { address: boolean | 'both'; torOn: boolean; id?: string }) {
  return (
    <ul className="meet-points" id={id}>
      <li>
        <ExternalLink aria-hidden="true" />
        <span><strong>You leave the wallet.</strong> Rooms open on Boostr.live in your web browser. Boostr is a separate video service.</span>
      </li>
      <li>
        <Mic aria-hidden="true" />
        <span><strong>Boostr asks before you join.</strong> It asks you to turn on your microphone and audio before it lets you into the room. Nothing turns on until you allow it.</span>
      </li>
      <li>
        <Users aria-hidden="true" />
        <span><strong>Anyone with the same room link can join,</strong> so several people can meet in one room.</span>
      </li>
      {address && (
        <li>
          <Info aria-hidden="true" />
          <span>
            <strong>{address === 'both' ? 'Address rooms use the address as the room name.' : 'The room name is this BSTY address.'}</strong>{' '}
            Anyone who knows the address can join, and Boostr sees the address and your IP address. For private talks, start a private room instead.
          </span>
        </li>
      )}
      <li>
        <KeyRound aria-hidden="true" />
        <span><strong>Only the room name goes to Boostr.</strong> Your keys, balance and wallet stay here, and the wallet can stay locked.</span>
      </li>
      {torOn && (
        <li>
          <Shield aria-hidden="true" />
          <span><strong>Not through Tor.</strong> Your browser connects to Boostr directly, not through the wallet's Tor connection.</span>
        </li>
      )}
    </ul>
  );
}

/** Shown before a room opens (unless turned off in Settings). */
export function BoostrDialog() {
  const { meetTarget, closeMeet, launchMeet, settings, saveSettings } = useApp();
  const [dontAsk, setDontAsk] = useState(false);
  const [busy, setBusy] = useState(false);
  if (!meetTarget) return null;
  const url = roomUrl(meetTarget.room);
  const close = () => {
    setDontAsk(false);
    closeMeet();
  };
  const open = async () => {
    setBusy(true);
    try {
      if (dontAsk && settings) {
        await saveSettings({ ...settings, boostr: { ...settings.boostr, confirm_before_open: false } }).catch(() => undefined);
      }
      await launchMeet(meetTarget.room);
    } finally {
      setBusy(false);
      close();
    }
  };
  return (
    <Dialog
      title={meetTarget.address ? 'Meet on Boostr at this address' : 'Open a Boostr video room'}
      onClose={close}
      describedBy="meet-explain"
      footer={
        <>
          <Button onClick={close}>Cancel</Button>
          <CopyButton text={url} label="Copy room link" />
          <Button variant="primary" icon={<ExternalLink aria-hidden="true" />} busy={busy} onClick={open} data-autofocus>
            Open in my browser
          </Button>
        </>
      }
    >
      <dl className="kv meet-room">
        <dt>Room</dt>
        <dd>{meetTarget.address ? <Chunked value={meetTarget.room} /> : <span className="mono">{meetTarget.room}</span>}</dd>
        <dt>Link</dt>
        <dd className="mono small meet-link">{url}</dd>
      </dl>
      <MeetPoints id="meet-explain" address={meetTarget.address} torOn={settings?.tor.mode !== 'off'} />
      <label className="check" style={{ marginTop: '1.25rem' }}>
        <input type="checkbox" checked={dontAsk} onChange={(e) => setDontAsk(e.target.checked)} />
        <span>Open rooms straight away from now on<br /><span className="muted small">You can turn this explanation back on in Settings &gt; Boostr.</span></span>
      </label>
    </Dialog>
  );
}

const ADDRESS_TIP = 'Opens a Boostr video room named after this address, in your web browser. You see what is shared before it opens.';

/** A Meet button for an address. Renders nothing when Boostr rooms are turned off. */
export function MeetButton({ room, label = 'Meet on Boostr', size, variant, iconOnly, tip = ADDRESS_TIP }: {
  room: string; label?: string; size?: 'sm' | 'lg'; variant?: 'primary' | 'secondary' | 'ghost'; iconOnly?: boolean; tip?: string;
}) {
  const { settings, requestMeet } = useApp();
  if (!settings?.boostr.enabled) return null;
  const icon = <Video aria-hidden="true" />;
  return iconOnly
    ? <Button size={size} variant={variant ?? 'ghost'} icon={icon} aria-label={label} tip={tip} onClick={() => requestMeet(room)} />
    : <Button size={size} variant={variant} icon={icon} tip={tip} onClick={() => requestMeet(room)}>{label}</Button>;
}

/** A Meet button with a one-line explanation under it. */
export function MeetAction({ room, label, explain, size }: { room: string; label: string; explain: string; size?: 'sm' | 'lg' }) {
  const { settings } = useApp();
  if (!settings?.boostr.enabled) return null;
  return (
    <div className="meet-action">
      <MeetButton room={room} label={label} size={size} />
      <p className="small muted">{explain}</p>
    </div>
  );
}
