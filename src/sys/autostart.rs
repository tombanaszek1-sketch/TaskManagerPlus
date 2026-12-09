//! Start with Windows through a logon task, so the app starts elevated without a UAC prompt.

use std::os::windows::process::CommandExt;
use std::process::Command;

// Separate from v1's task while both versions are installed side by side.
const TASK: &str = "Task Manager+ (v2)";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn schtasks(args: &[&str]) -> bool {
    Command::new("schtasks.exe").args(args).creation_flags(CREATE_NO_WINDOW).output().is_ok_and(|o| o.status.success())
}

pub fn enabled() -> bool {
    schtasks(&["/Query", "/TN", TASK])
}

/// Creating a task with highest run level needs administrator rights.
pub fn set(on: bool, minimized: bool) -> bool {
    if !on {
        return schtasks(&["/Delete", "/F", "/TN", TASK]) || !enabled();
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    let action = format!("\"{}\"{}", exe.display(), if minimized { " --minimized" } else { "" });
    schtasks(&["/Create", "/F", "/TN", TASK, "/SC", "ONLOGON", "/RL", "HIGHEST", "/DELAY", "0000:15", "/TR", &action])
}
