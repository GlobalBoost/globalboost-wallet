import { useState } from 'react';
import { LogIn, RefreshCw, Video } from 'lucide-react';
import { useApp } from '../../lib/appstate';
import { cleanRoomName, randomRoomName, roomUrl } from '../../lib/boostr';
import { Button, Callout, CopyButton, Field, PageHead } from '../../ui';
import { MeetPoints } from './MeetParts';

/** Meet on Boostr: start a private room, join any room by name, or meet at an address. */
export function Meet() {
  const { settings, saveSettings, requestMeet, navigate, toast } = useApp();
  const [name, setName] = useState('');
  const [addr, setAddr] = useState('');
  const [privateRoom, setPrivateRoom] = useState<string | null>(null);
  if (!settings) return null;

  const head = (
    <PageHead
      title="Meet on Boostr"
      intro="Video call other GlobalBoost users in a Boostr.live room. Rooms open in your web browser, and your wallet does not need to be unlocked."
      helpTopic="boostr"
      onHelp={(t) => navigate('help', { helpTopic: t })}
    />
  );

  if (!settings.boostr.enabled) {
    return (
      <>
        {head}
        <Callout kind="info" title="Boostr video rooms are turned off">
          <p>Turn them on to see this screen and the Meet buttons next to addresses.</p>
          <Button
            variant="primary"
            icon={<Video aria-hidden="true" />}
            onClick={async () => {
              await saveSettings({ ...settings, boostr: { ...settings.boostr, enabled: true } });
              toast('success', 'Boostr video rooms turned on.');
            }}
          >
            Turn on Boostr rooms
          </Button>
        </Callout>
      </>
    );
  }

  const room = name.trim() ? cleanRoomName(name) : null;
  const address = addr.trim() ? cleanRoomName(addr) : null;
  const addressError = !address ? null : !address.ok ? address.error : !address.address ? 'This is not a BSTY address. To use any other name, use Join a room.' : null;
  const addressOk = !!address && address.ok && address.address;

  const startPrivate = () => {
    const r = randomRoomName();
    setPrivateRoom(r);
    requestMeet(r);
  };

  return (
    <>
      {head}
      <div className="grid grid-2">
        <section className="card stack" aria-labelledby="meet-start-h">
          <h2 id="meet-start-h">Start a private room</h2>
          <p className="muted">Makes a new room with a name that is hard to guess. Send the link to the people you want to meet.</p>
          {privateRoom && (
            <div className="stack" style={{ gap: '0.5rem' }} aria-live="polite">
              <span className="small muted">Your room</span>
              <div className="addr-box mono">{privateRoom}</div>
              <div className="mono small meet-link">{roomUrl(privateRoom)}</div>
            </div>
          )}
          <div className="btn-row">
            {privateRoom ? (
              <>
                <Button variant="primary" size="lg" icon={<Video aria-hidden="true" />} onClick={() => requestMeet(privateRoom)}>Open my room</Button>
                <CopyButton text={roomUrl(privateRoom)} label="Copy room link" />
                <Button icon={<RefreshCw aria-hidden="true" />} tip="Make a different private room" onClick={startPrivate}>New room</Button>
              </>
            ) : (
              <Button variant="primary" size="lg" icon={<Video aria-hidden="true" />} onClick={startPrivate}>Start a private room</Button>
            )}
          </div>
        </section>

        <section className="card stack" aria-labelledby="meet-join-h">
          <h2 id="meet-join-h">Join a room</h2>
          <form className="stack" onSubmit={(e) => { e.preventDefault(); if (room?.ok) requestMeet(name); }}>
            <Field
              label="Room name or Boostr link"
              htmlFor="meet-room"
              error={room && !room.ok ? room.error : null}
              hint={
                room?.ok
                  ? <>Opens <span className="mono meet-link">{roomUrl(room.room)}</span>. Capital letters count.</>
                  : 'Type the name exactly as the others use it, or paste their Boostr link. Capital letters count: Team-Sync and team-sync are different rooms. Spaces and symbols become dashes.'
              }
            >
              <input id="meet-room" className="input" value={name} maxLength={300} autoComplete="off" spellCheck={false} onChange={(e) => setName(e.target.value)} />
            </Field>
            <div>
              <Button type="submit" variant="primary" size="lg" icon={<LogIn aria-hidden="true" />} disabled={!room?.ok}>Join room</Button>
            </div>
          </form>
        </section>
      </div>

      <section className="card stack" style={{ marginTop: '1.5rem' }} aria-labelledby="meet-addr-h">
        <h2 id="meet-addr-h">Meet at a BSTY address</h2>
        <p className="muted">Any address can be a meeting place. Paste your address or the other person's, and everyone who opens it lands in the same room. Receive, Send and History have Meet buttons too.</p>
        <form className="stack" onSubmit={(e) => { e.preventDefault(); if (addressOk) requestMeet(addr); }}>
          <Field label="BSTY address" htmlFor="meet-addr" error={addressError} ok={addressOk ? 'Valid BSTY address' : null}>
            <input id="meet-addr" className="input mono" value={addr} autoComplete="off" spellCheck={false} onChange={(e) => setAddr(e.target.value)} />
          </Field>
          <div>
            <Button type="submit" size="lg" icon={<Video aria-hidden="true" />} disabled={!addressOk}>Meet at this address</Button>
          </div>
        </form>
      </section>

      <section className="card stack" style={{ marginTop: '1.5rem' }} aria-labelledby="meet-how-h">
        <h2 id="meet-how-h">How it works</h2>
        <MeetPoints address="both" torOn={settings.tor.mode !== 'off'} />
      </section>
    </>
  );
}
