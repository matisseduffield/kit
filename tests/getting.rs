//! Getting and updating with the real code, on a PC where nothing matters: it starts programs and writes to the registry. It needs
//! docs/trial.py running and what that says in the environment.
#![cfg(all(windows, feature = "trial"))]

use kit::{apps::App, machine::{ELSEWHERE, Machine, Progress}, win::Real};
use std::{collections::HashMap, fs, path::PathBuf, sync::atomic::Ordering::Relaxed, time::Duration};

/// Says which version is the newest one now.
fn out(version: &str) { fs::write(std::env::var("TRIAL_LATEST").expect("docs/trial.py says where"), version).unwrap() }

#[test]
#[ignore = "only with docs/trial.py"]
fn an_app_is_got_and_updated_and_comes_back_if_the_new_one_is_no_good() {
    let (pc, app) = (Real, App::Charge);
    let folder = std::env::temp_dir().join(format!("kit-getting-{}", std::process::id()));
    let version = || pc.look(&HashMap::from([(app, folder.join("Charge").join("Charge.exe"))])).get(&app).map(|found| found.version.clone());
    let get = || {
        let progress = Progress::default();
        pc.get(app, &folder, &progress)
    };
    let stop = |exe: &PathBuf| pc.stop(app, exe);
    assert_eq!(version(), None, "it isn't there yet");

    // A first one: it's put there, and runs.
    out("0.4.0");
    let newest = pc.newest().unwrap();
    assert_eq!((newest.len(), newest[&app].version.as_str(), newest[&app].says.as_str()), (1, "0.4.0", "Knows more mice, Quicker to open"));
    let exe = get().unwrap();
    assert_eq!(exe, folder.join("Charge").join("Charge.exe"));
    pc.set_along(app, &exe, true).unwrap();
    assert_eq!(version().as_deref(), Some("0.4.0"));

    // A newer one takes its place while it runs, and the one from before stays beside it.
    out("0.4.1");
    assert_eq!(get().unwrap(), exe);
    assert_eq!(version().as_deref(), Some("0.4.0"), "the same program under another number");
    assert!(exe.with_file_name("Charge (previous).exe").exists());

    // One that never starts, and one that was changed on the way.
    let before = fs::read(&exe).unwrap();
    for (bad, why) in [("0.4.2", "didn’t start"), ("0.4.3", "damaged")] {
        out(bad);
        let said = get().unwrap_err();
        assert!(said.contains(why), "{said}");
        std::thread::sleep(Duration::from_secs(3));
        assert!(fs::read(&exe).unwrap() == before, "the one from before is back");
        assert_eq!(stop(&exe), Ok(true), "and runs");
        pc.open(&exe, true).unwrap();
        std::thread::sleep(Duration::from_secs(4));
    }

    // One that isn't running is put there and left alone.
    assert_eq!(stop(&exe), Ok(true));
    out("0.4.1");
    get().unwrap();
    assert_eq!(stop(&exe), Ok(false));

    // Nothing signed.
    out("0.0.0");
    assert_eq!(get().unwrap_err(), ELSEWHERE);
    assert!(pc.newest().unwrap().is_empty());
    let progress = Progress::default();
    progress.stop.store(true, Relaxed);
    out("0.4.0");
    assert_eq!(pc.get(app, &folder, &progress).unwrap_err(), "Stopped");
    pc.set_along(app, &exe, false).unwrap();
    let _ = fs::remove_dir_all(&folder);
}
