//! Native GUI window — the double-click experience.
//!
//! Design language: warm-paper magazine style (matches the HTML report's
//! serif editorial identity). Light mode is the default — paper white,
//! hairline borders, serif display headings, restrained amber accents; dark
//! mode is the warm-black counterpart. Fonts are embedded subsets of
//! Noto Sans SC (UI) + Noto Serif SC (display), with system CJK fonts as a
//! fallback for rare glyphs. One code path renders on Windows / macOS /
//! Linux; scanning, reports and the trust store reuse the library layer.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use eframe::egui::{
    self, pos2, Align2, Color32, FontId, Rect, RichText, Sense, Shape, Stroke, TextStyle, Vec2,
};

use crate::models::{Focus, ScanResult, Severity, SkillKind};
use crate::plain::{Verdict, VerdictLevel};

// ---------------------------------------------------------------------------
// Palette — warm paper (light) / warm ink (dark)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Palette {
    bg: Color32,
    surface: Color32,
    surface_in: Color32,
    hairline: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
    accent_hi: Color32,
    accent_deep: Color32,
    on_accent: Color32,
    green: Color32,
    red: Color32,
    shadow: Option<Color32>,
}

fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: Color32::from_rgb(24, 21, 18), // warm ink
            surface: Color32::from_rgb(33, 29, 25),
            surface_in: Color32::from_rgb(41, 36, 31),
            hairline: Color32::from_rgba_premultiplied(26, 26, 26, 26),
            text: Color32::from_rgb(231, 229, 228),
            muted: Color32::from_rgb(168, 162, 158),
            accent: Color32::from_rgb(245, 166, 35),
            accent_hi: Color32::from_rgb(255, 211, 122),
            accent_deep: Color32::from_rgb(196, 124, 18),
            on_accent: Color32::from_rgb(30, 22, 8),
            green: Color32::from_rgb(52, 211, 153),
            red: Color32::from_rgb(248, 113, 113),
            shadow: None,
        }
    } else {
        Palette {
            bg: Color32::from_rgb(250, 249, 246), // warm paper
            surface: Color32::from_rgb(255, 255, 255),
            surface_in: Color32::from_rgb(245, 244, 240),
            hairline: Color32::from_rgba_premultiplied(26, 25, 23, 26),
            text: Color32::from_rgb(28, 25, 23),
            muted: Color32::from_rgb(120, 113, 108),
            accent: Color32::from_rgb(217, 119, 6), // deep amber, readable on white
            accent_hi: Color32::from_rgb(245, 166, 35),
            accent_deep: Color32::from_rgb(146, 64, 6),
            on_accent: Color32::from_rgb(255, 251, 235),
            green: Color32::from_rgb(4, 120, 87),
            red: Color32::from_rgb(185, 28, 28),
            shadow: Some(Color32::from_rgba_premultiplied(28, 25, 23, 14)),
        }
    }
}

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
    dark: bool,
}

pub fn run() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([640.0, 800.0])
            .with_min_inner_size([540.0, 640.0])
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
            apply_visuals(&cc.egui_ctx, false);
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
            if std::env::var("SKILLGUARD_GUI_DARK").is_ok() {
                app.dark = true;
                apply_visuals(&cc.egui_ctx, true);
            }
            Box::new(app)
        }),
    )
}

// ---------------------------------------------------------------------------
// Fonts & theme
// ---------------------------------------------------------------------------

/// Embedded subset fonts: Noto Sans SC (UI) + Noto Serif SC (display
/// headings), with system CJK fonts appended as a fallback for rare glyphs.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "sans-reg".to_string(),
        egui::FontData::from_owned(
            include_bytes!("../assets/fonts/NotoSansSC-Regular.subset.otf").to_vec(),
        ),
    );
    fonts.font_data.insert(
        "serif".to_string(),
        egui::FontData::from_owned(
            include_bytes!("../assets/fonts/NotoSerifSC-SemiBold.subset.otf").to_vec(),
        ),
    );

    set_family(&mut fonts, egui::FontFamily::Proportional, &["sans-reg"]);
    set_family(&mut fonts, egui::FontFamily::Monospace, &["sans-reg"]);
    set_family(
        &mut fonts,
        egui::FontFamily::Name("serif".into()),
        &["serif"],
    );

    // System CJK fallbacks for glyphs outside the subset (paths, skill
    // names, anything rare).
    const FALLBACKS: &[&str] = &[
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/simhei.ttf",
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    ];
    let mut fb_index = 0usize;
    for path in FALLBACKS {
        if let Ok(data) = std::fs::read(path) {
            let name = format!("sys-cjk-{fb_index}");
            fb_index += 1;
            fonts
                .font_data
                .insert(name.clone(), egui::FontData::from_owned(data));
            push_family(&mut fonts, egui::FontFamily::Proportional, &name);
            push_family(&mut fonts, egui::FontFamily::Monospace, &name);
            push_family(&mut fonts, egui::FontFamily::Name("serif".into()), &name);
        }
    }
    ctx.set_fonts(fonts);
}

fn set_family(fonts: &mut egui::FontDefinitions, family: egui::FontFamily, names: &[&str]) {
    let list = fonts.families.entry(family).or_default();
    list.clear();
    for n in names {
        list.push((*n).to_string());
    }
}

fn push_family(fonts: &mut egui::FontDefinitions, family: egui::FontFamily, name: &str) {
    fonts
        .families
        .entry(family)
        .or_default()
        .push(name.to_string());
}

fn apply_visuals(ctx: &egui::Context, dark: bool) {
    let p = palette(dark);
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = p.bg;
    v.window_fill = p.bg;
    v.extreme_bg_color = p.surface;
    v.faint_bg_color = p.surface_in;
    v.selection.bg_fill = p.accent;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.hairline);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.hairline);
    v.widgets.inactive.bg_fill = p.surface_in;
    v.widgets.hovered.bg_fill = p.surface_in;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent_deep);
    ctx.set_visuals(v);
    // Register the custom serif text style (required before first use).
    ctx.style_mut(|s| {
        s.text_styles.insert(
            TextStyle::Name("serif".into()),
            FontId::new(16.0, egui::FontFamily::Name("serif".into())),
        );
    });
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

/// Magazine card: surface, hairline, soft shadow (light mode), rounded.
fn card(
    ui: &mut egui::Ui,
    p: &Palette,
    fill: Color32,
    shadow: bool,
    add: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let mut frame = egui::Frame::none()
        .fill(fill)
        .rounding(14.0)
        .stroke(Stroke::new(1.0_f32, p.hairline))
        .inner_margin(egui::Margin::same(18.0));
    if shadow {
        if let Some(col) = p.shadow {
            frame = frame.shadow(egui::epaint::Shadow {
                offset: Vec2::new(0.0, 3.0),
                blur: 8.0,
                spread: 0.0,
                color: col,
            });
        }
    }
    frame.show(ui, add).response
}

/// Hairline divider across the available width.
fn hairline(ui: &mut egui::Ui, p: &Palette) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, p.hairline);
}

/// Primary gold button — gradient fill, cream label, soft shadow.
fn gold_button(ui: &mut egui::Ui, p: &Palette, text: &str, enabled: bool) -> bool {
    let w = ui.available_width().min(420.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, 50.0), Sense::click());
    let painter = ui.painter().with_clip_rect(rect);
    if enabled {
        if let Some(col) = p.shadow {
            let shadow_rect = rect.translate(Vec2::new(0.0, 3.0));
            painter.rect_filled(shadow_rect, 12.0, col);
        }
        let (c1, c2) = if response.hovered() {
            (p.accent_hi, p.accent)
        } else {
            (p.accent, p.accent_deep)
        };
        gradient_rect(&painter, rect, c1, c2);
    } else {
        painter.rect_filled(rect, 12.0, p.surface_in);
        painter.rect_stroke(rect, 12.0, Stroke::new(1.0_f32, p.hairline));
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(15.0),
        if enabled { p.on_accent } else { p.muted },
    );
    response.clicked() && enabled
}

/// Quiet outline button with an explicit width.
fn ghost_button(ui: &mut egui::Ui, p: &Palette, text: &str, width: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 10.0, p.surface);
    painter.rect_stroke(
        rect,
        10.0,
        if response.hovered() {
            Stroke::new(1.0_f32, p.accent)
        } else {
            Stroke::new(1.0_f32, p.hairline)
        },
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(13.0),
        if response.hovered() {
            p.accent
        } else {
            p.muted
        },
    );
    response.clicked()
}

/// Paint a shield silhouette (the U+26E8 glyph is missing from the font
/// subsets, so we draw it).
fn paint_shield(
    painter: &egui::Painter,
    center: egui::Pos2,
    half_w: f32,
    half_h: f32,
    color: Color32,
) {
    let pts = vec![
        pos2(center.x - half_w, center.y - half_h),
        pos2(center.x + half_w, center.y - half_h),
        pos2(center.x + half_w, center.y + half_h * 0.35),
        pos2(center.x + half_w * 0.55, center.y + half_h * 0.82),
        pos2(center.x, center.y + half_h),
        pos2(center.x - half_w * 0.55, center.y + half_h * 0.82),
        pos2(center.x - half_w, center.y + half_h * 0.35),
    ];
    painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// Small gold shield badge (gradient rounded square + drawn shield).
fn shield_badge(ui: &mut egui::Ui, p: &Palette, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(size, size), Sense::hover());
    let painter = ui.painter();
    gradient_rect(painter, rect, p.accent_hi, p.accent_deep);
    painter.rect_stroke(
        rect,
        size * 0.28,
        Stroke::new(1.0_f32, Color32::from_rgba_premultiplied(255, 255, 255, 51)),
    );
    paint_shield(
        painter,
        rect.center(),
        size * 0.22,
        size * 0.27,
        p.on_accent,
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
        let p = palette(self.dark);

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

        // ---- header: pure typography, no boxes ----
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.add_space(20.0);
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                shield_badge(ui, &p, 30.0);
                ui.add_space(11.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("SKILLGUARD")
                                .text_style(TextStyle::Name("serif".into()))
                                .size(19.0)
                                .color(p.text),
                        );
                        ui.add_space(9.0);
                        ui.label(
                            RichText::new(format!("v{}", crate::VERSION))
                                .size(10.0)
                                .color(p.muted),
                        );
                    });
                    ui.label(
                        RichText::new("Agent Skill 安全审计 · 密钥 / 危险命令 / 提示注入")
                            .size(10.5)
                            .color(p.muted),
                    );
                });
                // theme toggle, right-aligned via layout
                // Theme toggle painted at an absolute position — layout
                // space after the wordmark row is unreliable here.
                let panel_rect = ui.max_rect();
                let btn = Rect::from_min_max(
                    pos2(panel_rect.right() - 86.0, panel_rect.top() + 22.0),
                    pos2(panel_rect.right() - 22.0, panel_rect.top() + 56.0),
                );
                let resp = ui.interact(btn, ui.next_auto_id(), Sense::click());
                let painter = ui.painter();
                painter.rect_filled(btn, 8.0, p.surface);
                painter.rect_stroke(
                    btn,
                    8.0,
                    Stroke::new(1.0_f32, if resp.hovered() { p.accent } else { p.hairline }),
                );
                painter.text(
                    btn.center(),
                    Align2::CENTER_CENTER,
                    if self.dark { "浅色" } else { "深色" },
                    FontId::proportional(12.0),
                    if resp.hovered() { p.accent } else { p.muted },
                );
                if resp.clicked() {
                    self.dark = !self.dark;
                    apply_visuals(ctx, self.dark);
                }
            });
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                hairline(ui, &p);
            });
            ui.add_space(4.0);
        });

        // ---- footer ----
        egui::TopBottomPanel::bottom("footer").show(ctx, |ui| {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                ui.label(
                    RichText::new("报告自包含，可离线打开与转发")
                        .size(10.0)
                        .color(p.muted),
                );
            });
            ui.add_space(10.0);
        });

        // ---- body ----
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(30.0);

            ui.label(RichText::new("扫描目标").size(11.0).color(p.muted));
            ui.add_space(9.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.target)
                    .hint_text("拖入技能文件夹，或粘贴 GitHub 地址")
                    .desired_width(f32::INFINITY)
                    .font(FontId::proportional(13.5)),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ghost_button(ui, &p, "浏览…", 88.0) {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.target = dir.display().to_string();
                    }
                }
                ui.add_space(8.0);
                ui.label(
                    RichText::new("支持拖放 · 远程仓库粘贴 github:owner/repo 即可")
                        .size(10.5)
                        .color(p.muted),
                );
            });

            ui.add_space(20.0);

            // options row — quiet, no card
            ui.horizontal(|ui| {
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::click());
                if response.clicked() {
                    self.security_only = !self.security_only;
                }
                let painter = ui.painter();
                if self.security_only {
                    gradient_rect(painter, rect, p.accent_hi, p.accent_deep);
                    painter.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        "✓",
                        FontId::proportional(11.0),
                        p.on_accent,
                    );
                } else {
                    painter.rect_filled(rect, 5.0, p.surface_in);
                    painter.rect_stroke(rect, 5.0, Stroke::new(1.0_f32, p.hairline));
                }
                ui.add_space(9.0);
                ui.label(
                    RichText::new("只检查安全问题（推荐）")
                        .size(13.0)
                        .color(p.text),
                );
                ui.add_space(7.0);
                ui.label(
                    RichText::new("隐藏风格 / 规范类提示")
                        .size(10.5)
                        .color(p.muted),
                );
            });

            ui.add_space(18.0);

            let scanning = matches!(self.phase, Phase::Scanning);
            let can_scan = !self.target.trim().is_empty() && !scanning;
            let text = if scanning {
                "扫描中…"
            } else {
                "开始扫描"
            };
            if gold_button(ui, &p, text, can_scan) {
                self.start_scan(ctx.clone());
            }

            ui.add_space(28.0);
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                hairline(ui, &p);
            });
            ui.add_space(20.0);

            // ---- status / result ----
            match &mut self.phase {
                Phase::Idle => {
                    // Magazine block: serif display heading, left-aligned.
                    ui.horizontal(|ui| {
                        ui.add_space(2.0);
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(48.0, 48.0), Sense::hover());
                        let painter = ui.painter();
                        painter.circle_filled(
                            rect.center(),
                            23.0,
                            Color32::from_rgba_premultiplied(217, 119, 6, 26),
                        );
                        paint_shield(painter, rect.center(), 9.0, 11.0, p.accent);
                        ui.add_space(16.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("装技能之前，先扫一下")
                                    .text_style(TextStyle::Name("serif".into()))
                                    .size(24.0)
                                    .color(p.text),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("红绿灯告诉你这个技能能不能装")
                                    .size(12.5)
                                    .color(p.muted),
                            );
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
                                .color(p.text),
                        );
                    });
                }
                Phase::Failed(msg) => {
                    card(ui, &p, p.surface, true, |ui| {
                        ui.label(
                            RichText::new(format!("扫描失败 · {msg}"))
                                .size(13.5)
                                .color(p.red),
                        );
                    });
                }
                Phase::Done(outcome) => {
                    render_outcome(ui, &p, outcome);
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

fn render_outcome(ui: &mut egui::Ui, p: &Palette, outcome: &mut Outcome) {
    let level = outcome.verdict.level;
    let (accent, headline) = match level {
        VerdictLevel::Green => (p.green, "没发现明显问题，可以安装"),
        VerdictLevel::Yellow => (p.accent, "有可疑点，建议看看下方说明"),
        VerdictLevel::Red => (p.red, "发现密钥 / 注入语句，不建议安装"),
    };

    // verdict card with a left accent bar
    let resp = card(ui, p, p.surface, true, |ui| {
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(headline)
                        .text_style(TextStyle::Name("serif".into()))
                        .size(20.0)
                        .color(accent),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{}", outcome.result.worst_score()))
                            .text_style(TextStyle::Name("serif".into()))
                            .size(30.0)
                            .color(p.text),
                    );
                    ui.label(RichText::new("/100").size(12.0).color(p.muted));
                    ui.add_space(14.0);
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
                        .color(p.muted),
                    );
                });
            });
        });
    });
    let r = resp.rect;
    let bar = Rect::from_min_max(
        pos2(r.left() + 0.5, r.top() + 8.0),
        pos2(r.left() + 4.5, r.bottom() - 8.0),
    );
    ui.painter().rect_filled(bar, 2.0, accent);

    ui.add_space(14.0);

    // actions
    ui.horizontal(|ui| {
        if ghost_button(ui, p, "打开报告", 104.0) {
            crate::cli::open_in_browser(&outcome.report_path);
        }
        ui.add_space(6.0);
        if ghost_button(ui, p, "信任此技能", 104.0) {
            outcome.trusted_note = Some(trust(outcome));
        }
        if let Some(note) = &outcome.trusted_note {
            ui.add_space(8.0);
            ui.label(RichText::new(note).size(11.0).color(p.green));
        }
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new(outcome.report_path.display().to_string())
            .size(10.0)
            .color(p.muted),
    );

    ui.add_space(16.0);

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
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&skill.skill_name).size(13.5).color(p.text));
                    if skill.kind == SkillKind::Standalone {
                        ui.label(RichText::new("独立技能").size(10.5).color(p.muted));
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!("{}/100", skill.score))
                            .size(11.0)
                            .color(p.muted),
                    );
                });
                ui.add_space(8.0);
                for f in &skill.findings {
                    let dot = match f.severity {
                        Severity::Critical | Severity::High => p.red,
                        Severity::Medium => p.accent,
                        _ => p.muted,
                    };
                    card(ui, p, p.surface_in, false, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_top(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 3.5, dot);
                            ui.add_space(7.0);
                            ui.vertical(|ui| {
                                let plain = crate::plain::explain(&f.rule_id, f.category);
                                let avail = ui.available_width().max(120.0);
                                let max_cells = ((avail / 24.0) * 2.0).max(12.0) as usize;
                                for line_text in wrap_cells(plain, max_cells) {
                                    ui.label(RichText::new(line_text).size(12.5).color(p.text));
                                }
                                ui.add_space(3.0);
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {}{}",
                                        f.rule_id,
                                        f.file,
                                        f.line.map(|n| format!(":{n}")).unwrap_or_default()
                                    ))
                                    .size(10.0)
                                    .color(p.muted),
                                );
                            });
                        });
                    });
                    ui.add_space(7.0);
                }
                ui.add_space(6.0);
            }
            if !any {
                ui.add_space(14.0);
                ui.label(
                    RichText::new("没有发现值得注意的问题")
                        .size(12.5)
                        .color(p.green),
                );
                ui.add_space(14.0);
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

/// Manual CJK-aware wrapping (Label::wrap is unreliable in tight layouts).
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
