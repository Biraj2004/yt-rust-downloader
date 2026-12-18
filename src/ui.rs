use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    path::PathBuf,
    sync::{atomic::Ordering, mpsc},
    thread,
};

use eframe::egui::{
    self, Align, Button, Color32, Context, Frame, Layout, Margin, RichText, Stroke, TextEdit, Ui,
};

use crate::{
    dialog,
    download::{Download, Progress},
    request::{Media, Naming, Quality, Request, Source},
    settings::Settings,
    tools::{Kind, Tools},
};

const BACK: Color32 = Color32::from_rgb(19, 19, 25);
const PANEL: Color32 = Color32::from_rgb(27, 27, 36);
const FIELD: Color32 = Color32::from_rgb(32, 32, 43);
const EDGE: Color32 = Color32::from_rgb(48, 47, 62);
const TEXT: Color32 = Color32::from_rgb(243, 240, 250);
const SUB: Color32 = Color32::from_rgb(167, 165, 184);
const ACCENT: Color32 = Color32::from_rgb(190, 166, 255);
const GREEN: Color32 = Color32::from_rgb(144, 218, 181);
const RED: Color32 = Color32::from_rgb(251, 158, 169);

type ToolScan = mpsc::Receiver<Tools>;
type Picker = (
    Option<Kind>,
    mpsc::Receiver<std::io::Result<Option<PathBuf>>>,
);

pub struct App {
    owner: isize,
    icon: egui::TextureHandle,
    settings: Settings,
    tools: Tools,
    scan: Option<ToolScan>,
    picker: Option<Picker>,
    download: Option<Download>,
    show_tools: bool,
    media: Media,
    playlist: bool,
    link: String,
    message: String,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, bitmap: &egui::ColorImage) -> Self {
        let owner = cc
            .window_handle()
            .ok()
            .and_then(|handle| match handle.as_raw() {
                RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
                _ => None,
            })
            .unwrap_or_default();
        let ctx = &cc.egui_ctx;
        let icon = ctx.load_texture("app-icon", bitmap.clone(), egui::TextureOptions::LINEAR);
        let mut style = (*ctx.style()).clone();
        style.animation_time = 0.14;
        style.spacing.item_spacing = egui::vec2(10.0, 7.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.interact_size.y = 31.0;
        style.visuals = egui::Visuals::dark();
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.extreme_bg_color = FIELD;
        style.visuals.panel_fill = BACK;
        style.visuals.window_fill = PANEL;
        style.visuals.selection.bg_fill = Color32::from_rgb(96, 72, 151);
        style.visuals.selection.stroke = Stroke::new(1.0_f32, TEXT);
        style.visuals.widgets.inactive.weak_bg_fill = FIELD;
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, EDGE);
        style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(51, 47, 68);
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.68));
        style.visuals.widgets.active.weak_bg_fill = Color32::from_rgb(63, 53, 82);
        style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
        style.visuals.widgets.open.weak_bg_fill = FIELD;
        style.visuals.widgets.noninteractive.fg_stroke.color = SUB;
        for (name, size) in [
            (egui::TextStyle::Body, 15.0),
            (egui::TextStyle::Button, 14.0),
            (egui::TextStyle::Small, 13.0),
        ] {
            style
                .text_styles
                .insert(name, egui::FontId::proportional(size));
        }
        ctx.set_style(style);
        let mut app = Self {
            owner,
            icon,
            settings: Settings::load(),
            tools: Tools::default(),
            scan: None,
            picker: None,
            download: None,
            show_tools: false,
            media: Media::Music,
            playlist: false,
            link: String::new(),
            message: String::new(),
        };
        app.check_tools(ctx);
        app
    }

    fn check_tools(&mut self, ctx: &Context) {
        let settings = self.settings.tools.clone();
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(Tools::detect(&settings));
            ctx.request_repaint();
        });
        self.scan = Some(rx);
    }

    fn choose(&mut self, ctx: &Context, kind: Option<Kind>) {
        let (tx, rx) = mpsc::channel();
        let owner = self.owner;
        let initial = match kind {
            None => self.settings.destination.clone(),
            Some(kind) => self
                .tools
                .get(kind)
                .and_then(|tool| tool.path.parent())
                .map(std::path::Path::to_owned)
                .unwrap_or_default(),
        };
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(dialog::pick(owner, kind.is_none(), &initial));
            ctx.request_repaint();
        });
        self.picker = Some((kind, rx));
    }

    fn save(&mut self) {
        if let Err(error) = self.settings.save() {
            self.message = format!("Could not save preferences. {error}");
        }
    }

    fn poll(&mut self, ctx: &Context) {
        if let Some(rx) = &self.scan {
            match rx.try_recv() {
                Ok(tools) => {
                    self.show_tools |= !tools.ready();
                    self.tools = tools;
                    self.scan = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.scan = None;
                    self.message =
                        "Tool detection stopped unexpectedly. Run the check again.".into();
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some((kind, rx)) = &self.picker {
            let kind = *kind;
            let result = match rx.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Err(std::io::Error::other("The folder or file picker stopped."))
                }
            };
            self.picker = None;
            match (kind, result) {
                (Some(kind), Ok(Some(file))) => {
                    if file
                        .file_name()
                        .is_some_and(|name| name.eq_ignore_ascii_case(kind.executable()))
                    {
                        self.settings.tools.set(kind, Some(file));
                        self.save();
                        self.check_tools(ctx);
                    } else {
                        self.message = format!("Choose the {} executable.", kind.executable());
                    }
                }
                (None, Ok(Some(path))) => {
                    self.settings.destination = path;
                    self.save();
                }
                (_, Err(error)) => self.message = error.to_string(),
                (_, Ok(None)) => {}
            }
        }
    }

    fn busy(&self) -> bool {
        self.download
            .as_ref()
            .is_some_and(|task| !task.snapshot().finished)
    }

    fn start(&mut self, ctx: &Context) {
        if !self.settings.destination.is_dir() {
            self.message = "Choose an existing destination folder first.".into();
            return;
        }
        let source = match Source::parse(&self.link, self.playlist) {
            Ok(source) => source,
            Err(error) => {
                self.message = error.into();
                return;
            }
        };
        self.message.clear();
        self.download = Some(Download::start(
            Request {
                source,
                destination: self.settings.destination.clone(),
                media: self.media,
                naming: self.settings.naming,
                quality: self.settings.quality,
            },
            self.tools.clone(),
            ctx.clone(),
        ));
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.image((self.icon.id(), egui::vec2(46.0, 46.0)));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new("YT Rust Downloader").size(26.0).strong());
                ui.label(
                    RichText::new("YouTube and YouTube Music")
                        .size(13.0)
                        .color(SUB),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (label, color) = if self.scan.is_some() {
                    ("Checking tools", SUB)
                } else if self.tools.ready() {
                    ("Tools ready", GREEN)
                } else {
                    ("Tools need attention", RED)
                };
                if ui
                    .button(RichText::new(label).color(color))
                    .on_hover_text("Show tool setup")
                    .clicked()
                {
                    self.show_tools = !self.show_tools;
                }
            });
        });
    }

    fn setup(&mut self, ui: &mut Ui, ctx: &Context) {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Download tools").size(19.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            self.scan.is_none() && !self.busy(),
                            Button::new("Check again"),
                        )
                        .clicked()
                    {
                        self.check_tools(ctx);
                    }
                });
            });
            ui.add_space(6.0);
            for (index, kind) in Kind::ALL.into_iter().enumerate() {
                let (status, detail, color) = if self.scan.is_some() {
                    ("Checking…".to_owned(), String::new(), SUB)
                } else if let Some(tool) = self.tools.get(kind) {
                    (
                        format!("{} · {}", tool.version, tool.source),
                        tool.path.display().to_string(),
                        GREEN,
                    )
                } else {
                    (self.tools.issues[index].clone(), String::new(), RED)
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(kind.name()).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let enabled = self.picker.is_none() && self.scan.is_none() && !self.busy();
                        if ui.add_enabled(enabled, Button::new("Locate…")).clicked() {
                            self.choose(ctx, Some(kind));
                        }
                        if self.settings.tools.get(kind).is_some()
                            && ui
                                .add_enabled(enabled, Button::new("Auto-detect"))
                                .clicked()
                        {
                            self.settings.tools.set(kind, None);
                            self.save();
                            self.check_tools(ctx);
                        }
                    });
                });
                ui.label(RichText::new(status).size(13.0).color(color))
                    .on_hover_text(detail.clone());
                if !detail.is_empty() {
                    ui.add(
                        egui::Label::new(RichText::new(&detail).size(12.0).color(SUB)).truncate(),
                    )
                    .on_hover_text(detail);
                }
                ui.add_space(5.0);
            }
            if let Some((runtime, tool)) = &self.tools.runtime {
                ui.label(
                    RichText::new(format!("YouTube JavaScript  ·  {runtime} ready"))
                        .size(13.0)
                        .color(GREEN),
                )
                .on_hover_text(format!(
                    "{}\n{}",
                    tool.version,
                    tool.path.display()
                ));
            } else if self.scan.is_none() {
                ui.label(
                    RichText::new("Install Deno for full YouTube format support.")
                        .size(13.0)
                        .color(SUB),
                );
            }
            ui.horizontal_wrapped(|ui| {
                ui.hyperlink_to(
                    "Get yt-dlp",
                    "https://github.com/yt-dlp/yt-dlp/releases/latest",
                );
                ui.hyperlink_to(
                    "Get FFmpeg and FFprobe",
                    "https://www.ffmpeg.org/download.html#build-windows",
                );
                ui.hyperlink_to(
                    "Get Deno",
                    "https://docs.deno.com/runtime/getting_started/installation/",
                );
            });
        });
    }

    fn configure(&mut self, ui: &mut Ui, ctx: &Context, busy: bool) {
        ui.add_enabled_ui(!busy, |ui| {
            ui.columns(2, |columns| {
                for (index, (media, title, detail)) in [
                    (Media::Music, "Music", "MP3 audio"),
                    (Media::Video, "Video", "MKV video"),
                ]
                .into_iter()
                .enumerate()
                {
                    let col = &mut columns[index];
                    let selected = self.media == media;
                    let label = format!("{title}\n{detail}");
                    let button = Button::new(RichText::new(label).size(16.0).color(if selected {
                        ACCENT
                    } else {
                        TEXT
                    }))
                    .selected(selected)
                    .rounding(10.0)
                    .fill(if selected {
                        Color32::from_rgb(44, 36, 63)
                    } else {
                        PANEL
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if selected {
                            ACCENT.gamma_multiply(0.7)
                        } else {
                            EDGE
                        },
                    ));
                    if col
                        .add_sized([col.available_width(), 62.0], button)
                        .clicked()
                    {
                        self.media = media;
                        self.message.clear();
                    }
                }
            });
            ui.add_space(9.0);
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Source").size(19.0).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.selectable_value(&mut self.playlist, true, "Playlist");
                        ui.selectable_value(&mut self.playlist, false, "Single");
                    });
                });
                ui.add_space(6.0);
                let prompt = if self.playlist {
                    "Paste a YouTube playlist link"
                } else {
                    "Paste a YouTube link"
                };
                if ui
                    .add_sized(
                        [ui.available_width(), 39.0],
                        TextEdit::singleline(&mut self.link)
                            .hint_text(RichText::new(prompt).color(SUB))
                            .char_limit(2048)
                            .margin(egui::vec2(11.0, 9.0)),
                    )
                    .changed()
                {
                    self.message.clear();
                }
                ui.add_space(8.0);
                ui.label(RichText::new("Save to").strong());
                ui.horizontal(|ui| {
                    let path = if self.settings.destination.as_os_str().is_empty() {
                        "Choose a download folder".into()
                    } else {
                        self.settings.destination.display().to_string()
                    };
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(self.picker.is_none(), Button::new("Browse…"))
                            .clicked()
                        {
                            self.choose(ctx, None);
                        }
                        ui.add_sized(
                            [ui.available_width(), 31.0],
                            egui::Label::new(RichText::new(&path).color(SUB)).truncate(),
                        )
                        .on_hover_text(path);
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    let label = match self.media {
                        Media::Music => "File naming",
                        Media::Video => "Video quality",
                    };
                    ui.label(RichText::new(label).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let previous = (self.settings.naming, self.settings.quality);
                        if self.media == Media::Music {
                            let text = match self.settings.naming {
                                Naming::TitleArtist => "Title – Artist",
                                Naming::Title => "Title only",
                            };
                            egui::ComboBox::from_id_source("naming")
                                .selected_text(text)
                                .width(150.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.settings.naming,
                                        Naming::TitleArtist,
                                        "Title – Artist",
                                    );
                                    ui.selectable_value(
                                        &mut self.settings.naming,
                                        Naming::Title,
                                        "Title only",
                                    );
                                });
                        } else {
                            egui::ComboBox::from_id_source("quality")
                                .selected_text(self.settings.quality.label())
                                .width(150.0)
                                .show_ui(ui, |ui| {
                                    for quality in [Quality::Hd, Quality::FullHd, Quality::Best] {
                                        ui.selectable_value(
                                            &mut self.settings.quality,
                                            quality,
                                            quality.label(),
                                        );
                                    }
                                });
                        }
                        if previous != (self.settings.naming, self.settings.quality) {
                            self.save();
                        }
                    });
                });
            });
        });
    }

    fn status(&mut self, ui: &mut Ui, progress: &Progress) {
        card(ui, |ui| {
            let cancelling = !progress.finished
                && self
                    .download
                    .as_ref()
                    .is_some_and(|task| task.cancel.load(Ordering::Relaxed));
            let color = if progress.error {
                RED
            } else if progress.finished {
                GREEN
            } else {
                ACCENT
            };
            ui.horizontal(|ui| {
                if !progress.finished && progress.percent.is_none() {
                    ui.spinner();
                }
                ui.label(
                    RichText::new(if cancelling {
                        "Cancelling…"
                    } else {
                        progress.phase
                    })
                    .color(color)
                    .strong(),
                );
            });
            if !progress.finished && !progress.title.is_empty() {
                ui.add(egui::Label::new(&progress.title).truncate())
                    .on_hover_text(&progress.title);
            }
            if let Some(percent) = progress.percent {
                ui.add(
                    egui::ProgressBar::new(percent)
                        .fill(ACCENT)
                        .show_percentage(),
                );
                if !progress.speed.is_empty() {
                    ui.label(RichText::new(progress.speed.trim()).size(13.0).color(SUB));
                }
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} saved   ·   {} already present",
                        progress.added, progress.skipped
                    ))
                    .color(SUB),
                );
                if progress.failed > 0 {
                    ui.label(RichText::new(format!("{} errors", progress.failed)).color(RED));
                }
            });
            if progress.finished && progress.error && !progress.diagnostic.is_empty() {
                ui.add(
                    egui::Label::new(RichText::new(&progress.diagnostic).color(RED))
                        .wrap()
                        .selectable(true),
                );
            }
            if progress.finished
                && let Some(dir) = &progress.directory
                && ui
                    .button("Open folder")
                    .on_hover_text(dir.display().to_string())
                    .clicked()
                && let Err(error) = dialog::open_folder(dir)
            {
                self.message = error.to_string();
            }
        });
    }
}

fn card(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    Frame::none()
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, EDGE))
        .rounding(12.0)
        .inner_margin(Margin::symmetric(17.0, 13.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui);
        });
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        let progress = self.download.as_ref().map(Download::snapshot);
        let busy = progress.as_ref().is_some_and(|value| !value.finished);
        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(BACK)
                    .inner_margin(Margin::symmetric(23.0, 21.0)),
            )
            .show(ctx, |ui| {
                self.header(ui);
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(10.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.show_tools {
                            self.setup(ui, ctx);
                            ui.add_space(12.0);
                        }
                        self.configure(ui, ctx, busy);
                        ui.add_space(9.0);
                        if busy {
                            let task = self.download.as_ref().expect("active download");
                            if ui
                                .add_enabled(
                                    !task.cancel.load(Ordering::Relaxed),
                                    Button::new("Cancel download"),
                                )
                                .clicked()
                            {
                                task.cancel.store(true, Ordering::Relaxed);
                            }
                        } else {
                            let enabled = self.tools.ready()
                                && self.scan.is_none()
                                && self.picker.is_none()
                                && !self.link.trim().is_empty();
                            let title = match (self.media, self.playlist) {
                                (Media::Music, false) => "Download MP3",
                                (Media::Music, true) => "Download MP3 playlist",
                                (Media::Video, false) => "Download video",
                                (Media::Video, true) => "Download video playlist",
                            };
                            let fill = if enabled { ACCENT } else { FIELD };
                            let fg = if enabled { BACK } else { SUB };
                            let button = Button::new(RichText::new(title).strong().color(fg))
                                .fill(fill)
                                .rounding(9.0)
                                .stroke(Stroke::new(1.0_f32, fill));
                            if ui
                                .add_enabled_ui(enabled, |ui| {
                                    ui.add_sized([ui.available_width(), 42.0], button)
                                })
                                .inner
                                .clicked()
                            {
                                self.start(ctx);
                            }
                        }
                        if !self.message.is_empty() {
                            ui.label(RichText::new(&self.message).color(RED));
                        }
                        if let Some(progress) = progress {
                            ui.add_space(8.0);
                            self.status(ui, &progress);
                        }
                    });
            });
    }
}
