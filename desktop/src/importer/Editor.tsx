import { useEffect, useRef, useState } from "react";
import {
  DEFAULT_PET_HEIGHT,
  IMPORT_STATES,
  JUMP_PHASES,
  MAX_PETS,
  NO_AUTO_FLIP,
  PET_HEIGHT_RANGE,
  REVIEW_STATES,
  SHEET_ROWS,
  fill,
  petManifest,
  type AnimationName,
  type BuiltState,
  type FrameRef,
  type ImportSpec,
  type MotionName,
  type PetFacing,
  type PetImportInfo,
  type SheetRows,
} from "@tinyworld/core";
import { api } from "../api";
import { useMessages } from "../i18n";
import type { BuildClient } from "./builder";
import { describeError } from "./errors";
import { Frame, StatePreview, StrollPreview } from "./frames";
import { toBase64 } from "./images";
import {
  MAX_STATE_FRAMES,
  SLOT_STATES,
  addRef,
  currentMotion,
  currentRefs,
  editRef,
  flipChoice,
  resetState,
  rowSize,
  usesDefault,
  withFlip,
  withMotion,
  withSize,
  withSlot,
} from "./picks";
import type { EditedSheet, LoadedSheet } from "./sources";

/** Tên pet tối đa chừng này ký tự, khớp `NAME_MAX` trong user_pets.rs. */
const NAME_MAX = 40;
/** Đổi liên tục (kéo thanh trượt) thì đợi chừng này mới dựng lại. */
const BUILD_DELAY_MS = 200;
/** Ô xem trước: khung 192 thu nửa, đúng cỡ pet trên màn hình (`scale` 0,5 trong pet.json). */
const PREVIEW_SIZE = 96;
/** Dải pet đi thử: rộng bằng cột trạng thái (470 px trừ lề và viền của panel). */
const STROLL_WIDTH = 440;
const FACINGS: readonly PetFacing[] = ["right", "left"];
/** Bề rộng mỗi frame trong ảnh gốc và trong danh sách frame đã chọn. */
const SHEET_THUMB = 48;
const CHIP_THUMB = 46;
const MOTION_NAMES: readonly MotionName[] = ["swing", "tilt", "breathe"];
const SIZE_RANGE = { min: 0.6, max: 1.5, step: 0.01 };

interface Props {
  client: BuildClient;
  sheet: LoadedSheet | EditedSheet;
  /** Các hàng frame của sheet đã làm sạch (`BuildClient.load`). */
  rows: SheetRows;
  onBack: () => void;
}

type Status =
  | { kind: "saved"; id: string; name: string }
  | { kind: "shown"; name: string }
  | { kind: "full" }
  | { kind: "error"; text: string }
  | null;

/**
 * Màn chọn frame: tên, chiều cao, 12 trạng thái chạy thử (bấm một ô để sửa), ảnh gốc chia theo hàng (bấm frame để
 * thêm vào trạng thái đang sửa, chỉnh cỡ từng hàng) và nút Lưu. Mỗi lần đổi, worker dựng lại các trạng thái bị ảnh
 * hưởng (`PetBuilder`).
 */
export function Editor({ client, sheet, rows, onBack }: Props) {
  const m = useMessages();
  const edited = "pet" in sheet ? sheet : null;
  const [petId, setPetId] = useState<string | null>(edited?.pet ?? null);
  const [name, setName] = useState(sheet.name);
  const [spec, setSpec] = useState<ImportSpec>(() => specOf(edited?.info ?? null));
  // Bản đã lưu, để biết còn thay đổi chưa lưu không; pet mới thì chưa có.
  const [saved, setSaved] = useState<string | null>(() => (edited ? snapshot(sheet.name, specOf(edited.info)) : null));
  const [selected, setSelected] = useState<AnimationName>("idle");
  // Ô đang chọn của trạng thái chọn theo ô (nhảy): bấm frame trong ảnh gốc thì thay ô này rồi sang ô sau.
  const [slot, setSlot] = useState(0);
  const [built, setBuilt] = useState<BuiltState[] | null>(null);
  const [hints, setHints] = useState<[string, number][]>([]);
  const [building, setBuilding] = useState(true);
  const [buildError, setBuildError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [status, setStatus] = useState<Status>(null);
  const [tooMany, setTooMany] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const ticket = useRef(0);
  const hasBuilt = useRef(false);

  // Dựng lại sau mỗi lần đổi; kết quả của lần dựng cũ về muộn thì bỏ.
  useEffect(() => {
    const mine = ++ticket.current;
    setBuilding(true);
    const timer = window.setTimeout(
      () => {
        client
          .build(spec)
          .then(({ states, hints }) => {
            if (mine !== ticket.current) return;
            hasBuilt.current = true;
            setBuilt(states);
            setHints(hints);
            setBuildError(null);
            setBuilding(false);
          })
          .catch((error: unknown) => {
            if (mine !== ticket.current) return;
            setBuildError(describeError(m, error));
            setBuilding(false);
          });
      },
      hasBuilt.current ? BUILD_DELAY_MS : 0,
    );
    return () => window.clearTimeout(timer);
  }, [client, spec, m]);

  const update = (next: ImportSpec) => {
    setSpec(next);
    setTooMany(false);
    setLeaving(false);
    if (status?.kind !== "error") setStatus(null);
  };

  const trimmed = name.trim();
  const dirty = snapshot(name, spec) !== saved;
  const canSave = !saving && !building && !buildError && built !== null && trimmed.length > 0 && dirty;
  const sheetRows = SHEET_ROWS.filter((row) => rows[row]?.length);
  const pick = spec.pick?.[selected];
  const slotted = SLOT_STATES.includes(selected);
  const refs = currentRefs(selected, rows, pick);
  const used = new Set(refs.map((ref) => `${ref.row}:${ref.index}`));
  const hintOf = new Map(hints);
  const facing = spec.facing ?? "right";
  const walkState = built?.find((s) => s.name === "walk");
  const idleState = built?.find((s) => s.name === "idle");
  const selectedState = built?.find((s) => s.name === selected);
  const direction = flipChoice(selected, pick);

  const save = async () => {
    setSaving(true);
    setStatus(null);
    try {
      // Atlas dựng theo đúng `spec` này, dù người dùng đổi tiếp trong lúc lưu.
      const { webp, animations } = await client.atlas(spec);
      const info: PetImportInfo = { name: trimmed, source: sheet.source, ...spec };
      const { id } = await api.saveUserPet({
        ...(petId ? { pet: petId } : { hint: sheet.hint }),
        manifest: petManifest(trimmed, animations, { facing: spec.facing }),
        atlas: toBase64(webp),
        // Sửa pet thì sheet không đổi: overlay giữ ảnh gốc đã lưu.
        ...(petId ? {} : { source: { data: toBase64(sheet.sheet), ext: sheet.ext } }),
        info,
      });
      setPetId(id);
      setSaved(snapshot(trimmed, spec));
      setName(trimmed);
      setStatus({ kind: "saved", id, name: trimmed });
    } catch (error) {
      setStatus({ kind: "error", text: describeError(m, error) });
    } finally {
      setSaving(false);
    }
  };

  const show = async (id: string, petName: string) => {
    try {
      const settings = await api.getSettings();
      if (!settings.pets.includes(id)) {
        if (settings.pets.length >= MAX_PETS) {
          setStatus({ kind: "full" });
          return;
        }
        await api.setSettings({ ...settings, pets: [...settings.pets, id] });
      }
      setStatus({ kind: "shown", name: petName });
    } catch (error) {
      setStatus({ kind: "error", text: describeError(m, error) });
    }
  };

  const remove = async () => {
    if (!petId) return;
    try {
      await api.deleteUserPet(petId);
      onBack();
    } catch (error) {
      setDeleting(false);
      setStatus({ kind: "error", text: describeError(m, error) });
    }
  };

  const back = () => {
    if (dirty && !leaving) setLeaving(true);
    else onBack();
  };

  const clickFrame = (ref: FrameRef) => {
    if (slotted) {
      update(withSlot(spec, selected, rows, slot, ref));
      setSlot((slot + 1) % Math.max(1, refs.length));
      return;
    }
    const next = addRef(spec, selected, rows, ref);
    if (next) update(next);
    else setTooMany(true);
  };

  const source = sheet.source;
  const author = source.author;

  return (
    <div className="editor">
      <header className="editor__bar">
        <button type="button" className={leaving ? "button button--danger" : "button"} onClick={back}>
          {leaving ? m.importer.editor.discard : m.importer.editor.back}
        </button>
        <label className="bar-field bar-field--name">
          <span>{m.importer.editor.name}</span>
          <input
            className="input"
            value={name}
            maxLength={NAME_MAX}
            onChange={(event) => {
              setName(event.target.value);
              setLeaving(false);
            }}
          />
        </label>
        <label className="bar-field">
          <span>
            {m.importer.editor.height} <output>{spec.height ?? DEFAULT_PET_HEIGHT}</output>
          </span>
          <input
            type="range"
            min={PET_HEIGHT_RANGE.min}
            max={PET_HEIGHT_RANGE.max}
            step={1}
            value={spec.height ?? DEFAULT_PET_HEIGHT}
            onChange={(event) => update(withHeight(spec, Number(event.target.value)))}
          />
        </label>
        <label className="bar-field">
          <span>{m.importer.editor.measure}</span>
          <select
            className="input select"
            value={spec.measure ?? "idle"}
            onChange={(event) => update(withMeasure(spec, event.target.value))}
          >
            {sheetRows.map((row) => (
              <option key={row} value={row}>
                {rowLabel(m, row)}
              </option>
            ))}
          </select>
        </label>
        <div className="editor__actions">
          {building && <span className="editor__building">{m.importer.editor.building}</span>}
          <button type="button" className="button button--primary" disabled={!canSave} onClick={save}>
            {saving ? m.importer.editor.saving : m.importer.editor.save}
          </button>
        </div>
      </header>

      <div className="editor__status">
        {author && (
          <span className="hint">
            {fill(m.importer.editor.credit, { author })}
            {source.type === "petdex" && (
              <>
                {" · "}
                <button type="button" className="link-button" onClick={() => openLink(source.page)}>
                  {m.importer.list.page}
                </button>
              </>
            )}
          </span>
        )}
        <StatusLine status={status} onShow={show} />
        {buildError && <span className="hint hint--error">{buildError}</span>}
        {petId &&
          (deleting ? (
            <span className="confirm">
              <span>{fill(m.importer.list.confirm, { name: trimmed || sheet.name })}</span>
              <button type="button" className="button button--danger" onClick={remove}>
                {m.importer.list.delete}
              </button>
              <button type="button" className="button" onClick={() => setDeleting(false)}>
                {m.importer.list.cancel}
              </button>
            </span>
          ) : (
            <button type="button" className="link-button link-button--danger" onClick={() => setDeleting(true)}>
              {m.importer.editor.delete}
            </button>
          ))}
      </div>

      <div className="editor__body">
        <section className="panel panel--states">
          <h2 className="panel__title">{m.importer.editor.states}</h2>
          <div className="stroll">
            <div className="stroll__stage">
              {walkState && idleState ? (
                <StrollPreview
                  walk={walkState}
                  idle={idleState}
                  facing={facing}
                  width={STROLL_WIDTH}
                  size={PREVIEW_SIZE}
                />
              ) : null}
            </div>
            <div className="stroll__facing">
              <span>{m.importer.facing.label}</span>
              <div className="segments" role="radiogroup" aria-label={m.importer.facing.label}>
                {FACINGS.map((side) => (
                  <button
                    key={side}
                    type="button"
                    role="radio"
                    aria-checked={facing === side}
                    className={facing === side ? "segment segment--active" : "segment"}
                    onClick={() => update(withFacing(spec, side))}
                  >
                    {m.importer.facing[side]}
                  </button>
                ))}
              </div>
            </div>
            <p className="hint hint--small">{m.importer.facing.hint}</p>
          </div>
          <div className="states" role="listbox" aria-label={m.importer.editor.states}>
            {IMPORT_STATES.map(({ name: state }) => {
              const preview = built?.find((s) => s.name === state);
              const review = REVIEW_STATES.includes(state) && usesDefault(spec.pick?.[state]);
              return (
                <button
                  key={state}
                  type="button"
                  role="option"
                  aria-selected={state === selected}
                  className={state === selected ? "state state--active" : "state"}
                  onClick={() => {
                    setSelected(state);
                    setSlot(0);
                    setTooMany(false);
                  }}
                >
                  <span className="state__stage">
                    {preview ? (
                      <StatePreview
                        state={preview}
                        size={PREVIEW_SIZE}
                        wall={state === "climb" ? facing : undefined}
                      />
                    ) : null}
                  </span>
                  <span className="state__name">{m.importer.states[state]}</span>
                  {review && <span className="state__badge">{m.importer.editor.review}</span>}
                  {preview?.flipped && (
                    <span className="state__flip" title={m.importer.direction.badge}>
                      ⇋
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        </section>

        {/* Trạng thái đang sửa ở trên, ảnh gốc ở dưới: bấm frame ngay dưới chỗ thấy frame đã chọn. */}
        <div className="editor__side">
          <section className="panel panel--picked">
            <div className="picked__head">
              <h3>{m.importer.states[selected]}</h3>
              <button
                type="button"
                className="link-button"
                disabled={!spec.pick?.[selected]}
                onClick={() => {
                  update(resetState(spec, selected));
                  setSlot(0);
                }}
              >
                {m.importer.editor.default}
              </button>
            </div>
            {selected in m.importer.tips && (
              <p className="hint">
                {fill(m.importer.tips[selected as keyof typeof m.importer.tips], { side: m.importer.side[facing] })}
              </p>
            )}
            <p className="hint hint--small">
              {slotted
                ? m.importer.editor.slotHint
                : usesDefault(pick)
                  ? m.importer.editor.usingDefault
                  : m.importer.editor.pickHint}
            </p>
            <ul className="chips" aria-label={m.importer.editor.frames}>
              {refs.map((ref, at) => {
                const image = rows[ref.row]?.[ref.index];
                const thumb = image ? (
                  <Frame image={image} width={CHIP_THUMB} flip={ref.flip} />
                ) : (
                  <span className="chip__missing" />
                );
                const edit = (action: Parameters<typeof editRef>[4]) => update(editRef(spec, selected, rows, at, action));
                const flip = (
                  <ChipButton label={m.importer.editor.flip} pressed={ref.flip} onClick={() => edit("flip")}>
                    ⇋
                  </ChipButton>
                );
                if (slotted) {
                  const phase = JUMP_PHASES[at];
                  const label = phase ? m.importer.phases[phase] : String(at + 1);
                  return (
                    <li key={`${at}-${ref.row}-${ref.index}`} className={at === slot ? "chip chip--active" : "chip"}>
                      <button
                        type="button"
                        className="chip__slot"
                        aria-pressed={at === slot}
                        title={label}
                        onClick={() => setSlot(at)}
                      >
                        {thumb}
                        <span className="chip__label">{label}</span>
                      </button>
                      <span className="chip__tools">{flip}</span>
                    </li>
                  );
                }
                return (
                  <li key={`${at}-${ref.row}-${ref.index}`} className="chip">
                    {thumb}
                    <span className="chip__tools">
                      <ChipButton label={m.importer.editor.earlier} disabled={at === 0} onClick={() => edit("earlier")}>
                        ‹
                      </ChipButton>
                      {flip}
                      <ChipButton label={m.importer.editor.remove} onClick={() => edit("remove")}>
                        ×
                      </ChipButton>
                      <ChipButton label={m.importer.editor.later} disabled={at === refs.length - 1} onClick={() => edit("later")}>
                        ›
                      </ChipButton>
                    </span>
                  </li>
                );
              })}
            </ul>
            {tooMany && <p className="hint hint--error">{fill(m.importer.editor.maxFrames, { max: MAX_STATE_FRAMES })}</p>}
            {/* Nhảy lấy frame theo pha: chuyển động ra thêm frame làm sai pha. */}
            {!slotted && (
              <label className="bar-field bar-field--inline">
                <span>{m.importer.editor.motion}</span>
                <select
                  className="input select"
                  value={currentMotion(selected, pick) ?? "none"}
                  onChange={(event) =>
                    update(
                      withMotion(spec, selected, event.target.value === "none" ? null : (event.target.value as MotionName)),
                    )
                  }
                >
                  <option value="none">{m.importer.motions.none}</option>
                  {MOTION_NAMES.map((motion) => (
                    <option key={motion} value={motion}>
                      {m.importer.motions[motion]}
                    </option>
                  ))}
                </select>
              </label>
            )}
            {selected === "walk" ? (
              <p className="hint hint--small">{m.importer.direction.walk}</p>
            ) : (
              <label className="bar-field bar-field--inline">
                <span>{m.importer.direction.label}</span>
                <select
                  className="input select"
                  value={direction}
                  onChange={(event) => {
                    const choice = event.target.value;
                    // Trạng thái không tự lật thì "như ảnh gốc" là mặc định, khỏi ghi vào pick.
                    const keep = NO_AUTO_FLIP.includes(selected) ? null : false;
                    update(withFlip(spec, selected, choice === "auto" ? null : choice === "flip" ? true : keep));
                  }}
                >
                  {!NO_AUTO_FLIP.includes(selected) && (
                    <option value="auto">
                      {fill(m.importer.direction.auto, {
                        result: selectedState?.flipped ? m.importer.direction.flipped : m.importer.direction.kept,
                      })}
                    </option>
                  )}
                  <option value="keep">{m.importer.direction.keep}</option>
                  <option value="flip">{m.importer.direction.flip}</option>
                </select>
              </label>
            )}
          </section>

          <section className="panel panel--sheet">
            <h2 className="panel__title">{m.importer.editor.sheet}</h2>
            <div className="sheet">
              {sheetRows.map((row) => {
                const size = rowSize(spec, row);
                const hint = hintOf.get(row);
                return (
                  <div key={row} className="sheet-row">
                    <div className="sheet-row__head">
                      <span className="sheet-row__name">{rowLabel(m, row)}</span>
                      <label className="sheet-row__size">
                        <span>{m.importer.editor.rowSize}</span>
                        <input
                          type="range"
                          min={SIZE_RANGE.min}
                          max={SIZE_RANGE.max}
                          step={SIZE_RANGE.step}
                          value={size}
                          onChange={(event) => update(withSize(spec, row, Number(event.target.value)))}
                        />
                        <output>{size.toFixed(2)}×</output>
                      </label>
                    </div>
                    {hint !== undefined && (
                      <p className="sheet-row__hint">
                        {fill(m.importer.editor.sizeHint, { ratio: hint.toFixed(2) })}{" "}
                        <button type="button" className="link-button" onClick={() => update(withSize(spec, row, 1 / hint))}>
                          {m.importer.editor.applyHint}
                        </button>
                      </p>
                    )}
                    <div className="sheet-row__frames">
                      {rows[row].map((image, index) => (
                        <button
                          key={index}
                          type="button"
                          className={used.has(`${row}:${index}`) ? "sheet-frame sheet-frame--used" : "sheet-frame"}
                          title={`${rowLabel(m, row)} ${index + 1}`}
                          onClick={() => clickFrame({ row, index, flip: false })}
                        >
                          <Frame image={image} width={SHEET_THUMB} />
                        </button>
                      ))}
                    </div>
                  </div>
                );
              })}
            </div>
          </section>
        </div>
      </div>
    </div>
  );
}

function StatusLine({ status, onShow }: { status: Status; onShow: (id: string, name: string) => void }) {
  const m = useMessages();
  if (!status) return null;
  switch (status.kind) {
    case "saved":
      return (
        <span className="status status--ok">
          {fill(m.importer.editor.saved, { name: status.name })}
          <button type="button" className="button button--small" onClick={() => onShow(status.id, status.name)}>
            {m.importer.editor.show}
          </button>
        </span>
      );
    case "shown":
      return <span className="status status--ok">{fill(m.importer.editor.shown, { name: status.name })}</span>;
    case "full":
      return <span className="status">{fill(m.importer.editor.full, { max: MAX_PETS })}</span>;
    case "error":
      return <span className="status hint--error">{status.text}</span>;
  }
}

function ChipButton({
  label,
  disabled,
  pressed,
  onClick,
  children,
}: {
  label: string;
  disabled?: boolean;
  pressed?: boolean;
  onClick: () => void;
  children: string;
}) {
  return (
    <button
      type="button"
      className="chip__button"
      title={label}
      aria-label={label}
      aria-pressed={pressed}
      disabled={disabled}
      onClick={onClick}
    >
      {children}
    </button>
  );
}

function rowLabel(m: ReturnType<typeof useMessages>, row: string): string {
  return (m.importer.rows as Record<string, string>)[row] ?? row;
}

function openLink(url: string): void {
  api.openLink(url).catch((error: unknown) => console.warn("Không mở được link:", error));
}

/** Cách đổi đã lưu của pet (import.json), bỏ phần tên và nguồn. */
function specOf(info: PetImportInfo | null): ImportSpec {
  if (!info) return {};
  const spec: ImportSpec = {};
  if (info.facing === "left") spec.facing = "left";
  if (info.height !== undefined && info.height !== DEFAULT_PET_HEIGHT) spec.height = info.height;
  if (info.measure && info.measure !== "idle") spec.measure = info.measure;
  if (info.sizes && Object.keys(info.sizes).length) spec.sizes = info.sizes;
  if (info.pick && Object.keys(info.pick).length) spec.pick = info.pick;
  return spec;
}

/** Tên và cách đổi thành chuỗi để so (khoá xếp theo tên: thứ tự khoá đổi sau mỗi lần sửa). */
function snapshot(name: string, spec: ImportSpec): string {
  return JSON.stringify({ name: name.trim(), spec }, (_, value: unknown) =>
    value && typeof value === "object" && !Array.isArray(value)
      ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => a.localeCompare(b)))
      : value,
  );
}

function withHeight(spec: ImportSpec, height: number): ImportSpec {
  const { height: _, ...rest } = spec;
  return height === DEFAULT_PET_HEIGHT ? rest : { ...rest, height };
}

function withFacing(spec: ImportSpec, facing: PetFacing): ImportSpec {
  const { facing: _, ...rest } = spec;
  return facing === "right" ? rest : { ...rest, facing };
}

function withMeasure(spec: ImportSpec, measure: string): ImportSpec {
  const { measure: _, ...rest } = spec;
  return measure === "idle" ? rest : { ...rest, measure };
}
