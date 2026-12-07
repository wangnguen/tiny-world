import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import {
  errorMessage,
  fill,
  isAppError,
  messages,
  type ChatImage,
  type ChatTarget,
  type FollowUp,
  type Lang,
  type VoiceState,
} from "@tinyworld/core";
import { api } from "../api";
import { LangContext, guessLang, useMessages } from "../i18n";
import { setSmoothing } from "../sprites/spriteSet";
import { listPacks, loadThumbnail, setUserPets } from "../sprites/sprites";
import { ChatScene, HILL_FOOT } from "./ChatScene";
import { parseReply, type Inline } from "./markdown";
import { MESSAGE_MAX, buildPrompt, dayKey, dayText, personaOf, pickSuggestions, turnsOf, type Line } from "./prompt";

/** Chiều cao frame của pet ở đầu khung chat (CSS pixel); frame có chừa khoảng trống quanh nhân vật. */
const AVATAR_HEIGHT = 76;
/** Chữ "Đã chép" hiện chừng này ms. */
const COPIED_MS = 1500;
/**
 * Câu của pet chạy ra dần: mỗi khung hình thêm ít nhất chừng này ký tự, và thêm phần chữ chưa hiện chia cho số này để
 * không tụt xa câu trả lời đang nhận (Google gửi dần khoảng 1000 ký tự mỗi giây).
 */
const REVEAL_MIN = 3;
const REVEAL_CATCH_UP = 15;

/**
 * Một dòng trong khung chat: câu của người dùng, câu của pet, ghi chú (mất mạng, gửi nhanh quá...), hoặc câu
 * pet nói khi Google trả lời lâu quá giữa đoạn chat (`restart`, xem `turnsOf`).
 */
interface Entry extends Line {
  id: number;
  /** Câu hỏi tiếp Gemini gợi ý (chỉ câu của pet), hiện thành nút khi đây là lượt chat mới nhất. */
  followUps?: FollowUp[];
  /** Ảnh Google tìm được (chỉ câu của pet), hiện dưới câu trả lời. */
  images?: ChatImage[];
  /** Câu của pet đang nhận dần (`onChatPartial`), chưa có câu trả lời cuối. */
  streaming?: boolean;
}

/**
 * Cửa sổ chat với một pet (click chuột phải vào pet). Lịch sử chỉ giữ trong lúc cửa sổ còn mở; đổi sang
 * con khác thì bắt đầu đoạn chat mới.
 */
export function ChatApp() {
  const [target, setTarget] = useState<ChatTarget | null>(null);
  const [entries, setEntries] = useState<Entry[]>([]);
  const [input, setInput] = useState("");
  const [sending, setSending] = useState(false);
  const [assistantOn, setAssistantOn] = useState(true);
  const [voice, setVoice] = useState<VoiceState | null>(null);
  /** Ngôn ngữ theo Cài đặt (đổi trong lúc đang mở thì đổi theo); chưa đọc được thì đoán theo Windows. */
  const [lang, setLang] = useState<Lang>(guessLang);
  const m = messages(lang);
  /** Gợi ý lúc chưa hỏi gì (bấm là gửi luôn): câu Gemini viết cho hôm nay nếu có, không thì câu có sẵn. */
  const [suggestions, setSuggestions] = useState(() => pickSuggestions(m.prompt.suggestions));
  /** Câu gợi ý Gemini viết cho hôm nay, theo ngôn ngữ đang dùng; rỗng là chưa có. */
  const written = useRef<string[]>([]);
  const nextId = useRef(1);
  /** Id dành cho câu trả lời đang chờ; `null` là không chờ gì (chữ gửi tới muộn thì bỏ). */
  const streamId = useRef<number | null>(null);
  const end = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  const sendGeminiRef = useRef<(message: string) => void>(() => {});

  useEffect(() => {
    api
      .getSettings()
      .then((settings) => {
        setLang(settings.lang);
        setAssistantOn(settings.assistant);
      })
      .catch((e: unknown) => console.warn("Không đọc được cài đặt:", errorMessage(e)));
    api
      .getVoice()
      .then(setVoice)
      .catch(() => {});
    const unlisten = [
      api.onChatTarget((next) => {
        setTarget((current) => {
          if (current?.pet !== next.pet) {
            setEntries([]);
            setSuggestions((shown) => (written.current.length > 0 ? pickSuggestions(written.current) : shown));
          }
          return next;
        });
        box.current?.focus();
      }),
      api.onSettingsChanged((settings) => {
        setLang(settings.lang);
        setAssistantOn(settings.assistant);
      }),
      api.onChatPartial((text) => {
        const id = streamId.current;
        if (id !== null) setEntries((list) => upsert(list, { id, kind: "pet", text, streaming: true }));
      }),
      api.onVoiceStateChanged(setVoice),
      api.onVoiceTranscribed((payload) => {
        if (payload.error) {
          setEntries((list) => [...list, { id: nextId.current++, kind: "note", text: payload.reply }]);
          return;
        }
        if (!payload.text.trim()) return;
        if (payload.handled) {
          setEntries((list) => [
            ...list,
            { id: nextId.current++, kind: "user", text: payload.text },
            { id: nextId.current++, kind: "pet", text: payload.reply },
          ]);
        } else {
          sendGeminiRef.current(payload.text);
        }
      }),
    ];
    // Hỏi sau khi đã nghe event: trang dựng sẵn (chưa có pet nào) mà được mở đúng lúc đang tải thì không lỡ mất pet.
    unlisten[0]
      .then(() => api.chatTarget())
      .then((t) => t && setTarget(t))
      .catch((e: unknown) => console.warn("Không biết đang chat với ai:", errorMessage(e)));
    return () => {
      for (const promise of unlisten) promise.then((stop) => stop()).catch(() => {});
    };
  }, []);

  // Câu gợi ý theo ngôn ngữ: Rust chỉ hỏi Gemini mỗi ngày một lần cho mỗi ngôn ngữ, mở lại khung chat thì lấy
  // lại danh sách đã có; chưa có thì dùng câu có sẵn.
  useEffect(() => {
    const text = messages(lang);
    let alive = true;
    written.current = [];
    setSuggestions(pickSuggestions(text.prompt.suggestions));
    const now = new Date();
    api
      .chatSuggestions(dayKey(now), dayText(now, text))
      .then((list) => {
        if (!alive || list.length < 2) return;
        written.current = list;
        setSuggestions(pickSuggestions(list));
      })
      .catch((e: unknown) => console.warn("Không lấy được câu gợi ý:", errorMessage(e)));
    return () => {
      alive = false;
    };
  }, [lang]);

  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [entries, sending]);

  const add = (kind: Entry["kind"], text: string, extra?: Pick<Entry, "followUps" | "images">) =>
    setEntries((list) => [...list, { id: nextId.current++, kind, text, ...extra }]);

  const sendGemini = async (message: string) => {
    if (!target || sending || !message) return;
    const history = turnsOf(entries);
    const prompt = buildPrompt(personaOf(target.pet, target.name, m), history, message, new Date(), m);
    const id = nextId.current++;
    setEntries((list) => [...list, { id, kind: "user", text: message }]);
    setInput("");
    setSending(true);
    const replyId = nextId.current++;
    streamId.current = replyId;
    try {
      const reply = await api.sendChat(prompt);
      streamId.current = null;
      setEntries((list) =>
        upsert(list, { id: replyId, kind: "pet", text: reply.text, followUps: reply.followUps, images: reply.images }),
      );
    } catch (e) {
      // Chữ đã nhận dần mà cuối cùng lỗi thì bỏ, để không gửi kèm câu dở vào lượt sau.
      streamId.current = null;
      setEntries((list) => list.filter((entry) => entry.id !== replyId));
      if (isAppError(e) && e.code === "BUSY") {
        // Chưa gửi đi: trả lại câu vào ô nhập để gửi lại sau.
        setEntries((list) => list.filter((entry) => entry.id !== id));
        setInput(message);
      }
      if (isAppError(e) && e.code === "TIMEOUT" && history.length > 0) {
        // Gửi kèm đoạn chat mà Google trả lời lâu quá: pet nói đoạn chat dài quá, lần sau bắt đầu lại.
        add("restart", m.chat.restart);
      } else {
        add("note", isAppError(e) && e.code === "OFFLINE" ? m.chat.offline : errorMessage(e));
      }
    } finally {
      setSending(false);
      box.current?.focus();
    }
  };

  sendGeminiRef.current = (text: string) => {
    void sendGemini(text.trim().slice(0, MESSAGE_MAX));
  };

  const send = async (text: string) => {
    const message = text.trim().slice(0, MESSAGE_MAX);
    if (!target || sending || !message) return;
    if (assistantOn) {
      try {
        const outcome = await api.runCommand(message);
        if (outcome.handled) {
          setInput("");
          setEntries((list) => [
            ...list,
            { id: nextId.current++, kind: "user", text: message },
            { id: nextId.current++, kind: "pet", text: outcome.reply },
          ]);
          box.current?.focus();
          return;
        }
      } catch (e) {
        console.warn("Không chạy được lệnh cục bộ:", errorMessage(e));
      }
    }
    await sendGemini(message);
  };

  const toggleMic = async () => {
    try {
      setVoice(await api.listenVoice());
    } catch (e) {
      add("note", errorMessage(e));
    }
  };

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      void send(input);
    }
  };

  const name = target?.name ?? "pet";
  /** Lượt chat mới nhất (không tính ghi chú): là câu của pet có câu hỏi tiếp thì hiện nút dưới nó. */
  const lastTurn = entries.filter((entry) => entry.kind !== "note").at(-1);
  return (
    <LangContext.Provider value={lang}>
      <main className="chat">
        <header className="chat__head">
          <ChatScene />
          <strong className="chat__title">{name}</strong>
          {target && <Avatar pet={target.pet} />}
        </header>
        <section className="chat__list" aria-live="polite">
          {entries.length === 0 && (
            <div className="chat__empty">
              <div className="chat__hello">
                <strong>{fill(m.chat.anything, { name })}</strong>
                <span>{assistantOn ? m.chat.commandExamples : m.chat.examples}</span>
              </div>
              <div className="chat__suggestions">
                {suggestions.map((s) => (
                  <button key={s} type="button" className="chip" disabled={!target || sending} onClick={() => void send(s)}>
                    {s}
                  </button>
                ))}
              </div>
            </div>
          )}
          {entries.map((entry) =>
            entry.kind === "note" ? (
              <p key={entry.id} className="note">
                {entry.text}
              </p>
            ) : (
              <Message
                key={entry.id}
                entry={entry}
                name={name}
                onGrow={() => end.current?.scrollIntoView({ block: "end" })}
                footer={
                  entry === lastTurn &&
                  entry.followUps &&
                  entry.followUps.length > 0 && (
                    <div className="chat__followups">
                      {entry.followUps.map((followUp) => (
                        <button
                          key={followUp.label}
                          type="button"
                          className="chip"
                          title={followUp.query}
                          disabled={!target || sending}
                          onClick={() => void send(followUp.query)}
                        >
                          {followUp.label}
                        </button>
                      ))}
                    </div>
                  )
                }
              />
            ),
          )}
          {sending && !entries.some((entry) => entry.streaming) && (
            <p className="typing">
              <span className="typing__name">{name}</span> {m.chat.thinking}
              <span className="typing__dots" aria-hidden="true" />
            </p>
          )}
          <div ref={end} />
        </section>
        <form
          className="composer"
          onSubmit={(event) => {
            event.preventDefault();
            void send(input);
          }}
        >
          <textarea
            ref={box}
            className="composer__input"
            rows={1}
            autoFocus
            maxLength={MESSAGE_MAX}
            placeholder={
              voice?.listening
                ? m.assistant.voice.micListening
                : voice?.transcribing
                  ? m.assistant.voice.micTranscribing
                  : fill(m.chat.placeholder, { name })
            }
            value={input}
            onChange={(event) => setInput(event.target.value)}
            onKeyDown={onKeyDown}
          />
          <button
            type="button"
            className={voice?.listening ? "composer__mic composer__mic--active" : "composer__mic"}
            aria-label={voice?.listening ? m.assistant.voice.micListening : m.assistant.voice.micButton}
            title={voice?.listening ? m.assistant.voice.micListening : m.assistant.voice.micButton}
            disabled={!target || sending || Boolean(voice?.transcribing)}
            onClick={() => void toggleMic()}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <rect x="9" y="3.5" width="6" height="10.5" rx="3" />
              <path d="M6 11a6 6 0 0 0 12 0M12 17v3.5M8.5 20.5h7" />
            </svg>
          </button>
          <button
            type="submit"
            className="composer__send"
            aria-label={m.chat.send}
            title={m.chat.sendTitle}
            disabled={!target || sending || !input.trim()}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M4 12l16-8-6 16-2.5-6.5z" />
              <path d="M11.5 13.5L20 4" />
            </svg>
          </button>
        </form>
      </main>
    </LangContext.Provider>
  );
}

/** Thêm `entry`, hay thay câu cùng id nếu đã có (câu trả lời đang nhận dần). */
function upsert(list: Entry[], entry: Entry): Entry[] {
  return list.some((e) => e.id === entry.id) ? list.map((e) => (e.id === entry.id ? entry : e)) : [...list, entry];
}

/**
 * Chữ chạy ra dần như đang gõ, tới hết `text` (chữ dài thêm thì chạy tiếp): mỗi khung hình thêm `REVEAL_MIN` ký tự, còn
 * nhiều chưa hiện thì thêm nhanh hơn. Trả về phần đã hiện và đã hiện hết chưa.
 */
function useReveal(text: string, animate: boolean): [string, boolean] {
  const [shown, setShown] = useState(animate ? 0 : text.length);
  useEffect(() => {
    if (shown >= text.length) return;
    const frame = requestAnimationFrame(() =>
      setShown((n) => Math.min(text.length, n + Math.max(REVEAL_MIN, Math.ceil((text.length - n) / REVEAL_CATCH_UP)))),
    );
    return () => cancelAnimationFrame(frame);
  }, [shown, text]);
  let n = Math.min(shown, text.length);
  // Không cắt giữa cặp surrogate (emoji).
  if (n < text.length && /[\uD800-\uDBFF]/.test(text[n - 1] ?? "")) n += 1;
  return [text.slice(0, n), n >= text.length];
}

/**
 * Một câu trong đoạn chat; câu của pet có tên pet phía trên và nút Chép (câu bắt đầu lại thì không). Câu trả lời của
 * pet chạy ra dần (`useReveal`), hết chữ mới hiện ảnh, nút Chép và `footer` (nút hỏi tiếp); `onGrow` mỗi lần chữ dài
 * thêm.
 */
function Message({
  entry,
  name,
  footer,
  onGrow,
}: {
  entry: Entry;
  name: string;
  footer?: ReactNode;
  onGrow: () => void;
}) {
  const m = useMessages();
  const [copied, setCopied] = useState(false);
  const [shown, revealed] = useReveal(entry.text, entry.kind === "pet");
  const done = revealed && !entry.streaming;
  useEffect(() => {
    if (entry.kind === "pet") onGrow();
    // Chỉ theo độ dài chữ đã hiện và lúc hiện hết (ảnh, nút); `onGrow` đổi mỗi lần vẽ lại.
  }, [shown.length, done]);
  if (entry.kind === "user") return <div className="msg msg--user">{entry.text}</div>;
  if (entry.kind === "restart") {
    return (
      <div className="msg msg--pet">
        <span className="msg__name">{name}</span>
        <p>{entry.text}</p>
      </div>
    );
  }
  const copy = () => {
    navigator.clipboard
      .writeText(entry.text)
      .then(() => {
        setCopied(true);
        window.setTimeout(() => setCopied(false), COPIED_MS);
      })
      .catch((e: unknown) => console.warn("Không chép được:", e));
  };
  return (
    <>
      <div className="msg msg--pet">
        <span className="msg__name">{name}</span>
        <Reply text={shown} />
        {done && entry.images && entry.images.length > 0 && (
          <div className="msg__images">
            {entry.images.map((image) => (
              <button
                key={image.src}
                type="button"
                className="msg__image"
                title={fill(m.chat.imageSource, { title: image.title, site: image.site }).trim()}
                onClick={() =>
                  api.openLink(image.page).catch((e: unknown) => console.warn("Không mở được link:", errorMessage(e)))
                }
              >
                <img src={image.src} alt={image.title} width={image.width || undefined} height={image.height || undefined} />
              </button>
            ))}
          </div>
        )}
        {done && (
          <button type="button" className="msg__copy" onClick={copy}>
            {copied ? m.chat.copied : m.chat.copy}
          </button>
        )}
      </div>
      {done && footer}
    </>
  );
}

function Reply({ text }: { text: string }) {
  return (
    <>
      {parseReply(text).map((block, i) => {
        switch (block.kind) {
          case "heading":
            return (
              <p key={i} className="md-heading">
                <Inlines parts={block.content} />
              </p>
            );
          case "code":
            return (
              <pre key={i} className="md-code">
                {block.text}
              </pre>
            );
          case "list": {
            const items = block.items.map((item, j) => (
              <li key={j}>
                <Inlines parts={item} />
              </li>
            ));
            return block.ordered ? <ol key={i}>{items}</ol> : <ul key={i}>{items}</ul>;
          }
          default:
            return (
              <p key={i}>
                {block.lines.map((line, j) => (
                  <span key={j}>
                    {j > 0 && <br />}
                    <Inlines parts={line} />
                  </span>
                ))}
              </p>
            );
        }
      })}
    </>
  );
}

function Inlines({ parts }: { parts: Inline[] }): ReactNode {
  return parts.map((part, i) => {
    switch (part.kind) {
      case "bold":
        return <strong key={i}>{part.text}</strong>;
      case "italic":
        return <em key={i}>{part.text}</em>;
      case "code":
        return <code key={i}>{part.text}</code>;
      case "link":
        return (
          <a
            key={i}
            href={part.url}
            title={part.url}
            onClick={(event) => {
              event.preventDefault();
              api.openLink(part.url).catch((e: unknown) => console.warn("Không mở được link:", errorMessage(e)));
            }}
          >
            {part.text}
          </a>
        );
      default:
        return <span key={i}>{part.text}</span>;
    }
  });
}

/**
 * Pet đứng trên đồi ở đầu khung chat, chạy animation `idle`, quay mặt sang trái (về phía tên và đoạn chat).
 * Chỉ nạp một ảnh `idle` của pack, không nạp cả bộ như overlay.
 */
function Avatar({ pet }: { pet: string }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    let cancelled = false;
    let timer = 0;
    // Pet nhập không đóng gói trong bản build: đọc danh sách pet nhập từ overlay trước.
    const known = listPacks().some((pack) => pack.id === pet);
    (known ? Promise.resolve() : api.listUserPets().then(setUserPets))
      .then(() => loadThumbnail(pet))
      .then(({ image, frames, fps, anchor, pixelArt, facing }) => {
        const canvas = ref.current;
        const ctx = canvas?.getContext("2d");
        if (cancelled || !canvas || !ctx) return;
        const { width, height } = frames[0];
        // Ảnh lớn thu về đúng cỡ; ảnh nhỏ phóng theo số nguyên để giữ nét pixel.
        const fit = AVATAR_HEIGHT / height;
        const scale = fit >= 1 ? Math.round(fit) : fit;
        const flip = facing === "right";
        const footX = (flip ? width - anchor.x : anchor.x) * scale;
        const dpr = window.devicePixelRatio || 1;
        canvas.width = Math.round(width * scale * dpr);
        canvas.height = Math.round(height * scale * dpr);
        Object.assign(canvas.style, {
          width: `${width * scale}px`,
          height: `${height * scale}px`,
          right: `${HILL_FOOT.right - (width * scale - footX)}px`,
          top: `${HILL_FOOT.y - anchor.y * scale}px`,
        });
        let index = 0;
        const draw = () => {
          const frame = frames[index++ % frames.length];
          ctx.setTransform(1, 0, 0, 1, 0, 0);
          ctx.clearRect(0, 0, canvas.width, canvas.height);
          setSmoothing(ctx, pixelArt, scale * dpr);
          if (flip) ctx.setTransform(-1, 0, 0, 1, canvas.width, 0);
          ctx.drawImage(image, frame.x, frame.y, frame.width, frame.height, 0, 0, canvas.width, canvas.height);
        };
        draw();
        if (frames.length > 1) timer = window.setInterval(draw, 1000 / fps);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [pet]);
  return <canvas ref={ref} className="chat__avatar" aria-hidden="true" />;
}
