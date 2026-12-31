//! Whether a file was sent, as Windows says it for a folder like OneDrive's. This makes such a folder, in the temporary one, and takes it
//! away again. Wine doesn't have that part of Windows, and nothing is tried there.
#![cfg(windows)]

use kit::{machine::Machine, prefs::Kind, sent::Sent, win::Real};
use std::{ffi::c_void, fs, os::windows::ffi::OsStrExt, os::windows::io::AsRawHandle, path::Path, ptr::{null, null_mut}};
use windows_sys::{Win32::{Foundation::HANDLE, Storage::CloudFilters::*, System::LibraryLoader::{GetProcAddress, LoadLibraryW}}, core::HRESULT, w};

fn wide(path: &Path) -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() }

/// One of its functions, whose kind is said by where it goes.
macro_rules! part { ($name:literal) => { unsafe { std::mem::transmute(GetProcAddress(LoadLibraryW(w!("cldapi.dll")), $name.as_ptr().cast()).unwrap()) } } }

#[test]
fn onedrive_says_what_it_has_sent() {
    if unsafe { GetProcAddress(LoadLibraryW(w!("cldapi.dll")), c"CfRegisterSyncRoot".as_ptr().cast()) }.is_none() { return println!("Windows' part for this isn't here") }
    let register: unsafe extern "system" fn(*const u16, *const CF_SYNC_REGISTRATION, *const CF_SYNC_POLICIES, i32) -> HRESULT = part!(c"CfRegisterSyncRoot");
    let forget: unsafe extern "system" fn(*const u16) -> HRESULT = part!(c"CfUnregisterSyncRoot");
    let convert: unsafe extern "system" fn(HANDLE, *const c_void, u32, i32, *mut i64, *mut c_void) -> HRESULT = part!(c"CfConvertToPlaceholder");
    let set: unsafe extern "system" fn(HANDLE, i32, i32, *mut i64) -> HRESULT = part!(c"CfSetInSyncState");

    let home = std::env::temp_dir().join(format!("kit-cloud-{}", std::process::id()));
    let (root, other) = (home.join("One"), home.join("other.json"));
    fs::create_dir_all(root.join("Mixer")).unwrap();
    fs::write(&other, "{}").unwrap();
    let file = root.join("Mixer").join("mixer.json");
    let says = |path: &Path| Real.sent(Kind::OneDrive, path);

    fs::write(&file, "{\"a\":1}").unwrap();
    assert_eq!(says(&file), Sent::Unsure, "nobody looks after this folder yet");
    let policies = CF_SYNC_POLICIES { StructSize: size_of::<CF_SYNC_POLICIES>() as u32, Hydration: CF_HYDRATION_POLICY { Primary: CF_HYDRATION_POLICY_FULL, Modifier: 0 }, Population: CF_POPULATION_POLICY { Primary: CF_POPULATION_POLICY_ALWAYS_FULL, Modifier: 0 }, InSync: CF_INSYNC_POLICY_TRACK_ALL, HardLink: 0, PlaceholderManagement: 0 };
    let about = CF_SYNC_REGISTRATION { StructSize: size_of::<CF_SYNC_REGISTRATION>() as u32, ProviderName: w!("Kit's test"), ProviderVersion: w!("1"), SyncRootIdentity: null(), SyncRootIdentityLength: 0, FileIdentity: null(), FileIdentityLength: 0, ProviderId: windows_sys::core::GUID::from_u128(0x6b69_7420_7465_7374_0000_0000_0000_0001) };
    let done = unsafe { register(wide(&root).as_ptr(), &about, &policies, 0) };
    assert!(done >= 0, "{done:x}");

    let seen = std::panic::catch_unwind(|| {
        let with = |what: &dyn Fn(HANDLE) -> HRESULT| {
            let open = fs::OpenOptions::new().read(true).write(true).open(&file).unwrap();
            let done = what(open.as_raw_handle());
            assert!(done >= 0, "{done:x}");
        };
        assert_eq!(says(&file), Sent::No, "it's new");
        with(&|file| unsafe { convert(file, c"mine".as_ptr().cast(), 4, CF_CONVERT_FLAG_NONE, null_mut(), null_mut()) });
        assert_eq!(says(&file), Sent::No, "it's known, but wasn't sent");
        with(&|file| unsafe { set(file, CF_IN_SYNC_STATE_IN_SYNC, CF_SET_IN_SYNC_FLAG_NONE, null_mut()) });
        assert_eq!(says(&file), Sent::Yes);
        fs::write(&file, "{\"a\":2}").unwrap();
        assert_eq!(says(&file), Sent::No, "it changed since");
        assert_eq!((says(&other), says(&root.join("gone"))), (Sent::Unsure, Sent::Unsure));
    });
    let _ = unsafe { forget(wide(&root).as_ptr()) };
    let _ = fs::remove_dir_all(&home);
    if let Err(why) = seen { std::panic::resume_unwind(why) }
}

/// Google's drive says it beside each file. Windows' own disks can have the same beside one, so that this needs no Google.
#[test]
fn what_google_says_is_read_from_beside_the_file() {
    let file = std::env::temp_dir().join(format!("kit-beside-{}.json", std::process::id()));
    fs::write(&file, "{\"a\":1}").unwrap();
    let says = |words: &str| {
        let mut beside = file.clone().into_os_string();
        beside.push(":user.drive.itemprotostr");
        if fs::write(&beside, words).is_err() || fs::read_to_string(&beside).ok().as_deref() != Some(words) { return None }
        Some(Real.sent(Kind::Google, &file))
    };
    assert_eq!(Real.sent(Kind::Google, &file), Sent::Unsure, "it says nothing");
    let all = [says("id: \"local-7\"\nstable_id: 7\n"), says("id: \"1abc\"\nfile_size: 7\nmd5_checksum: \"00\"\nstable_id: 7\n"), says("id: \"1abc\"\nfile_size: 6\nmd5_checksum: \"00\"\nstable_id: 7\n")];
    let _ = fs::remove_file(&file);
    if all[0].is_none() { return println!("This disk has nothing beside its files") }
    assert_eq!(all, [Some(Sent::No), Some(Sent::Yes), Some(Sent::No)]);
    assert_eq!(Real.sent(Kind::Google, &file), Sent::Unsure, "it's gone");
}
