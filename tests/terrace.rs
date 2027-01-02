//! Terrace's own program, got, put in place and taken away with the real code. Only on a PC where nothing matters: it changes the
//! taskbar and the registry. It needs docs/terrace.py running and what that says in the environment.
#![cfg(all(windows, feature = "trial"))]

use kit::{machine::{Machine, Progress}, smooth, win::Real};
use std::{fs, path::{Path, PathBuf}, sync::atomic::{AtomicBool, Ordering::Relaxed}, time::Duration};
use windows_sys::Win32::UI::WindowsAndMessaging::{BM_CLICK, FindWindowW, GetDlgItem, IDCANCEL, IDNO, IDOK, IDYES, IsWindowVisible, PostMessageW};

fn local() -> PathBuf { PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()) }

/// Takes Terrace away while its questions are answered: the first one like this, a later one, about its settings, with No, and
/// what has an OK alone with that. Terrace asks about its settings only if it has some.
fn removing(home: &Path, first: i32) -> Result<bool, String> {
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let over = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut last = 0;
            while !over.load(Relaxed) {
                std::thread::sleep(Duration::from_millis(100));
                let window = unsafe { FindWindowW(wide("#32770").as_ptr(), wide("Terrace").as_ptr()) };
                if window.is_null() || window as usize == last { continue }
                std::thread::sleep(Duration::from_millis(300));
                // An OK alone has the number of Cancel in Windows, and its own under Wine.
                let with = if last == 0 { first } else { IDNO };
                let button = [with, IDOK, IDCANCEL].into_iter().map(|id| unsafe { GetDlgItem(window, id) }).find(|on| unsafe { IsWindowVisible(*on) } != 0);
                let Some(button) = button else { continue };
                unsafe { PostMessageW(button, BM_CLICK, 0, 0) };
                last = window as usize;
            }
        });
        let said = Real.remove_smooth(home);
        over.store(true, Relaxed);
        said
    })
}

#[test]
#[ignore = "only with docs/terrace.py"]
fn terrace_comes_as_it_was_published_and_goes_again() {
    let pc = Real;
    assert!(pc.takes_smooth());
    assert_eq!(pc.smooth(), None, "it isn't there yet");
    let get = || pc.get_smooth(&Progress::default());
    let says = |what: &str| fs::write(std::env::var("TRIAL_TERRACE").unwrap(), what).unwrap();
    let home = smooth::home(&pc.usual());

    // Changed on the way, not there, and stopped.
    for (what, why) in [("changed", "damaged"), ("gone", "GitHub said no")] {
        says(what);
        let said = get().unwrap_err();
        assert!(said.contains(why), "{said}");
    }
    says("fine");
    let progress = Progress::default();
    progress.stop.store(true, Relaxed);
    assert_eq!(pc.get_smooth(&progress).unwrap_err(), "Stopped");
    assert!(!home.exists() && pc.smooth().is_none());

    assert_eq!(get().unwrap(), home);
    let found = pc.smooth().unwrap();
    assert_eq!((found.exe.as_path(), found.version.as_str(), found.along), (home.as_path(), smooth::version().as_str(), false));
    assert_eq!(fs::metadata(&home).unwrap().len(), smooth::SIZE);
    let left: Vec<_> = fs::read_dir(local().join("terrace").join("update")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    assert!(left.is_empty(), "{left:?}");

    // The switch is the one that Terrace has itself.
    pc.set_smooth_along(&home, true).unwrap();
    assert!(pc.smooth().unwrap().along);
    pc.set_smooth_along(&home, false).unwrap();
    assert!(!pc.smooth().unwrap().along);

    // With one there nothing's got.
    let when = || fs::metadata(&home).unwrap().modified().unwrap();
    let put = when();
    says("gone");
    assert_eq!(get().unwrap(), home);
    assert_eq!(when(), put);

    // Someone's own copy isn't taken away.
    assert!(pc.remove_smooth(Path::new("C:\\somewhere\\terrace.exe")).is_err());

    assert_eq!(removing(&home, IDNO), Ok(false));
    assert!(pc.smooth().is_some());
    assert_eq!(removing(&home, IDYES), Ok(true));
    assert!(!home.exists() && pc.smooth().is_none());
}
