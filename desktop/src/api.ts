import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  EVENTS,
  type ChatPrefill,
  type ChatReply,
  type ChatTarget,
  type CityResult,
  type CommandOutcome,
  type FishBook,
  type Mutation,
  type NotesState,
  type LookKind,
  type PondSchedule,
  type PetdexPet,
  type PreviewState,
  type SaveUserPet,
  type WeatherPreview,
  type ScreenStats,
  type Settings,
  type TackleState,
  type TaskImage,
  type TaskTargets,
  type UpdateInfo,
  type UpdateProgress,
  type UserPet,
  type UserPetSource,
  type WeatherFailure,
  type WeatherReport,
} from "@tinyworld/core";

/**
 * Gọi command `name` của overlay (native/src/commands.rs). Cửa sổ Cài đặt và khung chat chạy ở tiến trình riêng,
 * mọi command đi qua một Tauri command `call` (desktop/src-tauri/src/ui.rs) rồi sang overlay.
 */
function call<T>(name: string, args: Record<string, unknown> = {}): Promise<T> {
  return invoke<T>("call", { name, args });
}

export const api = {
  getSettings: () => call<Settings>("get_settings"),
  /** Trả về giá trị thật sự được lưu (Rust kẹp vào khoảng cho phép). */
  setSettings: (settings: Settings) => call<Settings>("set_settings", { settings }),
  /** Chạy cùng Windows (khoá Run trong registry). */
  getAutostart: () => call<boolean>("get_autostart"),
  setAutostart: (enabled: boolean) => call<void>("set_autostart", { enabled }),
  /** Version ghi trong `tauri.conf.json` lúc build (workflow Build và Release ghi vào trước khi build). */
  version: () => getVersion(),
  /** Thời tiết gần nhất của thành phố đang chọn; `null` nếu chưa chọn hoặc chưa lấy được. */
  getWeather: () => call<WeatherReport | null>("get_weather"),
  /** Tìm thành phố theo tên (Open-Meteo); mất mạng thì lỗi `OFFLINE`. */
  searchCity: (query: string) => call<CityResult[]>("search_city", { query }),
  /** Giờ ngồi máy đã lưu (chỉ có khi bật `screenTime`). */
  getStats: () => call<ScreenStats>("get_stats"),
  /** Xoá hết giờ ngồi máy đã lưu. */
  clearStats: () => call<void>("clear_stats"),
  /**
   * Mục Xem thử trong Cài đặt: pet gặp ngay thời tiết, nhiệt độ `preview`; cả hai `null` là thôi xem thử. Pet đang
   * ẩn, tạm dừng thì lỗi.
   */
  previewWeather: (preview: WeatherPreview) => call<void>("preview_weather", { preview }),
  /** Mục Xem thử: con ma bay qua ngay. */
  previewGhost: () => call<void>("preview_ghost"),
  /** Cài đặt vừa mở: đang xem thử gì. */
  getPreview: () => call<PreviewState>("get_preview"),
  /** Câu gợi ý của hôm nay do Gemini viết (`today` "2026-10-01", `date` "Thứ Năm 01/10/2026"); rỗng là chưa có. */
  chatSuggestions: (today: string, date: string) => call<string[]>("chat_suggestions", { today, date }),
  /** Cửa sổ chat đang chat với con nào. */
  chatTarget: () => call<ChatTarget | null>("chat_target"),
  /** Chữ gõ sẵn cho khung chat (nút hẹn giờ cạnh pet), lấy một lần; không có thì `null`. */
  takeChatPrefill: () => call<ChatPrefill | null>("take_chat_prefill"),
  /** Giao việc (tab Giao việc): lệnh "/" hay câu tự nhiên; không hiểu thì `handled = false`. */
  runCommand: (text: string) => call<CommandOutcome>("run_command", { text }),
  /** Ứng dụng, trang web giao việc mở được, cho bảng gợi ý `/app`, `/web`. */
  taskTargets: () => call<TaskTargets>("task_targets"),
  /** Cả bộ ghi chú. */
  getNotes: () => call<NotesState>("get_notes"),
  /** Ghi chú cần mở (vừa bấm vào tờ dán trên màn hình), lấy một lần; không có thì `null`. */
  takeNotesFocus: () => call<string | null>("take_notes_focus"),
  /** Lưu cả bộ ghi chú (cửa sổ Ghi chú vừa sửa); trả về bộ đã cắt cho đúng giới hạn. */
  saveNotes: (state: NotesState) => call<NotesState>("save_notes", { state }),
  removeNote: (id: string) => call<void>("remove_note", { id }),
  storeNoteImage: (data: string) => call<string>("store_note_image", { data }),
  readNoteImage: (reference: string) => call<string>("read_note_image", { reference }),
  /** Ghi cả bộ ra Tài liệu\TinyWorld\notes.md rồi mở file đó; trả về đường dẫn. */
  exportNotes: () => call<string>("export_notes"),
  /** Mở cửa sổ Ghi chú. */
  openNotes: () => call<void>("open_notes"),
  /** Mở thư mục lưu ảnh chụp màn hình của `/chup`. */
  openScreenshots: () => call<void>("open_screenshots"),
  /** Gửi câu hỏi, chờ câu trả lời; gửi dồn dập thì lỗi `BUSY`, mất mạng `OFFLINE`, Google lỗi `UNAVAILABLE`. */
  sendChat: (prompt: string, request: string) => call<ChatReply>("send_chat", { prompt, request }),
  /** Mở link http/https bằng trình duyệt. */
  openLink: (url: string) => call<void>("open_link", { url }),
  /** Mở thư mục chứa `tinyworld.log` bằng Explorer. */
  openLogFolder: () => call<void>("open_log_folder"),
  /** Bản mới theo lần hỏi GitHub gần nhất; `null` là chưa thấy. */
  getUpdate: () => call<UpdateInfo | null>("get_update"),
  /** Hỏi GitHub ngay; `null` là đang dùng bản mới nhất, mất mạng thì lỗi `OFFLINE`. */
  checkUpdate: () => call<UpdateInfo | null>("check_update"),
  /**
   * Tải bộ cài bản mới (tiến độ qua `onUpdateProgress`) rồi thoát app; bộ cài chạy lúc app thoát hẳn, cài đè rồi tự
   * mở lại TinyWorld. Đang tải thì lỗi `BUSY`.
   */
  installUpdate: () => call<void>("install_update"),
  /** Pet người dùng đã nhập (thư mục `pets/` trong thư mục dữ liệu). */
  listUserPets: () => call<UserPet[]>("list_user_pets"),
  /** Sheet gốc và cách đổi của pet nhập `pet`, để mở lại chọn frame. */
  getUserPet: (pet: string) => call<UserPetSource>("get_user_pet", { pet }),
  /** Lưu pet nhập (pet mới khi không có `pet`); overlay kiểm tra pack trước khi nhận. Trả về mã pet. */
  saveUserPet: (save: SaveUserPet) => call<{ id: string }>("save_user_pet", { ...save }),
  /** Xoá pet nhập; đang chọn thì bỏ khỏi các nhân vật đang hiện. */
  deleteUserPet: (pet: string) => call<void>("delete_user_pet", { pet }),
  /** Lấy pet từ Petdex theo link trang pet hoặc slug; mất mạng thì lỗi `OFFLINE`. */
  fetchPetdex: (query: string) => call<PetdexPet>("fetch_petdex", { query }),
  /** Mở cửa sổ Nhập pet; `pet`: mở thẳng màn sửa pet nhập đó. */
  openImport: (pet?: string) => call<void>("open_import", { pet: pet ?? null }),
  /** Cửa sổ Nhập pet vừa mở: mở để sửa pet nào (`null`: màn đầu). */
  importTarget: () => call<string | null>("import_target"),
  /** Sổ cá: các loài đã câu được. */
  fishbook: () => call<FishBook>("fishbook"),
  /** Giỏ cá, ví xu và cửa hàng. */
  tackle: () => call<TackleState>("tackle"),
  /** Bán các con ở vị trí `indices` trong giỏ; `null` là bán hết. */
  sellFish: (keys: number[]) => call<TackleState>("sell_fish", { keys }),
  /** Mua (nếu chưa có) rồi dùng luôn; thiếu xu thì lỗi. */
  buyLook: (kind: LookKind, id: string) => call<TackleState>("buy_look", { kind, id }),
  /** Dùng cần hay hồ đã có. */
  equipLook: (kind: LookKind, id: string) => call<TackleState>("equip_look", { kind, id }),
  /** Xem thử cần hay hồ 40 giây trên màn hình (kể cả chưa mua); đang tắt câu cá thì lỗi. */
  previewLook: (kind: LookKind, id: string) => call<void>("preview_look", { kind, id }),
  /** Lịch đột biến của ao: đang diễn ra (hoặc đang xem thử) và sắp tới trong một ngày. */
  pondSchedule: () => call<PondSchedule>("pond_schedule"),
  /** Mục Xem thử: ao có đột biến `mutation` một lúc, một con ra ao câu; `null` là thôi. Đang tắt câu cá thì lỗi. */
  previewMutation: (mutation: Mutation | null) => call<void>("preview_mutation", { mutation }),

  onSettingsChanged: (callback: (settings: Settings) => void) =>
    listen<Settings>(EVENTS.settingsChanged, (event) => callback(event.payload)),
  onWeatherChanged: (callback: (report: WeatherReport | null) => void) =>
    listen<WeatherReport | null>(EVENTS.weatherChanged, (event) => callback(event.payload)),
  onWeatherFailed: (callback: (failure: WeatherFailure) => void) =>
    listen<WeatherFailure>(EVENTS.weatherFailed, (event) => callback(event.payload)),
  onChatTarget: (callback: (target: ChatTarget) => void) =>
    listen<ChatTarget>(EVENTS.chatTarget, (event) => callback(event.payload)),
  /** Chữ của câu trả lời đã có tới giờ, trong lúc chờ `sendChat`. */
  onChatPartial: (callback: (part: { request: string; text: string }) => void) =>
    listen<{ request: string; text: string }>(EVENTS.chatPartial, (event) => callback(event.payload)),
  /** Overlay vừa đổi thứ đang xem thử (cửa sổ Cài đặt nghe). */
  onPreviewChanged: (callback: (state: PreviewState) => void) =>
    listen<PreviewState>(EVENTS.previewChanged, (event) => callback(event.payload)),
  /** GitHub có bản mới hơn bản đang chạy (vòng hỏi nền hoặc nút Kiểm tra bản mới). */
  onUpdateAvailable: (callback: (info: UpdateInfo) => void) =>
    listen<UpdateInfo>(EVENTS.updateAvailable, (event) => callback(event.payload)),
  /** Đang tải bộ cài bản mới (sau khi bấm Cập nhật ngay). */
  onUpdateProgress: (callback: (progress: UpdateProgress) => void) =>
    listen<UpdateProgress>(EVENTS.updateProgress, (event) => callback(event.payload)),
  /** Vừa lưu hay xoá một pet nhập. */
  onUserPetsChanged: (callback: () => void) => listen(EVENTS.userPetsChanged, () => callback()),
  /** Pet vừa câu được thêm một con: cả sổ cá mới. */
  onFishbookChanged: (callback: (book: FishBook) => void) =>
    listen<FishBook>(EVENTS.fishbookChanged, (event) => callback(event.payload)),
  /** Giỏ cá hay ví xu đổi (câu được cá). */
  onTackleChanged: (callback: (state: TackleState) => void) =>
    listen<TackleState>(EVENTS.tackleChanged, (event) => callback(event.payload)),
  /** Cửa sổ Nhập pet đang mở được gọi mở lại (nút trong Cài đặt): sửa pet `pet`, `null` là màn đầu. */
  /** Ảnh chụp màn hình của `/chup` vừa lưu (khung chat nghe). */
  onTaskImage: (callback: (image: TaskImage) => void) =>
    listen<TaskImage>(EVENTS.taskImage, (event) => callback(event.payload)),
  /** Vừa thêm ghi chú từ tab Giao việc (cửa sổ Ghi chú nghe). */
  onNotesChanged: (callback: (state: NotesState) => void) =>
    listen<NotesState>(EVENTS.notesChanged, (event) => callback(event.payload)),
  /** Vừa bấm vào tờ ghi chú dán trên màn hình (cửa sổ Ghi chú nghe): lấy mã bằng `takeNotesFocus`. */
  onNotesFocus: (callback: () => void) => listen(EVENTS.notesFocus, () => callback()),
  onNoteRemoved: (callback: (id: string) => void) => listen<string>(EVENTS.noteRemoved, (event) => callback(event.payload)),
  /** Chuyển sang tab `mode` của khung chat, gõ sẵn `text` (nút hẹn giờ cạnh pet). */
  /** Overlay vừa để chữ gõ sẵn cho khung chat: lấy bằng `takeChatPrefill`. */
  onChatPrefill: (callback: () => void) => listen(EVENTS.chatPrefill, () => callback()),
  onImportTarget: (callback: (pet: string | null) => void) =>
    listen<{ pet: string | null }>(EVENTS.importTarget, (event) => callback(event.payload.pet)),
};
