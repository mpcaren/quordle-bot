//! Gets finished games into the app without typing.
//!
//! The browser extension reads the game from the Quordle page and hands it to this executable,
//! which Chrome or Edge starts as a native messaging host. The host checks the game, leaves it in
//! an inbox file and then starts QuordleBot or brings it forward. The running app watches the
//! inbox. If the host isn't registered yet, the extension offers a copy button.
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::OnceLock,
};

pub const HOST: &str = "com.quordlebot.importer";
/// Fixed by the public key in extension/manifest.json.
pub const EXTENSION_ID: &str = "cdaffppbbacddnjhklmcdahlcmmdffkg";

pub fn data_dir() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        return std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join("Library/Application Support/QuordleBot"));
    }
    std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|p| p.join("QuordleBot"))
}

fn inbox() -> Option<PathBuf> {
    data_dir().map(|d| d.join("inbox.txt"))
}

/// A game in the text form the extension copies and the inbox stores.
#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    pub guesses: Vec<String>,
    pub answers: Vec<String>,
}

impl Game {
    pub fn text(&self) -> String {
        format!(
            "QuordleBot game\nGuesses: {}\nAnswers: {}\n",
            self.guesses.join(" "),
            self.answers.join(" ")
        )
    }

    fn check(self) -> Result<Self, String> {
        let ok = |w: &String| w.len() == 5 && w.bytes().all(|b| b.is_ascii_uppercase());
        if self.answers.len() != 4 || !self.answers.iter().all(ok) {
            return Err("The game needs all four answers. Finish the game first.".into());
        }
        if self.guesses.is_empty() || !self.guesses.iter().all(ok) {
            return Err("No guesses were found in the game.".into());
        }
        if self.guesses.len() > 9 {
            return Err(format!(
                "QuordleBot analyzes classic games of up to nine guesses. This game has {}.",
                self.guesses.len()
            ));
        }
        let mut editor = crate::editor::Editor::from_words(&self.guesses, &self.answers);
        if editor.puzzle().is_none() {
            return Err(editor.error);
        }
        Ok(self)
    }
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| c.is_whitespace() || ",;|".contains(c))
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_uppercase)
        .collect()
}

/// Accepts the extension's JSON message or the copied text. Returns None for other text.
pub fn parse(text: &str) -> Option<Result<Game, String>> {
    let t = text.trim();
    if t.starts_with('{') {
        let v: Value = serde_json::from_str(t).ok()?;
        return Some(from_value(v.get("game").unwrap_or(&v)));
    }
    let mut guesses = None;
    let mut answers = None;
    for line in t.lines() {
        let line = line.trim();
        if let Some((key, rest)) = line.split_once(':') {
            match key.trim().to_ascii_lowercase().as_str() {
                "guesses" => guesses = Some(words(rest)),
                "answers" | "solutions" => answers = Some(words(rest)),
                _ => {}
            }
        }
    }
    Some(
        Game {
            guesses: guesses?,
            answers: answers?,
        }
        .check(),
    )
}

fn from_value(v: &Value) -> Result<Game, String> {
    let list = |k: &str| -> Vec<String> {
        v.get(k)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|s| s.as_str().unwrap_or_default().trim().to_ascii_uppercase())
                    .collect()
            })
            .unwrap_or_default()
    };
    Game {
        guesses: list("guesses"),
        answers: list("answers"),
    }
    .check()
}

/// Takes a game the extension delivered, if one is waiting.
pub fn take_inbox() -> Option<Result<Game, String>> {
    let path = inbox()?;
    let text = fs::read_to_string(&path).ok()?;
    fs::remove_file(&path).ok()?;
    parse(&text)
}

fn put_inbox(game: &Game) -> io::Result<()> {
    let path = inbox().ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(path.parent().unwrap())?;
    let _lock = lock_file(&path.with_extension("lock"))?;
    if path.try_exists()? {
        return Err(io::Error::other(
            "Another game is waiting. Open QuordleBot first.",
        ));
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, game.text())?;
    fs::rename(tmp, path)
}

fn lock_file(path: &Path) -> io::Result<fs::File> {
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    file.try_lock()?;
    Ok(file)
}

/// Held for the life of the app so the host can tell whether it's running.
pub fn hold_instance_lock() {
    static LOCK: OnceLock<Option<fs::File>> = OnceLock::new();
    LOCK.get_or_init(|| {
        let dir = data_dir()?;
        fs::create_dir_all(&dir).ok()?;
        let f = lock_file(&dir.join("instance.lock")).ok()?;
        #[cfg(windows)]
        let _ = fs::write(dir.join("instance.pid"), std::process::id().to_string());
        Some(f)
    });
}

fn app_running() -> bool {
    let Some(path) = data_dir().map(|d| d.join("instance.lock")) else {
        return false;
    };
    match fs::OpenOptions::new().write(true).open(path) {
        Ok(f) => matches!(f.try_lock(), Err(fs::TryLockError::WouldBlock)),
        Err(_) => false,
    }
}

/// True when Chrome or Edge started this executable as the native messaging host.
pub fn is_host_launch() -> bool {
    std::env::args_os()
        .skip(1)
        .any(|a| a.to_string_lossy().starts_with("chrome-extension://"))
}

pub fn run_host() {
    if std::env::args_os().nth(1).as_deref()
        != Some(std::ffi::OsStr::new(&format!(
            "chrome-extension://{EXTENSION_ID}/"
        )))
    {
        return;
    }
    let reply = match read_message(&mut io::stdin().lock()) {
        Ok(msg) => handle(&msg),
        Err(e) => {
            json!({ "ok": false, "error": format!("QuordleBot couldn't read the game: {e}") })
        }
    };
    let _ = write_message(&mut io::stdout().lock(), &reply);
}

fn handle(msg: &Value) -> Value {
    if msg.get("type").and_then(Value::as_str) == Some("ping") {
        return json!({ "ok": true, "version": env!("CARGO_PKG_VERSION") });
    }
    let game = match from_value(msg.get("game").unwrap_or(msg)) {
        Ok(g) => g,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    if let Err(e) = put_inbox(&game) {
        return json!({ "ok": false, "error": format!("QuordleBot couldn't save the game: {e}") });
    }
    match open_app() {
        Ok(()) => json!({ "ok": true }),
        Err(e) => {
            if let Some(path) = inbox() {
                let _ = fs::remove_file(path);
            }
            json!({ "ok": false, "error": format!("QuordleBot couldn't open: {e}") })
        }
    }
}

pub fn read_message(r: &mut impl Read) -> io::Result<Value> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_ne_bytes(len) as usize;
    if len > 1 << 20 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "message too large",
        ));
    }
    let mut buf = vec![0; len];
    r.read_exact(&mut buf)?;
    serde_json::from_slice(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

pub fn write_message(w: &mut impl Write, v: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(v)?;
    w.write_all(&(bytes.len() as u32).to_ne_bytes())?;
    w.write_all(&bytes)?;
    w.flush()
}

/// The .app bundle around this executable, if there is one.
fn bundle(exe: &Path) -> Option<PathBuf> {
    let app = exe.parent()?.parent()?.parent()?;
    (app.extension()? == "app").then(|| app.to_path_buf())
}

fn open_app() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    if cfg!(target_os = "macos")
        && let Some(app) = bundle(&exe)
    {
        // Opens QuordleBot, or brings the running copy forward.
        let status = std::process::Command::new("/usr/bin/open")
            .arg("-a")
            .arg(app)
            .status()?;
        return if status.success() {
            Ok(())
        } else {
            Err(io::Error::other("open failed"))
        };
    }
    if app_running() {
        #[cfg(windows)]
        if let Some(pid) = data_dir()
            .and_then(|dir| fs::read_to_string(dir.join("instance.pid")).ok())
            .and_then(|s| s.parse::<u32>().ok())
        {
            unsafe extern "system" {
                fn AllowSetForegroundWindow(pid: u32) -> i32;
            }
            unsafe { AllowSetForegroundWindow(pid) };
        }
        return Ok(());
    }
    let mut cmd = std::process::Command::new(&exe);
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use std::os::windows::process::CommandExt;
        // Command redirects the child's standard streams but Windows can also
        // inherit copies of the original browser pipes. That delays EOF until
        // the desktop window closes. Keep them in the host process only.
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetHandleInformation(handle: *mut std::ffi::c_void, mask: u32, flags: u32) -> i32;
        }
        const HANDLE_FLAG_INHERIT: u32 = 1;
        for handle in [
            io::stdin().as_raw_handle(),
            io::stdout().as_raw_handle(),
            io::stderr().as_raw_handle(),
        ] {
            if !handle.is_null() && handle as isize != -1 {
                unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
            }
        }
        const DETACHED: u32 = 0x8 | 0x200; // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
        const BREAKAWAY: u32 = 0x0100_0000; // CREATE_BREAKAWAY_FROM_JOB
        // Leave the browser's job so closing the browser doesn't close QuordleBot.
        if cmd.creation_flags(DETACHED | BREAKAWAY).spawn().is_ok() {
            return Ok(());
        }
        cmd.creation_flags(DETACHED);
    }
    cmd.spawn().map(drop)
}

pub fn host_manifest(exe: &Path) -> String {
    serde_json::to_string_pretty(&json!({
        "name": HOST,
        "description": "Sends finished Quordle games to QuordleBot",
        "path": exe,
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{EXTENSION_ID}/")],
    }))
    .unwrap()
}

/// Register this copy for the current user only when they choose Connect browser.
pub fn register() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let manifest = host_manifest(&exe);
    let write = |path: &Path| -> io::Result<()> {
        if fs::read_to_string(path).ok().as_deref() == Some(manifest.as_str()) {
            return Ok(());
        }
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, &manifest)
    };
    #[cfg(windows)]
    {
        let path = data_dir()
            .ok_or(io::ErrorKind::NotFound)?
            .join(format!("{HOST}.json"));
        write(&path)?;
        for browser in [r"Google\Chrome", r"Microsoft\Edge"] {
            set_registry_default(
                &format!(r"Software\{browser}\NativeMessagingHosts\{HOST}"),
                &path.to_string_lossy(),
            )?;
        }
    }
    #[cfg(not(windows))]
    {
        let home = PathBuf::from(std::env::var_os("HOME").ok_or(io::ErrorKind::NotFound)?);
        let roots: &[&str] = if cfg!(target_os = "macos") {
            &[
                "Library/Application Support/Google/Chrome",
                "Library/Application Support/Microsoft Edge",
            ]
        } else {
            &[".config/google-chrome", ".config/microsoft-edge"]
        };
        for root in roots {
            let root = home.join(root);
            write(
                &root
                    .join("NativeMessagingHosts")
                    .join(format!("{HOST}.json")),
            )?;
        }
    }
    Ok(())
}

#[cfg(windows)]
fn set_registry_default(key: &str, value: &str) -> io::Result<()> {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegSetKeyValueW(
            hkey: isize,
            subkey: *const u16,
            name: *const u16,
            kind: u32,
            data: *const std::ffi::c_void,
            len: u32,
        ) -> i32;
    }
    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, value) = (wide(key), wide(value));
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            std::ptr::null(),
            1, // REG_SZ
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status))
    }
}

/// Windows screenshot tools put a device-independent bitmap on the clipboard, which GPUI doesn't
/// read. Wraps it in a BMP file header.
#[cfg(windows)]
pub fn clipboard_bitmap() -> Option<Vec<u8>> {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(owner: isize) -> i32;
        fn CloseClipboard() -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalLock(h: *mut c_void) -> *const u8;
        fn GlobalUnlock(h: *mut c_void) -> i32;
        fn GlobalSize(h: *mut c_void) -> usize;
    }
    const CF_DIB: u32 = 8;
    unsafe {
        if OpenClipboard(0) == 0 {
            return None;
        }
        let h = GetClipboardData(CF_DIB);
        let dib = if h.is_null() {
            None
        } else {
            let p = GlobalLock(h);
            if p.is_null() {
                None
            } else {
                let len = GlobalSize(h);
                let out =
                    (len <= 128 * 1024 * 1024).then(|| std::slice::from_raw_parts(p, len).to_vec());
                GlobalUnlock(h);
                out
            }
        };
        CloseClipboard();
        dib_to_bmp(&dib?)
    }
}

#[cfg(any(windows, test))]
pub fn dib_to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    let u32_at = |i: usize| Some(u32::from_le_bytes(dib.get(i..i + 4)?.try_into().ok()?));
    let header = u32_at(0)? as usize;
    if header < 40 || header > dib.len() {
        return None;
    }
    let bits = u16::from_le_bytes(dib.get(14..16)?.try_into().ok()?);
    let compression = u32_at(16)?;
    let used = u32_at(32)? as usize;
    let mut offset = 14 + header;
    if header == 40 && compression == 3 {
        offset += 12; // BI_BITFIELDS masks follow a plain header.
    }
    if bits <= 8 {
        offset += 4 * if used > 0 { used } else { 1 << bits };
    }
    if offset >= 14 + dib.len() {
        return None;
    }
    let mut bmp = Vec::with_capacity(14 + dib.len());
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&((14 + dib.len()) as u32).to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&(offset as u32).to_le_bytes());
    bmp.extend_from_slice(dib);
    Some(bmp)
}
