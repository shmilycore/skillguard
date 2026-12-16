//! Terminal UI for the double-click flow.
//!
//! One code path renders on every platform: Unicode box-drawing + ANSI
//! colours, styled after the app icon and the HTML report (navy + amber,
//! traffic-light semantics). Windows gets virtual-terminal processing
//! enabled first so the escape codes work in conhost too.

use std::io::Write;

// 16-colour ANSI — supported by conhost, Terminal.app, iTerm, gnome-terminal.
pub const RESET: &str = "\x1b[0m";
pub const BOLD: &str = "\x1b[1m";
pub const DIM: &str = "\x1b[2m";
pub const C_AMBER: &str = "\x1b[33m"; // brand accent (shield gold)
pub const C_CYAN: &str = "\x1b[36m";
pub const C_GREEN: &str = "\x1b[92m";
pub const C_YELLOW: &str = "\x1b[93m";
pub const C_RED: &str = "\x1b[91m";
pub const C_WHITE: &str = "\x1b[97m";

/// Fixed inner width for every panel: readable at 80 cols, safe at 100+.
pub const W: usize = 58;

/// Left margin, so the whole UI sits inset from the window edge.
pub const MARGIN: &str = "    ";

/// Enable ANSI escape processing on Windows consoles (no-op elsewhere).
pub fn init(out: &mut dyn Write) {
    #[cfg(windows)]
    {
        enable_vt();
    }
    // Clear screen + home cursor; harmless on dumb terminals.
    let _ = write!(out, "\x1b[2J\x1b[H");
}

#[cfg(windows)]
fn enable_vt() {
    use windows_sys::Win32::System::Console::{
        GetConsoleMode, GetStdHandle, SetConsoleMode, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
        STD_OUTPUT_HANDLE,
    };
    unsafe {
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut mode: u32 = 0;
        if GetConsoleMode(handle, &mut mode) != 0 {
            SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
        }
    }
}

/// Display width of a string in terminal cells (CJK counts as 2).
pub fn disp_width(s: &str) -> usize {
    s.chars()
        .map(|ch| {
            let c = ch as u32;
            let wide = (0x1100..=0x115F).contains(&c)
                || (0x2E80..=0xA4CF).contains(&c)
                || (0xAC00..=0xD7A3).contains(&c)
                || (0xF900..=0xFAFF).contains(&c)
                || (0xFE30..=0xFE4F).contains(&c)
                || (0xFF00..=0xFF60).contains(&c)
                || (0xFFE0..=0xFFE6).contains(&c)
                || (0x20000..=0x3FFFD).contains(&c);
            if wide {
                2
            } else {
                1
            }
        })
        .sum()
}

fn pad(line: &str) -> String {
    let w = disp_width(line);
    if w >= W {
        line.to_string()
    } else {
        format!("{line}{}", " ".repeat(W - w))
    }
}

/// A rounded panel containing `lines`, already colour-coded.
pub fn panel(lines: &[String]) -> String {
    let mut s = String::new();
    s.push_str(MARGIN);
    s.push_str(&format!("{C_AMBER}╭{}╮{RESET}\n", "─".repeat(W + 2)));
    for l in lines {
        s.push_str(MARGIN);
        s.push_str(&format!("{C_AMBER}│{RESET} {} {C_AMBER}│{RESET}\n", pad(l)));
    }
    s.push_str(MARGIN);
    s.push_str(&format!("{C_AMBER}╰{}╯{RESET}\n", "─".repeat(W + 2)));
    s
}

/// One-line message inside the margin (no panel).
pub fn line(s: &str) -> String {
    format!("{MARGIN}{s}{RESET}\n")
}

/// The brand header: shield + wordmark + tagline.
pub fn banner(version: &str) -> String {
    let mut s = String::new();
    s.push_str(&line(&format!(
        "{BOLD}{C_AMBER}  ⛨  S K I L L G U A R D{RESET}{DIM}  v{version}{RESET}"
    )));
    s.push_str(&line(&format!(
        "{C_AMBER}  ────────────────────────────────────────────────────{RESET}"
    )));
    s.push_str(&line(&format!(
        "{DIM}  Agent Skill 安全审计 · 密钥 / 危险命令 / 提示注入{RESET}"
    )));
    s
}

/// The input prompt card shown while waiting for a target.
pub fn prompt_card() -> String {
    panel(&[
        format!("{BOLD}{C_WHITE}  把技能文件夹或技能文件拖进这个窗口{RESET}"),
        "  然后按回车开始扫描".to_string(),
        String::new(),
        format!("  {C_CYAN}▸{RESET} 直接回车        扫描当前目录"),
        format!("  {C_CYAN}▸{RESET} 粘贴地址        {DIM}github:owner/repo 即可远程扫描{RESET}"),
        format!("  {C_CYAN}▸{RESET} {DIM}skillguard 自身的程序会自动跳过{RESET}"),
    ])
}

/// "Scanning…" status with a spinner frame.
pub fn scanning(frame: usize, target: &str) -> String {
    const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    let spin = FRAMES[frame % FRAMES.len()];
    let short = shorten(target, 42);
    line(&format!(
        "  {C_AMBER}{spin}{RESET} 正在扫描 {BOLD}{short}{RESET} …"
    ))
}

fn shorten(s: &str, max: usize) -> String {
    if disp_width(s) <= max {
        return s.to_string();
    }
    let mut out = String::new();
    let mut w = 0;
    for ch in s.chars() {
        let cw = disp_width(&ch.to_string());
        if w + cw > max - 1 {
            break;
        }
        out.push(ch);
        w += cw;
    }
    format!("{out}…")
}

/// Traffic-light result card: verdict + score + grade.
pub fn result_card(headline: &str, score: i32, grade: &str, red: bool, green: bool) -> String {
    let accent = if red {
        C_RED
    } else if green {
        C_GREEN
    } else {
        C_YELLOW
    };
    panel(&[
        format!("{BOLD}{accent}{headline}{RESET}"),
        String::new(),
        format!(
            "  综合评分 {BOLD}{score}{RESET}/100 {DIM}·{RESET} 等级 {BOLD}{accent}{grade}{RESET}"
        ),
    ])
}

/// Footer hint + wait-for-enter prompt.
pub fn footer_wait() -> String {
    let mut s = line(&format!(
        "{DIM}  ────────────────────────────────────────────────────{RESET}"
    ));
    s.push_str(&line(&format!(
        "  {DIM}按回车退出 · 报告已保存到上方路径{RESET}"
    )));
    s
}

// ---------------------------------------------------------------------------
// Rendering tests: width budget + a stripped preview artifact
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn strip_ansi(s: &str) -> String {
        let mut out = String::new();
        let mut chars = s.chars();
        while let Some(ch) = chars.next() {
            if ch == '\x1b' {
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            } else {
                out.push(ch);
            }
        }
        out
    }

    #[test]
    fn ui_lines_stay_within_width_budget() {
        let blocks = [
            banner("2.2.0-beta.1"),
            prompt_card(),
            scanning(3, "github:owner/repo"),
            result_card("🟢 没发现明显问题，可以安装", 100, "A", false, true),
            result_card(
                "🔴 发现密钥/注入语句/危险命令，不建议安装",
                0,
                "F",
                true,
                false,
            ),
            footer_wait(),
        ];
        for block in &blocks {
            for raw in block.lines() {
                let plain = strip_ansi(raw);
                let w = disp_width(&plain);
                assert!(
                    w <= W + MARGIN.len() + 4,
                    "line exceeds width budget ({w}): {plain:?}"
                );
            }
        }
    }

    #[test]
    fn ui_preview_artifact() {
        let mut all = String::new();
        all.push_str(&banner("2.2.0-beta.1"));
        all.push('\n');
        all.push_str(&prompt_card());
        all.push('\n');
        all.push_str(&scanning(3, "github:anthropics/skills"));
        all.push('\n');
        all.push_str(&result_card(
            "🟢 没发现明显问题，可以安装",
            100,
            "A",
            false,
            true,
        ));
        all.push('\n');
        all.push_str(&footer_wait());
        let stripped: String = all
            .lines()
            .map(|l| format!("{}\n", strip_ansi(l)))
            .collect();
        let preview = std::env::temp_dir().join("skillguard-tui-preview.txt");
        std::fs::write(&preview, stripped).unwrap();
    }
}
