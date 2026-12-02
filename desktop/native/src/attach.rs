//! Attaching pictures and files: the system's file chooser, files dropped on the window, and a picture from the clipboard.
use std::path::{Path, PathBuf};
use std::process::Command;

fn cache_dir() -> PathBuf { let d = hearth_relay::util::home().join(".cache/hearth-native/attached"); let _ = std::fs::create_dir_all(&d); d }

/// Asks the system for files. Empty when you cancel (or when no chooser is installed).
pub fn pick_files() -> Vec<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let split = |o: std::process::Output, sep: char| -> Vec<PathBuf> { if !o.status.success() { return vec![]; } String::from_utf8_lossy(&o.stdout).split(sep).map(|l| l.trim()).filter(|l| !l.is_empty()).map(PathBuf::from).collect() };
        if let Ok(o) = Command::new("zenity").args(["--file-selection", "--multiple", "--separator=|", "--title=Attach files"]).output() { return split(o, '|'); }
        if let Ok(o) = Command::new("kdialog").args(["--getopenfilename", &hearth_relay::util::home().to_string_lossy(), "*", "--multiple", "--separate-output", "--title", "Attach files"]).output() { return split(o, '\n'); }
        vec![]
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let ps = "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.OpenFileDialog; $f.Multiselect = $true; if ($f.ShowDialog() -eq 'OK') { $f.FileNames -join '|' }";
        Command::new("powershell").args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", ps]).creation_flags(0x0800_0000).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().split('|').filter(|x| !x.is_empty()).map(PathBuf::from).collect()).unwrap_or_default()
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("osascript").args(["-e", "set fs to choose file with multiple selections allowed\nset out to \"\"\nrepeat with f in fs\nset out to out & POSIX path of f & \"|\"\nend repeat\nreturn out"]).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().split('|').filter(|x| !x.is_empty()).map(PathBuf::from).collect()).unwrap_or_default()
    }
}

/// A picture on the clipboard, saved as a file (None when the clipboard holds no picture).
pub fn clipboard_image() -> Option<PathBuf> {
    let file = cache_dir().join(format!("pasted-{}.png", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    #[cfg(target_os = "linux")]
    {
        let want = ["image/png", "image/jpeg", "image/bmp", "image/webp"];
        if let Ok(o) = Command::new("wl-paste").arg("--list-types").output() { let types = String::from_utf8_lossy(&o.stdout).to_string();
            if let Some(ty) = want.iter().find(|w| types.lines().any(|l| l.trim() == **w)) { if let Ok(img) = Command::new("wl-paste").args(["--type", ty]).output() { if img.status.success() && img.stdout.len() > 100 { let ext = ty.rsplit('/').next().unwrap_or("png"); let f = file.with_extension(ext); if std::fs::write(&f, &img.stdout).is_ok() { return Some(f); } } } } }
        if let Ok(o) = Command::new("xclip").args(["-selection", "clipboard", "-t", "TARGETS", "-o"]).output() { let types = String::from_utf8_lossy(&o.stdout).to_string();
            if types.lines().any(|l| l.trim() == "image/png") { if let Ok(img) = Command::new("xclip").args(["-selection", "clipboard", "-t", "image/png", "-o"]).output() { if img.status.success() && img.stdout.len() > 100 && std::fs::write(&file, &img.stdout).is_ok() { return Some(file); } } } }
        None
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let ps = format!("Add-Type -AssemblyName System.Windows.Forms; $i = [System.Windows.Forms.Clipboard]::GetImage(); if ($i) {{ $i.Save('{}', [System.Drawing.Imaging.ImageFormat]::Png); 'ok' }}", file.display());
        let o = Command::new("powershell").args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps]).creation_flags(0x0800_0000).output().ok()?;
        if String::from_utf8_lossy(&o.stdout).contains("ok") && file.exists() { Some(file) } else { None }
    }
    #[cfg(target_os = "macos")]
    { let _ = &file; None }
}

/// The file as Claude should see it: a path without spaces (a copy is made when the name has any).
pub fn usable_path(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if !s.chars().any(|c| c.is_whitespace()) { return p.to_path_buf(); }
    let name: String = p.file_name().map(|n| n.to_string_lossy().chars().map(|c| if c.is_whitespace() { '_' } else { c }).collect()).unwrap_or_else(|| "file".into());
    let dst = cache_dir().join(format!("{}-{}", chrono::Local::now().format("%H%M%S"), name));
    if std::fs::copy(p, &dst).is_ok() { dst } else { p.to_path_buf() }
}
pub fn is_image(p: &str) -> bool { let l = p.to_lowercase(); [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp"].iter().any(|e| l.ends_with(e)) }
