//! `--launch`: start the desktop app beside this command and wait until its
//! command-line listener answers a read-only probe. The caller then sends the
//! requested command once. Nothing here sends or repeats an edit.

use crate::transport::{self, Failure};
use serde_json::json;
use std::{
    env,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const READY_TIMEOUT: Duration = Duration::from_secs(45);
const POLL: Duration = Duration::from_millis(250);

/// How to start the app that owns this command.
#[derive(Debug, PartialEq)]
enum Target {
    /// A Mac app bundle, opened with Launch Services.
    Bundle(PathBuf),
    /// An executable started directly and left running.
    Executable(PathBuf),
}

fn target() -> Result<Target, String> {
    if let Some(path) = env::var_os("PODLIST_APP") {
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            return Err("PODLIST_APP must be an absolute path".into());
        }
        return Ok(classify(path));
    }
    let exe = env::current_exe()
        .and_then(|p| p.canonicalize())
        .map_err(|e| format!("Cannot locate this command ({e})"))?;
    sibling(&exe).ok_or_else(|| {
        format!(
            "Cannot find PodList beside {}. Open PodList yourself or set PODLIST_APP.",
            exe.display()
        )
    })
}

fn classify(path: PathBuf) -> Target {
    if path.extension().is_some_and(|e| e == "app") {
        Target::Bundle(path)
    } else {
        Target::Executable(path)
    }
}

/// The app beside `exe`: the enclosing Mac bundle, or else `podlist-gpui`
/// beside an installed `podlist`, or `podlist` beside a portable `podlist-cli`.
fn sibling(exe: &Path) -> Option<Target> {
    let dir = exe.parent()?;
    if dir.ends_with("Contents/MacOS") {
        let bundle = dir.parent()?.parent()?;
        if bundle.extension().is_some_and(|e| e == "app") {
            return Some(Target::Bundle(bundle.to_owned()));
        }
    }
    let app = if exe.file_stem()? == "podlist" {
        "podlist-gpui"
    } else {
        "podlist"
    };
    let path = dir.join(format!("{app}{}", env::consts::EXE_SUFFIX));
    path.is_file().then_some(Target::Executable(path))
}

fn start(target: &Target) -> Result<(), String> {
    match target {
        Target::Bundle(bundle) => {
            // -g leaves the current app in front.
            let status = Command::new("/usr/bin/open")
                .arg("-g")
                .arg(bundle)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .status()
                .map_err(|e| format!("Cannot open {} ({e})", bundle.display()))?;
            if !status.success() {
                return Err(format!("Cannot open {}", bundle.display()));
            }
        }
        Target::Executable(path) => {
            let mut command = Command::new(path);
            command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            detach(&mut command);
            command
                .spawn()
                .map_err(|e| format!("Cannot start {} ({e})", path.display()))?;
        }
    }
    Ok(())
}

/// Keep the app running after this command exits or the terminal sends Ctrl-C.
fn detach(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
}

/// Start PodList and wait until a read-only `now_playing` succeeds.
pub fn launch_and_wait() -> Result<(), String> {
    start(&target()?)?;
    let deadline = Instant::now() + READY_TIMEOUT;
    // Launching never turns the listener on, so the usual cause is the setting.
    let mut last = "Check that Enable Command-Line Tool is on in Settings > Automation.".to_owned();
    while Instant::now() < deadline {
        match transport::call("now_playing", json!({})) {
            Ok(_) => return Ok(()),
            // Read-only, so repeating the probe is safe while the app opens its Library.
            Err(Failure::Failed(message)) => last = message,
            Err(Failure::Unavailable(_)) => {}
        }
        thread::sleep(POLL);
    }
    Err(format!(
        "PodList did not answer within {} seconds. Nothing was sent. {last}",
        READY_TIMEOUT.as_secs()
    ))
}

/// Whether `failure` allows `--launch` to start PodList and send the command.
pub fn may_launch(failure: &Failure) -> bool {
    matches!(failure, Failure::Unavailable(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_app_beside_each_layout() {
        let root = env::temp_dir().join(format!("podlist-launch-{}", std::process::id()));
        let installed = root.join("installed");
        let portable = root.join("portable");
        let bundle = root.join("PodList.app/Contents/MacOS");
        for dir in [&installed, &portable, &bundle] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let exe = |name: &str| format!("{name}{}", env::consts::EXE_SUFFIX);
        std::fs::write(installed.join(exe("podlist-gpui")), "").unwrap();
        std::fs::write(portable.join(exe("podlist")), "").unwrap();
        assert_eq!(
            sibling(&installed.join(exe("podlist"))),
            Some(Target::Executable(installed.join(exe("podlist-gpui"))))
        );
        assert_eq!(
            sibling(&portable.join(exe("podlist-cli"))),
            Some(Target::Executable(portable.join(exe("podlist"))))
        );
        assert_eq!(
            sibling(&bundle.join("podlist-cli")),
            Some(Target::Bundle(root.join("PodList.app")))
        );
        // A portable command never starts itself.
        assert_eq!(sibling(&installed.join(exe("podlist-cli"))), None);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
