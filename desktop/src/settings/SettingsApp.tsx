import { useEffect, useState } from "react";
import { errorMessage, fill, messages, type Language, type Messages, type Settings } from "@tinyworld/core";
import { api } from "../api";
import { LangContext, guessLang } from "../i18n";
import { listPacks, resolvePacks, setUserPets, type PackInfo } from "../sprites/sprites";
import { ChatIcon, CubeIcon, GaugeIcon, GlobeIcon, InfoIcon, RunnerIcon, WindowsIcon } from "./icons";
import { PetPicker } from "./PetPicker";
import { PetPreview } from "./PetPreview";
import { CornerDecor, HILL_SPOT, NightScene, PineDecor } from "./scenery";
import { FishArea } from "./Fishing";
import { AssistantSettings } from "./AssistantSettings";
import { HealthSettings } from "./HealthSettings";
import { Panels } from "./Panels";
import { Toggle } from "./Toggle";
import { UpdateCard, UpdateCheck, useUpdate } from "./Update";
import { WorldSettings } from "./WorldSettings";

interface Option<T> {
  value: T;
  label: string;
}

const SIZES: Option<number>[] = [0.5, 0.75, 1, 1.5, 2].map((value) => ({
  value,
  label: `${value * 100}%`,
}));

const SPEEDS: { value: number; key: keyof Messages["settings"]["speeds"] }[] = [
  { value: 0.5, key: "slow" },
  { value: 1, key: "normal" },
  { value: 1.5, key: "fast" },
];

/** `0` là theo nhịp màn hình. */
const FPS: { value: number; key: keyof Messages["settings"]["fpsChoices"] }[] = [
  { value: 30, key: "low" },
  { value: 60, key: "high" },
  { value: 0, key: "display" },
];

const LANGUAGES: Language[] = ["auto", "vi", "en"];

type Tab = "pet" | "world" | "health" | "fishbook";
const TABS: Tab[] = ["pet", "world", "health", "fishbook"];

/** Dòng dưới tiêu đề: bản Release chỉ có số version, bản build khi push lên `main` kèm số lần chạy và commit. */
function versionLabel(version: string, m: Messages): string {
  // Chạy dev thì version trong tauri.conf.json không phải version thật (CI ghi vào lúc build).
  if (import.meta.env.DEV) return m.settings.devBuild;
  const build = import.meta.env.VITE_BUILD;
  return build ? fill(m.settings.versionBuild, { version, build }) : fill(m.settings.version, { version });
}

/** Cửa sổ cài đặt (tray → Cài đặt…). Đổi gì áp dụng ngay cho pet, không cần bấm lưu. */
export function SettingsApp() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [version, setVersion] = useState<string | null>(null);
  const [tab, setTab] = useState<Tab>("pet");
  // Pack đóng gói sẵn và pet nhập; `null` tới lúc đọc xong pet nhập (trước đó pet nhập đang chọn bị coi là không còn).
  const [packs, setPacks] = useState<PackInfo[] | null>(null);
  const updater = useUpdate();
  // Chưa đọc được cài đặt thì đoán theo Windows; đổi ngôn ngữ thì Rust trả về `lang` mới.
  const lang = settings?.lang ?? guessLang();
  const m = messages(lang);

  useEffect(() => {
    Promise.all([api.getSettings(), api.getAutostart()])
      .then(([loaded, enabled]) => {
        setSettings(loaded);
        setAutostart(enabled);
      })
      .catch((e) => setError(errorMessage(e)));
    // Không đọc được version thì chỉ thiếu một dòng chữ, không báo lỗi.
    api
      .version()
      .then(setVersion)
      .catch((e: unknown) => console.warn("Không đọc được version:", errorMessage(e)));
  }, []);

  useEffect(() => {
    let alive = true;
    // Không đọc được pet nhập thì vẫn hiện các pack đóng gói sẵn.
    const refresh = () =>
      api
        .listUserPets()
        .then(setUserPets)
        .catch((e: unknown) => console.warn("Không đọc được pet nhập:", errorMessage(e)))
        .finally(() => {
          if (alive) setPacks(listPacks());
        });
    void refresh();
    // Cửa sổ Nhập pet lưu hay xoá pet; xoá pet đang chọn thì overlay đổi cả cài đặt.
    const unlisten = [api.onUserPetsChanged(() => void refresh()), api.onSettingsChanged(setSettings)];
    return () => {
      alive = false;
      for (const promise of unlisten) promise.then((stop) => stop()).catch(() => {});
    };
  }, []);

  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  const update = async (patch: Partial<Settings>) => {
    if (!settings) return;
    const previous = settings;
    setSettings({ ...settings, ...patch });
    try {
      setSettings(await api.setSettings({ ...settings, ...patch }));
      setError(null);
    } catch (e) {
      setSettings(previous);
      setError(errorMessage(e));
    }
  };

  const toggleAutostart = async (enabled: boolean) => {
    setAutostart(enabled);
    try {
      await api.setAutostart(enabled);
      setAutostart(await api.getAutostart());
      setError(null);
    } catch (e) {
      setAutostart(!enabled);
      setError(errorMessage(e));
    }
  };

  // Pack đã chọn không còn thì overlay bỏ qua (hết cả thì dùng pack đầu tiên), ở đây cũng đánh dấu đúng như vậy.
  const pets = settings && packs ? resolvePacks(settings.pets).flatMap((id) => id ?? []) : [];
  // Sửa pet nhập đang đứng trên đồi thì vẽ lại.
  const shown = packs?.find((pack) => pack.id === pets[0]);

  return (
    <LangContext.Provider value={lang}>
      <main className="page">
        <header className="hero">
          <NightScene />
          {settings && packs && (
            <PetPreview
              key={`${pets[0]}:${shown?.version ?? ""}`}
              pet={pets[0] ?? null}
              footX={HILL_SPOT.x}
              footY={HILL_SPOT.y}
              height={96}
            />
          )}
          <h1>{m.settings.title}</h1>
          {version && <p className="hero__version">{versionLabel(version, m)}</p>}
          <UpdateCheck update={updater} />
        </header>
        <UpdateCard update={updater} />

        {!settings || autostart === null || !packs ? (
          <p className="muted loading">{error ?? m.settings.loading}</p>
        ) : (
          <>
            <nav className="tabs" role="tablist">
              {TABS.map((id) => (
                <button
                  key={id}
                  type="button"
                  role="tab"
                  aria-selected={tab === id}
                  className={tab === id ? "tab tab--active" : "tab"}
                  onClick={() => setTab(id)}
                >
                  {m.settings.tabs[id]}
                </button>
              ))}
            </nav>
            {/* Tab đã mở thì giữ lại (chỉ ẩn), tab chưa mở thì dựng sẵn lúc rảnh: chuyển tab không giật. */}
            <Panels ids={TABS} active={tab}>
              {(id) =>
                id === "world" ? (
                  <WorldSettings settings={settings} onChange={update} />
                ) : id === "health" ? (
                  <HealthSettings settings={settings} onChange={update} />
                ) : id === "fishbook" ? (
                  <FishArea />
                ) : (
                  <>
                    {packs.length > 1 && (
                      <PetPicker packs={packs} value={pets} onChange={(ids) => update({ pets: ids })} />
                    )}
                    <section className="field">
                      <h2 className="field__label">
                        <CubeIcon />
                        {m.settings.size}
                      </h2>
                      <Choices
                        options={SIZES}
                        value={settings.size}
                        onChange={(size) => update({ size })}
                        sparkle
                      />
                    </section>
                    <section className="field">
                      <h2 className="field__label">
                        <RunnerIcon />
                        {m.settings.speed}
                      </h2>
                      <Choices
                        options={SPEEDS.map(({ value, key }) => ({ value, label: m.settings.speeds[key] }))}
                        value={settings.speed}
                        onChange={(speed) => update({ speed })}
                      />
                    </section>
                    <section className="field">
                      <h2 className="field__label">
                        <GaugeIcon />
                        {m.settings.fps}
                      </h2>
                      <p className="hint">{m.settings.fpsHint}</p>
                      <Choices
                        options={FPS.map(({ value, key }) => ({ value, label: m.settings.fpsChoices[key] }))}
                        value={settings.fps}
                        onChange={(fps) => update({ fps })}
                        compact
                      />
                    </section>
                    <section className="field">
                      <h2 className="field__label">
                        <ChatIcon />
                        {m.settings.chat}
                      </h2>
                      <div className="toggles">
                        <Toggle
                          label={m.settings.chatToggle}
                          hint={m.settings.chatHint}
                          checked={settings.chat}
                          onChange={(chat) => update({ chat })}
                        />
                      </div>
                    </section>
                    <AssistantSettings settings={settings} onChange={update} />
                    <section className="field">
                      <h2 className="field__label">
                        <GlobeIcon />
                        {m.settings.language}
                      </h2>
                      <Choices
                        options={LANGUAGES.map((value) => ({ value, label: m.settings.languages[value] }))}
                        value={settings.language}
                        onChange={(language) => update({ language })}
                        compact
                      />
                    </section>
                    <label className="startup">
                      <WindowsIcon />
                      <input
                        className="checkbox"
                        type="checkbox"
                        checked={autostart}
                        onChange={(event) => toggleAutostart(event.target.checked)}
                      />
                      <span className="startup__text">
                        <strong>{m.settings.startup}</strong>
                        <small>{m.settings.startupHint}</small>
                      </span>
                      <PineDecor />
                    </label>
                  </>
                )
              }
            </Panels>
            {error && <p className="error">{error}</p>}
          </>
        )}

        <footer className="note">
          <InfoIcon />
          {m.settings.applied}
          <button
            type="button"
            className="note__link"
            title={m.settings.openLogHint}
            onClick={() => api.openLogFolder().catch((e: unknown) => setError(errorMessage(e)))}
          >
            {m.settings.openLog}
          </button>
          {/* Nằm trong footer để luôn ở góc dưới cùng của trang, kể cả khi trang dài phải cuộn. */}
          <CornerDecor />
        </footer>
      </main>
    </LangContext.Provider>
  );
}

function Choices<T extends number | string>({
  options,
  value,
  onChange,
  sparkle = false,
  compact = false,
}: {
  options: Option<T>[];
  value: T;
  onChange: (value: T) => void;
  /** Vài tia sáng nhỏ trên nút đang chọn. */
  sparkle?: boolean;
  /** Chữ nhỏ hơn cho nút có chữ dài. */
  compact?: boolean;
}) {
  const className = ["choices", sparkle && "choices--sparkle", compact && "choices--compact"].filter(Boolean).join(" ");
  return (
    <div className={className} role="radiogroup">
      {options.map((option) => {
        const active = option.value === value;
        return (
          <button
            key={option.value}
            type="button"
            role="radio"
            aria-checked={active}
            className={active ? "choice choice--active" : "choice"}
            onClick={() => onChange(option.value)}
          >
            {option.label}
          </button>
        );
      })}
    </div>
  );
}
