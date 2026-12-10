/** Event Rust gửi cho overlay, tên phải khớp với desktop/src-tauri/src/events.rs. */
export const EVENTS = {
  /** `CursorInfo`, chỉ gửi khi con trỏ di chuyển, phím Ctrl hoặc nút chuột đổi trạng thái. */
  cursorMoved: "cursor-moved",
  /** `WindowList`: cửa sổ vừa mở, đóng, di chuyển, đổi thứ tự chồng, taskbar tự ẩn trồi lên/thụt xuống; tối đa 30 lần/giây. */
  windowsChanged: "windows-changed",
  /** `ScreenChange`: overlay vừa sang màn hình khác, hoặc màn hình đổi độ phân giải, DPI, taskbar. */
  screenChanged: "screen-changed",
  /** `boolean`: overlay vừa hiện (`true`) hoặc ẩn (tray, có app fullscreen). */
  overlayVisibility: "overlay-visibility",
  /** `boolean`: tray bật/tắt Tạm dừng. */
  paused: "pet-paused",
  /** `boolean`, chỉ gửi cho overlay: tray bật Im lặng (pet không nói, ít đi lại) hoặc vừa hết Im lặng. */
  quiet: "pet-quiet",
  /** `Settings`: người dùng vừa đổi cài đặt. */
  settingsChanged: "settings-changed",
  /** Không có payload: tray bấm Thoát, overlay lưu trạng thái rồi gọi command `quit`. */
  quitRequested: "quit-requested",
  /** `WeatherReport | null`: vừa lấy được thời tiết mới, hoặc `null` khi đổi/bỏ thành phố. */
  weatherChanged: "weather-changed",
  /** `WeatherFailure`: không lấy được thời tiết, chỉ gửi ở lần lỗi đầu của mỗi đợt lỗi. */
  weatherFailed: "weather-failed",
  /** `boolean`: người dùng vừa bắt đầu (`true`) hoặc thôi gõ phím. */
  activityChanged: "activity-changed",
  /** `Reminder`: pet nhắc nghỉ, nhắc khuya, kêu vì spam Ctrl+S. */
  reminder: "reminder",
  /** `ChatTarget`, chỉ gửi cho cửa sổ chat: đang mở mà click chuột phải vào con khác. */
  chatTarget: "chat-target",
  /** `string`, chỉ gửi cho cửa sổ chat: chữ của câu trả lời đã có tới giờ, trong lúc chờ `send_chat`. */
  chatPartial: "chat-partial",
  /** Không có payload, chỉ gửi cho overlay: cửa sổ chat vừa đóng. */
  chatClosed: "chat-closed",
  /** `WeatherPreview`, chỉ gửi cho overlay: người dùng bấm xem thử thời tiết, nhiệt độ trong Cài đặt. */
  weatherPreview: "weather-preview",
  /** Không có payload, chỉ gửi cho overlay: người dùng bấm xem thử con ma trong Cài đặt. */
  ghostPreview: "ghost-preview",
  /** `PreviewState`, chỉ gửi cho cửa sổ Cài đặt: overlay vừa đổi thứ đang xem thử. */
  previewChanged: "preview-changed",
  /** `UpdateInfo`: GitHub có bản mới hơn bản đang chạy (Cài đặt hiện thẻ cập nhật, pet nói một câu). */
  updateAvailable: "update-available",
  /** `UpdateProgress`: đang tải bộ cài bản mới. */
  updateProgress: "update-progress",
  /** Không có payload: vừa lưu hay xoá một pet nhập (cửa sổ Nhập pet, Cài đặt), Cài đặt đọc lại danh sách. */
  userPetsChanged: "user-pets-changed",
  /** `{ pet: string | null }`, chỉ gửi cho cửa sổ Nhập pet đang mở: mở để sửa pet nhập `pet` (`null`: màn đầu). */
  importTarget: "import-target",
  /** `FishBook`, chỉ gửi cho cửa sổ Cài đặt: pet vừa câu được thêm một con. */
  fishbookChanged: "fishbook-changed",
  /** `TackleState`, chỉ gửi cho cửa sổ Cài đặt: giỏ cá hay ví xu vừa đổi (câu được cá). */
  tackleChanged: "tackle-changed",
  /** `TaskImage`, chỉ gửi cho cửa sổ chat: ảnh chụp màn hình của việc giao `/chup` vừa lưu. */
  taskImage: "task-image",
  /** `{ mode, text }`, chỉ gửi cho cửa sổ chat: chuyển sang tab `mode`, gõ sẵn `text` (nút hẹn giờ cạnh pet). */
  chatPrefill: "chat-prefill",
  /** `NotesState`, chỉ gửi cho cửa sổ Ghi chú: vừa thêm ghi chú từ tab Giao việc. */
  notesChanged: "notes-changed",
  noteRemoved: "note-removed",
  /** Chỉ gửi cho cửa sổ Ghi chú: bấm vào tờ ghi chú dán trên màn hình, mở ghi chú đó (lấy mã bằng `takeNotesFocus`). */
  notesFocus: "notes-focus",
} as const;
