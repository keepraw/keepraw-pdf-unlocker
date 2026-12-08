#![windows_subsystem = "windows"]

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Sense, Stroke, Vec2};
use keepraw_pdf_unlocker::{default_output_path, unlock_pdf};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

const ACCENT: Color32 = Color32::from_rgb(37, 99, 235);
const SUCCESS: Color32 = Color32::from_rgb(22, 163, 74);
const DANGER: Color32 = Color32::from_rgb(220, 38, 38);

enum State {
    Waiting,
    Done,
    Failed(String),
}

struct Job {
    input: PathBuf,
    state: State,
}

#[derive(Default)]
struct App {
    jobs: Vec<Job>,
    output_dir: Option<PathBuf>,
    password: String,
    results: Option<Receiver<(usize, Result<(), String>)>>,
    remaining: usize,
}

impl App {
    fn running(&self) -> bool {
        self.results.is_some()
    }

    fn output_of(&self, job: &Job) -> PathBuf {
        default_output_path(&job.input, self.output_dir.as_deref())
    }

    fn add(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        for input in paths {
            let is_pdf = input
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"));
            if is_pdf && !self.jobs.iter().any(|job| job.input == input) {
                self.jobs.push(Job {
                    input,
                    state: State::Waiting,
                });
            }
        }
    }

    fn pick_files(&mut self) {
        let files = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .pick_files();
        self.add(files.unwrap_or_default());
    }

    fn pending(&self) -> usize {
        self.jobs
            .iter()
            .filter(|job| !matches!(job.state, State::Done))
            .count()
    }

    fn start(&mut self, ctx: &egui::Context) {
        let mut work: Vec<(usize, PathBuf, PathBuf)> = Vec::new();
        for index in 0..self.jobs.len() {
            if matches!(self.jobs[index].state, State::Done) {
                continue;
            }
            let output = self.output_of(&self.jobs[index]);
            if work.iter().any(|(_, _, other)| *other == output) {
                self.jobs[index].state = State::Failed("与列表中另一个文件的输出同名".into());
                continue;
            }
            work.push((index, self.jobs[index].input.clone(), output));
        }
        if work.is_empty() {
            return;
        }

        let overwrite = work.iter().any(|(_, _, output)| output.exists());
        if overwrite {
            let answer = rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title("确认覆盖")
                .set_description("部分输出文件已存在，是否覆盖？")
                .set_buttons(rfd::MessageButtons::YesNo)
                .show();
            if answer != rfd::MessageDialogResult::Yes {
                return;
            }
        }

        let (tx, rx) = mpsc::channel();
        let password = self.password.clone();
        let ctx = ctx.clone();
        self.remaining = work.len();
        self.results = Some(rx);
        thread::spawn(move || {
            for (index, input, output) in work {
                let result = unlock_pdf(&input, &output, Some(&password), overwrite)
                    .map_err(|err| err.to_string());
                if tx.send((index, result)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
    }

    fn collect_results(&mut self) {
        let Some(rx) = &self.results else { return };
        for (index, result) in rx.try_iter() {
            self.jobs[index].state = match result {
                Ok(()) => State::Done,
                Err(message) => State::Failed(message),
            };
            self.remaining -= 1;
        }
        if self.remaining == 0 {
            self.results = None;
        }
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        let running = self.running();
        ui.add_enabled_ui(!running, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.password)
                        .password(true)
                        .hint_text("打开密码（没有则留空）")
                        .desired_width(220.0)
                        .margin(Vec2::new(10.0, 8.0)),
                );

                let folder = match &self.output_dir {
                    Some(dir) => format!("保存到 {}", dir.display()),
                    None => "保存到原文件夹".to_owned(),
                };
                let link = ui
                    .link(folder)
                    .on_hover_text("点击选择文件夹，右键恢复为原文件夹");
                if link.clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.output_dir = Some(dir);
                    }
                } else if link.secondary_clicked() {
                    self.output_dir = None;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let pending = self.pending();
                    let label = if running {
                        format!(
                            "处理中 {}/{}",
                            self.jobs.len() - self.remaining,
                            self.jobs.len()
                        )
                    } else {
                        "解锁".to_owned()
                    };
                    let button =
                        egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
                            .fill(ACCENT)
                            .min_size(Vec2::new(120.0, 36.0));
                    if ui.add_enabled(pending > 0, button).clicked() {
                        self.start(ui.ctx());
                    }
                });
            });
        });
    }

    fn drop_zone(&mut self, ui: &mut egui::Ui, hovering: bool) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click());
        let visuals = ui.visuals();
        let active = hovering || response.hovered();
        let stroke = if active {
            Stroke::new(2.0, ACCENT)
        } else {
            Stroke::new(1.5, visuals.widgets.noninteractive.bg_stroke.color)
        };
        let fill = if active {
            ACCENT.gamma_multiply(0.08)
        } else {
            visuals.faint_bg_color
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(12),
            fill,
            stroke,
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center() - Vec2::new(0.0, 14.0),
            egui::Align2::CENTER_CENTER,
            "把 PDF 拖到这里",
            egui::FontId::proportional(20.0),
            visuals.strong_text_color(),
        );
        ui.painter().text(
            rect.center() + Vec2::new(0.0, 18.0),
            egui::Align2::CENTER_CENTER,
            "或点击选择文件",
            egui::FontId::proportional(14.0),
            visuals.weak_text_color(),
        );
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.pick_files();
        }
    }

    fn job_list(&mut self, ui: &mut egui::Ui) {
        let running = self.running();
        let mut remove = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (index, job) in self.jobs.iter().enumerate() {
                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let close =
                                    egui::Button::new(RichText::new("×").size(20.0)).frame(false);
                                if ui.add_enabled(!running, close).clicked() {
                                    remove = Some(index);
                                }
                                ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                    let name = job.input.file_name().unwrap_or_default();
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(name.to_string_lossy()).strong(),
                                        )
                                        .truncate(),
                                    );
                                    let (text, color) = match &job.state {
                                        State::Waiting => (
                                            job.input
                                                .parent()
                                                .unwrap_or(&job.input)
                                                .display()
                                                .to_string(),
                                            ui.visuals().weak_text_color(),
                                        ),
                                        State::Done => (
                                            format!("已解锁 → {}", self.output_of(job).display()),
                                            SUCCESS,
                                        ),
                                        State::Failed(message) => (message.clone(), DANGER),
                                    };
                                    ui.add(
                                        egui::Label::new(RichText::new(text).small().color(color))
                                            .truncate(),
                                    );
                                });
                            });
                        });
                    });
                ui.add_space(2.0);
            }
            ui.add_space(4.0);
            ui.add_enabled_ui(!running, |ui| {
                ui.horizontal(|ui| {
                    if ui.link("＋ 添加文件").clicked() {
                        self.pick_files();
                    }
                    if ui.link("清空").clicked() {
                        self.jobs.clear();
                    }
                });
            });
        });
        if let Some(index) = remove {
            self.jobs.remove(index);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.collect_results();

        let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
        let dropped = ui.input(|i| i.raw.dropped_files.clone());
        if !self.running() {
            self.add(dropped.iter().map(|file| file.path().to_path_buf()));
        }

        let margin = egui::Margin::symmetric(24, 16);
        let footer = egui::Frame::side_top_panel(ui.style()).inner_margin(margin);
        let body = egui::Frame::central_panel(ui.style()).inner_margin(margin);
        egui::Panel::bottom("footer")
            .frame(footer)
            .show(ui, |ui| self.footer(ui));
        egui::CentralPanel::default().frame(body).show(ui, |ui| {
            if self.jobs.is_empty() {
                self.drop_zone(ui, hovering);
            } else {
                self.job_list(ui);
            }
        });
    }
}

fn setup(ctx: &egui::Context) {
    // egui 自带字体没有中文，使用系统的微软雅黑
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\msyh.ttc") {
        let mut fonts = egui::FontDefinitions::default();
        fonts
            .font_data
            .insert("msyh".into(), egui::FontData::from_owned(bytes).into());
        for family in fonts.families.values_mut() {
            family.insert(0, "msyh".into());
        }
        ctx.set_fonts(fonts);
    }
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(12.0, 8.0);
        style.spacing.button_padding = Vec2::new(14.0, 8.0);
        for (text_style, font) in style.text_styles.iter_mut() {
            font.size = if *text_style == egui::TextStyle::Small {
                13.0
            } else {
                15.0
            };
        }
        style.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.35);
        style.visuals.hyperlink_color = ACCENT;
    });
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([640.0, 480.0])
            .with_min_inner_size([480.0, 320.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "Keepraw PDF Unlocker",
        options,
        Box::new(|cc| {
            setup(&cc.egui_ctx);
            Ok(Box::new(App::default()))
        }),
    )
}
