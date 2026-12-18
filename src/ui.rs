use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use eframe::egui::{
    self, Align, Button, Color32, Context, Frame, Layout, Margin, Pos2, Rect, RichText, Stroke,
    TextEdit, Ui, vec2,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::{
    dialog,
    download::{Download, Progress},
    managed::{self, Package},
    placement::Placement,
    request::{Media, Naming, Request, Source},
    settings::Settings,
    tools::{Kind, Tools},
    video::{Codec, Container, Quality},
};

const BACK: Color32 = Color32::from_rgb(20, 21, 23);
const RAIL: Color32 = Color32::from_rgb(27, 28, 31);
const FIELD: Color32 = Color32::from_rgb(35, 37, 41);
const RULE: Color32 = Color32::from_rgb(52, 54, 59);
const TEXT: Color32 = Color32::from_rgb(245, 242, 243);
const DIM: Color32 = Color32::from_rgb(178, 179, 186);
const ROSE: Color32 = Color32::from_rgb(252, 160, 174);
const ROSE_BG: Color32 = Color32::from_rgb(67, 42, 49);
const GREEN: Color32 = Color32::from_rgb(157, 209, 178);
const RED: Color32 = Color32::from_rgb(255, 165, 161);

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Music,
    Video,
    Tools,
    About,
}

impl Page {
    const ALL: [Self; 4] = [Self::Music, Self::Video, Self::Tools, Self::About];

    fn label(self) -> &'static str {
        match self {
            Self::Music => "Music",
            Self::Video => "Video",
            Self::Tools => "Tools",
            Self::About => "About",
        }
    }

    fn line_icon(self, ui: &Ui, origin: Pos2, color: Color32) {
        let p = ui.painter();
        let line = Stroke::new(1.5_f32, color);
        let at = |x, y| origin + vec2(x, y);
        match self {
            Self::Music => {
                p.line_segment([at(6.0, 12.0), at(6.0, 3.5)], line);
                p.line_segment([at(6.0, 3.5), at(14.0, 1.5)], line);
                p.line_segment([at(14.0, 1.5), at(14.0, 10.0)], line);
                p.circle_filled(at(3.8, 12.6), 2.4, color);
                p.circle_filled(at(11.7, 10.7), 2.4, color);
            }
            Self::Video => {
                p.rect_stroke(
                    Rect::from_min_size(at(0.5, 2.0), vec2(16.0, 12.0)),
                    2.0,
                    line,
                );
                p.add(egui::Shape::closed_line(
                    vec![at(6.5, 5.0), at(11.0, 8.0), at(6.5, 11.0)],
                    line,
                ));
            }
            Self::Tools => {
                for (y, x) in [(3.0, 5.0), (8.0, 11.0), (13.0, 7.0)] {
                    p.line_segment([at(1.0, y), at(16.0, y)], line);
                    p.circle_filled(at(x, y), 2.3, color);
                }
            }
            Self::About => {
                p.circle_stroke(at(8.5, 8.0), 7.0, line);
                p.circle_filled(at(8.5, 4.9), 0.95, color);
                p.line_segment([at(8.5, 7.5), at(8.5, 11.5)], line);
            }
        }
    }
}

#[derive(Clone, Copy)]
enum PickerTarget {
    Destination(Media),
    Tool(Kind),
}

type Picker = (
    PickerTarget,
    mpsc::Receiver<std::io::Result<Option<PathBuf>>>,
);

struct ToolUpdate {
    label: String,
    cancel: Arc<AtomicBool>,
    output: mpsc::Receiver<(Vec<Package>, std::io::Result<String>)>,
}

impl Drop for ToolUpdate {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

pub struct App {
    owner: isize,
    icon: egui::TextureHandle,
    settings: Settings,
    tools: Tools,
    scan: Option<mpsc::Receiver<Tools>>,
    updater: Option<ToolUpdate>,
    picker: Option<Picker>,
    download: Option<Download>,
    page: Page,
    music_link: String,
    video_link: String,
    music_playlist: bool,
    video_playlist: bool,
    message: String,
    tools_message: String,
    tools_error: bool,
    placement_dirty: Option<Instant>,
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
        ctx.set_style(style(ctx));
        let icon = ctx.load_texture("app-icon", bitmap.clone(), egui::TextureOptions::LINEAR);
        let mut settings = Settings::load();
        settings.video.get_or_insert(crate::video::Video {
            quality: settings.quality,
            ..Default::default()
        });
        Placement::apply(owner, settings.window);
        let mut app = Self {
            owner,
            icon,
            settings,
            tools: Tools::default(),
            scan: None,
            updater: None,
            picker: None,
            download: None,
            page: Page::Music,
            music_link: String::new(),
            video_link: String::new(),
            music_playlist: false,
            video_playlist: false,
            message: String::new(),
            tools_message: String::new(),
            tools_error: false,
            placement_dirty: None,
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

    fn update_packages(&mut self, ctx: &Context, packages: Vec<Package>) {
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let ctx = ctx.clone();
        let label = match packages.as_slice() {
            [package] => format!("Setting up {}…", package.label()),
            _ => "Setting up download tools…".to_owned(),
        };
        self.tools_message.clear();
        thread::spawn(move || {
            let mut complete = Vec::new();
            let mut result = Ok("Download tools are ready.".to_owned());
            for package in packages {
                result = managed::update(package, &worker_cancel);
                if result.is_err() {
                    break;
                }
                complete.push(package);
            }
            let _ = tx.send((complete, result));
            ctx.request_repaint();
        });
        self.updater = Some(ToolUpdate {
            label,
            cancel,
            output: rx,
        });
    }

    fn choose(&mut self, ctx: &Context, target: PickerTarget) {
        let (tx, rx) = mpsc::channel();
        let owner = self.owner;
        let initial = match target {
            PickerTarget::Destination(media) => self.settings.destination(media).to_owned(),
            PickerTarget::Tool(kind) => self
                .tools
                .get(kind)
                .and_then(|tool| tool.path.parent())
                .map(Path::to_owned)
                .unwrap_or_default(),
        };
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(dialog::pick(
                owner,
                matches!(target, PickerTarget::Destination(_)),
                &initial,
            ));
            ctx.request_repaint();
        });
        self.picker = Some((target, rx));
    }

    fn save(&mut self) {
        if let Err(error) = self.settings.save() {
            self.message = format!("Could not save preferences. {error}");
        }
    }

    fn poll(&mut self, ctx: &Context) {
        if let Some(worker) = &self.updater {
            let result = match worker.output.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Disconnected) => Some((
                    Vec::new(),
                    Err(std::io::Error::other("Tool setup stopped unexpectedly.")),
                )),
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some((complete, result)) = result {
                self.updater = None;
                for package in complete {
                    self.settings.tools.prefer_managed(package);
                }
                self.save();
                self.tools_error = result.is_err();
                self.tools_message = result.unwrap_or_else(|error| error.to_string());
                self.check_tools(ctx);
            }
        }
        if let Some(rx) = &self.scan {
            match rx.try_recv() {
                Ok(tools) => {
                    self.tools = tools;
                    self.scan = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.scan = None;
                    self.tools_error = true;
                    self.tools_message = "Tool detection stopped. Recheck the tools.".into();
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some((target, rx)) = &self.picker {
            let target = *target;
            let result = match rx.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Err(std::io::Error::other("The file picker stopped."))
                }
            };
            self.picker = None;
            match (target, result) {
                (PickerTarget::Tool(kind), Ok(Some(file))) => {
                    if file
                        .file_name()
                        .is_some_and(|name| name.eq_ignore_ascii_case(kind.executable()))
                    {
                        self.settings.tools.set(kind, Some(file));
                        self.save();
                        self.check_tools(ctx);
                    } else {
                        self.tools_error = true;
                        self.tools_message =
                            format!("Choose the {} executable.", kind.executable());
                    }
                }
                (PickerTarget::Destination(media), Ok(Some(path))) => {
                    self.settings.set_destination(media, path);
                    self.message.clear();
                    self.save();
                }
                (PickerTarget::Tool(_), Err(error)) => {
                    self.tools_error = true;
                    self.tools_message = error.to_string();
                }
                (PickerTarget::Destination(_), Err(error)) => self.message = error.to_string(),
                (_, Ok(None)) => {}
            }
        }
    }

    fn remember_window(&mut self, ctx: &Context) {
        if let Some(rect) = Placement::read(self.owner)
            && self.settings.window != Some(rect)
        {
            self.settings.window = Some(rect);
            self.placement_dirty = Some(Instant::now());
        }
        if let Some(changed) = self.placement_dirty {
            let remaining = Duration::from_millis(550).saturating_sub(changed.elapsed());
            if remaining.is_zero() || ctx.input(|input| input.viewport().close_requested()) {
                self.save();
                self.placement_dirty = None;
            } else {
                ctx.request_repaint_after(remaining);
            }
        }
    }

    fn busy(&self) -> bool {
        self.download
            .as_ref()
            .is_some_and(|task| !task.snapshot().finished)
    }

    fn start(&mut self, ctx: &Context, media: Media) {
        let destination = self.settings.destination(media);
        if !destination.is_dir() {
            self.message =
                "The save folder is unavailable. Reconnect it or choose another folder.".into();
            return;
        }
        let (link, playlist) = if media == Media::Music {
            (&self.music_link, self.music_playlist)
        } else {
            (&self.video_link, self.video_playlist)
        };
        let source = match Source::parse(link, playlist) {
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
                destination: destination.to_owned(),
                media,
                naming: self.settings.naming,
                video: self.settings.video.unwrap_or_default(),
            },
            self.settings.tools.clone(),
            ctx.clone(),
        ));
    }

    fn navigation(&mut self, ctx: &Context) {
        egui::SidePanel::left("navigation")
            .resizable(false)
            .exact_width(172.0)
            .frame(
                Frame::none()
                    .fill(RAIL)
                    .inner_margin(Margin::symmetric(12.0, 18.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.image((self.icon.id(), vec2(29.0, 29.0)));
                    ui.label(
                        RichText::new(
                            "YT Rust
Downloader",
                        )
                        .size(14.0)
                        .strong(),
                    );
                });
                ui.add_space(23.0);
                for page in Page::ALL {
                    if page == Page::Tools {
                        ui.add_space(13.0);
                        ui.separator();
                        ui.add_space(7.0);
                    }
                    let selected = self.page == page;
                    let text = RichText::new(format!("        {}", page.label()))
                        .color(if selected { ROSE } else { TEXT });
                    let button = Button::new(text)
                        .min_size(vec2(ui.available_width(), 38.0))
                        .frame(true)
                        .selected(selected)
                        .rounding(6.0);
                    let response = ui.add(button);
                    page.line_icon(
                        ui,
                        response.rect.left_center() + vec2(10.0, -8.0),
                        if selected { ROSE } else { DIM },
                    );
                    if response.clicked() {
                        self.page = page;
                        self.message.clear();
                    }
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.label(
                        RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                            .color(DIM)
                            .size(12.0),
                    );
                    if self.busy() {
                        ui.label(RichText::new("Download running").color(ROSE).size(12.0));
                    }
                });
            });
    }

    fn form(&mut self, ctx: &Context, ui: &mut Ui, media: Media) {
        let video = media == Media::Video;
        title(
            ui,
            if video {
                "Download video"
            } else {
                "Download music"
            },
        );
        let busy = self.busy();
        if self.scan.is_none() && !self.tools.ready() {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Download tools need setup.").color(RED));
                if ui.button("Open Tools").clicked() {
                    self.page = Page::Tools;
                }
            });
            ui.add_space(10.0);
        }
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Source link").strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let playlist = if video {
                        &mut self.video_playlist
                    } else {
                        &mut self.music_playlist
                    };
                    ui.selectable_value(playlist, true, "Playlist");
                    ui.selectable_value(playlist, false, "Single");
                });
            });
            let link = if video {
                &mut self.video_link
            } else {
                &mut self.music_link
            };
            let response = ui.add_sized(
                [ui.available_width(), 39.0],
                TextEdit::singleline(link)
                    .hint_text("Paste a YouTube link")
                    .char_limit(2048)
                    .margin(vec2(12.0, 9.0)),
            );
            if response.changed() {
                self.message.clear();
            }
            ui.add_space(12.0);
            ui.label(
                RichText::new(if video {
                    "Save videos to"
                } else {
                    "Save music to"
                })
                .strong(),
            );
            ui.horizontal(|ui| {
                let destination = self.settings.destination(media);
                let path = if destination.as_os_str().is_empty() {
                    "Choose a folder".to_owned()
                } else {
                    destination.display().to_string()
                };
                let width = (ui.available_width() - 93.0).max(80.0);
                ui.allocate_ui_with_layout(
                    vec2(width, 31.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_min_width(width);
                        ui.add(egui::Label::new(RichText::new(&path).color(DIM)).truncate())
                            .on_hover_text(path);
                    },
                );
                if ui
                    .add_enabled(self.picker.is_none(), Button::new("Browse…"))
                    .clicked()
                {
                    self.choose(ctx, PickerTarget::Destination(media));
                }
            });
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);
            if video {
                self.video_options(ui);
            } else {
                self.music_options(ui);
            }
        });
        ui.add_space(14.0);
        if !busy {
            let ready = self.tools.ready()
                && self.scan.is_none()
                && self.updater.is_none()
                && self.picker.is_none();
            let (link, playlist) = if video {
                (&self.video_link, self.video_playlist)
            } else {
                (&self.music_link, self.music_playlist)
            };
            let enabled = ready && !link.trim().is_empty();
            let label = match (video, playlist) {
                (false, false) => "Download MP3",
                (false, true) => "Download MP3 playlist",
                (true, false) => "Download video",
                (true, true) => "Download video playlist",
            };
            if ui.add_enabled(enabled, primary(label, enabled)).clicked() {
                self.start(ctx, media);
            }
        }
        if !self.message.is_empty() {
            ui.label(RichText::new(&self.message).color(RED));
        }
        if let Some(progress) = self.download.as_ref().map(Download::snapshot) {
            ui.add_space(15.0);
            self.status(ui, &progress);
        }
    }

    fn music_options(&mut self, ui: &mut Ui) {
        let old = self.settings.naming;
        ui.horizontal(|ui| {
            ui.label(RichText::new("File name").strong());
            ui.selectable_value(
                &mut self.settings.naming,
                Naming::TitleArtist,
                "Title – Artist",
            );
            ui.selectable_value(&mut self.settings.naming, Naming::Title, "Title only");
        });
        if old != self.settings.naming {
            self.save();
        }
    }

    fn video_options(&mut self, ui: &mut Ui) {
        let old = self.settings.video.unwrap_or_default();
        let mut video = old;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Format").strong());
            for container in [Container::Mkv, Container::Mp4] {
                ui.selectable_value(&mut video.container, container, container.label());
            }
            ui.add_space(10.0);
            ui.label(RichText::new("Resolution").strong());
            egui::ComboBox::from_id_source("quality")
                .width(122.0)
                .selected_text(video.quality.label())
                .show_ui(ui, |ui| {
                    for quality in Quality::ALL {
                        ui.selectable_value(&mut video.quality, quality, quality.label());
                    }
                });
        });
        ui.add_space(5.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Video codec").strong());
            ui.selectable_value(&mut video.codec, Codec::Auto, "Auto");
            ui.selectable_value(&mut video.codec, Codec::Hevc, "H.265")
                .on_hover_text("Encode with FFmpeg. This can take longer than downloading.");
            ui.add_space(9.0);
            ui.checkbox(&mut video.subtitles, "Embed subtitles")
                .on_hover_text("Include available human-authored captions.");
        });
        if video != old {
            self.settings.video = Some(video);
            self.save();
        }
    }

    fn status(&mut self, ui: &mut Ui, progress: &Progress) {
        ui.separator();
        ui.add_space(6.0);
        let task = self.download.as_ref().expect("download status");
        let cancelling = task.cancel.load(Ordering::Relaxed) && !progress.finished;
        ui.horizontal(|ui| {
            if !progress.finished && progress.percent.is_none() {
                ui.spinner();
            }
            let phase = if cancelling {
                "Cancelling…"
            } else {
                progress.phase
            };
            ui.label(
                RichText::new(phase)
                    .strong()
                    .color(if progress.error { RED } else { TEXT }),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !progress.finished
                    && ui.add_enabled(!cancelling, Button::new("Cancel")).clicked()
                {
                    task.cancel.store(true, Ordering::Relaxed);
                }
                if progress.finished
                    && let Some(dir) = &progress.directory
                    && ui.button("Open folder").clicked()
                    && let Err(error) = dialog::open_folder(dir)
                {
                    self.message = error.to_string();
                }
            });
        });
        if !progress.finished && !progress.title.is_empty() {
            ui.add(egui::Label::new(&progress.title).truncate())
                .on_hover_text(&progress.title);
        }
        if let Some(percent) = progress.percent {
            ui.add(egui::ProgressBar::new(percent).fill(ROSE).show_percentage());
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} saved  ·  {} already present",
                    progress.added, progress.skipped
                ))
                .color(DIM),
            );
            if !progress.speed.is_empty() {
                ui.label(RichText::new(progress.speed.trim()).color(DIM));
            }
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
    }

    fn tools_page(&mut self, ctx: &Context, ui: &mut Ui) {
        title(ui, "Download tools");
        if let Some(worker) = &self.updater {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(&worker.label);
                let cancelling = worker.cancel.load(Ordering::Relaxed);
                if ui.add_enabled(!cancelling, Button::new("Cancel")).clicked() {
                    worker.cancel.store(true, Ordering::Relaxed);
                }
            });
        }
        if !self.tools_message.is_empty() {
            ui.label(
                RichText::new(&self.tools_message).color(if self.tools_error {
                    RED
                } else {
                    GREEN
                }),
            );
        }

        let available =
            self.scan.is_none() && self.picker.is_none() && self.updater.is_none() && !self.busy();
        let missing: Vec<_> = Package::ALL
            .into_iter()
            .filter(|package| match package {
                Package::Deno => self.tools.runtime.is_none(),
                _ => Kind::REQUIRED
                    .into_iter()
                    .any(|kind| package.contains(kind) && self.tools.get(kind).is_none()),
            })
            .collect();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(available, Button::new("Recheck PATH"))
                .clicked()
            {
                self.check_tools(ctx);
            }
            if self.scan.is_some() {
                ui.spinner();
            }
            if available
                && !missing.is_empty()
                && ui.add(primary("Set up missing tools", true)).clicked()
            {
                self.update_packages(ctx, missing);
            }
        });
        ui.add_space(7.0);
        for package in Package::ALL {
            ui.separator();
            ui.add_space(6.0);
            self.tool_package(ui, ctx, package, available);
            ui.add_space(7.0);
        }
        ui.label(RichText::new("App-managed tools update here. Update Windows PATH tools through the installer or package manager you used.").size(13.0).color(DIM));
    }

    fn tool_package(&mut self, ui: &mut Ui, ctx: &Context, package: Package, enabled: bool) {
        let primary = match package {
            Package::Ytdlp => Kind::Ytdlp,
            Package::Ffmpeg => Kind::Ffmpeg,
            Package::Deno => Kind::Deno,
        };
        let existing = self.tools.get(primary);
        let action = match existing {
            Some(tool) if tool.source == "App managed" => "Check for update",
            Some(_) => "Use managed copy",
            None => "Install",
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(package.label()).size(16.0).strong());
            if ui
                .add_enabled(enabled, Button::new(action))
                .on_hover_text("Downloads a verified copy into the app’s local tools directory.")
                .clicked()
            {
                self.update_packages(ctx, vec![package]);
            }
            if self.settings.tools.has_override(package)
                && ui
                    .add_enabled(enabled, Button::new("Use Windows PATH"))
                    .clicked()
            {
                self.settings.tools.auto(package);
                self.save();
                self.check_tools(ctx);
            }
        });
        for kind in Kind::ALL.into_iter().filter(|kind| package.contains(*kind)) {
            let details = self.tools.get(kind).cloned();
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 146.0).max(90.0);
                ui.allocate_ui_with_layout(
                    vec2(width, 31.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_min_width(width);
                        if let Some(tool) = &details {
                            let line = format!("{}   ·   {}", tool.version, tool.source);
                            ui.add(
                                egui::Label::new(RichText::new(&line).color(GREEN).size(13.0))
                                    .truncate(),
                            )
                            .on_hover_text(line);
                        } else {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(if self.scan.is_some() {
                                        "Checking…"
                                    } else {
                                        self.tools.issue(kind)
                                    })
                                    .color(DIM)
                                    .size(13.0),
                                )
                                .truncate(),
                            );
                        }
                    },
                );
                if ui
                    .add_enabled(enabled, Button::new(format!("Locate {}…", kind.name())))
                    .clicked()
                {
                    self.choose(ctx, PickerTarget::Tool(kind));
                }
            });
            if let Some(tool) = details {
                let path = tool.path.display().to_string();
                ui.add(
                    egui::Label::new(RichText::new(&path).monospace().color(DIM).size(12.0))
                        .truncate(),
                )
                .on_hover_text(&path)
                .context_menu(|ui| {
                    if ui.button("Copy path").clicked() {
                        ui.output_mut(|output| output.copied_text = path.clone());
                        ui.close_menu();
                    }
                });
            }
        }
        if package == Package::Deno
            && let Some(("node", tool)) = &self.tools.runtime
        {
            ui.label(
                RichText::new(format!(
                    "Active runtime: Node.js {} · {}",
                    tool.version, tool.source
                ))
                .size(13.0)
                .color(GREEN),
            )
            .on_hover_text(tool.path.display().to_string());
        }
    }
}

fn style(ctx: &Context) -> egui::Style {
    let mut style = (*ctx.style()).clone();
    style.animation_time = 0.12;
    style.spacing.item_spacing = vec2(9.0, 6.0);
    style.spacing.button_padding = vec2(10.0, 6.0);
    style.spacing.interact_size.y = 31.0;
    style.visuals = egui::Visuals::dark();
    let visuals = &mut style.visuals;
    visuals.override_text_color = Some(TEXT);
    visuals.extreme_bg_color = FIELD;
    visuals.panel_fill = BACK;
    visuals.window_fill = RAIL;
    visuals.hyperlink_color = ROSE;
    visuals.selection.bg_fill = ROSE_BG;
    visuals.selection.stroke = Stroke::new(1.0_f32, ROSE);
    visuals.widgets.inactive.weak_bg_fill = FIELD;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, RULE);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(50, 48, 54);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, DIM);
    visuals.widgets.active.weak_bg_fill = ROSE_BG;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ROSE);
    for (name, size) in [
        (egui::TextStyle::Body, 15.0),
        (egui::TextStyle::Button, 14.0),
        (egui::TextStyle::Small, 12.0),
    ] {
        style
            .text_styles
            .insert(name, egui::FontId::proportional(size));
    }
    style
}

fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(27.0).strong());
    ui.add_space(17.0);
}

fn primary(label: &str, enabled: bool) -> Button<'_> {
    Button::new(
        RichText::new(label)
            .strong()
            .color(if enabled { BACK } else { DIM }),
    )
    .min_size(vec2(146.0, 37.0))
    .rounding(6.0)
    .fill(if enabled { ROSE } else { FIELD })
    .stroke(Stroke::NONE)
}

fn about(ui: &mut Ui) {
    title(ui, "About");
    ui.label(RichText::new(concat!("YT Rust Downloader ", env!("CARGO_PKG_VERSION"))).strong());
    ui.horizontal(|ui| {
        ui.label("Developed and maintained by");
        ui.hyperlink_to("Biraj Sarkar", "https://github.com/Biraj2004");
    });
    ui.add_space(12.0);
    for (name, detail, link) in [
        (
            "ytm-rs",
            "Native Rust interface and visual inspiration",
            "https://github.com/grapedjuice/ytm-rs",
        ),
        (
            "Seal",
            "Download workflow inspiration",
            "https://github.com/JunkFood02/Seal",
        ),
        (
            "simple-ytmusic-downloader",
            "Original downloader by Biraj",
            "https://github.com/Biraj2004/simple-ytmusic-downloader",
        ),
        (
            "yt-dlp",
            "Media retrieval",
            "https://github.com/yt-dlp/yt-dlp",
        ),
        ("FFmpeg", "Media processing", "https://ffmpeg.org/"),
        (
            "Gyan Doshi",
            "Windows FFmpeg builds",
            "https://www.gyan.dev/ffmpeg/builds/",
        ),
        (
            "Deno",
            "YouTube JavaScript runtime",
            "https://github.com/denoland/deno",
        ),
        (
            "egui",
            "Desktop graphics and widgets",
            "https://github.com/emilk/egui",
        ),
    ] {
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to(name, link);
            ui.label(RichText::new(detail).color(DIM));
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        self.remember_window(ctx);
        self.navigation(ctx);
        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(BACK)
                    .inner_margin(Margin::symmetric(26.0, 22.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_source(self.page.label())
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(740.0);
                        match self.page {
                            Page::Music => self.form(ctx, ui, Media::Music),
                            Page::Video => self.form(ctx, ui, Media::Video),
                            Page::Tools => self.tools_page(ctx, ui),
                            Page::About => about(ui),
                        }
                    });
            });
    }
}
