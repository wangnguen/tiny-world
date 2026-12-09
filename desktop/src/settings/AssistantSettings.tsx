import type { OpenMode, Settings } from "@tinyworld/core";
import { useMessages } from "../i18n";
import { TaskIcon } from "./icons";
import { Toggle } from "./Toggle";

const OPEN_MODES: OpenMode[] = ["walk", "fast"];

/** Mục Giao việc trong tab Pet: bật tab Giao việc của khung chat, chọn cách mở trang web, ứng dụng. */
export function AssistantSettings({
  settings,
  onChange,
}: {
  settings: Settings;
  onChange: (patch: Partial<Settings>) => void;
}) {
  const m = useMessages();
  return (
    <section className="field">
      <h2 className="field__label">
        <TaskIcon />
        {m.assistant.title}
      </h2>
      <div className="toggles">
        <Toggle
          label={m.assistant.toggle}
          hint={m.assistant.hint}
          checked={settings.assistant}
          onChange={(assistant) => onChange({ assistant })}
        />
      </div>
      {settings.assistant && (
        <div className="sub-field">
          <p className="hint">{m.assistant.openModeHint}</p>
          <div className="choices choices--compact" role="radiogroup" aria-label={m.assistant.openMode}>
            {OPEN_MODES.map((mode) => (
              <button
                key={mode}
                type="button"
                role="radio"
                aria-checked={settings.openMode === mode}
                className={settings.openMode === mode ? "choice choice--active" : "choice"}
                onClick={() => onChange({ openMode: mode })}
              >
                {m.assistant.openModes[mode]}
              </button>
            ))}
          </div>
        </div>
      )}
    </section>
  );
}
