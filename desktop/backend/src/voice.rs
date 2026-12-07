//! Nhận diện giọng nói Offline tốc độ cao cho TinyWorld:
//! - Dùng engine C++ gốc **`whisper-server.exe`** (`ggml-org/whisper.cpp`, tối ưu đa luồng AVX2 / Alder Lake SIMD) kết hợp
//!   model **`PhoWhisper Small`** (`VinAI Research`, huấn luyện chuyên sâu trên 844 giờ tiếng Việt đa vùng miền).
//! - Giữ `whisper-server.exe` ấm sẵn trong RAM ở cổng loopback nội bộ `127.0.0.1` (0% CPU khi rảnh, gắn vào Win32 Job Object
//!   để tự tắt sạch ngay khi TinyWorld thoát) giúp thời gian dịch một câu nói chỉ mất **~0.7–0.9 giây**.
//! - Thu âm trực tiếp từ micro mặc định của Windows ở 16 kHz mono PCM qua Win32 `waveInOpen`; chỉ báo đèn đang nghe sau khi
//!   phần cứng micro đã thật sự bắt đầu thu.

use crate::error::{AppError, AppResult};
use crate::events::{Event, Host};
use crate::i18n::{self, Lang};
use crate::update::UpdateProgress;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

const ENGINE_ZIP_URL: &str = "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip";
const ENGINE_ESTIMATE_BYTES: u64 = 9_170_000;

const MODEL_FILE: &str = "ggml-phowhisper-small-q5_1.bin";
const MODEL_URL: &str = "https://huggingface.co/ben7697/phowhisper-ggml/resolve/main/ggml-phowhisper-small-q5_1.bin";
const MODEL_ESTIMATE_BYTES: u64 = 190_085_504;

const LEGACY_FILES: [&str; 7] = [
    "config-tiny.json",
    "tokenizer-tiny.json",
    "model-tiny-q80.gguf",
    "config-small.json",
    "tokenizer-small.json",
    "model-small-q41.gguf",
    "whisper-bin-x64.zip",
];

/// Cỡ ước tính của gói giọng nói PhoWhisper Small + Engine AVX2 (~190 MB) để hiện trước khi tải.
pub const PACK_ESTIMATE_BYTES: u64 = ENGINE_ESTIMATE_BYTES + MODEL_ESTIMATE_BYTES;
const MAX_FILE_BYTES: u64 = 350 * 1024 * 1024;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(900);

/// Tần số mẫu chuẩn của Whisper: 16 kHz mono.
const SAMPLE_RATE: u32 = 16_000;
/// Mỗi mảnh thu 100 ms (1600 mẫu i16).
const CHUNK_SAMPLES: usize = 1_600;
/// Chờ người dùng bắt đầu nói tối đa chừng này.
const WAIT_SPEECH_MAX: Duration = Duration::from_millis(4500);
/// Ngừng nói liên tục chừng này thì tự kết thúc câu.
const TRAILING_SILENCE: Duration = Duration::from_millis(950);
/// Khoảng đệm im lặng 200 ms ở đầu và cuối đoạn thu giúp cửa sổ STFT không cắt mất phụ âm đầu câu.
const SILENCE_PAD_SAMPLES: usize = (SAMPLE_RATE as usize) / 5;
/// Độ dài tối đa của một câu ra lệnh bằng giọng nói.
const MAX_RECORD_DURATION: Duration = Duration::from_secs(9);

/// Trạng thái gói giọng nói và micro gửi cho Cài đặt và khung Chat, khớp `VoiceState` trong packages/core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceState {
    /// Đã tải đủ gói model Offline trong thư mục dữ liệu.
    pub ready: bool,
    /// Đang tải gói model về máy.
    pub downloading: bool,
    /// Đang mở micro lắng nghe người dùng nói.
    pub listening: bool,
    /// Đang giải mã câu vừa thu sang chữ.
    pub transcribing: bool,
    /// Dung lượng gói model trên ổ cứng (hoặc cỡ ước tính khi chưa tải).
    pub size_bytes: u64,
}

struct WarmServer {
    child: Child,
    port: u16,
    lang: Lang,
}

impl WarmServer {
    fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for WarmServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct Voice {
    dir: PathBuf,
    downloading: AtomicBool,
    listening: AtomicBool,
    transcribing: AtomicBool,
    /// Gạt thành `true` khi người dùng bấm lại phím tắt / nút Mic để kết thúc thu âm ngay.
    stop_recording: Arc<AtomicBool>,
    server: Mutex<Option<WarmServer>>,
}

impl Voice {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.join("voice"),
            downloading: AtomicBool::new(false),
            listening: AtomicBool::new(false),
            transcribing: AtomicBool::new(false),
            stop_recording: Arc::new(AtomicBool::new(false)),
            server: Mutex::new(None),
        }
    }

    pub fn state(&self) -> VoiceState {
        let (ready, disk_bytes) = pack_status(&self.dir);
        VoiceState {
            ready,
            downloading: self.downloading.load(Ordering::Relaxed),
            listening: self.listening.load(Ordering::Relaxed),
            transcribing: self.transcribing.load(Ordering::Relaxed),
            size_bytes: if ready { disk_bytes } else { PACK_ESTIMATE_BYTES },
        }
    }

    pub fn is_ready(&self) -> bool {
        pack_status(&self.dir).0
    }

    pub fn is_listening(&self) -> bool {
        self.listening.load(Ordering::Relaxed)
    }

    pub fn is_busy(&self) -> bool {
        self.listening.load(Ordering::Relaxed) || self.transcribing.load(Ordering::Relaxed)
    }

    /// Ngắt thu âm sớm để chuyển ngay sang bước dịch chữ (khi bấm phím tắt / nút Mic lần 2).
    pub fn finish_listening(&self) {
        self.stop_recording.store(true, Ordering::Relaxed);
    }

    /// Khởi động sẵn `whisper-server.exe` ở luồng nền để lần bấm Mic đầu tiên phản hồi dưới 1 giây mà không tốn thời gian nạp model.
    pub fn warm(self: &Arc<Self>, lang: Lang) {
        if !self.is_ready() {
            return;
        }
        let voice = Arc::clone(self);
        std::thread::spawn(move || {
            let _ = voice.ensure_server(lang);
        });
    }

    /// Dừng tiến trình `whisper-server.exe` nền (khi người dùng tắt tính năng giọng nói để giải phóng RAM).
    pub fn stop_server(&self) {
        *self.server.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Xoá gói giọng nói đã tải để giải phóng ổ cứng và RAM.
    pub fn delete_pack(&self, host: &dyn Host) -> AppResult<VoiceState> {
        if self.downloading.load(Ordering::Relaxed) || self.is_busy() {
            return Err(AppError::busy(i18n::t("errors.voiceBusy")));
        }
        self.stop_server();
        if self.dir.exists() {
            fs::remove_dir_all(&self.dir)
                .map_err(|e| AppError::internal(i18n::tf("errors.voiceSave", &[("error", &e)])))?;
        }
        let next = self.state();
        host.emit(Event::VoiceStateChanged(next));
        Ok(next)
    }

    /// Tải gói engine C++ `whisper.cpp` + model `PhoWhisper Small` về `%APPDATA%\...\voice\`, báo tiến độ qua `Event::VoiceProgress`.
    pub async fn download(&self, host: Arc<dyn Host>) -> AppResult<VoiceState> {
        if self.is_ready() {
            let state = self.state();
            host.emit(Event::VoiceStateChanged(state));
            return Ok(state);
        }
        if self.downloading.swap(true, Ordering::AcqRel) {
            return Err(AppError::busy(i18n::t("errors.voiceDownloading")));
        }
        host.emit(Event::VoiceStateChanged(self.state()));
        let result = download_files(&self.dir, host.as_ref()).await;
        self.downloading.store(false, Ordering::Release);
        let state = self.state();
        host.emit(Event::VoiceStateChanged(state));
        result.map(|()| state)
    }

    /// Thu một câu nói từ micro rồi gửi sang `whisper-server.exe` nội bộ để nhận văn bản trong ~0.8 giây.
    pub fn listen_and_transcribe(&self, lang: Lang, host: &dyn Host) -> AppResult<String> {
        if !self.is_ready() {
            return Err(AppError::bad_request(i18n::t("errors.voiceNotInstalled")));
        }
        if self.listening.swap(true, Ordering::AcqRel) {
            return Err(AppError::busy(i18n::t("errors.voiceBusy")));
        }
        self.stop_recording.store(false, Ordering::Relaxed);

        let recorded = record_from_mic(&self.stop_recording, || {
            host.emit(Event::VoiceStateChanged(self.state()));
        });
        self.listening.store(false, Ordering::Release);

        let pcm = match recorded {
            Ok(pcm) => pcm,
            Err(e) => {
                host.emit(Event::VoiceStateChanged(self.state()));
                return Err(e);
            }
        };

        self.transcribing.store(true, Ordering::Release);
        host.emit(Event::VoiceStateChanged(self.state()));

        let text_res = self.transcribe_pcm(&pcm, lang);
        self.transcribing.store(false, Ordering::Release);
        host.emit(Event::VoiceStateChanged(self.state()));
        text_res
    }

    fn ensure_server(&self, lang: Lang) -> AppResult<u16> {
        let mut guard = self.server.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(srv) = guard.as_mut() {
            if srv.lang == lang && srv.is_alive() {
                return Ok(srv.port);
            }
        }
        *guard = None;
        let started = spawn_warm_server(&self.dir, lang)?;
        let port = started.port;
        *guard = Some(started);
        Ok(port)
    }

    fn transcribe_pcm(&self, pcm: &[f32], lang: Lang) -> AppResult<String> {
        let port = self.ensure_server(lang)?;
        let wav = encode_wav_16k(pcm);
        match infer_via_server(port, &wav) {
            Ok(text) => finish_transcript(&text),
            Err(InferError::Connect) => {
                // Chỉ thử khởi động lại 1 lần khi tiến trình whisper-server thật sự chết / mất kết nối cổng.
                self.stop_server();
                let retry_port = self.ensure_server(lang)?;
                match infer_via_server(retry_port, &wav) {
                    Ok(text) => finish_transcript(&text),
                    Err(_) => Err(AppError::bad_request(i18n::t("errors.voiceSilence"))),
                }
            }
            Err(InferError::TimeoutOrBadReply(detail)) => {
                crate::log!("whisper-server không đọc được câu nói ({detail}), làm mới server nền.");
                // Dọn server bị kẹt ở nền để lần bấm tiếp theo luôn sạch và tức thì, không bắt người dùng chờ lần 2.
                self.stop_server();
                Err(AppError::bad_request(i18n::t("errors.voiceSilence")))
            }
        }
    }
}

fn server_exe_path(dir: &Path) -> Option<PathBuf> {
    for rel in ["engine/Release/whisper-server.exe", "engine/whisper-server.exe"] {
        let p = dir.join(rel);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn model_path(dir: &Path) -> PathBuf {
    dir.join(MODEL_FILE)
}

fn pack_status(dir: &Path) -> (bool, u64) {
    let Some(exe) = server_exe_path(dir) else {
        return (false, 0);
    };
    let Ok(model_meta) = fs::metadata(model_path(dir)) else {
        return (false, 0);
    };
    if !model_meta.is_file() || model_meta.len() < 50 * 1024 * 1024 {
        return (false, 0);
    }
    let engine_bytes = exe
        .parent()
        .and_then(|p| fs::read_dir(p).ok())
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| e.metadata().ok())
                .filter(|m| m.is_file())
                .map(|m| m.len())
                .sum::<u64>()
        })
        .unwrap_or(ENGINE_ESTIMATE_BYTES);
    (true, model_meta.len() + engine_bytes)
}

async fn download_files(dir: &Path, host: &dyn Host) -> AppResult<()> {
    fs::create_dir_all(dir).map_err(|e| AppError::internal(i18n::tf("errors.voiceSave", &[("error", &e)])))?;
    for old in LEGACY_FILES {
        let _ = fs::remove_file(dir.join(old));
    }

    let client = reqwest::Client::builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .user_agent(concat!("TinyWorld/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| AppError::internal(i18n::tf("errors.httpClient", &[("error", &e)])))?;

    let mut total_expected = PACK_ESTIMATE_BYTES;
    let mut received_all = 0u64;
    host.emit(Event::VoiceProgress(UpdateProgress { received: 0, total: total_expected }));

    // 1. Tải và giải nén engine C++ AVX2 `whisper-server.exe` nếu chưa có.
    if server_exe_path(dir).is_none() {
        let zip_dest = dir.join("engine.zip");
        download_single(
            &client,
            ENGINE_ZIP_URL,
            &zip_dest,
            ENGINE_ESTIMATE_BYTES,
            &mut received_all,
            &mut total_expected,
            host,
        )
        .await?;
        extract_zip(&zip_dest, &dir.join("engine"))?;
        let _ = fs::remove_file(&zip_dest);
        if server_exe_path(dir).is_none() {
            return Err(AppError::internal(i18n::t("errors.voiceFailed")));
        }
    } else {
        received_all += ENGINE_ESTIMATE_BYTES;
        host.emit(Event::VoiceProgress(UpdateProgress { received: received_all, total: total_expected }));
    }

    // 2. Tải model tiếng Việt `PhoWhisper Small` (q5_1).
    let dest = model_path(dir);
    let already_ok = fs::metadata(&dest).is_ok_and(|m| m.is_file() && m.len() >= 50 * 1024 * 1024);
    if !already_ok {
        download_single(
            &client,
            MODEL_URL,
            &dest,
            MODEL_ESTIMATE_BYTES,
            &mut received_all,
            &mut total_expected,
            host,
        )
        .await?;
    } else {
        host.emit(Event::VoiceProgress(UpdateProgress { received: total_expected, total: total_expected }));
    }

    Ok(())
}

async fn download_single(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    estimate: u64,
    received_all: &mut u64,
    total_expected: &mut u64,
    host: &dyn Host,
) -> AppResult<()> {
    let mut resp = client
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(map_net_err)?;

    if let Some(len) = resp.content_length() {
        if len > MAX_FILE_BYTES {
            return Err(AppError::internal(i18n::t("errors.voiceFailed")));
        }
        *total_expected = total_expected.saturating_sub(estimate) + len;
    }

    let file_name = dest.file_name().and_then(|s| s.to_str()).unwrap_or("download.bin");
    let part = dest.with_file_name(format!("{file_name}.part"));
    let mut file =
        fs::File::create(&part).map_err(|e| AppError::internal(i18n::tf("errors.voiceSave", &[("error", &e)])))?;
    let mut last_percent = 0u64;

    while let Some(chunk) = resp.chunk().await.map_err(map_net_err)? {
        file.write_all(&chunk)
            .map_err(|e| AppError::internal(i18n::tf("errors.voiceSave", &[("error", &e)])))?;
        *received_all += chunk.len() as u64;
        if *received_all > MAX_FILE_BYTES * 2 {
            let _ = fs::remove_file(&part);
            return Err(AppError::internal(i18n::t("errors.voiceFailed")));
        }
        let percent = (*received_all * 100) / (*total_expected).max(1);
        if percent >= last_percent + 2 || *received_all >= *total_expected {
            last_percent = percent;
            host.emit(Event::VoiceProgress(UpdateProgress {
                received: (*received_all).min(*total_expected),
                total: *total_expected,
            }));
        }
    }
    file.sync_all()
        .map_err(|e| AppError::internal(i18n::tf("errors.voiceSave", &[("error", &e)])))?;
    drop(file);
    fs::rename(&part, dest).map_err(|e| AppError::internal(i18n::tf("errors.voiceSave", &[("error", &e)])))?;
    Ok(())
}

fn extract_zip(zip_path: &Path, target_dir: &Path) -> AppResult<()> {
    fs::create_dir_all(target_dir).map_err(|e| AppError::internal(i18n::tf("errors.voiceSave", &[("error", &e)])))?;
    let mut cmd = Command::new("tar.exe");
    cmd.arg("-xf").arg(zip_path).arg("-C").arg(target_dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let status = cmd
        .status()
        .map_err(|e| AppError::internal(i18n::tf("errors.voiceSave", &[("error", &e)])))?;
    if !status.success() {
        return Err(AppError::internal(i18n::t("errors.voiceFailed")));
    }
    Ok(())
}

fn map_net_err(e: reqwest::Error) -> AppError {
    if e.is_connect() || e.is_timeout() {
        AppError::offline(i18n::t("errors.voiceOffline"))
    } else {
        AppError::internal(i18n::t("errors.voiceFailed"))
    }
}

fn spawn_warm_server(dir: &Path, lang: Lang) -> AppResult<WarmServer> {
    let exe = server_exe_path(dir).ok_or_else(|| AppError::bad_request(i18n::t("errors.voiceNotInstalled")))?;
    let model = model_path(dir);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .map_err(|e| AppError::internal(format!("whisper port: {e}")))?;
    let port = listener
        .local_addr()
        .map_err(|e| AppError::internal(format!("whisper addr: {e}")))?
        .port();
    drop(listener);

    let lang_arg = match lang {
        Lang::Vi => "vi",
        Lang::En => "auto",
    };

    let mut cmd = Command::new(&exe);
    if let Some(work_dir) = exe.parent() {
        cmd.current_dir(work_dir);
    }
    cmd.args([
        "-m",
        &model.to_string_lossy(),
        "-l",
        lang_arg,
        "-t",
        "6",
        "-bs",
        "-1",
        "-bo",
        "1",
        "-nf",
        "-mc",
        "0",
        "-et",
        "2.1",
        "-nt",
        "--host",
        "127.0.0.1",
        "--port",
        &port.to_string(),
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| AppError::internal(format!("Không chạy được whisper-server: {e}")))?;

    #[cfg(windows)]
    attach_child_to_kill_job(&child);

    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        if !matches!(child.try_wait(), Ok(None)) {
            return Err(AppError::internal(i18n::t("errors.voiceFailed")));
        }
        if TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok() {
            return Ok(WarmServer { child, port, lang });
        }
        std::thread::sleep(Duration::from_millis(70));
    }
    let _ = child.kill();
    Err(AppError::internal(i18n::t("errors.voiceFailed")))
}

/// Gắn tiến trình con vào Win32 Job Object có cờ `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` để kể cả khi `tinyworld.exe` bị
/// tắt cưỡng bức, Windows vẫn tự dọn sạch `whisper-server.exe`.
#[cfg(windows)]
fn attach_child_to_kill_job(child: &Child) {
    use std::os::windows::io::AsRawHandle;

    #[repr(C)]
    #[derive(Default)]
    struct IoCounters {
        read_ops: u64,
        write_ops: u64,
        other_ops: u64,
        read_bytes: u64,
        write_bytes: u64,
        other_bytes: u64,
    }

    #[repr(C)]
    #[derive(Default)]
    struct BasicLimitInfo {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct ExtendedLimitInfo {
        basic: BasicLimitInfo,
        io_info: IoCounters,
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(attrs: *const core::ffi::c_void, name: *const u16) -> isize;
        fn SetInformationJobObject(job: isize, class: i32, info: *const core::ffi::c_void, len: u32) -> i32;
        fn AssignProcessToJobObject(job: isize, process: isize) -> i32;
    }

    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;

    static JOB: OnceLock<isize> = OnceLock::new();
    let job = *JOB.get_or_init(|| unsafe {
        let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if h != 0 {
            let mut info = ExtendedLimitInfo::default();
            info.basic.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let _ = SetInformationJobObject(
                h,
                JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
                &info as *const _ as *const core::ffi::c_void,
                size_of::<ExtendedLimitInfo>() as u32,
            );
        }
        h
    });
    if job != 0 {
        unsafe {
            let _ = AssignProcessToJobObject(job, child.as_raw_handle() as isize);
        }
    }
}

/// Đóng gói mẫu âm thanh `pcm` (16 kHz mono f32) thành file WAV chuẩn RIFF PCM 16-bit ngay trong bộ nhớ.
fn encode_wav_16k(pcm: &[f32]) -> Vec<u8> {
    let total_samples = pcm.len() + SILENCE_PAD_SAMPLES * 2;
    let data_bytes = (total_samples * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // 1 kênh mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());

    for _ in 0..SILENCE_PAD_SAMPLES {
        out.extend_from_slice(&0i16.to_le_bytes());
    }
    for &s in pcm {
        let q = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&q.to_le_bytes());
    }
    for _ in 0..SILENCE_PAD_SAMPLES {
        out.extend_from_slice(&0i16.to_le_bytes());
    }
    out
}

#[derive(Deserialize)]
struct ServerJson {
    text: String,
}

enum InferError {
    Connect,
    TimeoutOrBadReply(String),
}

/// Gửi mảng WAV qua HTTP multipart tới `127.0.0.1:<port>/inference` của `whisper-server.exe`.
fn infer_via_server(port: u16, wav: &[u8]) -> Result<String, InferError> {
    let boundary = "----TinyWorldVoiceBoundary7e9a";
    let mut body = Vec::with_capacity(wav.len() + 512);
    write!(
        &mut body,
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"speech.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
    )
    .ok();
    body.extend_from_slice(wav);
    write!(
        &mut body,
        "\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"response_format\"\r\n\r\njson\r\n--{boundary}--\r\n"
    )
    .ok();

    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).map_err(|_| InferError::Connect)?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let header = format!(
        "POST /inference HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: multipart/form-data; boundary={boundary}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream
        .write_all(header.as_bytes())
        .and_then(|()| stream.write_all(&body))
        .map_err(|_| InferError::Connect)?;

    let mut resp = Vec::new();
    stream
        .read_to_end(&mut resp)
        .map_err(|e| InferError::TimeoutOrBadReply(e.to_string()))?;

    parse_server_response(&resp).map_err(|e| InferError::TimeoutOrBadReply(e.message))
}

fn parse_server_response(raw_http: &[u8]) -> AppResult<String> {
    let s = String::from_utf8_lossy(raw_http);
    let payload = s.split_once("\r\n\r\n").map_or(s.as_ref(), |(_, b)| b);
    let Some(start) = payload.find('{') else {
        return Err(AppError::internal(i18n::t("errors.voiceFailed")));
    };
    let Some(end) = payload.rfind('}') else {
        return Err(AppError::internal(i18n::t("errors.voiceFailed")));
    };
    let parsed: ServerJson =
        serde_json::from_str(&payload[start..=end]).map_err(|_| AppError::internal(i18n::t("errors.voiceFailed")))?;
    Ok(parsed.text)
}

fn finish_transcript(raw_text: &str) -> AppResult<String> {
    let cleaned = dedup_repeated_phrase(raw_text.trim());
    if is_hallucination(&cleaned) {
        return Err(AppError::bad_request(i18n::t("errors.voiceSilence")));
    }
    Ok(cleaned)
}

/// Đôi khi file thu rất ngắn (< 2s) khiến segment không có timestamp lặp đúng 2 lần liên tiếp cùng một câu
/// (ví dụ `"tắt tiếng máy tính cho tôi.tắt tiếng máy tính cho tôi."`) -> gộp lại còn 1 câu gọn.
fn dedup_repeated_phrase(text: &str) -> String {
    let t = text.trim();
    for sep in [". ", ".", "\n"] {
        let parts: Vec<&str> = t.split(sep).map(str::trim).filter(|p| !p.is_empty()).collect();
        if parts.len() >= 2 && parts.iter().all(|p| crate::assistant::fold_vi(p) == crate::assistant::fold_vi(parts[0])) {
            return parts[0].to_owned();
        }
    }
    let words: Vec<&str> = t.split_whitespace().collect();
    if words.len() >= 4 && words.len() % 2 == 0 {
        let half = words.len() / 2;
        let left = crate::assistant::fold_vi(&words[..half].join(" "));
        let right = crate::assistant::fold_vi(&words[half..].join(" "));
        if !left.is_empty() && left == right {
            return words[..half].join(" ");
        }
    }
    t.to_owned()
}

fn is_hallucination(text: &str) -> bool {
    let f = crate::assistant::fold_vi(text);
    if f.is_empty() {
        return true;
    }
    let ghosts = [
        "subtitles by",
        "amara org",
        "cam on cac ban da xem",
        "cam on da xem",
        "hen gap lai cac ban",
        "hay subscribe cho kenh",
        "hay dang ky kenh",
        "thank you for watching",
        "thanks for watching",
    ];
    ghosts.iter().any(|g| f.contains(g))
}

#[cfg(windows)]
fn record_from_mic(stop_flag: &AtomicBool, on_started: impl FnOnce()) -> AppResult<Vec<f32>> {
    use windows::Win32::Media::Audio::{
        waveInAddBuffer, waveInClose, waveInOpen, waveInPrepareHeader, waveInReset, waveInStart, waveInStop,
        waveInUnprepareHeader, CALLBACK_NULL, HWAVEIN, WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER,
    };

    const WHDR_DONE_FLAG: u32 = 0x0000_0001;
    const NUM_BUFFERS: usize = 4;

    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: SAMPLE_RATE,
        nAvgBytesPerSec: SAMPLE_RATE * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };

    let mut handle = HWAVEIN::default();
    let opened = unsafe { waveInOpen(Some(&mut handle), WAVE_MAPPER, &format, None, None, CALLBACK_NULL) };
    if opened != 0 {
        return Err(AppError::unavailable(i18n::t("errors.voiceNoMic")));
    }

    let mut storage: Vec<Vec<i16>> = (0..NUM_BUFFERS).map(|_| vec![0i16; CHUNK_SAMPLES]).collect();
    let mut headers: Vec<WAVEHDR> = storage
        .iter_mut()
        .map(|buf| WAVEHDR {
            lpData: windows::core::PSTR(buf.as_mut_ptr() as *mut u8),
            dwBufferLength: (CHUNK_SAMPLES * 2) as u32,
            dwBytesRecorded: 0,
            dwUser: 0,
            dwFlags: 0,
            dwLoops: 0,
            lpNext: std::ptr::null_mut(),
            reserved: 0,
        })
        .collect();

    unsafe {
        for hdr in &mut headers {
            if waveInPrepareHeader(handle, hdr, size_of::<WAVEHDR>() as u32) != 0
                || waveInAddBuffer(handle, hdr, size_of::<WAVEHDR>() as u32) != 0
            {
                let _ = waveInClose(handle);
                return Err(AppError::unavailable(i18n::t("errors.voiceNoMic")));
            }
        }
        if waveInStart(handle) != 0 {
            for hdr in &mut headers {
                let _ = waveInUnprepareHeader(handle, hdr, size_of::<WAVEHDR>() as u32);
            }
            let _ = waveInClose(handle);
            return Err(AppError::unavailable(i18n::t("errors.voiceNoMic")));
        }
    }
    on_started();

    let start = Instant::now();
    let mut spoke_at: Option<Instant> = None;
    let mut last_voice_at = start;
    let mut noise_floor = 0.010_f32;
    let mut calibrated = 0usize;
    let mut samples: Vec<f32> = Vec::with_capacity(SAMPLE_RATE as usize * 5);
    let mut next_buf = 0usize;

    loop {
        if stop_flag.load(Ordering::Relaxed) && samples.len() >= SAMPLE_RATE as usize / 4 {
            break;
        }
        let now = Instant::now();
        if now.duration_since(start) >= MAX_RECORD_DURATION {
            break;
        }
        if spoke_at.is_none() && now.duration_since(start) >= WAIT_SPEECH_MAX {
            break;
        }
        if spoke_at.is_some() && now.duration_since(last_voice_at) >= TRAILING_SILENCE {
            break;
        }

        let hdr_done = (headers[next_buf].dwFlags & WHDR_DONE_FLAG) != 0;
        if !hdr_done {
            std::thread::sleep(Duration::from_millis(16));
            continue;
        }

        let count = (headers[next_buf].dwBytesRecorded as usize / 2).min(CHUNK_SAMPLES);
        if count > 0 {
            let chunk = &storage[next_buf][..count];
            let mut sum_sq = 0.0_f64;
            for &s in chunk {
                let v = f64::from(s) / 32768.0;
                sum_sq += v * v;
                samples.push(v as f32);
            }
            let rms = (sum_sq / (count as f64)).sqrt() as f32;
            if calibrated < 2 {
                noise_floor = ((noise_floor + rms) * 0.5).clamp(0.005, 0.028);
                calibrated += 1;
            }
            let threshold = (noise_floor * 2.3).max(0.012);
            if rms >= threshold {
                let t = Instant::now();
                if spoke_at.is_none() {
                    spoke_at = Some(t);
                }
                last_voice_at = t;
            }
        }

        unsafe {
            let _ = waveInUnprepareHeader(handle, &mut headers[next_buf], size_of::<WAVEHDR>() as u32);
            headers[next_buf].dwFlags = 0;
            headers[next_buf].dwBytesRecorded = 0;
            let _ = waveInPrepareHeader(handle, &mut headers[next_buf], size_of::<WAVEHDR>() as u32);
            let _ = waveInAddBuffer(handle, &mut headers[next_buf], size_of::<WAVEHDR>() as u32);
        }
        next_buf = (next_buf + 1) % NUM_BUFFERS;
    }

    unsafe {
        let _ = waveInStop(handle);
        let _ = waveInReset(handle);
        for hdr in &mut headers {
            let _ = waveInUnprepareHeader(handle, hdr, size_of::<WAVEHDR>() as u32);
        }
        let _ = waveInClose(handle);
    }

    if spoke_at.is_none() || samples.len() < SAMPLE_RATE as usize / 5 {
        return Err(AppError::bad_request(i18n::t("errors.voiceSilence")));
    }

    let mean = samples.iter().copied().sum::<f32>() / (samples.len() as f32);
    if mean.abs() > 1e-5 {
        for s in &mut samples {
            *s -= mean;
        }
    }
    let peak = samples.iter().fold(0.0_f32, |m, &x| m.max(x.abs()));
    if (0.012..0.45).contains(&peak) {
        let gain = (0.75 / peak).min(10.0);
        for s in &mut samples {
            *s = (*s * gain).clamp(-1.0, 1.0);
        }
    }
    Ok(samples)
}

#[cfg(not(windows))]
fn record_from_mic(_stop_flag: &AtomicBool, _on_started: impl FnOnce()) -> AppResult<Vec<f32>> {
    Err(AppError::unavailable(i18n::t("errors.voiceNoMic")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dong_goi_wav_16k_dung_dinh_dang_riff_pcm() {
        let wav = encode_wav_16k(&[0.0, 0.5, -0.5]);
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..16], b"WAVEfmt ");
        assert_eq!(&wav[36..40], b"data");
        let expected_samples = 3 + SILENCE_PAD_SAMPLES * 2;
        assert_eq!(wav.len(), 44 + expected_samples * 2);
    }

    #[test]
    fn gop_cau_lap_va_doc_json_tu_whisper_server() {
        assert_eq!(
            dedup_repeated_phrase("tắt tiếng máy tính cho tôi.tắt tiếng máy tính cho tôi."),
            "tắt tiếng máy tính cho tôi"
        );
        let http = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n2d\r\n{\"text\":\"m\xE1\xBB\x9F rai \xE1\xBB\x9Bt l\xE1\xBA\xA1i g\xE1\xBA\xA7n cho t\xC3\xB4i.\\n\"}\r\n0\r\n\r\n";
        let txt = parse_server_response(http).unwrap();
        assert_eq!(finish_transcript(&txt).unwrap(), "mở rai ớt lại gần cho tôi.");
    }
}
