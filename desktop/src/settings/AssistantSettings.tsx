import { useEffect, useState } from "react";
import {
  errorMessage,
  fill,
  type OpenMode,
  type Settings,
  type UpdateProgress,
  type VoiceHotkey,
  type VoiceState,
} from "@tinyworld/core";
import { api } from "../api";
import { useLang, useMessages } from "../i18n";
import { MicIcon } from "./icons";
import { Toggle } from "./Toggle";

const OPEN_MODES: OpenMode[] = ["walk", "fast"];
const HOTKEYS: VoiceHotkey[] = ["altSpace", "ctrlSpace", "altV", "none"];

export function AssistantSettings({
  settings,
  onChange,
}: {
  settings: Settings;
  onChange: (patch: Partial<Settings>) => void;
}) {
  const m = useMessages();
  const lang = useLang();
  const locale = lang === "vi" ? "vi-VN" : "en-US";
  const [voice, setVoice] = useState<VoiceState | null>(null);
  const [progress, setProgress] = useState<UpdateProgress | null>(null);
  const [voiceError, setVoiceError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    api
      .getVoice()
      .then((s) => alive && setVoice(s))
      .catch((e: unknown) => console.warn("Không đọc được trạng thái giọng nói:", errorMessage(e)));
    const unlisten = [
      api.onVoiceStateChanged((s) => {
        if (alive) setVoice(s);
      }),
      api.onVoiceProgress((p) => {
        if (alive) setProgress(p);
      }),
    ];
    return () => {
      alive = false;
      for (const promise of unlisten) promise.then((stop) => stop()).catch(() => {});
    };
  }, []);

  const downloadPack = () => {
    setVoiceError(null);
    setProgress(null);
    api
      .downloadVoice()
      .then((next) => {
        setVoice(next);
        if (next.ready && !settings.voice) {
          onChange({ voice: true });
        }
      })
      .catch((e: unknown) => setVoiceError(errorMessage(e)));
  };

  const removePack = () => {
    setVoiceError(null);
    api
      .deleteVoice()
      .then((next) => {
        setVoice(next);
        if (settings.voice) onChange({ voice: false });
      })
      .catch((e: unknown) => setVoiceError(errorMessage(e)));
  };

  const sizeMb = voice
    ? (voice.sizeBytes / 1024 / 1024).toLocaleString(locale, { maximumFractionDigits: 1 })
    : "44.2";
  const percent =
    progress && progress.total > 0 ? Math.min(100, Math.floor((progress.received / progress.total) * 100)) : 0;

  return (
    <section className="field">
      <h2 className="field__label">
        <MicIcon />
        {m.assistant.title}
      </h2>
      <div className="toggles">
        <Toggle
          label={m.assistant.toggle}
          hint={m.assistant.hint}
          checked={settings.assistant}
          onChange={(assistant) => onChange({ assistant })}
        />
        <Toggle
          label={m.assistant.voice.toggle}
          hint={m.assistant.voice.hint}
          checked={settings.voice}
          onChange={(enabled) => onChange({ voice: enabled })}
        />
      </div>

      {settings.assistant && (
        <div className="sub-field">
          <p className="hint">{m.assistant.openModeHint}</p>
          <div className="choices choices--compact" role="radiogroup" aria-label={m.assistant.openMode}>
            {OPEN_MODES.map((mode) => {
              const active = settings.openMode === mode;
              return (
                <button
                  key={mode}
                  type="button"
                  role="radio"
                  aria-checked={active}
                  className={active ? "choice choice--active" : "choice"}
                  onClick={() => onChange({ openMode: mode })}
                >
                  {m.assistant.openModes[mode]}
                </button>
              );
            })}
          </div>
        </div>
      )}

      {voice && (settings.voice || !voice.ready || voice.downloading) && (
        <div className="update" aria-live="polite">
          <div className="update__text">
            <strong>
              {voice.ready
                ? fill(m.assistant.voice.packReady, { size: sizeMb })
                : fill(m.assistant.voice.packTitle, { size: sizeMb })}
            </strong>
            <small>
              {voice.downloading
                ? fill(m.assistant.voice.downloading, { percent })
                : m.assistant.voice.packHint}
            </small>
          </div>
          <div className="update__actions">
            {voice.ready ? (
              <button
                type="button"
                className="button button--quiet"
                disabled={voice.downloading || voice.listening || voice.transcribing}
                onClick={removePack}
              >
                {m.assistant.voice.delete}
              </button>
            ) : (
              <button
                type="button"
                className="button button--primary"
                disabled={voice.downloading}
                onClick={downloadPack}
              >
                {m.assistant.voice.download}
              </button>
            )}
          </div>
          {voiceError && <p className="update__message">{voiceError}</p>}
          {voice.downloading && <span className="update__bar" style={{ width: `${percent}%` }} />}
        </div>
      )}

      {settings.voice && (
        <div className="sub-field">
          <p className="hint">{m.assistant.voice.hotkey}</p>
          <div className="choices choices--compact" role="radiogroup" aria-label={m.assistant.voice.hotkey}>
            {HOTKEYS.map((hk) => {
              const active = settings.voiceHotkey === hk;
              return (
                <button
                  key={hk}
                  type="button"
                  role="radio"
                  aria-checked={active}
                  className={active ? "choice choice--active" : "choice"}
                  onClick={() => onChange({ voiceHotkey: hk })}
                >
                  {m.assistant.voice.hotkeys[hk]}
                </button>
              );
            })}
          </div>
        </div>
      )}
    </section>
  );
}
