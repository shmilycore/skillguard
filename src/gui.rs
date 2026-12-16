//! Native GUI window — the double-click experience.
//!
//! Visual language: deep navy surfaces, amber-gold accent, generous
//! whitespace and rounded cards (Linear/Raycast-grade polish). One egui
//! code path renders on Windows / macOS / Linux; scanning, reports and the
//! trust store reuse the library layer unchanged.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use eframe::egui::{
    self, pos2, Align2, Color32, FontId, Rect, RichText, Sense, Shape, Stroke, Vec2,
};

use crate::models::{Focus, ScanResult, Severity, SkillKind};
use crate::plain::{Verdict, VerdictLevel};

// ---- palette (design spec: navy bg + amber gold accent) ----
const BG: Color32 = Color32::from_rgb(13, 20, 33); // #0D1421
const SURFACE: Color32 = Color32::from_rgb(23, 34, 47); // #17222F
const SURFACE_IN: Color32 = Color32::from_rgb(16, 26, 40); // #101A28
const HAIRLINE: Color32 = Color32::from_rgba_premultiplied(18, 18, 18, 18); // ~7% white
const TEXT: Color32 = Color32::from_rgb(226, 232, 240); // #E2E8F0
const MUTED: Color32 = Color32::from_rgb(120, 135, 158); // #78879E
const AMBER: Color32 = Color32::from_rgb(245, 166, 35); // #F5A623
const AMBER_HI: Color32 = Color32::from_rgb(255, 211, 122); // #FFD37A
const GREEN: Color32 = Color32::from_rgb(52, 211, 153); // #34D399
const RED: Color32 = Color32::from_rgb(248, 113, 113); // #F87171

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
            .with_inner_size([620.0, 780.0])
            .with_min_inner_size([520.0, 620.0])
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
        "C:/Windows/Fonts/simhei.ttf",
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/simsun.ttc",
        "C:/Windows/Fonts/msyhl.ttc",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/System/Library/Fonts/STHeiti Light.ttc",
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
    visuals.extreme_bg_color = SURFACE;
    visuals.faint_bg_color = SURFACE_IN;
    visuals.selection.bg_fill = AMBER;
    visuals.hyperlink_color = AMBER_HI;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, AMBER);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, AMBER_HI);
    ctx.set_visuals(visuals);
}

// ---------------------------------------------------------------------------
// Painter helpers
// ---------------------------------------------------------------------------

/// Vertical two-stop gradient (triangle mesh — egui fills are flat).
fn gradient_rect(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// A card: filled surface, hairline border, rounded corners.
fn card(ui: &mut egui::Ui, fill: Color32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(fill)
        .rounding(12.0)
        .stroke(Stroke::new(1.0_f32, HAIRLINE))
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, add);
}

/// Primary gold button, full remaining width (capped), dark label.
fn gold_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    let w = ui.available_width().min(360.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, 48.0), Sense::click());
    let painter = ui.painter().with_clip_rect(rect);
    if enabled {
        let base = if response.hovered() { AMBER_HI } else { AMBER };
        painter.rect_filled(rect, 10.0, base);
        let sheen = Rect::from_min_max(pos2(rect.left(), rect.center().y), rect.max);
        gradient_rect(
            &painter,
            sheen,
            Color32::from_rgba_unmultiplied(255, 255, 255, 22),
            Color32::from_rgba_unmultiplied(0, 0, 0, 34),
        );
    } else {
        painter.rect_filled(rect, 10.0, SURFACE);
    }
    let label = if enabled {
        Color32::from_rgb(28, 20, 6)
    } else {
        Color32::from_rgb(160, 172, 192)
    };
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(15.5),
        label,
    );
    response.clicked() && enabled
}

/// Secondary outline button.
fn ghost_button(ui: &mut egui::Ui, text: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(96.0, 38.0), Sense::click());
    let painter = ui.painter();
    let stroke = if response.hovered() {
        Stroke::new(1.0_f32, AMBER)
    } else {
        Stroke::new(1.0_f32, HAIRLINE)
    };
    painter.rect_filled(rect, 8.0, SURFACE_IN);
    painter.rect_stroke(rect, 8.0, stroke);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(13.0),
        if response.hovered() { AMBER_HI } else { MUTED },
    );
    response.clicked()
}

/// Gold shield badge (gradient rounded square + glyph).
fn shield_badge(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(size, size), Sense::hover());
    let painter = ui.painter();
    gradient_rect(painter, rect, AMBER_HI, Color32::from_rgb(196, 124, 18));
    painter.rect_stroke(
        rect,
        size * 0.22,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 60)),
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "⛨",
        FontId::proportional(size * 0.52),
        Color32::from_rgb(30, 22, 8),
    );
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

        // ---- header ----
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                shield_badge(ui, 42.0);
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("SKILLGUARD").size(21.0).color(TEXT).strong());
                        ui.add_space(8.0);
                        let pill = format!("v{}", crate::VERSION);
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(88.0, 18.0), Sense::hover());
                        ui.painter().rect_filled(
                            rect,
                            9.0,
                            Color32::from_rgba_unmultiplied(245, 166, 35, 28),
                        );
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            pill,
                            FontId::proportional(10.5),
                            AMBER_HI,
                        );
                    });
                    ui.label(
                        RichText::new("Agent Skill 安全审计 · 密钥 / 危险命令 / 提示注入")
                            .size(11.5)
                            .color(MUTED),
                    );
                });
            });
            ui.add_space(16.0);
        });

        // ---- footer ----
        egui::TopBottomPanel::bottom("footer").show(ctx, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.label(
                    RichText::new("报告自包含，可离线打开与转发")
                        .size(10.5)
                        .color(MUTED),
                );
            });
            ui.add_space(8.0);
        });

        // ---- body ----
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(4.0);

            // target card
            card(ui, SURFACE, |ui| {
                ui.label(RichText::new("扫描目标").size(12.0).color(MUTED).strong());
                ui.add_space(8.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.target)
                        .hint_text("拖入技能文件夹，或粘贴 GitHub 地址")
                        .desired_width(f32::INFINITY)
                        .font(FontId::proportional(13.5)),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ghost_button(ui, "浏览…") {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            self.target = dir.display().to_string();
                        }
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("支持拖放 · 也可以粘贴 GitHub 地址远程扫描")
                            .size(11.0)
                            .color(MUTED),
                    );
                });
            });

            ui.add_space(12.0);

            // options + scan button card
            card(ui, SURFACE, |ui| {
                ui.horizontal(|ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::click());
                    if response.clicked() {
                        self.security_only = !self.security_only;
                    }
                    let painter = ui.painter();
                    if self.security_only {
                        painter.rect_filled(rect, 5.0, AMBER);
                        painter.text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            "✓",
                            FontId::proportional(12.0),
                            Color32::from_rgb(28, 20, 6),
                        );
                    } else {
                        painter.rect_filled(rect, 5.0, SURFACE_IN);
                        painter.rect_stroke(rect, 5.0, Stroke::new(1.0_f32, HAIRLINE));
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("只检查安全问题（推荐）")
                            .size(13.0)
                            .color(TEXT),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("隐藏风格 / 规范类提示")
                            .size(11.0)
                            .color(MUTED),
                    );
                });
                ui.add_space(14.0);
                let scanning = matches!(self.phase, Phase::Scanning);
                let can_scan = !self.target.trim().is_empty() && !scanning;
                let text = if scanning {
                    "扫描中…"
                } else {
                    "开始扫描"
                };
                if gold_button(ui, text, can_scan) {
                    self.start_scan(ctx.clone());
                }
            });

            ui.add_space(14.0);

            // ---- status / result ----
            match &mut self.phase {
                Phase::Idle => {
                    ui.add_space(24.0);
                    card(ui, SURFACE_IN, |ui| {
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(48.0, 48.0), Sense::hover());
                            ui.painter().circle_filled(
                                rect.center(),
                                23.0,
                                Color32::from_rgba_unmultiplied(245, 166, 35, 22),
                            );
                            ui.painter().text(
                                rect.center(),
                                Align2::CENTER_CENTER,
                                "⛨",
                                FontId::proportional(22.0),
                                AMBER,
                            );
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("装技能之前，先扫一下").size(15.0).color(TEXT),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("红绿灯告诉你这个技能能不能装")
                                        .size(12.0)
                                        .color(MUTED),
                                );
                            });
                        });
                    });
                }
                Phase::Scanning => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(format!("正在扫描 {} …", shorten(&self.target, 40)))
                                .size(13.5)
                                .color(TEXT),
                        );
                    });
                }
                Phase::Failed(msg) => {
                    card(ui, Color32::from_rgb(58, 26, 28), |ui| {
                        ui.label(
                            RichText::new(format!("扫描失败 · {msg}"))
                                .size(13.5)
                                .color(RED),
                        );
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
    let (accent, headline) = match level {
        VerdictLevel::Green => (GREEN, "没发现明显问题，可以安装"),
        VerdictLevel::Yellow => (AMBER, "有可疑点，建议看看下方说明"),
        VerdictLevel::Red => (RED, "发现密钥 / 注入语句，不建议安装"),
    };

    // verdict card: colored ring icon + headline + big score
    card(ui, SURFACE, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 15.0, accent);
            ui.painter().circle_filled(rect.center(), 7.5, SURFACE);
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(headline).size(17.0).color(accent).strong());
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{}", outcome.result.worst_score()))
                            .size(26.0)
                            .color(TEXT)
                            .strong(),
                    );
                    ui.label(RichText::new("/100").size(12.0).color(MUTED));
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(format!(
                            "{} 个技能 · 等级 {}",
                            outcome.result.skills.len(),
                            outcome
                                .result
                                .skills
                                .iter()
                                .map(|s| s.grade.as_str())
                                .collect::<Vec<_>>()
                                .join("/")
                        ))
                        .size(11.5)
                        .color(MUTED),
                    );
                });
            });
        });
    });

    ui.add_space(12.0);

    // action row
    ui.horizontal(|ui| {
        if ghost_button(ui, "打开报告") {
            crate::cli::open_in_browser(&outcome.report_path);
        }
        ui.add_space(6.0);
        if ghost_button(ui, "信任此技能") {
            outcome.trusted_note = Some(trust(outcome));
        }
        if let Some(note) = &outcome.trusted_note {
            ui.add_space(8.0);
            ui.label(RichText::new(note).size(11.5).color(GREEN));
        }
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new(outcome.report_path.display().to_string())
            .size(10.5)
            .color(MUTED),
    );

    ui.add_space(12.0);

    // findings
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut any = false;
            for skill in &outcome.result.skills {
                if skill.findings.is_empty() {
                    continue;
                }
                any = true;
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&skill.skill_name)
                            .size(14.0)
                            .color(TEXT)
                            .strong(),
                    );
                    if skill.kind == SkillKind::Standalone {
                        ui.label(RichText::new("独立技能").size(10.5).color(MUTED));
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!("{}/100", skill.score))
                            .size(11.5)
                            .color(MUTED),
                    );
                });
                ui.add_space(8.0);
                for f in &skill.findings {
                    let dot = match f.severity {
                        Severity::Critical | Severity::High => RED,
                        Severity::Medium => AMBER,
                        _ => MUTED,
                    };
                    card(ui, SURFACE_IN, |ui| {
                        ui.horizontal_top(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 3.5, dot);
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                let plain = crate::plain::explain(&f.rule_id, f.category);
                                let avail = ui.available_width().max(120.0);
                                let max_cells = ((avail / 24.0) * 2.0).max(12.0) as usize;
                                for line_text in wrap_cells(plain, max_cells) {
                                    ui.label(RichText::new(line_text).size(12.5).color(TEXT));
                                }
                                ui.add_space(3.0);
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
                        });
                    });
                    ui.add_space(6.0);
                }
                ui.add_space(6.0);
            }
            if !any {
                ui.vertical_centered(|ui| {
                    ui.add_space(18.0);
                    ui.label(
                        RichText::new("没有发现值得注意的问题")
                            .size(13.0)
                            .color(GREEN),
                    );
                    ui.add_space(18.0);
                });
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

fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let head: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{head}…")
}
