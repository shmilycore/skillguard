fn main() {
    // Embed the application icon and version metadata on Windows so the exe
    // shows a real icon in Explorer / the taskbar and carries identifying
    // version info (a small trust signal for SmartScreen).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        if let Some(rc) = find_rc_exe() {
            // winresource reads RC_PATH when invoking the resource compiler.
            // Probing manually avoids its registry-based SDK lookup.
            std::env::set_var("RC_PATH", &rc);
            println!("cargo:warning=winresource: using RC_PATH={}", rc.display());
        }
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/skillguard.ico");
        res.set("ProductName", "skillguard");
        res.set(
            "FileDescription",
            "skillguard - Agent Skill security auditor",
        );
        res.set("LegalCopyright", "MIT License");
        res.set("OriginalFilename", "skillguard.exe");
        res.set("InternalName", "skillguard");
        if let Err(e) = res.compile() {
            // Do not fail the build on machines without rc.exe; the icon is
            // cosmetic and release CI always has the Windows SDK available.
            println!("cargo:warning=winresource: {e}");
        }
    }
}

/// Locate `rc.exe` from the Windows SDK without touching the registry.
fn find_rc_exe() -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var_os("RC_PATH") {
        return Some(std::path::PathBuf::from(p));
    }
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86") => "x86",
        _ => "x64",
    };
    let roots = [
        r"C:\Program Files (x86)\Windows Kits\10\bin",
        r"C:\Program Files\Windows Kits\10\bin",
    ];
    let mut best: Option<(String, std::path::PathBuf)> = None;
    for root in roots {
        let entries = match std::fs::read_dir(root) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("10.") {
                continue;
            }
            let candidate = entry.path().join(arch).join("rc.exe");
            if candidate.is_file() {
                let better = match &best {
                    Some((v, _)) => name > *v,
                    None => true,
                };
                if better {
                    best = Some((name, candidate));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}
