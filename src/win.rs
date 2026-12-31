//! The real PC.

use crate::{
    apps::App,
    backup::Guard,
    machine::{ELSEWHERE, Found, Machine, Newer, Offer, Progress, USED},
    prefs::Kind,
    sent::{self, Sent},
    smooth,
};
use std::{
    collections::HashMap,
    ffi::c_void,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::atomic::Ordering::Relaxed,
    time::Duration,
};
use windows_sys::core::{BOOL, HRESULT};
use zeroize::{Zeroize, Zeroizing};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, LocalFree, RECT, WAIT_OBJECT_0},
    Graphics::{Dwm::{DWM_CLOAKED_APP, DWMWA_CLOAKED, DwmGetWindowAttribute}, Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow}},
    Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
    Storage::{CloudFilters::{CF_IN_SYNC_STATE_IN_SYNC, CF_PLACEHOLDER_BASIC_INFO}, FileSystem::{CreateFileW, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDiskFreeSpaceExW, GetDriveTypeW, GetFileVersionInfoSizeW, GetFileVersionInfoW, GetLogicalDrives, GetVolumeInformationW, OPEN_EXISTING, VS_FIXEDFILEINFO, VerQueryValueW}},
    System::{
        Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize},
        Diagnostics::{Debug::{SEM_FAILCRITICALERRORS, SetThreadErrorMode}, ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS}},
        LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
        Memory::{GetProcessHeap, HeapOptimizeResources, HeapSetInformation},
        Registry::*,
        Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject},
    },
    UI::{Shell::*, WindowsAndMessaging::{EnumWindows, FindWindowW, GWL_STYLE, GetClassNameW, GetForegroundWindow, GetPropW, GetShellWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_SHOWNORMAL, WS_CAPTION}},
};

pub struct Real;

const LOOSE: u32 = 2;
const FIXED: u32 = 3;
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Where Task Manager keeps what was switched off there. An odd first byte means off.
const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
const QUIETLY: &str = "--minimized";
/// How long an app has to stop, in milliseconds. Mostly it takes a tenth of a second.
const PATIENCE: u32 = 8000;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn text(letters: &[u16]) -> String {
    String::from_utf16_lossy(&letters[..letters.iter().position(|l| *l == 0).unwrap_or(letters.len())])
}

fn folder(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute())
}

/// The shell's functions want this on whichever thread uses them.
struct Com(bool);
impl Com {
    fn new() -> Self { Self(unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) } >= 0) }
}
impl Drop for Com {
    fn drop(&mut self) { if self.0 { unsafe { CoUninitialize() } } }
}


fn open(what: &str, with: Option<&str>, folder: Option<&Path>) -> bool {
    let _com = Com::new();
    let (with, folder) = (with.map(wide), folder.map(|folder| wide(&folder.to_string_lossy())));
    // More than 32 means that it worked.
    unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(what).as_ptr(), with.as_ref().map_or(null(), |w| w.as_ptr()), folder.as_ref().map_or(null(), |f| f.as_ptr()), SW_SHOWNORMAL) as usize > 32 }
}

/// Where one of someone's own folders is, also when it was moved, for instance into OneDrive.
fn own_folder(name: &str, usual: &str) -> Option<PathBuf> {
    let (mut room, mut size) = ([0u16; 1024], 2048);
    let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\User Shell Folders");
    let name = wide(name);
    let result = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, null_mut(), room.as_mut_ptr().cast(), &mut size) };
    let moved = (result == 0).then(|| PathBuf::from(text(&room))).filter(|path| path.is_absolute());
    moved.or_else(|| folder("USERPROFILE").map(|home| home.join(usual))).filter(|path| path.is_dir())
}

fn pick_folder() -> Option<PathBuf> {
    use windows_sys::core::GUID;
    const DIALOG: GUID = GUID::from_u128(0xDC1C5A9C_E88A_4DDE_A5A1_60F82A20AEF7);
    const OPENS: GUID = GUID::from_u128(0xD57C7288_D4AD_4768_BE02_9D969532D960);
    const RELEASE: usize = 2;
    const SHOW: usize = 3;
    const SET_OPTIONS: usize = 9;
    const GET_RESULT: usize = 20;
    const GET_NAME: usize = 5;
    /// Folders, and only ones that are really on a disk.
    const FOLDERS: u32 = 0x20 | 0x40 | 0x800;
    const AS_PATH: u32 = 0x8005_8000;
    type One = *mut c_void;
    /// The function at this place in the object's own list.
    unsafe fn at<F: Copy>(one: One, place: usize) -> F { unsafe { *(*one.cast::<*const One>()).add(place).cast::<F>() } }
    let _com = Com::new();
    unsafe {
        let mut dialog: One = null_mut();
        if CoCreateInstance(&DIALOG, null_mut(), CLSCTX_INPROC_SERVER, &OPENS, &mut dialog) < 0 || dialog.is_null() { return None }
        let release = |one: One| at::<unsafe extern "system" fn(One) -> u32>(one, RELEASE)(one);
        at::<unsafe extern "system" fn(One, u32) -> HRESULT>(dialog, SET_OPTIONS)(dialog, FOLDERS);
        let mut picked = None;
        // In front of the window it was asked from. It says no when it's cancelled.
        if at::<unsafe extern "system" fn(One, *mut c_void) -> HRESULT>(dialog, SHOW)(dialog, GetForegroundWindow()) >= 0 {
            let mut one: One = null_mut();
            if at::<unsafe extern "system" fn(One, *mut One) -> HRESULT>(dialog, GET_RESULT)(dialog, &mut one) >= 0 && !one.is_null() {
                let mut name: *mut u16 = null_mut();
                if at::<unsafe extern "system" fn(One, u32, *mut *mut u16) -> HRESULT>(one, GET_NAME)(one, AS_PATH, &mut name) >= 0 && !name.is_null() {
                    let long = (0..).take_while(|n| *name.add(*n) != 0).count();
                    picked = Some(PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(name, long))));
                    CoTaskMemFree(name.cast());
                }
                release(one);
            }
        }
        release(dialog);
        picked.filter(|path| path.is_absolute())
    }
}

fn to_recycle_bin(path: &Path) -> Result<(), String> {
    if !path.is_absolute() || path.parent().is_none() { return Err("That can’t be removed".into()) }
    let _com = Com::new();
    // Backslashes only, and two noughts at the end: it's a list.
    let from: Vec<u16> = path.as_os_str().encode_wide().map(|l| if l == u16::from(b'/') { u16::from(b'\\') } else { l }).chain([0, 0]).collect();
    let mut order: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    order.wFunc = FO_DELETE;
    order.pFrom = from.as_ptr();
    order.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_WANTNUKEWARNING) as u16;
    let answer = unsafe { SHFileOperationW(&mut order) };
    if answer == 0 && order.fAnyOperationsAborted == 0 { Ok(()) } else { Err("Windows wouldn’t move that".into()) }
}

fn registered(key: &str, name: &str) -> Option<String> {
    let (mut room, mut size) = ([0u16; 2048], 4096);
    let result = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), room.as_mut_ptr().cast(), &mut size) };
    (result == 0).then(|| text(&room))
}

/// The program in a line of what starts with Windows.
fn program_in(line: &str) -> Option<PathBuf> {
    line.strip_prefix('"').and_then(|rest| rest.split('"').next()).map(PathBuf::from).filter(|path| path.is_absolute())
}

/// Whether an entry of what starts with Windows was switched off in Task Manager.
fn is_off(name: &str) -> bool {
    let (mut state, mut size) = ([0u8; 64], 64);
    let result = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(APPROVED).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_BINARY, null_mut(), state.as_mut_ptr().cast(), &mut size) };
    result == 0 && state[0] & 1 == 1
}

/// Puts this line among what starts with Windows, or takes away what's there under this name.
fn put_along(name: &str, line: Option<&str>) -> Result<(), String> {
    let name = wide(name);
    let away = |key: &str| unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), name.as_ptr()) };
    let result = match line {
        Some(line) => {
            let line = wide(line);
            let result = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), name.as_ptr(), REG_SZ, line.as_ptr().cast(), (line.len() * 2) as u32) };
            if result == 0 { away(APPROVED); }
            result
        }
        None => away(RUN),
    };
    // 2 is that it was never there.
    if result == 0 || line.is_none() && result == 2 { Ok(()) } else { Err("Windows refused that".into()) }
}

fn command(exe: &Path) -> String { format!("\"{}\" {QUIETLY}", exe.display()) }

fn is_along(app: App, exe: &Path) -> bool {
    !is_off(app.name()) && registered(RUN, app.name()).is_some_and(|line| line.eq_ignore_ascii_case(&command(exe)))
}

fn version(exe: &Path) -> Option<String> {
    let path = wide(&exe.to_string_lossy());
    unsafe {
        let size = GetFileVersionInfoSizeW(path.as_ptr(), null_mut());
        if size == 0 { return None }
        // In fours, as what's in it wants to be read that way.
        let mut about = vec![0u32; (size as usize).div_ceil(4)];
        if GetFileVersionInfoW(path.as_ptr(), 0, size, about.as_mut_ptr().cast()) == 0 { return None }
        let (mut spot, mut long) = (null_mut(), 0);
        if VerQueryValueW(about.as_ptr().cast(), wide("\\").as_ptr(), &mut spot, &mut long) == 0 || (long as usize) < size_of::<VS_FIXEDFILEINFO>() { return None }
        let fixed = spot.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        Some(format!("{}.{}.{}", fixed.dwFileVersionMS >> 16, fixed.dwFileVersionMS & 0xFFFF, fixed.dwFileVersionLS >> 16))
    }
}

/// The process of an app that's running, which has to be closed again.
struct Running(windows_sys::Win32::Foundation::HANDLE);
impl Drop for Running { fn drop(&mut self) { unsafe { CloseHandle(self.0) }; } }

/// The process that this window belongs to.
fn process_of(window: HWND) -> Option<Running> {
    unsafe {
        let mut id = 0;
        GetWindowThreadProcessId(window, &mut id);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, 0, id);
        (!process.is_null()).then_some(Running(process))
    }
}

/// Whether what's typed goes to one of Kit's windows.
pub fn has_keyboard() -> bool {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut id) };
    id == std::process::id()
}

/// The window of an app's icon, which is there for as long as it runs.
fn window(app: App) -> Option<HWND> {
    let window = unsafe { FindWindowW(wide(&format!("{}Tray", app.name())).as_ptr(), null()) };
    (!window.is_null()).then_some(window)
}

/// Whether a window is where someone could see it, also on another desktop, or minimised. While they're closed our apps keep theirs far off
/// to the side, or cloaked by themselves, and to Windows it's shown then too. So is an empty one that winit has for itself.
fn is_out(window: HWND) -> bool {
    unsafe {
        let (mut cloaked, mut name) = (0_u32, [0; 32]);
        let long = GetClassNameW(window, name.as_mut_ptr(), 32) as usize;
        if String::from_utf16_lossy(&name[..long]) == "Winit Thread Event Target" { return false }
        DwmGetWindowAttribute(window, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
        IsWindowVisible(window) != 0 && cloaked & DWM_CLOAKED_APP == 0 && (IsIconic(window) != 0 || !MonitorFromWindow(window, MONITOR_DEFAULTTONULL).is_null())
    }
}

/// Whether any window of an app can be seen, also a small one that says it's recording.
fn is_seen(app: App) -> bool {
    struct Look { id: u32, seen: bool }
    unsafe extern "system" fn each(window: HWND, look: LPARAM) -> BOOL {
        unsafe {
            let (look, mut id) = (&mut *(look as *mut Look), 0);
            GetWindowThreadProcessId(window, &mut id);
            look.seen |= id == look.id && is_out(window);
            i32::from(!look.seen)
        }
    }
    let Some(tray) = window(app) else { return false };
    let mut look = Look { id: 0, seen: false };
    unsafe {
        GetWindowThreadProcessId(tray, &mut look.id);
        EnumWindows(Some(each), std::ptr::from_mut(&mut look) as LPARAM);
    }
    look.seen
}

/// Stash and Swap would lock if they stopped, so whoever's in the middle of something would have to type a password again. While nothing
/// would be lost they put `FREE` on the window of their icon. It's missing in every other case, also in versions from before it.
fn is_not_free(app: App) -> bool {
    const FREE: &str = "Free";
    matches!(app, App::Stash | App::Swap) && window(app).is_some_and(|window| unsafe { GetPropW(window, wide(FREE).as_ptr()) }.is_null())
}

/// Whether what's in front fills its whole screen, such as a game or a film. Windows' own answer to that also counts what lies behind
/// everything, such as a moving wallpaper or Smooth, and would say so for ever.
fn is_busy() -> bool {
    unsafe {
        let mut state = 0;
        if SHQueryUserNotificationState(&mut state) >= 0 && matches!(state, QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE) { return true }
        fills(GetForegroundWindow())
    }
}

/// A window with a title that's only as big as it gets doesn't count, nor does the desktop.
fn fills(window: HWND) -> bool {
    unsafe {
        if window.is_null() || window == GetShellWindow() || IsWindowVisible(window) == 0 || GetWindowLongW(window, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION { return false }
        let mut name = [0; 32];
        let long = GetClassNameW(window, name.as_mut_ptr(), 32) as usize;
        if matches!(String::from_utf16_lossy(&name[..long]).as_str(), "Progman" | "WorkerW" | "SmoothShell") { return false }
        let (mut at, mut screen) = (std::mem::zeroed::<RECT>(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() });
        let whole = GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut screen) != 0 && GetWindowRect(window, &mut at) != 0;
        let all = screen.rcMonitor;
        whole && at.left <= all.left && at.top <= all.top && at.right >= all.right && at.bottom >= all.bottom
    }
}

fn running(app: App) -> Option<Running> { process_of(window(app)?) }

fn program_of(running: &Running) -> Option<PathBuf> {
    let (mut room, mut long) = ([0u16; 1024], 1024);
    let done = unsafe { QueryFullProcessImageNameW(running.0, PROCESS_NAME_WIN32, room.as_mut_ptr(), &mut long) };
    (done != 0).then(|| PathBuf::from(text(&room)))
}

/// What `renew` has to know about an app.
fn about(app: App, exe: PathBuf) -> renew::App {
    renew::App {
        name: app.name().into(), repo: app.repo(), exe, data: folder("APPDATA").unwrap_or_default().join(app.name()),
        files: app.keeps().files.iter().map(|name| (*name).into()).collect(),
    }
}

/// Whether a file can be this app's program. A browser that gets it again calls it `Stash (1).exe`, and that runs just as well.
fn is_program(app: App, path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let more = name.strip_prefix(&app.name().to_lowercase()).and_then(|rest| rest.strip_suffix(".exe"));
    more.is_some_and(|more| more.is_empty() || more.strip_prefix(" (").and_then(|more| more.strip_suffix(')')).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
}

/// Where an app's program is. What Windows starts comes first: a copy that's only being tried out may be running too.
fn program(app: App, seen: Option<&Path>) -> Option<PathBuf> {
    let file = format!("{}.exe", app.name());
    let usual = [own_folder("Personal", "Documents"), folder("LOCALAPPDATA").map(|at| at.join("Programs"))].into_iter().flatten().map(|at| at.join(app.name()).join(&file));
    let all = [registered(RUN, app.name()).as_deref().and_then(program_in), seen.map(PathBuf::from), running(app).as_ref().and_then(program_of)];
    all.into_iter().flatten().chain(usual).find(|path| is_program(app, path) && path.is_file())
}

// ------------------------------------------------------------ Smooth

/// How long Smooth has to put itself in place.
const SETTLES: Duration = Duration::from_secs(60);
/// How long someone has to answer Smooth when it asks whether it should go. After that Kit no longer waits for it.
const ANSWERS: Duration = Duration::from_secs(300);
/// It's in the list of installed apps for as long as it's there.
const INSTALLED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Smooth";

fn is_smooth(path: &Path) -> bool { path.file_name().is_some_and(|name| name.eq_ignore_ascii_case("smooth.exe")) && path.is_file() }

fn smooth_program(usual: &Path) -> Option<PathBuf> {
    let window = unsafe { FindWindowW(wide("SmoothShellHost").as_ptr(), null()) };
    let runs = (!window.is_null()).then(|| process_of(window)).flatten().as_ref().and_then(program_of);
    let own = own_folder("Personal", "Documents").map(|at| at.join(smooth::NAME).join("smooth.exe"));
    [registered(RUN, smooth::NAME).as_deref().and_then(program_in), runs, Some(smooth::home(usual)), own].into_iter().flatten().find(|path| is_smooth(path))
}

/// Which build of Windows this is.
fn build() -> u32 {
    let (mut room, mut size) = ([0u16; 32], 64);
    let key = wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let result = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), wide("CurrentBuildNumber").as_ptr(), RRF_RT_REG_SZ, null_mut(), room.as_mut_ptr().cast(), &mut size) };
    if result == 0 { text(&room).trim().parse().unwrap_or(0) } else { 0 }
}

/// Runs one of Smooth's own programs and waits for it to end. None if it takes longer than this.
fn run_smooth(exe: &Path, what: &str, long: Duration) -> Result<Option<bool>, String> {
    let mut child = std::process::Command::new(exe).arg(what).spawn().map_err(|_| "Windows couldn’t open that")?;
    let since = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(end)) => return Ok(Some(end.success())),
            Ok(None) if since.elapsed() < long => std::thread::sleep(Duration::from_millis(100)),
            _ => return Ok(None),
        }
    }
}

fn room(at: &Path) -> Option<u64> {
    let mut free = 0;
    // Asked about a folder that isn't there yet, Windows knows nothing.
    let there = at.ancestors().find(|at| at.is_dir())?;
    (unsafe { GetDiskFreeSpaceExW(wide(&there.to_string_lossy()).as_ptr(), &mut free, null_mut(), null_mut()) } != 0).then_some(free)
}

/// Each drive with a letter: the letter, what it's called, and whether it's a stick or a card.
fn drives() -> Vec<(char, String, bool)> {
    // A card reader without a card is no reason for Windows to put up a message.
    unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS, null_mut()) };
    let there = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|at| there >> at & 1 == 1).filter_map(|at| {
        let root = wide(&format!("{}:\\", (b'A' + at) as char));
        let mut name = [0u16; 256];
        let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
        if kind != FIXED && kind != LOOSE { return None }
        // One without a disk in it says no here.
        let known = unsafe { GetVolumeInformationW(root.as_ptr(), name.as_mut_ptr(), 256, null_mut(), null_mut(), null_mut(), null_mut(), 0) };
        (known != 0).then(|| ((b'A' + at) as char, text(&name), kind == LOOSE))
    }).collect()
}

/// What Google's program shows of someone's files: a drive of its own with that folder in it, or a folder beside their others.
fn google(drives: &[(char, String, bool)]) -> Option<PathBuf> {
    let own = drives.iter().find(|(_, name, _)| name.starts_with("Google Drive")).and_then(|(letter, ..)| {
        let root = PathBuf::from(format!("{letter}:\\"));
        let usual = root.join("My Drive");
        if usual.is_dir() { return Some(usual) }
        // It has another name in another language. The other folders there are only for some.
        let mut all: Vec<PathBuf> = std::fs::read_dir(&root).ok()?.flatten().map(|entry| entry.path()).filter(|path| path.is_dir() && !path.file_name().unwrap_or_default().to_string_lossy().starts_with(['.', '$'])).collect();
        if all.len() == 1 { all.pop() } else { None }
    });
    own.or_else(|| folder("USERPROFILE").map(|home| home.join("My Drive")).filter(|path| path.is_dir()))
}

fn onedrive() -> Option<PathBuf> {
    [folder("OneDriveConsumer"), folder("OneDrive"), registered("Software\\Microsoft\\OneDrive", "UserFolder").map(PathBuf::from)].into_iter().flatten().find(|path| path.is_absolute() && path.is_dir())
}

/// What Google's program says of a file. It has to be asked for by name: listing what's beside a file finds nothing on its drive.
fn asked_google(file: &Path) -> Sent {
    let Ok(size) = std::fs::metadata(file).map(|about| about.len()) else { return Sent::Unsure };
    let mut name = file.as_os_str().to_owned();
    name.push(":user.drive.itemprotostr");
    match std::fs::read(name) {
        Ok(says) => sent::google(&String::from_utf8_lossy(&says), size),
        Err(_) => Sent::Unsure,
    }
}

/// What Windows knows of a file in a folder that's kept in step, such as OneDrive's. An older Windows doesn't have that part.
fn asked_windows(file: &Path) -> Sent {
    type Info = unsafe extern "system" fn(HANDLE, i32, *mut c_void, u32, *mut u32) -> HRESULT;
    type Root = unsafe extern "system" fn(*const u16, i32, *mut c_void, u32, *mut u32) -> HRESULT;
    const BASIC: i32 = 0;
    const NOT_KEPT: HRESULT = 0x8007_0178_u32 as HRESULT;
    let path = wide(&file.to_string_lossy());
    unsafe {
        let part = LoadLibraryExW(wide("cldapi.dll").as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if part.is_null() { return Sent::Unsure }
        let (Some(info), Some(root)) = (GetProcAddress(part, c"CfGetPlaceholderInfo".as_ptr().cast()), GetProcAddress(part, c"CfGetSyncRootInfoByPath".as_ptr().cast())) else { return Sent::Unsure };
        let (info, root) = (std::mem::transmute::<unsafe extern "system" fn() -> isize, Info>(info), std::mem::transmute::<unsafe extern "system" fn() -> isize, Root>(root));
        // Only asking about it, so that nothing has to be fetched.
        let handle = CreateFileW(path.as_ptr(), FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT, null_mut());
        if handle == INVALID_HANDLE_VALUE { return Sent::Unsure }
        // Whoever keeps it in step may have put up to 4096 bytes of their own behind it.
        let (mut room, mut long) = ([0u64; 600], 0);
        let size = size_of_val(&room) as u32;
        let end = info(handle, BASIC, room.as_mut_ptr().cast(), size, &mut long);
        CloseHandle(handle);
        if end >= 0 {
            let about = &*room.as_ptr().cast::<CF_PLACEHOLDER_BASIC_INFO>();
            return if about.InSyncState == CF_IN_SYNC_STATE_IN_SYNC { Sent::Yes } else { Sent::No };
        }
        // A file that's new is an ordinary one until it was sent. The same goes for one that nobody will ever send.
        if end == NOT_KEPT && root(path.as_ptr(), BASIC, room.as_mut_ptr().cast(), size, &mut long) >= 0 { Sent::No } else { Sent::Unsure }
    }
}

/// Whether a program of this name runs, whoever started it.
fn runs(name: &str) -> bool {
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        // If Windows doesn't say, there's nothing to complain about.
        if all == INVALID_HANDLE_VALUE { return true }
        let mut one: PROCESSENTRY32W = std::mem::zeroed();
        one.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(all, &mut one) != 0;
        let mut found = false;
        while more && !found {
            found = text(&one.szExeFile).eq_ignore_ascii_case(name);
            more = Process32NextW(all, &mut one) != 0;
        }
        CloseHandle(all);
        found
    }
}

/// Locks or unlocks with Windows' own key for this person. `word` has to be the same both times, and may be empty.
fn guarded(word: &[u8], bytes: &[u8], lock: bool) -> Option<Zeroizing<Vec<u8>>> {
    let blob = |bytes: &[u8]| Some(CRYPT_INTEGER_BLOB { cbData: u32::try_from(bytes.len()).ok()?, pbData: bytes.as_ptr().cast_mut() });
    let (from, word) = (blob(bytes)?, (!word.is_empty()).then(|| blob(word)));
    let word = match &word { Some(word) => std::ptr::from_ref(word.as_ref()?), None => null() };
    let mut to = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    unsafe {
        let done = if lock { CryptProtectData(&from, null(), word, null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut to) } else { CryptUnprotectData(&from, null_mut(), word, null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut to) };
        if done == 0 || to.pbData.is_null() { return None }
        let made = std::slice::from_raw_parts_mut(to.pbData, to.cbData as usize);
        let out = Zeroizing::new(made.to_vec());
        made.zeroize();
        LocalFree(to.pbData.cast());
        Some(out)
    }
}

impl Guard for Real {
    fn lock_with(&self, word: &[u8], plain: &[u8]) -> Option<Vec<u8>> { guarded(word, plain, true).map(|made| made.to_vec()) }
    fn unlock_with(&self, word: &[u8], locked: &[u8]) -> Option<Zeroizing<Vec<u8>>> { guarded(word, locked, false) }
}

impl Machine for Real {
    fn pc(&self) -> String { std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into()) }

    fn look(&self, seen: &HashMap<App, PathBuf>) -> HashMap<App, Found> {
        App::ALL.into_iter().filter_map(|app| {
            let exe = program(app, seen.get(&app).map(PathBuf::as_path))?;
            Some((app, Found { version: version(&exe).unwrap_or_default(), along: is_along(app, &exe), exe }))
        }).collect()
    }

    fn keeps(&self, app: App) -> PathBuf { folder("APPDATA").unwrap_or_default().join(app.name()) }

    fn offers(&self) -> Vec<Offer> {
        let drives = drives();
        let windows = folder("SystemRoot").and_then(|path| path.to_string_lossy().chars().next()).unwrap_or('C').to_ascii_uppercase();
        let google = google(&drives);
        let mut all = vec![Offer { kind: Kind::Google, free: google.as_deref().and_then(room), path: google }, Offer { kind: Kind::OneDrive, path: onedrive(), free: None }];
        let mut more: Vec<(bool, Offer)> = drives.into_iter().filter(|(letter, name, _)| *letter != windows && !name.starts_with("Google Drive")).map(|(letter, _, loose)| {
            let path = PathBuf::from(format!("{letter}:\\"));
            (loose, Offer { kind: Kind::Drive(letter), free: room(&path), path: Some(path) })
        }).collect();
        // Those inside the PC first, and of those the one with the most room.
        more.sort_by_key(|(loose, offer)| (*loose, std::cmp::Reverse(offer.free)));
        all.extend(more.into_iter().map(|(_, offer)| offer));
        all
    }

    fn free(&self, at: &Path) -> Option<u64> { room(at) }
    fn sent(&self, by: Kind, file: &Path) -> Sent { if by == Kind::Google { asked_google(file) } else { asked_windows(file) } }
    fn sends(&self, by: Kind) -> bool { runs(if by == Kind::Google { "GoogleDriveFS.exe" } else { "OneDrive.exe" }) }
    fn pick_folder(&self) -> Option<PathBuf> { pick_folder() }

    fn show(&self, path: &Path) {
        let path = path.to_string_lossy().replace('/', "\\");
        open("explorer.exe", Some(&format!("/select,\"{path}\"")), None);
    }

    fn page(&self, address: &str) { open(address, None, None); }

    fn open(&self, exe: &Path, quietly: bool) -> Result<(), String> {
        let done = open(&exe.to_string_lossy(), quietly.then_some(QUIETLY), exe.parent());
        done.then_some(()).ok_or_else(|| "Windows couldn’t open that".into())
    }

    fn stop(&self, app: App, exe: Option<&Path>) -> Result<Option<PathBuf>, String> {
        let why = || format!("Close {} first", app.name());
        // One that's there but doesn't let itself be looked at still has its files open.
        let Some(process) = running(app) else { return if window(app).is_none() { Ok(None) } else { Err(why()) } };
        let exe = program_of(&process).into_iter().chain(exe.map(PathBuf::from)).find(|exe| exe.is_file()).ok_or_else(why)?;
        // Each app knows how to ask the one that's running, whatever version that is.
        if !open(&exe.to_string_lossy(), Some("--quit"), exe.parent()) || unsafe { WaitForSingleObject(process.0, PATIENCE) } != WAIT_OBJECT_0 { return Err(why()) }
        Ok(Some(exe))
    }

    fn set_along(&self, app: App, exe: &Path, on: bool) -> Result<(), String> {
        put_along(app.name(), on.then(|| command(exe)).as_deref())
    }

    fn recycle(&self, path: &Path) -> Result<(), String> { to_recycle_bin(path) }

    fn can_get(&self) -> bool { true }

    fn in_use(&self, app: App) -> bool { is_seen(app) || is_not_free(app) }

    fn is_busy(&self) -> bool { is_busy() }

    fn newest(&self) -> Result<(HashMap<App, Newer>, Vec<App>), String> {
        let all: Vec<_> = std::thread::scope(|scope| {
            let asked: Vec<_> = App::ALL.into_iter().map(|app| (app, scope.spawn(move || renew::look(&about(app, PathBuf::new()))))).collect();
            asked.into_iter().map(|(app, answer)| (app, answer.join().unwrap_or_else(|_| Err("Windows didn’t let it".into())))).collect()
        });
        // One that can't be asked is no reason to say nothing about the others.
        if let [(_, Err(why)), ..] = all.as_slice() && all.iter().all(|(_, answer)| answer.is_err()) { return Err(why.clone()) }
        let silent = all.iter().filter(|(_, answer)| answer.is_err()).map(|(app, _)| *app).collect();
        Ok((all.into_iter().filter_map(|(app, answer)| {
            let (release, _) = answer.ok()??;
            Some((app, Newer { version: release.version.to_string(), says: release.news.join(", ") }))
        }).collect(), silent))
    }

    fn get(&self, app: App, there: Option<&Path>, folder: &Path, progress: &Progress) -> Result<PathBuf, String> {
        let there = program(app, there);
        let new = there.is_none();
        let what = about(app, there.unwrap_or_else(|| folder.join(app.name()).join(format!("{}.exe", app.name()))));
        let Some((release, _)) = renew::look(&what)? else {
            return Err(ELSEWHERE.into());
        };
        // The newest may have been taken back since it was seen. One that's older never comes in its place.
        let here = version(&what.exe).as_deref().and_then(renew::Version::read);
        if !new && here.is_some_and(|here| release.version <= here) { return Ok(what.exe) }
        let file = renew::fetch(&what, &release, &progress.stop, &|percent| progress.part.store(u32::from(percent) * 10, Relaxed))?;
        progress.part.store(0, Relaxed);
        let ran = running(app).is_some();
        let start = if new || ran { renew::Start::Quietly } else { renew::Start::Not };
        let aside = || if progress.unasked && self.in_use(app) { Err(USED.into()) } else { renew::close(&what, Duration::from_millis(PATIENCE.into())).map(|_| ()) };
        let back = || if ran && running(app).is_none() { let _ = what.start_quietly(); };
        // Up to here it can stop at any time, but not while two programs change places.
        let _under_way = popup::ending::under_way().ok_or("Kit is closing")?;
        renew::put(&what, &release, &file, &renew::Place { start, aside: &aside, back: &back })?;
        Ok(what.exe)
    }

    fn takes_smooth(&self) -> bool { build() >= smooth::NEEDS }

    fn smooth(&self) -> Option<Found> {
        let exe = smooth_program(&self.usual())?;
        let along = !is_off(smooth::NAME) && registered(RUN, smooth::NAME).as_deref().and_then(program_in).is_some_and(|line| line == exe);
        Some(Found { version: version(&exe).unwrap_or_default(), along, exe })
    }

    fn get_smooth(&self, progress: &Progress) -> Result<PathBuf, String> {
        // Whoever has one looks after it themselves.
        if let Some(exe) = smooth_program(&self.usual()) { return Ok(exe) }
        // Its file is called that on GitHub, and nothing else is read from here.
        let what = renew::App { name: "smooth".into(), repo: "fursonek/smooth".into(), exe: PathBuf::new(), data: PathBuf::new(), files: vec![] };
        let (a, b, c) = smooth::VERSION;
        let release = renew::Release { version: renew::Version(a, b, c), size: smooth::SIZE, sum: smooth::sum(), news: vec![] };
        let file = renew::fetch(&what, &release, &progress.stop, &|percent| progress.part.store(u32::from(percent) * 10, Relaxed))?;
        progress.part.store(0, Relaxed);
        let end = (|| {
            renew::check(&what, &release, &file)?;
            let _under_way = popup::ending::under_way().ok_or("Kit is closing")?;
            // It copies itself to where it belongs, says so to Windows, and starts from there. What goes wrong it says itself.
            if run_smooth(&file, "--install", SETTLES)? != Some(true) { return Err("It didn’t start".into()) }
            let exe = smooth::home(&self.usual());
            if exe.is_file() { Ok(exe) } else { Err("It isn’t there any more".into()) }
        })();
        // The folder is Smooth's own too, so only what came from here goes.
        let _ = std::fs::remove_file(&file);
        for folder in file.ancestors().skip(1).take(2) { let _ = std::fs::remove_dir(folder); }
        end
    }

    fn set_smooth_along(&self, exe: &Path, on: bool) -> Result<(), String> {
        // As it writes it itself: it knows no other words.
        put_along(smooth::NAME, on.then(|| format!("\"{}\"", exe.display())).as_deref())
    }

    fn remove_smooth(&self, exe: &Path) -> Result<bool, String> {
        if exe != smooth::home(&self.usual()) { return Err("It’s someone’s own copy".into()) }
        if run_smooth(exe, "--uninstall", ANSWERS)? == Some(false) { return Err("It couldn’t be removed".into()) }
        if registered(INSTALLED, "DisplayVersion").is_some() { return Ok(false) }
        // Its file goes a few seconds after it has.
        for _ in 0..100 {
            if !exe.exists() { return Ok(true) }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err("Its file is still there".into())
    }

    fn usual(&self) -> PathBuf { folder("LOCALAPPDATA").unwrap_or_default().join("Programs") }
    fn ahead(&self, now: u64) -> i64 { popup::careful::ahead_of_utc(now) }
    fn may_start_along(&self) -> bool { true }

    fn rest(&self) {
        // The version of the question, and no flags.
        let about = [1u32, 0];
        unsafe { HeapSetInformation(GetProcessHeap(), HeapOptimizeResources, (&raw const about).cast(), size_of_val(&about)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::is_newer;

    #[test]
    fn the_program_is_read_from_the_line() {
        assert_eq!(program_in(r#""C:\Users\sam\Snap\Snap.exe" --minimized"#), Some(PathBuf::from(r"C:\Users\sam\Snap\Snap.exe")));
        assert_eq!(program_in("Snap.exe"), None);
        assert_eq!(command(Path::new(r"C:\a b\Snap.exe")), r#""C:\a b\Snap.exe" --minimized"#);
    }

    #[test]
    fn a_program_that_was_got_twice_is_still_the_app() {
        for name in ["Stash.exe", "stash.EXE", "Stash (1).exe", "Stash (12).exe"] { assert!(is_program(App::Stash, Path::new(name)), "{name}") }
        for name in ["Stash (previous).exe", "Stash ().exe", "Stash 2.exe", "Stash.exe.new", "Snap.exe", "Stash"] { assert!(!is_program(App::Stash, Path::new(name)), "{name}") }
    }

    #[test]
    fn settings_that_are_held_open_arent_taken_for_none() {
        use crate::prefs::Prefs;
        use std::os::windows::fs::OpenOptionsExt;
        let path = std::env::temp_dir().join(format!("kit-held-{}.json", std::process::id()));
        Prefs { stays: vec![App::Stash], ..Default::default() }.save(&path).unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        assert!(Prefs::load(&path).is_err());
        drop(held);
        assert_eq!(Prefs::load(&path).unwrap().stays, [App::Stash]);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn what_is_locked_opens_again_and_nothing_else_does() {
        let locked = Real.lock_with(b"", b"word").unwrap();
        assert!(locked.windows(4).all(|part| part != b"word"));
        assert_eq!(Real.unlock_with(b"", &locked).unwrap()[..], b"word"[..]);
        assert!(Real.unlock_with(b"", b"word").is_none());
        // Clips locks with a word of its own.
        assert!(Real.unlock_with(b"another", &locked).is_none());
    }

    #[test]
    fn only_what_fills_the_screen_is_a_game() {
        let _alone = WINDOWS.lock();
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let class: Vec<u16> = "Static\0".encode_utf16().collect();
        let (wide, high) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        for (style, wide, high, is) in [(WS_POPUP, wide, high, true), (WS_POPUP, wide, high - 48, false), (WS_OVERLAPPEDWINDOW, wide + 16, high + 16, false)] {
            let window = unsafe { CreateWindowExW(WS_EX_NOACTIVATE, class.as_ptr(), class.as_ptr(), style | WS_VISIBLE, 0, 0, wide, high, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null()) };
            assert!(!window.is_null());
            let (fills, out) = (fills(window), is_out(window));
            unsafe { ShowWindow(window, SW_HIDE) };
            let hidden = is_out(window) || super::fills(window);
            unsafe { SetWindowPos(window, std::ptr::null_mut(), -10_000, -10_000, 0, 0, SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOACTIVATE) };
            let away = is_out(window);
            unsafe { DestroyWindow(window) };
            assert_eq!((fills, out, hidden, away), (is, true, false, false), "{style:x}");
        }
    }

    /// One test's window would be what the other one looks for: they're all of the same program.
    static WINDOWS: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn swap_is_left_alone_until_it_says_that_its_free() {
        let _alone = WINDOWS.lock();
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        // Not beside the real one.
        if window(App::Swap).is_some() { return }
        assert!(!Real.in_use(App::Swap), "one that isn't running has nothing to lose");
        let class = wide("SwapTray");
        let about = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), lpszClassName: class.as_ptr(), ..unsafe { std::mem::zeroed() } };
        unsafe { RegisterClassW(&about) };
        let tray = unsafe { CreateWindowExW(0, class.as_ptr(), std::ptr::null(), WS_OVERLAPPED, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null()) };
        assert!(!tray.is_null() && Real.in_use(App::Swap));
        unsafe { SetPropW(tray, wide("Free").as_ptr(), std::ptr::without_provenance_mut(1)) };
        let free = Real.in_use(App::Swap);
        unsafe { RemovePropW(tray, wide("Free").as_ptr()) };
        let without = Real.in_use(App::Swap);
        unsafe { DestroyWindow(tray) };
        assert_eq!((!free, without), (true, true));
    }

    #[test]
    fn looking_around_changes_nothing_and_finds_places() {
        for (app, found) in Real.look(&HashMap::new()) { assert!(found.exe.is_file() && is_newer(&found.version, "0.0.0"), "{app:?} {found:?}") }
        let offers = Real.offers();
        assert_eq!((offers[0].kind, offers[1].kind), (Kind::Google, Kind::OneDrive));
        assert!(!offers.iter().any(|offer| offer.kind == Kind::Drive('C')));
        assert!(Real.free(&std::env::temp_dir().join("not there")).is_some());
        // One that's running is somebody's: it's left alone.
        if running(App::Snap).is_none() { assert_eq!(Real.stop(App::Snap, Some(Path::new("Snap.exe"))), Ok(None)) }
    }
}
