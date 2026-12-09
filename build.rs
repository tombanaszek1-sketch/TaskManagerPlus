use std::path::Path;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(bundled_driver)");
    let driver = Path::new("third-party/PawnIO_setup.exe");
    println!("cargo::rerun-if-changed={}", driver.display());
    if driver.exists() {
        println!("cargo::rustc-cfg=bundled_driver");
    }

    // Release builds run elevated (per-process tracing, services, killing elevated processes);
    // debug builds run as the current user so they can be launched without a UAC prompt.
    // TMP_AS_INVOKER=1 builds a release binary that starts without UAC, for benchmarks.
    println!("cargo::rerun-if-env-changed=TMP_AS_INVOKER");
    let release = std::env::var("PROFILE").as_deref() == Ok("release");
    let level = if release && std::env::var_os("TMP_AS_INVOKER").is_none() { "requireAdministrator" } else { "asInvoker" };
    let manifest = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<assembly manifestVersion="1.0" xmlns="urn:schemas-microsoft-com:asm.v1">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges><requestedExecutionLevel level="{level}" uiAccess="false"/></requestedPrivileges></security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
</assembly>"#
    );
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/app.ico");
    res.set_manifest(&manifest);
    res.set("ProductName", "Task Manager+");
    res.set("FileDescription", "Task Manager+");
    res.set("LegalCopyright", "Copyright (c) 2026 Task Manager+ contributors");
    if let Err(e) = res.compile() {
        println!("cargo::warning=resource compile failed: {e}");
    }
}
