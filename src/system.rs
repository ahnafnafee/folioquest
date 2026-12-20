use anyhow::{Result, ensure};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};
/// The bridge asks for confirmation before it creates a public route.
pub fn open_tunnel() -> Result<()> {
    use anyhow::Context;
    let dir = std::env::current_exe()?
        .parent()
        .context("Missing app folder")?
        .join("Phone Library");
    #[cfg(debug_assertions)]
    let dir = if dir.exists() {
        dir
    } else {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bridge")
    };
    let script = dir.join("library.py");
    ensure!(
        script.is_file() && dir.join("opentunnel.mjs").is_file(),
        "Reinstall the Phone Library files."
    );
    let mut child = Command::new("pythonw.exe")
        .arg(&script)
        .arg("--opentunnel")
        .current_dir(dir)
        .spawn()
        .context("Install Python with Tk and put pythonw.exe on PATH.")?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
pub fn home() -> PathBuf {
    directories::BaseDirs::new()
        .expect("Windows profile")
        .data_local_dir()
        .join("FolioQuest")
}
pub fn store(path: &Path, v: &impl serde::Serialize) -> Result<()> {
    fs::create_dir_all(home())?;
    let mut f = tempfile::NamedTempFile::new_in(home())?;
    serde_json::to_writer(&mut f, v)?;
    f.flush()?;
    f.persist(path)?;
    Ok(())
}
pub fn load<T: serde::de::DeserializeOwned + Default>(p: &Path) -> T {
    fs::read(p)
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default()
}
fn shell(script: &str) -> Command {
    let mut cmd = Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into()))
            .join("System32/WindowsPowerShell/v1.0/powershell.exe"),
    );
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    cmd
}
pub fn ocr(image: &Path) -> Result<String> {
    let result = shell(include_str!("ocr.ps1"))
        .env("FOLIO_PAGE", image)
        .output()?;
    ensure!(
        result.status.success(),
        "Windows OCR unavailable. Check language packs and PowerShell. {}",
        crate::model::shorten(&String::from_utf8_lossy(&result.stderr), 140)
    );
    let text = String::from_utf8_lossy(&result.stdout).trim().to_owned();
    ensure!(
        !text.is_empty(),
        "No words recognized on this page. Use the source view."
    );
    Ok(text)
}
pub fn speak(text: String, speed: i32) -> Result<Child> {
    let mut p = shell(
        r#"$ErrorActionPreference='Stop'
 Add-Type -AssemblyName System.Speech
 [Console]::InputEncoding=[Text.Encoding]::UTF8
 $s=New-Object System.Speech.Synthesis.SpeechSynthesizer
 $s.Rate=[int]$env:FOLIO_RATE
 $s.Speak([Console]::In.ReadToEnd())
 $s.Dispose()"#,
    )
    .env("FOLIO_RATE", speed.to_string())
    .stdin(Stdio::piped())
    .spawn()?;
    let mut input = p.stdin.take().unwrap();
    std::thread::spawn(move || {
        let _ = input.write_all(text.as_bytes());
    });
    Ok(p)
}
