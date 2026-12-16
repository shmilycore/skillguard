//! Native GUI window — the double-click experience.
//!
//! A real window (title bar, icon from the exe, buttons), no terminal.
//! Same code path on Windows / macOS / Linux via egui+eframe; the heavy
//! lifting (scan, report, trust) reuses the library layer unchanged.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use eframe::egui::{self, Color32, RichText, Stroke};

use crate::models::{Focus, ScanResult, Severity, SkillKind};
use crate::plain::{Verdict, VerdictLevel};

// Brand palette — mirrors the app icon and the HTML report.
const ACCENT: Color32 = Color32::from_rgb(245, 166, 35); // amber gold
const BG: Color32 = Color32::from_rgb(22, 33, 62); // deep navy
const CARD: Color32 = Color32::from_rgb(30, 43, 77);
const MUTED: Color32 = Color32::from_rgb(150, 163, 190);
const OK: Color32 = Color32::from_rgb(80, 200, 120);
const WARN: Color32 = Color32::from_rgb(240, 200, 80);
const BAD: Color32 = Color32::from_rgb(235, 100, 90);

#[derive(Default)]
enum Phase {
    #[default]
    Idle,
    Scanning,
    Done(Box<Outcome>),
    Failed(String),
}

struct Outcome {
    report_path: PathBuf,
    result: ScanResult,
    verdict: Verdict,
    trusted_note: Option<String>,
}

#[derive(Default)]
struct App {
    target: String,
    security_only: bool,
    phase: Phase,
    rx: Option<mpsc::Receiver<Result<Outcome, String>>>,
    start_scan_now: bool,
}

pub fn run() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([560.0, 720.0])
            .with_min_inner_size([460.0, 560.0])
            .with_title("skillguard · Agent Skill 安全审计")
            .with_icon(egui::IconData {
                rgba: include_bytes!("../assets/skillguard-64.rgba").to_vec(),
                width: 64,
                height: 64,
            }),
        ..Default::default()
    };
    eframe::run_native(
        "skillguard",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            style(&cc.egui_ctx);
            let mut app = App {
                security_only: true,
                ..Default::default()
            };
            // Undocumented automation hooks (used for visual QA).
            if let Ok(t) = std::env::var("SKILLGUARD_GUI_TARGET") {
                app.target = t;
                if std::env::var("SKILLGUARD_GUI_AUTOSCAN").is_ok() {
                    app.start_scan_now = true;
                }
            }
            Box::new(app)
        }),
    )
}

// ---------------------------------------------------------------------------
// Fonts & theme
// ---------------------------------------------------------------------------

/// Load a system CJK font so Chinese text renders everywhere.
fn install_fonts(ctx: &egui::Context) {
    const CANDIDATES: &[&str] = &[
        // Windows (single-file fonts first — collections may not parse)
        "C:/Windows/Fonts/simhei.ttf",
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/simsun.ttc",
        "C:/Windows/Fonts/msyhl.ttc",
        // macOS
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/System/Library/Fonts/STHeiti Light.ttc",
        // Linux
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    for path in CANDIDATES {
        if let Ok(data) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts
                .font_data
                .insert("cjk".to_string(), egui::FontData::from_owned(data));
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .push("cjk".to_string());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("cjk".to_string());
            ctx.set_fonts(fonts);
            return;
        }
    }
}

fn style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.extreme_bg_color = CARD;
    visuals.selection.bg_fill = ACCENT;
    visuals.hyperlink_color = ACCENT;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    ctx.set_visuals(visuals);
}

// ---------------------------------------------------------------------------
// Scan plumbing (runs on a worker thread)
// ---------------------------------------------------------------------------

fn do_scan(spec: &str, focus: Focus) -> Result<Outcome, String> {
    let remote = if crate::cli::is_remote_spec(spec) {
        Some(crate::cli::clone_remote(spec)?)
    } else {
        None
    };
    let path_str = match &remote {
        Some(c) => c.dir.display().to_string(),
        None => spec.to_string(),
    };
    let target = Path::new(&path_str);
    if remote.is_none() && !target.exists() {
        return Err(format!("路径不存在：{spec}"));
    }

    let opts = crate::scanner::ScanOptions {
        focus,
        ..Default::default()
    };
    let mut result = crate::scanner::scan_path(target, &opts)?;
    if let Some(r) = &remote {
        result.target = spec.to_string();
        let prefix = r.dir.display().to_string();
        for skill in &mut result.skills {
            if skill.skill_path.starts_with(&prefix) {
                let rel = skill.skill_path[prefix.len()..]
                    .trim_start_matches(['\\', '/'])
                    .replace('\\', "/");
                skill.skill_path = if rel.is_empty() {
                    spec.to_string()
                } else {
                    format!("{spec}/{rel}")
                };
            }
        }
    }

    let html = crate::report::render(&result, "html", Some(false), None);
    let report_path = if remote.is_some() {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("skillguard-report.html")
    } else if target.is_dir() {
        target.join("skillguard-report.html")
    } else {
        target
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."))
            .join("skillguard-report.html")
    };
    std::fs::write(&report_path, html).map_err(|e| format!("无法写报告：{e}"))?;

    let all: Vec<crate::models::Finding> = result
        .skills
        .iter()
        .flat_map(|s| s.findings.iter().cloned())
        .collect();
    let verdict = Verdict::from_findings(&all);

    Ok(Outcome {
        report_path,
        result,
        verdict,
        trusted_note: None,
    })
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.start_scan_now && matches!(self.phase, Phase::Idle) {
            self.start_scan_now = false;
            self.start_scan(ctx.clone());
        }
        // Collect scan results from the worker.
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(Ok(outcome)) => {
                    self.phase = Phase::Done(Box::new(outcome));
                    self.rx = None;
                }
                Ok(Err(msg)) => {
                    self.phase = Phase::Failed(msg);
                    self.rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(120))
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.phase = Phase::Failed("扫描进程意外结束".to_string());
                    self.rx = None;
                }
            }
        }

        // Drag & drop.
        let dropped: Vec<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.as_ref().map(|p| p.display().to_string()))
                .collect()
        });
        if let Some(first) = dropped.into_iter().next() {
            self.target = first;
        }

        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                // Shield badge.
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                ui.painter().rect_filled(rect.shrink(1.0), 9.0, ACCENT);
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "⛨",
                    egui::FontId::proportional(19.0),
                    BG,
                );
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("SKILLGUARD")
                            .size(19.0)
                            .color(ACCENT)
                            .strong(),
                    );
                    ui.label(
                        RichText::new("Agent Skill 安全审计 · 密钥 / 危险命令 / 提示注入")
                            .size(11.5)
                            .color(MUTED),
                    );
                });
            });
            ui.add_space(8.0);
            ui.separator();
        });

        egui::TopBottomPanel::bottom("footer").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.label(
                    RichText::new(format!(
                        "skillguard {} · 报告自包含可离线打开",
                        crate::VERSION
                    ))
                    .size(11.0)
                    .color(MUTED),
                );
            });
            ui.add_space(6.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(12.0);

            // ---- target picker ----
            ui.label(RichText::new("扫描目标").size(13.0).color(MUTED));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut self.target)
                        .hint_text("拖入技能文件夹 / 技能文件，或粘贴 github:owner/repo")
                        .desired_width(f32::INFINITY),
                );
                if ui.button("浏览…").clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.target = dir.display().to_string();
                    }
                    let _ = edit;
                }
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new("也可以直接把文件夹或文件拖进这个窗口")
                    .size(11.5)
                    .color(MUTED),
            );
            ui.add_space(10.0);

            ui.checkbox(
                &mut self.security_only,
                RichText::new("只检查安全问题（推荐 · 隐藏风格/规范类提示）").size(13.0),
            );
            ui.add_space(10.0);

            let scanning = matches!(self.phase, Phase::Scanning);
            let can_scan = !self.target.trim().is_empty() && !scanning;
            let btn = egui::Button::new(
                RichText::new(if scanning {
                    "扫描中…"
                } else {
                    "▶  开始扫描"
                })
                .size(15.0)
                .strong(),
            )
            .min_size(egui::vec2(160.0, 40.0))
            .fill(if can_scan { ACCENT } else { CARD })
            .stroke(Stroke::new(1.0_f32, ACCENT));
            if ui.add_enabled(can_scan, btn).clicked() {
                self.start_scan(ctx.clone());
            }
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);

            // ---- status / result ----
            match &mut self.phase {
                Phase::Idle => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(28.0);
                        ui.label(RichText::new("拖入或填入一个技能").size(14.0).color(MUTED));
                        ui.add_space(4.0);
                        ui.label(RichText::new("点「开始扫描」").size(14.0).color(MUTED));
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("装技能之前扫一下 · 红绿灯告诉你能不能装")
                                .size(12.0)
                                .color(MUTED),
                        );
                    });
                }
                Phase::Scanning => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(format!("正在扫描 {} …", shorten(&self.target, 40)))
                                .size(13.5),
                        );
                    });
                }
                Phase::Failed(msg) => {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(66, 30, 32))
                        .rounding(10.0)
                        .inner_margin(14.0)
                        .show(ui, |ui| {
                            ui.label(RichText::new(format!("✗ {msg}")).size(13.5).color(BAD));
                        });
                }
                Phase::Done(outcome) => {
                    render_outcome(ui, outcome);
                }
            }
        });
    }
}

impl App {
    fn start_scan(&mut self, ctx: egui::Context) {
        let (tx, rx) = mpsc::channel();
        let spec = self.target.trim().to_string();
        let focus = if self.security_only {
            Focus::Security
        } else {
            Focus::All
        };
        std::thread::spawn(move || {
            let _ = tx.send(do_scan(&spec, focus));
            ctx.request_repaint();
        });
        self.rx = Some(rx);
        self.phase = Phase::Scanning;
    }
}

fn render_outcome(ui: &mut egui::Ui, outcome: &mut Outcome) {
    let level = outcome.verdict.level;
    let (bg, fg, icon) = match level {
        VerdictLevel::Green => (Color32::from_rgb(32, 66, 44), OK, "\u{1f7e2}"),
        VerdictLevel::Yellow => (Color32::from_rgb(72, 62, 26), WARN, "\u{1f7e1}"),
        VerdictLevel::Red => (Color32::from_rgb(74, 32, 28), BAD, "\u{1f534}"),
    };
    egui::Frame::none()
        .fill(bg)
        .rounding(12.0)
        .stroke(Stroke::new(1.0_f32, fg))
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.label(
                RichText::new(format!("{icon} {}", plain_headline(level)))
                    .size(17.0)
                    .color(fg)
                    .strong(),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "综合评分 {}/100  ·  等级 {}  ·  {} 个技能",
                    outcome.result.worst_score(),
                    outcome
                        .result
                        .skills
                        .iter()
                        .map(|s| s.grade.as_str())
                        .collect::<Vec<_>>()
                        .join("/"),
                    outcome.result.skills.len()
                ))
                .size(12.5)
                .color(MUTED),
            );
        });

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui
            .button(RichText::new("📄 打开 HTML 报告").size(13.0))
            .clicked()
        {
            crate::cli::open_in_browser(&outcome.report_path);
        }
        if ui
            .button(RichText::new("🛡 信任此技能（防变卦）").size(13.0))
            .clicked()
        {
            outcome.trusted_note = Some(trust(outcome));
        }
    });
    if let Some(note) = &outcome.trusted_note {
        ui.add_space(4.0);
        ui.label(RichText::new(note).size(12.0).color(OK));
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new(outcome.report_path.display().to_string())
            .size(11.0)
            .color(MUTED),
    );

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);

    // Findings, plain-language first.
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut any = false;
            for skill in &outcome.result.skills {
                if skill.findings.is_empty() {
                    continue;
                }
                any = true;
                ui.label(
                    RichText::new(format!(
                        "{}{}  ·  {}/100",
                        skill.skill_name,
                        if skill.kind == SkillKind::Standalone {
                            "（独立技能）"
                        } else {
                            ""
                        },
                        skill.score
                    ))
                    .size(13.5)
                    .strong(),
                );
                for f in &skill.findings {
                    let dot = match f.severity {
                        Severity::Critical | Severity::High => BAD,
                        Severity::Medium => WARN,
                        _ => MUTED,
                    };
                    let plain = crate::plain::explain(&f.rule_id, f.category);
                    let avail = ui.available_width().max(120.0);
                    let max_cells = ((avail / 24.0) * 2.0).max(12.0) as usize;
                    ui.horizontal_top(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 3.5, dot);
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            for line_text in wrap_cells(plain, max_cells) {
                                ui.label(RichText::new(line_text).size(12.5));
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(format!(
                                "{} · {}{}",
                                f.rule_id,
                                f.file,
                                f.line.map(|n| format!(":{n}")).unwrap_or_default()
                            ))
                            .size(10.5)
                            .color(MUTED),
                        );
                    });
                    ui.add_space(6.0);
                }
                ui.add_space(8.0);
            }
            if !any {
                ui.label(RichText::new("没有发现值得注意的问题").size(12.5).color(OK));
            }
        });
}

fn trust(outcome: &Outcome) -> String {
    let store = crate::trust::store_path();
    let mut entries = crate::trust::load(&store).unwrap_or_default();
    let now = crate::trust::now();
    let mut names = Vec::new();
    for skill in &outcome.result.skills {
        let mut fps: Vec<String> = skill
            .findings
            .iter()
            .filter(|f| f.category == crate::models::Category::Security)
            .map(crate::baseline::fingerprint)
            .collect();
        fps.sort();
        fps.dedup();
        let entry = crate::trust::TrustEntry {
            path: skill.skill_path.clone(),
            name: skill.skill_name.clone(),
            content_hash: crate::trust::content_hash(Path::new(&skill.skill_path)),
            sec_fingerprints: fps,
            trusted_at: now,
        };
        match entries.iter_mut().find(|e| e.path == entry.path) {
            Some(slot) => *slot = entry,
            None => entries.push(entry),
        }
        names.push(skill.skill_name.clone());
    }
    match crate::trust::save(&store, &entries) {
        Ok(()) => format!(
            "✓ 已信任 {}（今后运行 skillguard check 体检）",
            names.join("、")
        ),
        Err(e) => format!("✗ 记录失败：{e}"),
    }
}

fn plain_headline(level: VerdictLevel) -> &'static str {
    match level {
        VerdictLevel::Green => "没发现明显问题，可以安装",
        VerdictLevel::Yellow => "有可疑点，建议看看下方说明",
        VerdictLevel::Red => "发现密钥 / 注入语句，不建议安装",
    }
}

fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let head: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{head}…")
}

/// Manual CJK-aware wrapping: the Label::wrap path is unreliable inside
/// horizontal layouts on egui 0.27, so we break lines ourselves.
fn wrap_cells(s: &str, max_cells: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut w = 0usize;
    for ch in s.chars() {
        let cw = if (ch as u32) >= 0x2E80 { 2 } else { 1 };
        if w + cw > max_cells && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
            w = 0;
        }
        cur.push(ch);
        w += cw;
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}
