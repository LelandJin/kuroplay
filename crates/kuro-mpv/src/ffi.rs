//! Dynamic C-ABI loader for `libmpv-2.dll` (libmpv v0.40+) via `libloading`.
//!
//! Zero static `.lib` link dependency: loads the shared library at runtime so
//! the crate compiles cleanly on `x86_64-pc-windows-gnu` (MinGW64), MSVC,
//! Linux, and macOS, and degrades gracefully when `libmpv` is not installed.

use std::ffi::{c_char, c_int, c_ulong, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::ptr::{self, NonNull};
use std::sync::Arc;

use libloading::Library;
use thiserror::Error;
use tracing::{debug, info, warn};

/// Opaque handle representing `struct mpv_handle` in libmpv's C ABI.
#[repr(C)]
pub struct MpvHandle {
    _private: [u8; 0],
}

/// C-ABI `struct mpv_event` returned by `mpv_wait_event`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct MpvEvent {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

/// Selected `mpv_event_id` constants from `mpv/client.h`.
pub mod event_id {
    use std::ffi::c_int;

    pub const NONE: c_int = 0;
    pub const SHUTDOWN: c_int = 1;
    pub const LOG_MESSAGE: c_int = 2;
    pub const GET_PROPERTY_REPLY: c_int = 3;
    pub const SET_PROPERTY_REPLY: c_int = 4;
    pub const COMMAND_REPLY: c_int = 5;
    pub const START_FILE: c_int = 6;
    pub const END_FILE: c_int = 7;
    pub const FILE_LOADED: c_int = 8;
    pub const IDLE: c_int = 11;
    pub const TICK: c_int = 14;
    pub const CLIENT_MESSAGE: c_int = 16;
    pub const VIDEO_RECONFIG: c_int = 17;
    pub const AUDIO_RECONFIG: c_int = 18;
    pub const SEEK: c_int = 20;
    pub const PLAYBACK_RESTART: c_int = 21;
    pub const PROPERTY_CHANGE: c_int = 22;
    pub const QUEUE_OVERFLOW: c_int = 24;
}

/// Selected `mpv_error` constants from `mpv/client.h`.
pub mod mpv_error {
    use std::ffi::c_int;

    pub const SUCCESS: c_int = 0;
    pub const PROPERTY_NOT_FOUND: c_int = -8;
    pub const PROPERTY_UNAVAILABLE: c_int = -10;
}

/// Errors returned by dynamic libmpv loading and C-ABI calls.
#[derive(Debug, Error)]
pub enum MpvError {
    #[error("libmpv shared library not found in any candidate path")]
    LibraryNotFound { searched: Vec<PathBuf> },

    #[error("failed to load libmpv from {path}: {source}")]
    LibraryLoadFailed {
        path: PathBuf,
        #[source]
        source: libloading::Error,
    },

    #[error("missing required libmpv symbol `{symbol}`: {source}")]
    SymbolMissing {
        symbol: &'static str,
        #[source]
        source: libloading::Error,
    },

    #[error("mpv_create returned null handle")]
    CreateFailed,

    #[error("mpv C API error ({code}) in `{context}`: {message}")]
    ApiError {
        code: c_int,
        context: String,
        message: String,
    },

    #[error("string contains interior NUL byte: {0}")]
    InvalidString(#[from] std::ffi::NulError),

    #[error("libmpv backend is unavailable: {0}")]
    Unavailable(String),
}

pub type Result<T> = std::result::Result<T, MpvError>;

type FnClientApiVersion = unsafe extern "C" fn() -> c_ulong;
type FnCreate = unsafe extern "C" fn() -> *mut MpvHandle;
type FnInitialize = unsafe extern "C" fn(ctx: *mut MpvHandle) -> c_int;
type FnSetOptionString =
    unsafe extern "C" fn(ctx: *mut MpvHandle, name: *const c_char, data: *const c_char) -> c_int;
type FnSetPropertyString =
    unsafe extern "C" fn(ctx: *mut MpvHandle, name: *const c_char, data: *const c_char) -> c_int;
type FnGetPropertyString =
    unsafe extern "C" fn(ctx: *mut MpvHandle, name: *const c_char) -> *mut c_char;
type FnFree = unsafe extern "C" fn(data: *mut c_void);
type FnCommand = unsafe extern "C" fn(ctx: *mut MpvHandle, args: *const *const c_char) -> c_int;
type FnCommandString = unsafe extern "C" fn(ctx: *mut MpvHandle, args: *const c_char) -> c_int;
type FnWaitEvent = unsafe extern "C" fn(ctx: *mut MpvHandle, timeout: f64) -> *mut MpvEvent;
type FnTerminateDestroy = unsafe extern "C" fn(ctx: *mut MpvHandle);
type FnErrorString = unsafe extern "C" fn(error: c_int) -> *const c_char;

/// Dynamically loaded `libmpv` symbol table owning the underlying OS `Library`.
///
/// Function pointers remain valid for the lifetime of `LibMpv` because
/// `_library` is dropped last when the final `Arc<LibMpv>` is released.
pub struct LibMpv {
    loaded_path: PathBuf,
    mpv_client_api_version: FnClientApiVersion,
    mpv_create: FnCreate,
    mpv_initialize: FnInitialize,
    mpv_set_option_string: FnSetOptionString,
    mpv_set_property_string: FnSetPropertyString,
    mpv_get_property_string: FnGetPropertyString,
    mpv_free: FnFree,
    mpv_command: FnCommand,
    mpv_command_string: FnCommandString,
    mpv_wait_event: FnWaitEvent,
    mpv_terminate_destroy: FnTerminateDestroy,
    mpv_error_string: FnErrorString,
    // Keep Library last so it stays loaded for the full lifetime of this struct.
    _library: Library,
}

// SAFETY: libmpv's C function pointers and OS library handle are thread-safe to
// share across threads (libmpv explicitly documents thread-safe API access).
unsafe impl Send for LibMpv {}
unsafe impl Sync for LibMpv {}

impl std::fmt::Debug for LibMpv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (major, minor) = self.api_version_parts();
        f.debug_struct("LibMpv")
            .field("loaded_path", &self.loaded_path)
            .field("api_version", &format!("{major}.{minor}"))
            .finish()
    }
}

/// Platform-appropriate shared library filename for libmpv.
pub fn platform_libmpv_filename() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "libmpv-2.dll"
    }
    #[cfg(target_os = "macos")]
    {
        "libmpv.2.dylib"
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        "libmpv.so.2"
    }
}

/// Build an ordered list of candidate paths to locate `libmpv-2.dll` (or platform equivalent).
///
/// Search order:
/// 1. `KUROPLAY_LIBMPV_PATH` environment variable (if set).
/// 2. Executable directory (`<exe_dir>/libmpv-2.dll`, `<exe_dir>/bin/libmpv-2.dll`)
///    plus up to 4 ancestor `bin/libmpv-2.dll` directories (supports `cargo test` & `tauri dev`).
/// 3. Current working directory (`./libmpv-2.dll`, `./bin/libmpv-2.dll`, ancestor `bin/libmpv-2.dll`).
/// 4. `%LOCALAPPDATA%\KuroPlay\bin\libmpv-2.dll` (Windows).
/// 5. Bare library name to let the OS loader search `PATH` / standard system library dirs.
pub fn candidate_dll_paths() -> Vec<PathBuf> {
    let lib_name = platform_libmpv_filename();
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(explicit) = std::env::var("KUROPLAY_LIBMPV_PATH") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            candidates.push(PathBuf::from(trimmed));
        }
    }

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push(exe_dir.join(lib_name));
            candidates.push(exe_dir.join("bin").join(lib_name));
            let mut ancestor = exe_dir.parent();
            for _ in 0..6 {
                if let Some(dir) = ancestor {
                    candidates.push(dir.join("bin").join(lib_name));
                    ancestor = dir.parent();
                } else {
                    break;
                }
            }
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join(lib_name));
        candidates.push(cwd.join("bin").join(lib_name));
        let mut ancestor = cwd.parent();
        for _ in 0..3 {
            if let Some(dir) = ancestor {
                candidates.push(dir.join("bin").join(lib_name));
                ancestor = dir.parent();
            } else {
                break;
            }
        }
    }

    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let trimmed = local_app_data.trim();
        if !trimmed.is_empty() {
            candidates.push(
                PathBuf::from(trimmed)
                    .join("KuroPlay")
                    .join("bin")
                    .join(lib_name),
            );
        }
    }

    // Fallback to OS loader / PATH lookup.
    candidates.push(PathBuf::from(lib_name));
    #[cfg(target_os = "windows")]
    {
        candidates.push(PathBuf::from("mpv-2.dll"));
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        candidates.push(PathBuf::from("libmpv.so"));
    }
    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from("libmpv.dylib"));
    }

    // Deduplicate while preserving search priority.
    let mut deduped = Vec::with_capacity(candidates.len());
    for path in candidates {
        if !deduped.contains(&path) {
            deduped.push(path);
        }
    }
    deduped
}

/// Find the first existing on-disk path among [`candidate_dll_paths`].
///
/// Note: bare filenames (for `PATH` lookup) are not checked on disk here; use
/// [`LibMpv::load_auto`] to attempt both concrete paths and `PATH` resolution.
pub fn discover_libmpv_path() -> Option<PathBuf> {
    candidate_dll_paths()
        .into_iter()
        .find(|p| p.components().count() > 1 && p.is_file())
}

impl LibMpv {
    /// Load `libmpv` from an explicit path or library name.
    pub fn load_from_path(path: impl AsRef<Path>) -> Result<Arc<Self>> {
        let path_buf = path.as_ref().to_path_buf();
        // SAFETY: Loading a native shared library is inherently unsafe; caller
        // provides a trusted libmpv DLL path.
        let library =
            unsafe { Library::new(&path_buf) }.map_err(|source| MpvError::LibraryLoadFailed {
                path: path_buf.clone(),
                source,
            })?;

        unsafe fn load_sym<T: Copy>(lib: &Library, name: &'static [u8]) -> Result<T> {
            let sym_name =
                std::str::from_utf8(&name[..name.len().saturating_sub(1)]).unwrap_or("<invalid>");
            let sym: libloading::Symbol<'_, T> =
                lib.get(name).map_err(|source| MpvError::SymbolMissing {
                    symbol: sym_name,
                    source,
                })?;
            Ok(*sym)
        }

        // SAFETY: Each symbol signature matches `mpv/client.h` for libmpv ABI v2.
        let loaded = unsafe {
            Self {
                loaded_path: path_buf,
                mpv_client_api_version: load_sym(&library, b"mpv_client_api_version\0")?,
                mpv_create: load_sym(&library, b"mpv_create\0")?,
                mpv_initialize: load_sym(&library, b"mpv_initialize\0")?,
                mpv_set_option_string: load_sym(&library, b"mpv_set_option_string\0")?,
                mpv_set_property_string: load_sym(&library, b"mpv_set_property_string\0")?,
                mpv_get_property_string: load_sym(&library, b"mpv_get_property_string\0")?,
                mpv_free: load_sym(&library, b"mpv_free\0")?,
                mpv_command: load_sym(&library, b"mpv_command\0")?,
                mpv_command_string: load_sym(&library, b"mpv_command_string\0")?,
                mpv_wait_event: load_sym(&library, b"mpv_wait_event\0")?,
                mpv_terminate_destroy: load_sym(&library, b"mpv_terminate_destroy\0")?,
                mpv_error_string: load_sym(&library, b"mpv_error_string\0")?,
                _library: library,
            }
        };

        let (major, minor) = loaded.api_version_parts();
        info!(
            path = %loaded.loaded_path.display(),
            api_version = %format!("{major}.{minor}"),
            "Loaded libmpv dynamically"
        );
        Ok(Arc::new(loaded))
    }

    /// Discover and load `libmpv` automatically using [`candidate_dll_paths`].
    pub fn load_auto() -> Result<Arc<Self>> {
        let candidates = candidate_dll_paths();
        let mut last_load_err: Option<MpvError> = None;

        for candidate in &candidates {
            let is_explicit_path = candidate.components().count() > 1;
            if is_explicit_path && !candidate.is_file() {
                continue;
            }
            debug!(candidate = %candidate.display(), "Attempting to load libmpv");
            match Self::load_from_path(candidate) {
                Ok(lib) => return Ok(lib),
                Err(err) => {
                    if is_explicit_path {
                        warn!(
                            candidate = %candidate.display(),
                            error = %err,
                            "Found candidate libmpv path but failed to load"
                        );
                        last_load_err = Some(err);
                    }
                }
            }
        }

        if let Some(err) = last_load_err {
            Err(err)
        } else {
            Err(MpvError::LibraryNotFound {
                searched: candidates,
            })
        }
    }

    /// Path or library name that was loaded.
    pub fn loaded_path(&self) -> &Path {
        &self.loaded_path
    }

    /// Raw packed `MPV_CLIENT_API_VERSION` (`(major << 16) | minor`).
    #[allow(clippy::unnecessary_cast)]
    pub fn client_api_version(&self) -> u32 {
        // SAFETY: `mpv_client_api_version` is a pure function returning a constant.
        // `c_ulong` is `u32` on Windows and `u64` on LP64 Unix, so the cast is needed cross-platform.
        unsafe { (self.mpv_client_api_version)() as u32 }
    }

    /// Decoded `(major, minor)` libmpv client API version (e.g. `(2, 4)` or `(2, 5)`).
    pub fn api_version_parts(&self) -> (u16, u16) {
        let raw = self.client_api_version();
        (((raw >> 16) & 0xFFFF) as u16, (raw & 0xFFFF) as u16)
    }

    /// Convert a libmpv error code into a human-readable message via `mpv_error_string`.
    pub fn error_string(&self, code: c_int) -> String {
        // SAFETY: `mpv_error_string` returns a static NUL-terminated C string.
        let ptr = unsafe { (self.mpv_error_string)(code) };
        if ptr.is_null() {
            return format!("unknown mpv error ({code})");
        }
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }

    /// Allocate a new uninitialized [`MpvInstance`] via `mpv_create`.
    pub fn create_instance(self: &Arc<Self>) -> Result<MpvInstance> {
        // SAFETY: `mpv_create` allocates a fresh independent mpv handle.
        let raw = unsafe { (self.mpv_create)() };
        let handle = NonNull::new(raw).ok_or(MpvError::CreateFailed)?;
        Ok(MpvInstance {
            lib: Arc::clone(self),
            handle: Some(handle),
            initialized: false,
        })
    }
}

/// Safe RAII wrapper over a single `mpv_handle*` instance.
///
/// Automatically calls `mpv_terminate_destroy` on drop if not already shut down.
pub struct MpvInstance {
    lib: Arc<LibMpv>,
    handle: Option<NonNull<MpvHandle>>,
    initialized: bool,
}

// SAFETY: `MpvInstance` has exclusive ownership of its `mpv_handle*`, and
// libmpv's C API is explicitly safe to invoke from any thread.
unsafe impl Send for MpvInstance {}

impl MpvInstance {
    fn raw_handle(&self) -> Result<*mut MpvHandle> {
        self.handle
            .map(NonNull::as_ptr)
            .ok_or_else(|| MpvError::Unavailable("mpv handle already destroyed".to_string()))
    }

    fn check(&self, code: c_int, context: impl Into<String>) -> Result<()> {
        if code >= 0 {
            Ok(())
        } else {
            Err(MpvError::ApiError {
                code,
                context: context.into(),
                message: self.lib.error_string(code),
            })
        }
    }

    /// Access the underlying loaded [`LibMpv`] symbol table.
    pub fn lib(&self) -> &Arc<LibMpv> {
        &self.lib
    }

    /// Whether `mpv_initialize` has completed successfully.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Call `mpv_initialize` on the handle. Idempotent if already initialized.
    pub fn initialize(&mut self) -> Result<()> {
        if self.initialized {
            return Ok(());
        }
        let ctx = self.raw_handle()?;
        // SAFETY: `ctx` is a valid non-null handle owned by `self`.
        let rc = unsafe { (self.lib.mpv_initialize)(ctx) };
        self.check(rc, "mpv_initialize")?;
        self.initialized = true;
        Ok(())
    }

    /// Call `mpv_set_option_string(name, value)`.
    pub fn set_option_string(&self, name: &str, value: &str) -> Result<()> {
        let ctx = self.raw_handle()?;
        let c_name = CString::new(name)?;
        let c_val = CString::new(value)?;
        // SAFETY: `ctx` is valid and both strings are valid NUL-terminated C strings.
        let rc = unsafe { (self.lib.mpv_set_option_string)(ctx, c_name.as_ptr(), c_val.as_ptr()) };
        self.check(rc, format!("mpv_set_option_string({name}={value})"))
    }

    /// Call `mpv_set_property_string(name, value)`.
    pub fn set_property_string(&self, name: &str, value: &str) -> Result<()> {
        let ctx = self.raw_handle()?;
        let c_name = CString::new(name)?;
        let c_val = CString::new(value)?;
        // SAFETY: `ctx` is valid and both strings are valid NUL-terminated C strings.
        let rc =
            unsafe { (self.lib.mpv_set_property_string)(ctx, c_name.as_ptr(), c_val.as_ptr()) };
        self.check(rc, format!("mpv_set_property_string({name}={value})"))
    }

    /// Call `mpv_get_property_string(name)` and automatically free the returned C string with `mpv_free`.
    ///
    /// Returns `Ok(None)` when the property is unavailable or not currently populated.
    pub fn get_property_string(&self, name: &str) -> Result<Option<String>> {
        let ctx = self.raw_handle()?;
        let c_name = CString::new(name)?;
        // SAFETY: `ctx` is valid and `c_name` is NUL-terminated.
        let raw_ptr = unsafe { (self.lib.mpv_get_property_string)(ctx, c_name.as_ptr()) };
        if raw_ptr.is_null() {
            return Ok(None);
        }
        let value = unsafe { CStr::from_ptr(raw_ptr) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: `raw_ptr` was allocated by libmpv and must be freed via `mpv_free`.
        unsafe { (self.lib.mpv_free)(raw_ptr.cast::<c_void>()) };
        Ok(Some(value))
    }

    /// Execute a structured command via `mpv_command` (`NULL`-terminated `const char*` array).
    pub fn command(&self, args: &[&str]) -> Result<()> {
        let ctx = self.raw_handle()?;
        let c_args: Vec<CString> = args
            .iter()
            .map(|arg| CString::new(*arg))
            .collect::<std::result::Result<_, _>>()?;
        let mut ptrs: Vec<*const c_char> = c_args.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(ptr::null());
        // SAFETY: `ctx` is valid and `ptrs` is a NULL-terminated array of valid C strings.
        let rc = unsafe { (self.lib.mpv_command)(ctx, ptrs.as_ptr()) };
        self.check(rc, format!("mpv_command({})", args.join(" ")))
    }

    /// Execute a command string via `mpv_command_string`.
    pub fn command_string(&self, cmd: &str) -> Result<()> {
        let ctx = self.raw_handle()?;
        let c_cmd = CString::new(cmd)?;
        // SAFETY: `ctx` is valid and `c_cmd` is NUL-terminated.
        let rc = unsafe { (self.lib.mpv_command_string)(ctx, c_cmd.as_ptr()) };
        self.check(rc, format!("mpv_command_string({cmd})"))
    }

    /// Poll the next event from libmpv via `mpv_wait_event(timeout)`.
    ///
    /// Pass `timeout = 0.0` for non-blocking polling.
    pub fn wait_event(&self, timeout: f64) -> Result<MpvEvent> {
        let ctx = self.raw_handle()?;
        // SAFETY: `mpv_wait_event` always returns a valid pointer until the next call.
        let ptr = unsafe { (self.lib.mpv_wait_event)(ctx, timeout) };
        if ptr.is_null() {
            return Ok(MpvEvent {
                event_id: event_id::NONE,
                error: 0,
                reply_userdata: 0,
                data: ptr::null_mut(),
            });
        }
        Ok(unsafe { *ptr })
    }

    /// Cleanly terminate playback and destroy the underlying `mpv_handle`.
    pub fn shutdown(&mut self) {
        if let Some(handle) = self.handle.take() {
            // SAFETY: `handle` is exclusively owned and only destroyed once.
            unsafe { (self.lib.mpv_terminate_destroy)(handle.as_ptr()) };
            self.initialized = false;
        }
    }
}

impl Drop for MpvInstance {
    fn drop(&mut self) {
        self.shutdown();
    }
}
