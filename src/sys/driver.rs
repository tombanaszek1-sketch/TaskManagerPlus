//! Installs the bundled, unmodified PawnIO setup silently so CPU temperatures work without a separate download.

#[cfg(bundled_driver)]
const SETUP: &[u8] = include_bytes!("../../third-party/PawnIO_setup.exe");

pub fn bundled() -> bool {
    cfg!(bundled_driver)
}

/// Runs the bundled installer. Blocks for a few seconds; call it off the UI thread.
#[cfg(bundled_driver)]
pub fn install() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    if super::sensors::driver_installed() {
        return Ok(());
    }
    if !super::ffi::is_elevated() {
        return Err("Administrator rights are needed to install the sensor driver".into());
    }
    let dir = std::env::temp_dir().join(format!("TaskManagerPlus-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let setup = dir.join("PawnIO_setup.exe");
    std::fs::write(&setup, SETUP).map_err(|e| e.to_string())?;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let status = std::process::Command::new(&setup).args(["-install", "-silent"]).creation_flags(CREATE_NO_WINDOW).status();
    let _ = std::fs::remove_dir_all(&dir);
    status.map_err(|e| e.to_string())?;
    if super::sensors::driver_installed() { Ok(()) } else { Err("The sensor driver installer did not finish".into()) }
}

#[cfg(not(bundled_driver))]
pub fn install() -> Result<(), String> {
    Err("This build does not include the sensor driver".into())
}
