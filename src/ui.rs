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
    self, Align, Context, Frame, Layout, Margin, RichText, Stroke, TextEdit, Ui, pos2, vec2,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::{
    app_update::{self, CheckStatus, InstallKind, ReleaseInfo},
    dialog,
    download::{Download, Progress},
    managed::{self, Package},
    placement::{Limits, Placement},
    request::{Media, Naming, Request, Source},
    settings::Settings,
    storage::{self, FolderStats, RegistryStats},
    tools::{Kind, Tools},
    user_path,
    video::{Codec, Container, Quality},
};

mod design;

use design::*;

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

    fn icon(self) -> Icon {
        match self {
            Self::Music => Icon::Music,
            Self::Video => Icon::Video,
            Self::Tools => Icon::Tools,
            Self::About => Icon::Info,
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

struct AppUpdateWorker {
    label: String,
    cancel: Arc<AtomicBool>,
    output: mpsc::Receiver<std::io::Result<()>>,
}

impl Drop for AppUpdateWorker {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

type UpdateCheckTask = (bool, mpsc::Receiver<std::io::Result<CheckStatus>>);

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
    limits: Option<Limits>,
    music_stats: FolderStats,
    video_stats: FolderStats,
    stats_rx: [Option<mpsc::Receiver<FolderStats>>; 2],
    registry_stats: RegistryStats,
    registry_rx: Option<mpsc::Receiver<RegistryStats>>,
    prune_rx: Option<mpsc::Receiver<std::io::Result<usize>>>,
    prune_status: Option<(bool, String)>,
    stats_refreshed_for_finished: bool,
    install_kind: InstallKind,
    app_update_check: Option<UpdateCheckTask>,
    available_update: Option<ReleaseInfo>,
    app_update_status: Option<(bool, String)>,
    app_update_dismissed: bool,
    app_updater: Option<AppUpdateWorker>,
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
            limits: None,
            music_stats: FolderStats::default(),
            video_stats: FolderStats::default(),
            stats_rx: [None, None],
            registry_stats: RegistryStats::default(),
            registry_rx: None,
            prune_rx: None,
            prune_status: None,
            stats_refreshed_for_finished: false,
            install_kind: InstallKind::detect(),
            app_update_check: None,
            available_update: None,
            app_update_status: None,
            app_update_dismissed: false,
            app_updater: None,
        };
        app.check_tools(ctx);
        app.check_app_update(ctx, false);
        app.refresh_folder_stats(ctx, Media::Music);
        app.refresh_folder_stats(ctx, Media::Video);
        app.refresh_registry_stats(ctx);
        app
    }

    fn refresh_folder_stats(&mut self, ctx: &Context, media: Media) {
        let slot = usize::from(media == Media::Video);
        let dir = self.settings.destination(media).to_owned();
        if !dir.is_dir() {
            *match media {
                Media::Music => &mut self.music_stats,
                Media::Video => &mut self.video_stats,
            } = FolderStats::default();
            self.stats_rx[slot] = None;
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(storage::folder_stats(&dir));
            ctx.request_repaint();
        });
        self.stats_rx[slot] = Some(rx);
    }

    fn refresh_registry_stats(&mut self, ctx: &Context) {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(storage::registry_stats());
            ctx.request_repaint();
        });
        self.registry_rx = Some(rx);
    }

    fn prune_registry(&mut self, ctx: &Context) {
        if self.prune_rx.is_some() || self.busy() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        self.prune_status = None;
        thread::spawn(move || {
            let _ = tx.send(storage::prune_missing_folders());
            ctx.request_repaint();
        });
        self.prune_rx = Some(rx);
    }

    fn check_app_update(&mut self, ctx: &Context, manual: bool) {
        if self.app_update_check.is_some() || self.app_updater.is_some() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        if manual {
            self.app_update_status = None;
            self.app_update_dismissed = false;
        }
        self.app_update_check = Some((manual, rx));
        thread::spawn(move || {
            let _ = tx.send(app_update::check_latest(&worker_cancel));
            ctx.request_repaint();
        });
    }

    fn start_app_update(&mut self, ctx: &Context) {
        if self.busy() || self.updater.is_some() || self.app_updater.is_some() {
            return;
        }
        let Some(info) = self.available_update.clone() else {
            return;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let label = format!("Downloading update v{}…", info.version);
        self.app_update_status = None;
        self.app_updater = Some(AppUpdateWorker {
            label,
            cancel,
            output: rx,
        });
        thread::spawn(move || {
            let _ = tx.send(app_update::apply_update(&info, &worker_cancel));
            ctx.request_repaint();
        });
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

    fn update_packages(&mut self, ctx: &Context, packages: Vec<Package>, register_path: bool) {
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let ctx = ctx.clone();
        let label = match (register_path, packages.as_slice()) {
            (true, []) => "Checking Windows PATH…".to_owned(),
            (true, _) => "Setting up tools and Windows PATH…".to_owned(),
            (false, [package]) => format!("Setting up {}…", package.label()),
            _ => "Setting up download tools…".to_owned(),
        };
        let mut settings = self.settings.tools.clone();
        self.tools_message.clear();
        thread::spawn(move || {
            let mut complete = Vec::new();
            let mut result = Ok("Download tools are ready.".to_owned());
            for package in packages {
                let kind = match package {
                    Package::Ytdlp => Some(Kind::Ytdlp),
                    Package::Ffmpeg => Some(Kind::Ffmpeg),
                    Package::Deno => None,
                };
                let installed_dir = || {
                    kind.and_then(managed::executable)
                        .and_then(|path| path.parent().map(Path::to_owned))
                };
                let before = installed_dir();
                result = managed::update(package, &worker_cancel);
                if result.is_err() {
                    break;
                }
                complete.push(package);
                settings.prefer_managed(package);
                if let (Some(before), Some(after)) = (before, installed_dir())
                    && !user_path::same_dir(&before, &after)
                    && let Err(error) = user_path::apply(&[], &[after])
                {
                    result = Err(std::io::Error::other(format!(
                        "{} updated in the app. Windows PATH could not be refreshed: {error}. Use Add to Windows PATH to retry.",
                        package.label()
                    )));
                    break;
                }
            }
            if register_path && !worker_cancel.load(Ordering::Relaxed) {
                let path_result = Tools::detect(&settings)
                    .command_line_dirs()
                    .and_then(|dirs| user_path::apply(&dirs, &[]))
                    .map(|changed| {
                        if changed {
                            "Windows User PATH updated. Open a new terminal to use these tools."
                        } else {
                            "The tool folders are already on Windows PATH. Use a new terminal to check."
                        }.to_owned()
                    })
                    .map_err(|error| std::io::Error::other(format!("Could not add tool folders to Windows PATH: {error}")));
                result = match (result, path_result) {
                    (Ok(_), paths) => paths,
                    (Err(error), Ok(message)) => Err(std::io::Error::other(format!(
                        "{message} Tool setup also reported: {error}"
                    ))),
                    (Err(error), Err(path_error)) => {
                        Err(std::io::Error::other(format!("{error} {path_error}")))
                    }
                };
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
        let picker_result = if let Some((target, rx)) = &self.picker {
            let target = *target;
            match rx.try_recv() {
                Ok(result) => Some((target, result)),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some((
                    target,
                    Err(std::io::Error::other("The file picker stopped.")),
                )),
            }
        } else {
            None
        };
        if let Some((target, result)) = picker_result {
            self.picker = None;
            match (target, result) {
                (PickerTarget::Tool(kind), Ok(Some(file))) => {
                    if file
                        .file_name()
                        .is_some_and(|name| name.eq_ignore_ascii_case(kind.executable()))
                    {
                        self.settings.tools.set(kind, Some(file));
                        self.tools_message.clear();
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
                    self.refresh_folder_stats(ctx, media);
                }
                (PickerTarget::Tool(_), Err(error)) => {
                    self.tools_error = true;
                    self.tools_message = error.to_string();
                }
                (PickerTarget::Destination(_), Err(error)) => self.message = error.to_string(),
                (_, Ok(None)) => {}
            }
        }
        for (slot, media) in [(0, Media::Music), (1, Media::Video)] {
            if let Some(rx) = &self.stats_rx[slot]
                && let Ok(stats) = rx.try_recv()
            {
                *match media {
                    Media::Music => &mut self.music_stats,
                    Media::Video => &mut self.video_stats,
                } = stats;
                self.stats_rx[slot] = None;
            }
        }
        if let Some(rx) = &self.registry_rx
            && let Ok(stats) = rx.try_recv()
        {
            self.registry_stats = stats;
            self.registry_rx = None;
        }
        if let Some(rx) = &self.prune_rx {
            let outcome = match rx.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err(std::io::Error::other("Registry cleanup stopped.")))
                }
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(result) = outcome {
                self.prune_rx = None;
                match result {
                    Ok(0) => {
                        self.prune_status = Some((
                            false,
                            "All tracked folders are present on mounted drives.".into(),
                        ));
                    }
                    Ok(removed) => {
                        self.prune_status = Some((
                            false,
                            format!(
                                "Pruned {removed} stale {} from deleted folders.",
                                if removed == 1 { "entry" } else { "entries" }
                            ),
                        ));
                        self.refresh_registry_stats(ctx);
                    }
                    Err(error) => {
                        self.prune_status = Some((true, error.to_string()));
                    }
                }
            }
        }
        if let Some(task) = &self.download
            && !self.stats_refreshed_for_finished
            && task.snapshot().finished
        {
            self.stats_refreshed_for_finished = true;
            let media = task.media;
            self.refresh_folder_stats(ctx, media);
            self.refresh_registry_stats(ctx);
        }
        if let Some((manual, rx)) = &self.app_update_check {
            let manual = *manual;
            let result = match rx.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err(std::io::Error::other("Update check stopped.")))
                }
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                self.app_update_check = None;
                match result {
                    Ok(CheckStatus::Available(info)) => {
                        self.app_update_status =
                            Some((false, format!("Version v{} is available.", info.version)));
                        self.available_update = Some(*info);
                    }
                    Ok(CheckStatus::UpToDate) => {
                        self.available_update = None;
                        if manual {
                            self.app_update_status = Some((
                                false,
                                concat!(
                                    "You are running the latest version (v",
                                    env!("CARGO_PKG_VERSION"),
                                    ")."
                                )
                                .to_owned(),
                            ));
                        }
                    }
                    Err(error) => {
                        if manual {
                            self.app_update_status = Some((true, error.to_string()));
                        }
                    }
                }
            }
        }
        if let Some(worker) = &self.app_updater {
            let result = match worker.output.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Disconnected) => Some(Err(std::io::Error::other(
                    "Update installation stopped unexpectedly.",
                ))),
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                self.app_updater = None;
                match result {
                    Ok(()) => {
                        self.save();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(error) => {
                        self.app_update_status = Some((true, error.to_string()));
                    }
                }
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

    fn active_download(&self) -> Option<(Media, Progress)> {
        let task = self.download.as_ref()?;
        let progress = task.snapshot();
        (!progress.finished).then_some((task.media, progress))
    }

    fn busy(&self) -> bool {
        self.active_download().is_some()
    }

    fn start(&mut self, ctx: &Context, media: Media) {
        if self.busy() {
            return;
        }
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
        self.stats_refreshed_for_finished = false;
        let video_cfg = self.settings.video.unwrap_or_default();
        let metadata = if media == Media::Music {
            self.settings.music_metadata
        } else {
            video_cfg.metadata
        };
        self.download = Some(Download::start(
            Request {
                source,
                destination: destination.to_owned(),
                media,
                naming: self.settings.naming,
                metadata,
                video: video_cfg,
            },
            self.settings.tools.clone(),
            ctx.clone(),
        ));
    }

    fn navigation(&mut self, ctx: &Context) {
        let active = self.active_download();
        let tools_missing = self.scan.is_none() && !self.tools.ready();
        let sidebar_width = if ctx.screen_rect().width() < 720.0 {
            142.0
        } else {
            172.0
        };
        let response = egui::SidePanel::left("navigation")
            .resizable(false)
            .exact_width(sidebar_width)
            .frame(
                Frame::none()
                    .fill(RAIL)
                    .inner_margin(Margin::symmetric(12.0, 18.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.image((self.icon.id(), vec2(32.0, 32.0)));
                    ui.add_space(2.0);
                    ui.label(RichText::new("YT Rust\nDownloader").size(14.0).strong());
                });
                ui.add_space(20.0);
                for page in Page::ALL {
                    if page == Page::Tools {
                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(10.0);
                    }
                    let selected = self.page == page;
                    let dot = match page {
                        Page::Music if active.as_ref().is_some_and(|(m, _)| *m == Media::Music) => {
                            Some(ROSE)
                        }
                        Page::Video if active.as_ref().is_some_and(|(m, _)| *m == Media::Video) => {
                            Some(ROSE)
                        }
                        Page::Tools if tools_missing => Some(RED),
                        Page::About if self.available_update.is_some() => Some(ROSE),
                        _ => None,
                    };
                    if nav_button(ui, page.label(), page.icon(), selected, dot).clicked() {
                        self.page = page;
                        self.message.clear();
                    }
                    ui.add_space(2.0);
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.label(
                        RichText::new(concat!("v", env!("CARGO_PKG_VERSION"), "  ·  Win x64"))
                            .color(DIM)
                            .size(11.5),
                    );
                    if let Some((media, progress)) = active {
                        ui.add_space(6.0);
                        let target_page = if media == Media::Music {
                            Page::Music
                        } else {
                            Page::Video
                        };
                        let status_text = if let Some(overall) = progress.playlist_fraction() {
                            format!("{} {:.0}%", target_page.label(), overall * 100.0)
                        } else if let Some(pct) = progress.percent {
                            format!("{} {:.0}%", target_page.label(), pct * 100.0)
                        } else {
                            format!("{} active", target_page.label())
                        };
                        let card = Frame::none()
                            .fill(ROSE_BG)
                            .stroke(Stroke::new(1.0_f32, ROSE.gamma_multiply(0.45)))
                            .rounding(7.0)
                            .inner_margin(Margin::symmetric(10.0, 6.0))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.add(egui::Spinner::new().color(ROSE).size(14.0));
                                    ui.label(
                                        RichText::new(status_text).color(ROSE).size(12.0).strong(),
                                    );
                                });
                            });
                        if ui
                            .interact(
                                card.response.rect,
                                ui.make_persistent_id("sidebar-active-download"),
                                egui::Sense::click(),
                            )
                            .action()
                            .on_hover_text("Jump to active download")
                            .clicked()
                        {
                            self.page = target_page;
                        }
                    }
                });
            });
        let right = response.response.rect.right();
        let top = response.response.rect.top();
        let bottom = response.response.rect.bottom();
        ctx.layer_painter(egui::LayerId::background()).line_segment(
            [pos2(right, top), pos2(right, bottom)],
            Stroke::new(1.0_f32, RULE),
        );
    }

    fn form(&mut self, ctx: &Context, ui: &mut Ui, media: Media) {
        let video = media == Media::Video;
        header(
            ui,
            if video {
                "Download video"
            } else {
                "Download music"
            },
            if video {
                "MKV or MP4 for a video or a playlist."
            } else {
                "MP3 for a track or a playlist, with optional tags and artwork."
            },
        );
        let busy = self.busy();
        if self.scan.is_none() && !self.tools.ready() {
            banner(
                ui,
                Icon::Info,
                RED,
                RED_BG,
                "Download tools need setup before saving media.",
                |ui| {
                    if icon_button(ui, "Open Tools", Icon::Tools, true, false).clicked() {
                        self.page = Page::Tools;
                    }
                },
            );
            ui.add_space(12.0);
        }

        if let Some(worker) = &self.app_updater {
            let cancelling = worker.cancel.load(Ordering::Relaxed);
            let label = worker.label.clone();
            banner(ui, Icon::Download, ROSE, ROSE_BG, &label, |ui| {
                if icon_button(
                    ui,
                    if cancelling {
                        "Cancelling…"
                    } else {
                        "Cancel"
                    },
                    Icon::Close,
                    !cancelling,
                    false,
                )
                .clicked()
                {
                    worker.cancel.store(true, Ordering::Relaxed);
                }
            });
            ui.add_space(12.0);
        } else if !self.app_update_dismissed
            && let Some(info) = self.available_update.clone()
        {
            let can_update = !busy && self.updater.is_none();
            let action = match self.install_kind {
                InstallKind::Installed => "Install update",
                InstallKind::Portable => "Update EXE",
            };
            banner(
                ui,
                Icon::Download,
                ROSE,
                ROSE_BG,
                &format!("YT Rust Downloader v{} is available.", info.version),
                |ui| {
                    if icon_button_with_height(ui, "", Icon::Close, true, false, 30.0)
                        .on_hover_text("Dismiss")
                        .clicked()
                    {
                        self.app_update_dismissed = true;
                    }
                    if icon_button(ui, "Details", Icon::Info, true, false).clicked() {
                        self.page = Page::About;
                    }
                    if icon_button(ui, action, Icon::Download, can_update, true)
                        .on_hover_text(
                            "Downloads and SHA-256 verifies the update, replaces the previous app binary, and keeps your preferences.",
                        )
                        .clicked()
                    {
                        self.start_app_update(ctx);
                    }
                },
            );
            ui.add_space(12.0);
        }

        let ready = self.tools.ready()
            && self.scan.is_none()
            && self.updater.is_none()
            && self.picker.is_none();
        if let Some(task) = &self.download {
            let progress = task.snapshot();
            if task.media == media || !progress.finished {
                self.status(ui, &progress);
                ui.add_space(14.0);
            }
        }
        let can_submit = !busy && ready && {
            let link = if video {
                &self.video_link
            } else {
                &self.music_link
            };
            !link.trim().is_empty()
        };
        let mut submit_requested = false;

        surface(ui, |ui| {
            ui.add_enabled_ui(!busy, |ui| {
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), 34.0),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        let playlist = if video {
                            &mut self.video_playlist
                        } else {
                            &mut self.music_playlist
                        };
                        segmented(ui, playlist, &[(false, "Single"), (true, "Playlist")]);
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.label(RichText::new("Source link").strong());
                        });
                    },
                );
                ui.add_space(4.0);
                let link = if video {
                    &mut self.video_link
                } else {
                    &mut self.music_link
                };
                let show_clear = !busy && !link.is_empty();
                let response = ui
                    .allocate_ui_with_layout(
                        vec2(ui.available_width(), 38.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            if show_clear
                                && icon_button_with_height(ui, "", Icon::Close, true, false, 38.0)
                                    .on_hover_text("Clear link")
                                    .clicked()
                            {
                                link.clear();
                                self.message.clear();
                            }
                            let input_width = ui.available_width().max(120.0);
                            ui.add_sized(
                                [input_width, 38.0],
                                TextEdit::singleline(link)
                                    .hint_text("Paste a YouTube or YouTube Music link…")
                                    .char_limit(2048)
                                    .margin(vec2(12.0, 9.0)),
                            )
                        },
                    )
                    .inner;
                if response.changed() {
                    self.message.clear();
                }
                if response.lost_focus()
                    && ui.input(|input| input.key_pressed(egui::Key::Enter))
                    && can_submit
                {
                    submit_requested = true;
                }

                ui.add_space(4.0);
                let trimmed_link = link.trim();
                let playlist_flag = if video {
                    self.video_playlist
                } else {
                    self.music_playlist
                };
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), 20.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        if busy {
                            ui.label(
                                RichText::new(
                                    "Download active — link and options locked until finished.",
                                )
                                .color(DIM)
                                .size(12.0),
                            );
                        } else if trimmed_link.is_empty() {
                            ui.label(
                                RichText::new(if playlist_flag {
                                    "Playlist mode · folder stays media-only via C: drive registry."
                                } else {
                                    "Single mode · paste a watch, short, live, or music track link."
                                })
                                .color(DIM)
                                .size(12.0),
                            );
                        } else {
                            let parsed = Source::parse(trimmed_link, playlist_flag);
                            let alt_playlist = Source::parse(trimmed_link, !playlist_flag);
                            match parsed {
                                Ok(_) => {
                                    let label = if playlist_flag {
                                        "Valid playlist link · folder stays media-only"
                                    } else {
                                        "Valid YouTube link"
                                    };
                                    ui.label(RichText::new(label).color(GREEN).size(12.0));
                                    if !playlist_flag
                                        && alt_playlist.is_ok()
                                        && ui
                                            .link(
                                                RichText::new("Switch to Playlist")
                                                    .color(ROSE)
                                                    .size(12.0),
                                            )
                                            .action()
                                            .clicked()
                                    {
                                        if video {
                                            self.video_playlist = true;
                                        } else {
                                            self.music_playlist = true;
                                        }
                                    }
                                }
                                Err(hint) => {
                                    if playlist_flag && alt_playlist.is_ok() {
                                        ui.label(
                                            RichText::new("This looks like a single video link.")
                                                .color(DIM)
                                                .size(12.0),
                                        );
                                        if ui
                                            .link(
                                                RichText::new("Switch to Single")
                                                    .color(ROSE)
                                                    .size(12.0),
                                            )
                                            .action()
                                            .clicked()
                                        {
                                            if video {
                                                self.video_playlist = false;
                                            } else {
                                                self.music_playlist = false;
                                            }
                                        }
                                    } else if trimmed_link.contains("://")
                                        || trimmed_link.contains('.')
                                    {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(hint).color(DIM).size(12.0),
                                            )
                                            .truncate(),
                                        );
                                    } else {
                                        ui.label(
                                            RichText::new("Paste a full https:// YouTube link.")
                                                .color(DIM)
                                                .size(12.0),
                                        );
                                    }
                                }
                            }
                        }
                    },
                );

                ui.add_space(8.0);
                let destination = self.settings.destination(media).to_owned();
                let empty_dest = destination.as_os_str().is_empty();
                let missing_dest = !empty_dest && !destination.is_dir();
                let stats = if video {
                    self.video_stats
                } else {
                    self.music_stats
                };
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), 22.0),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        if !empty_dest && !missing_dest {
                            let summary_text = if stats.files == 0 {
                                "Empty folder".to_owned()
                            } else if stats.playlists > 0 {
                                format!(
                                    "{} {} · {} {} · {}",
                                    stats.files,
                                    if stats.files == 1 { "file" } else { "files" },
                                    stats.playlists,
                                    if stats.playlists == 1 {
                                        "playlist"
                                    } else {
                                        "playlists"
                                    },
                                    storage::format_bytes(stats.bytes)
                                )
                            } else {
                                format!(
                                    "{} {} · {}",
                                    stats.files,
                                    if stats.files == 1 { "file" } else { "files" },
                                    storage::format_bytes(stats.bytes)
                                )
                            };
                            ui.label(RichText::new(summary_text).color(DIM).size(12.0));
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.label(
                                RichText::new(if video {
                                    "Save videos to"
                                } else {
                                    "Save music to"
                                })
                                .strong(),
                            );
                        });
                    },
                );
                ui.add_space(2.0);
                let path = if empty_dest {
                    "Choose a folder".to_owned()
                } else {
                    dialog::clean_path(&destination)
                };
                let (browse_resp, open_resp) = path_row(
                    ui,
                    &path,
                    &path,
                    missing_dest,
                    "Browse…",
                    !busy && self.picker.is_none(),
                    !busy && !empty_dest && !missing_dest,
                );
                if browse_resp.clicked() {
                    self.choose(ctx, PickerTarget::Destination(media));
                }
                if let Some(open) = open_resp
                    && open.clicked()
                    && let Err(error) = dialog::open_folder(&destination)
                {
                    self.message = error.to_string();
                }
                if missing_dest {
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new("This folder is unavailable. Choose another location.")
                            .color(RED)
                            .size(12.5),
                    );
                }

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(RichText::new("Output options").size(16.0).strong());
                ui.add_space(4.0);
                if video {
                    self.video_options(ui);
                } else {
                    self.music_options(ui);
                }
            });
        });

        if submit_requested {
            self.start(ctx, media);
            return;
        }

        ui.add_space(10.0);
        if !busy {
            let playlist = if video {
                self.video_playlist
            } else {
                self.music_playlist
            };
            let label = match (video, playlist) {
                (false, false) => "Download MP3",
                (false, true) => "Download MP3 playlist",
                (true, false) => "Download video",
                (true, true) => "Download video playlist",
            };
            ui.horizontal_wrapped(|ui| {
                if icon_button(ui, label, Icon::Download, can_submit, true).clicked() {
                    self.start(ctx, media);
                }
                if !ready && self.scan.is_none() {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Set up required tools in Tools first.")
                            .color(DIM)
                            .size(13.0),
                    );
                }
            });
        }
        if !self.message.is_empty() {
            ui.add_space(10.0);
            let message = self.message.clone();
            banner(ui, Icon::Info, RED, RED_BG, &message, |ui| {
                if icon_button_with_height(ui, "", Icon::Close, true, false, 28.0)
                    .on_hover_text("Dismiss")
                    .clicked()
                {
                    self.message.clear();
                }
            });
        }
    }

    fn music_options(&mut self, ui: &mut Ui) {
        let old_naming = self.settings.naming;
        let old_meta = self.settings.music_metadata;
        egui::Grid::new("music-output-options")
            .num_columns(2)
            .spacing(vec2(16.0, 8.0))
            .show(ui, |ui| {
                ui.label("File name");
                segmented(
                    ui,
                    &mut self.settings.naming,
                    &[
                        (Naming::TitleArtist, "Title – Artist"),
                        (Naming::Title, "Title only"),
                    ],
                );
                ui.end_row();
                ui.label("Audio");
                ui.label(RichText::new("MP3 · VBR 0").color(DIM));
                ui.end_row();
                ui.label("Metadata");
                ui.checkbox(
                    &mut self.settings.music_metadata,
                    "Embed tags and square cover art",
                )
                .action()
                .on_hover_text("Include available title, artist, album and cover artwork.");
                ui.end_row();
            });
        if old_naming != self.settings.naming || old_meta != self.settings.music_metadata {
            self.save();
        }
    }

    fn video_options(&mut self, ui: &mut Ui) {
        let old = self.settings.video.unwrap_or_default();
        let mut video = old;
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.set_width(210.0_f32.min(ui.available_width()));
                ui.label(RichText::new("Container").color(DIM).size(13.0));
                segmented(
                    ui,
                    &mut video.container,
                    &[
                        (Container::Mkv, Container::Mkv.label()),
                        (Container::Mp4, Container::Mp4.label()),
                    ],
                );
                ui.add_space(6.0);
                ui.label(RichText::new("Video codec").color(DIM).size(13.0));
                ui.horizontal(|ui| {
                    segmented(
                        ui,
                        &mut video.codec,
                        &[(Codec::Auto, "Auto"), (Codec::Hevc, "H.265")],
                    );
                })
                .response
                .on_hover_text("Auto copies the source stream. H.265 encodes with FFmpeg.");
            });
            ui.vertical(|ui| {
                ui.label(RichText::new("Resolution").color(DIM).size(13.0));
                egui::ComboBox::from_id_source("quality")
                    .width(150.0)
                    .selected_text(video.quality.label())
                    .show_ui(ui, |ui| {
                        for quality in Quality::ALL {
                            ui.selectable_value(&mut video.quality, quality, quality.label())
                                .action();
                        }
                    })
                    .response
                    .action();
                ui.add_space(5.0);
                ui.checkbox(&mut video.metadata, "Embed metadata")
                    .action()
                    .on_hover_text("Include available title, chapters and artwork.");
                ui.checkbox(&mut video.subtitles, "Embed subtitles")
                    .action()
                    .on_hover_text("Include available human-authored captions.");
            });
        });
        if video != old {
            self.settings.video = Some(video);
            self.save();
        }
    }

    fn status(&mut self, ui: &mut Ui, progress: &Progress) {
        let mut clear_status = false;
        let task = self.download.as_ref().expect("download status");
        let cancelled = task.cancel.load(Ordering::Relaxed);
        let phase = if cancelled && !progress.finished {
            "Cancelling…"
        } else {
            progress.phase
        };
        let (icon, color) = if progress.error {
            (Icon::Info, RED)
        } else if cancelled {
            (Icon::Pause, DIM)
        } else if progress.finished {
            (Icon::Check, GREEN)
        } else {
            (Icon::Download, ROSE)
        };
        surface(ui, |ui| {
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 34.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    if !progress.finished {
                        if icon_button(
                            ui,
                            if cancelled { "Cancelling…" } else { "Cancel" },
                            Icon::Close,
                            !cancelled,
                            false,
                        )
                        .clicked()
                        {
                            task.cancel.store(true, Ordering::Relaxed);
                        }
                    } else {
                        if icon_button_with_height(ui, "", Icon::Close, true, false, 32.0)
                            .on_hover_text("Dismiss")
                            .clicked()
                        {
                            clear_status = true;
                        }
                        if let Some(dir) = &progress.directory {
                            let clean_dir = dialog::clean_path(dir);
                            if icon_button(ui, "Open folder", Icon::Folder, true, false)
                                .on_hover_text(&clean_dir)
                                .clicked()
                                && let Err(error) = dialog::open_folder(dir)
                            {
                                self.message = error.to_string();
                                ui.ctx().request_repaint();
                            }
                        }
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(ICON_BOX, ICON_BOX), egui::Sense::hover());
                        icon.paint(ui, rect.min, color);
                        ui.label(RichText::new(phase).size(15.5).strong().color(color));
                        if !progress.finished && !cancelled && progress.percent.is_none() {
                            ui.add(egui::Spinner::new().color(ROSE).size(14.0));
                        }
                        let tag = match (task.media, task.playlist) {
                            (Media::Music, false) => "Music",
                            (Media::Music, true) => "Music playlist",
                            (Media::Video, false) => "Video",
                            (Media::Video, true) => "Video playlist",
                        };
                        pill(ui, tag, DIM, FIELD, RULE);
                        if task.playlist
                            && !progress.finished
                            && let Some(idx) = progress.item_index
                        {
                            let counter = match progress.item_total {
                                Some(total) => format!("Item {idx} / {total}"),
                                None => format!("Item {idx}"),
                            };
                            pill(ui, &counter, ROSE, ROSE_BG, ROSE.gamma_multiply(0.4));
                        }
                    });
                },
            );

            ui.add_space(4.0);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 20.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    if !progress.title.is_empty() && (!progress.finished || !task.playlist) {
                        ui.add(
                            egui::Label::new(RichText::new(&progress.title).color(TEXT)).truncate(),
                        )
                        .on_hover_text(&progress.title);
                    } else if progress.finished
                        && task.playlist
                        && let Some(dir) = &progress.directory
                        && let Some(name) = dir.file_name()
                    {
                        let folder_name = name.to_string_lossy().into_owned();
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("Playlist folder: {folder_name}")).color(DIM),
                            )
                            .truncate(),
                        )
                        .on_hover_text(dialog::clean_path(dir));
                    } else if !progress.finished {
                        let placeholder = if task.playlist {
                            "Checking playlist entries against C: registry…"
                        } else {
                            "Fetching media stream details…"
                        };
                        ui.label(RichText::new(placeholder).color(DIM).size(13.0));
                    }
                },
            );

            if !progress.finished {
                ui.add_space(6.0);
                let pct_text;
                let right_label = if let Some(percent) = progress.percent {
                    pct_text = format!("{:.0}%", percent * 100.0);
                    Some((pct_text.as_str(), ROSE, 44.0))
                } else {
                    let status = if cancelled {
                        "Stopping"
                    } else if progress.phase == "Processing media" {
                        "Muxing"
                    } else {
                        "Working"
                    };
                    Some((status, DIM, 52.0))
                };
                progress_bar(
                    ui,
                    "track-progress",
                    progress.percent,
                    8.0,
                    ROSE,
                    right_label,
                );
            }

            if task.playlist && !progress.finished {
                ui.add_space(4.0);
                if let (Some(overall), Some(total)) =
                    (progress.playlist_fraction(), progress.item_total)
                {
                    let done = (progress.added + progress.skipped + progress.failed).min(total);
                    let label = format!("Playlist {:.0}% ({done} / {total})", overall * 100.0);
                    progress_bar(
                        ui,
                        "playlist-progress",
                        Some(overall),
                        6.0,
                        ROSE.gamma_multiply(0.78),
                        Some((&label, DIM, 116.0)),
                    );
                } else {
                    progress_bar(
                        ui,
                        "playlist-progress",
                        None,
                        6.0,
                        ROSE.gamma_multiply(0.55),
                        Some(("Scanning list", DIM, 116.0)),
                    );
                }
            }

            let counts = summary(progress);
            let transferred = progress.transferred.trim();
            let speed = progress.speed.trim();
            let show_clean_pill = progress.finished && !progress.error && task.playlist;
            if counts.iter().any(Option::is_some)
                || !transferred.is_empty()
                || !speed.is_empty()
                || show_clean_pill
            {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for (index, count) in counts.into_iter().enumerate() {
                        if let Some(count) = count {
                            let (fg, bg, border) = match index {
                                0 => (GREEN, GREEN_BG, GREEN.gamma_multiply(0.4)),
                                2 => (RED, RED_BG, RED.gamma_multiply(0.45)),
                                _ => (DIM, FIELD, RULE),
                            };
                            pill(ui, &count, fg, bg, border);
                        }
                    }
                    if !transferred.is_empty() {
                        pill(ui, transferred, DIM, FIELD, RULE);
                    }
                    if !speed.is_empty() {
                        pill(ui, speed, ROSE, ROSE_BG, ROSE.gamma_multiply(0.4));
                    }
                    if show_clean_pill {
                        pill(ui, "Media-only folder", DIM, FIELD, RULE);
                    }
                });
            }

            if progress.finished && progress.error && !progress.diagnostic.is_empty() {
                ui.add_space(8.0);
                Frame::none()
                    .fill(RED_BG)
                    .stroke(Stroke::new(1.0_f32, RED.gamma_multiply(0.4)))
                    .rounding(7.0)
                    .inner_margin(Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.add(
                            egui::Label::new(
                                RichText::new(&progress.diagnostic).color(RED).size(13.0),
                            )
                            .wrap()
                            .selectable(true),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui
                                .link(RichText::new("Copy error details").color(TEXT).size(12.0))
                                .action()
                                .clicked()
                            {
                                let summary = format!(
                                    "YT Rust Downloader v{} ({}{})\n{}",
                                    env!("CARGO_PKG_VERSION"),
                                    match task.media {
                                        Media::Music => "Music",
                                        Media::Video => "Video",
                                    },
                                    if task.playlist { " playlist" } else { "" },
                                    progress.diagnostic
                                );
                                ui.ctx().copy_text(summary);
                                self.message =
                                    "Error summary copied to clipboard. Redact any private link before pasting."
                                        .into();
                            }
                            ui.label(RichText::new("·").color(DIM).size(12.0));
                            if ui
                                .link(RichText::new("Report an issue").color(ROSE).size(12.0))
                                .action()
                                .on_hover_text("Opens GitHub Issues bug report form.")
                                .clicked()
                            {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(
                                    "https://github.com/Biraj2004/yt-rust-downloader/issues/new?template=bug_report.yml",
                                ));
                            }
                        });
                    });
            }
        });
        if clear_status {
            self.download = None;
        }
    }

    fn tools_page(&mut self, ctx: &Context, ui: &mut Ui) {
        header(
            ui,
            "Download tools",
            "Verify or install yt-dlp, FFmpeg, FFprobe and the YouTube JavaScript runtime",
        );

        if let Some(worker) = &self.updater {
            let cancelling = worker.cancel.load(Ordering::Relaxed);
            surface(ui, |ui| {
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), 34.0),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        if icon_button(
                            ui,
                            if cancelling {
                                "Cancelling…"
                            } else {
                                "Cancel"
                            },
                            Icon::Close,
                            !cancelling,
                            false,
                        )
                        .clicked()
                        {
                            worker.cancel.store(true, Ordering::Relaxed);
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Spinner::new().color(ROSE).size(14.0));
                            ui.label(RichText::new(&worker.label).strong());
                        });
                    },
                );
            });
            ui.add_space(10.0);
        }

        if !self.tools_message.is_empty() {
            let message = self.tools_message.clone();
            let (icon, color, bg) = if self.tools_error {
                (Icon::Info, RED, RED_BG)
            } else {
                (Icon::Check, GREEN, GREEN_BG)
            };
            banner(ui, icon, color, bg, &message, |ui| {
                if icon_button_with_height(ui, "", Icon::Close, true, false, 28.0)
                    .on_hover_text("Dismiss")
                    .clicked()
                {
                    self.tools_message.clear();
                }
            });
            ui.add_space(10.0);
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

        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 38.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                if available && !missing.is_empty() {
                    if icon_button(ui, "Set up missing tools", Icon::Download, true, true).clicked()
                    {
                        self.update_packages(ctx, missing.clone(), false);
                    }
                } else if self.scan.is_none() && self.tools.ready() {
                    pill(
                        ui,
                        "All required tools ready",
                        GREEN,
                        GREEN_BG,
                        GREEN.gamma_multiply(0.45),
                    );
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if icon_button(ui, "Recheck PATH", Icon::Refresh, available, false).clicked() {
                        self.check_tools(ctx);
                    }
                    if self.scan.is_some() {
                        ui.add(egui::Spinner::new().color(ROSE).size(14.0));
                        ui.label(RichText::new("Scanning tools…").color(DIM).size(13.0));
                    } else if self.busy() {
                        ui.label(
                            RichText::new("Tool actions are locked while a download is running.")
                                .color(DIM)
                                .size(13.0),
                        );
                    }
                });
            },
        );

        ui.add_space(7.0);
        ui.horizontal_wrapped(|ui| {
            let ready = self.tools.ready();
            let label = if ready {
                "Add to Windows PATH"
            } else {
                "Set up and add to Windows PATH"
            };
            if icon_button(ui, label, Icon::Tools, available, false)
                .on_hover_text("Make yt-dlp and FFmpeg + FFprobe available to new terminals for this Windows user.")
                .clicked()
            {
                self.update_packages(ctx, if ready { Vec::new() } else { missing }, true);
            }
        });
        ui.add_space(12.0);
        for package in Package::ALL {
            surface(ui, |ui| self.tool_package(ui, ctx, package, available));
            ui.add_space(10.0);
        }
        ui.label(
            RichText::new("App-managed tools update here. Update Windows PATH tools through the installer or package manager you used.")
                .size(12.5)
                .color(DIM),
        );
    }

    fn tool_package(&mut self, ui: &mut Ui, ctx: &Context, package: Package, enabled: bool) {
        let (primary, role) = match package {
            Package::Ytdlp => (Kind::Ytdlp, "Media retrieval"),
            Package::Ffmpeg => (Kind::Ffmpeg, "Muxing, conversion & tagging"),
            Package::Deno => (Kind::Deno, "YouTube JavaScript runtime"),
        };
        let existing = self.tools.get(primary);
        let (action, action_icon) = match existing {
            Some(tool) if tool.source == "App managed" => ("Check for update", Icon::Refresh),
            Some(_) => ("Use managed copy", Icon::Download),
            None => ("Install", Icon::Download),
        };
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 34.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                if icon_button(ui, action, action_icon, enabled, false)
                    .on_hover_text(
                        "Downloads a verified copy into the app’s local tools directory.",
                    )
                    .clicked()
                {
                    self.update_packages(ctx, vec![package], false);
                }
                if self.settings.tools.has_override(package)
                    && icon_button(ui, "Use Windows PATH", Icon::Tools, enabled, false).clicked()
                {
                    self.settings.tools.auto(package);
                    self.tools_message.clear();
                    self.save();
                    self.check_tools(ctx);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(RichText::new(package.label()).size(16.0).strong());
                    ui.label(RichText::new(role).size(12.5).color(DIM));
                });
            },
        );

        for kind in Kind::ALL.into_iter().filter(|kind| package.contains(*kind)) {
            ui.add_space(6.0);
            let details = self.tools.get(kind).cloned();
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 34.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    if icon_button(
                        ui,
                        &format!("Locate {}…", kind.name()),
                        Icon::Folder,
                        enabled,
                        false,
                    )
                    .clicked()
                    {
                        self.choose(ctx, PickerTarget::Tool(kind));
                    }
                    let avail = ui.available_width().max(80.0);
                    ui.allocate_ui_with_layout(
                        vec2(avail, 28.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_min_width(avail);
                            if package == Package::Ffmpeg {
                                pill(ui, kind.name(), DIM, FIELD, RULE);
                            }
                            if let Some(tool) = &details {
                                let line = format!("{}  ·  {}", tool.version, tool.source);
                                ui.add(
                                    egui::Label::new(RichText::new(&line).color(GREEN).size(13.0))
                                        .truncate(),
                                )
                                .on_hover_text(line);
                            } else if self.scan.is_some() {
                                ui.label(RichText::new("Checking…").color(DIM).size(13.0));
                            } else {
                                let issue = self.tools.issue(kind);
                                ui.add(
                                    egui::Label::new(RichText::new(issue).color(RED).size(13.0))
                                        .truncate(),
                                )
                                .on_hover_text(issue);
                            }
                        },
                    );
                },
            );
            if let Some(tool) = details {
                let path = dialog::clean_path(&tool.path);
                ui.add_space(2.0);
                Frame::none()
                    .fill(FIELD)
                    .stroke(Stroke::new(1.0_f32, RULE))
                    .rounding(6.0)
                    .inner_margin(Margin::symmetric(10.0, 4.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.add(
                            egui::Label::new(
                                RichText::new(&path).monospace().color(DIM).size(12.0),
                            )
                            .truncate(),
                        )
                        .on_hover_text(format!("{path}\nRight-click to copy path"))
                        .context_menu(|ui| {
                            if ui.button("Copy path").action().clicked() {
                                ui.output_mut(|output| output.copied_text = path.clone());
                                ui.close_menu();
                            }
                        });
                    });
            }
        }

        if package == Package::Deno
            && let Some(("node", tool)) = &self.tools.runtime
        {
            ui.add_space(6.0);
            let runtime_path = dialog::clean_path(&tool.path);
            ui.horizontal_wrapped(|ui| {
                pill(
                    ui,
                    &format!(
                        "Active fallback: Node.js {} · {}",
                        tool.version, tool.source
                    ),
                    GREEN,
                    GREEN_BG,
                    GREEN.gamma_multiply(0.4),
                );
            })
            .response
            .on_hover_text(runtime_path);
        }
    }
}

fn style(ctx: &Context) -> egui::Style {
    let mut style = (*ctx.style()).clone();
    style.animation_time = 0.14;
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.button_padding = vec2(12.0, 6.0);
    style.spacing.interact_size.y = 32.0;
    style.spacing.scroll = egui::style::ScrollStyle::solid();
    style.spacing.scroll.floating = false;
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.bar_inner_margin = 9.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
    style.spacing.scroll.handle_min_length = 28.0;

    style.visuals = egui::Visuals::dark();
    let visuals = &mut style.visuals;
    visuals.override_text_color = Some(TEXT);
    visuals.extreme_bg_color = FIELD;
    visuals.panel_fill = BACK;
    visuals.window_fill = RAIL;
    visuals.window_stroke = Stroke::new(1.0_f32, RULE);
    visuals.window_rounding = egui::Rounding::same(8.0);
    visuals.hyperlink_color = ROSE;
    visuals.selection.bg_fill = ROSE_BG;
    visuals.selection.stroke = Stroke::new(1.5_f32, ROSE);
    visuals.widgets.inactive.weak_bg_fill = FIELD;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, RULE);
    visuals.widgets.hovered.weak_bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, DIM);
    visuals.widgets.active.weak_bg_fill = ROSE_BG;
    visuals.widgets.active.bg_fill = ROSE_BG;
    visuals.widgets.open.weak_bg_fill = FIELD;
    visuals.widgets.hovered.expansion = 0.0;
    visuals.widgets.active.expansion = 0.0;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ROSE);
    for (name, size) in [
        (egui::TextStyle::Heading, 28.0),
        (egui::TextStyle::Body, 14.0),
        (egui::TextStyle::Button, 14.0),
        (egui::TextStyle::Small, 12.0),
    ] {
        style
            .text_styles
            .insert(name, egui::FontId::proportional(size));
    }
    style
        .text_styles
        .insert(egui::TextStyle::Monospace, egui::FontId::monospace(12.0));
    style
}

fn header(ui: &mut Ui, heading: &str, subtitle: &str) {
    ui.label(RichText::new(heading).size(28.0).strong());
    ui.add_space(4.0);
    ui.label(RichText::new(subtitle).color(DIM).size(13.5));
    ui.add_space(16.0);
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        self.remember_window(ctx);
        if let Some(limits) = Limits::read(self.owner)
            && self.limits != Some(limits)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(limits.min.into()));
            ctx.send_viewport_cmd(egui::ViewportCommand::MaxInnerSize(limits.max.into()));
            self.limits = Some(limits);
        }
        self.navigation(ctx);
        egui::CentralPanel::default()
            .frame(Frame::none().fill(BACK).inner_margin(Margin {
                left: 24.0,
                right: 20.0,
                top: 20.0,
                bottom: 20.0,
            }))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_source(self.page.label())
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.page {
                        Page::Music => self.form(ctx, ui, Media::Music),
                        Page::Video => self.form(ctx, ui, Media::Video),
                        Page::Tools => self.tools_page(ctx, ui),
                        Page::About => self.about_page(ctx, ui),
                    });
            });
    }
}

impl App {
    fn about_page(&mut self, ctx: &Context, ui: &mut Ui) {
        let busy = self.busy() || self.updater.is_some();
        let checking = self.app_update_check.is_some();
        let updating = self.app_updater.is_some();
        let install_kind = self.install_kind;
        let available = self.available_update.clone();
        let status = self.app_update_status.clone();
        let updating_label = self
            .app_updater
            .as_ref()
            .map(|worker| (worker.label.clone(), worker.cancel.load(Ordering::Relaxed)));

        let reg_stats = self.registry_stats;
        let state_dir = storage::state_root().ok();
        let pruning = self.prune_rx.is_some();
        let prune_status = self.prune_status.clone();
        let mut prune_clicked = false;

        about(
            ui,
            self.icon.id(),
            |ui| {
                surface(ui, |ui| {
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 34.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            if let Some((label, cancelling)) = &updating_label {
                                if icon_button(
                                    ui,
                                    if *cancelling { "Cancelling…" } else { "Cancel" },
                                    Icon::Close,
                                    !*cancelling,
                                    false,
                                )
                                .clicked()
                                    && let Some(worker) = &self.app_updater
                                {
                                    worker.cancel.store(true, Ordering::Relaxed);
                                }
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.add(egui::Spinner::new().color(ROSE).size(14.0));
                                    ui.label(RichText::new(label).color(ROSE).strong());
                                });
                                return;
                            }

                            if let Some(info) = &available {
                                let update_label = match install_kind {
                                    InstallKind::Installed => "Install update",
                                    InstallKind::Portable => "Update portable EXE",
                                };
                                if icon_button(ui, update_label, Icon::Download, !busy, true)
                                    .on_hover_text(
                                        "Downloads and verifies the latest release from GitHub, replaces the old app version, and preserves all preferences.",
                                    )
                                    .clicked()
                                {
                                    self.start_app_update(ctx);
                                }
                                if icon_button(ui, "Release notes", Icon::External, true, false)
                                    .clicked()
                                {
                                    ui.ctx().open_url(egui::OpenUrl::new_tab(
                                        info.release_url.clone(),
                                    ));
                                }
                            }
                            if icon_button(
                                ui,
                                if checking {
                                    "Checking…"
                                } else {
                                    "Check for updates"
                                },
                                Icon::Refresh,
                                !checking && !updating,
                                false,
                            )
                            .clicked()
                            {
                                self.check_app_update(ctx, true);
                            }

                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.label(RichText::new("App updates").size(16.0).strong());
                                pill(ui, install_kind.label(), DIM, FIELD, RULE);
                                if checking {
                                    ui.add(egui::Spinner::new().color(ROSE).size(14.0));
                                }
                            });
                        },
                    );

                    ui.add_space(6.0);
                    if let Some((is_error, text)) = &status {
                        let color = if *is_error {
                            RED
                        } else if available.is_some() {
                            ROSE
                        } else {
                            GREEN
                        };
                        ui.label(RichText::new(text).color(color).size(13.0));
                    } else {
                        let summary = match install_kind {
                            InstallKind::Installed => {
                                "Installed updates run setup cleanly over the existing folder and preserve all settings."
                            }
                            InstallKind::Portable => {
                                "Portable updates verify the new executable, remove the previous version, and keep all settings."
                            }
                        };
                        ui.label(RichText::new(summary).color(DIM).size(13.0));
                    }
                });
            },
            |ui| {
                surface(ui, |ui| {
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 34.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            if let Some(dir) = &state_dir
                                && dir.is_dir()
                                && icon_button(ui, "Open data folder", Icon::Folder, true, false)
                                    .on_hover_text(dialog::clean_path(dir))
                                    .clicked()
                            {
                                let _ = dialog::open_folder(dir);
                            }
                            if reg_stats.entries > 0
                                && icon_button(
                                    ui,
                                    if pruning { "Cleaning…" } else { "Prune stale" },
                                    Icon::Refresh,
                                    !busy && !pruning,
                                    false,
                                )
                                .on_hover_text(
                                    "Removes entries for playlist folders deleted from mounted drives while keeping unplugged drive history safe.",
                                )
                                .clicked()
                            {
                                prune_clicked = true;
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.label(
                                    RichText::new("Local registry & staging")
                                        .size(16.0)
                                        .strong(),
                                );
                                pill(
                                    ui,
                                    "Clean media folders",
                                    GREEN,
                                    GREEN_BG,
                                    GREEN.gamma_multiply(0.4),
                                );
                            });
                        },
                    );
                    ui.add_space(6.0);
                    let stats_line = if reg_stats.entries == 0 && reg_stats.playlists == 0 {
                        "No playlist history recorded yet. Playlist IDs, track indexes, locks, and temp staging stay in Local AppData so download folders contain media only.".to_owned()
                    } else {
                        format!(
                            "{} tracked {} · {} {} · {} registry log on C: drive (download folders stay media-only)",
                            reg_stats.entries,
                            if reg_stats.entries == 1 {
                                "item"
                            } else {
                                "items"
                            },
                            reg_stats.playlists,
                            if reg_stats.playlists == 1 {
                                "playlist"
                            } else {
                                "playlists"
                            },
                            storage::format_bytes(reg_stats.bytes)
                        )
                    };
                    ui.label(RichText::new(stats_line).color(DIM).size(13.0));
                    if let Some((is_error, msg)) = &prune_status {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(msg)
                                .color(if *is_error { RED } else { GREEN })
                                .size(12.5),
                        );
                    }
                    if install_kind == InstallKind::Installed {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Installed per-user with native Windows uninstaller (unins000.exe).")
                                .color(DIM)
                                .size(12.5),
                        );
                    }
                });
            },
        );
        if prune_clicked {
            self.prune_registry(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[path = "path_smoke.rs"]
    mod path_smoke;

    fn dummy_app(ctx: &Context) -> App {
        ctx.set_style(style(ctx));
        let image = egui::ColorImage::new([16, 16], egui::Color32::from_rgb(248, 169, 185));
        let icon = ctx.load_texture("test-icon", image, egui::TextureOptions::LINEAR);
        App {
            owner: 0,
            icon,
            settings: Settings::default(),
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
            limits: None,
            music_stats: FolderStats::default(),
            video_stats: FolderStats::default(),
            stats_rx: [None, None],
            registry_stats: RegistryStats::default(),
            registry_rx: None,
            prune_rx: None,
            prune_status: None,
            stats_refreshed_for_finished: false,
            install_kind: InstallKind::Portable,
            app_update_check: None,
            available_update: None,
            app_update_status: None,
            app_update_dismissed: false,
            app_updater: None,
        }
    }

    fn render_at(app: &mut App, ctx: &Context, size: [f32; 2]) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(size[0], size[1]),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            app.navigation(ctx);
            egui::CentralPanel::default()
                .frame(Frame::none().fill(BACK).inner_margin(Margin {
                    left: 24.0,
                    right: 20.0,
                    top: 20.0,
                    bottom: 20.0,
                }))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_source(app.page.label())
                        .auto_shrink([false, false])
                        .show(ui, |ui| match app.page {
                            Page::Music => app.form(ctx, ui, Media::Music),
                            Page::Video => app.form(ctx, ui, Media::Video),
                            Page::Tools => app.tools_page(ctx, ui),
                            Page::About => app.about_page(ctx, ui),
                        });
                });
        });
    }

    #[test]
    fn all_pages_and_status_states_render_cleanly_across_window_sizes() {
        let ctx = Context::default();
        let mut app = dummy_app(&ctx);
        assert!(!ctx.style().spacing.scroll.floating);

        for size in [[1008.0, 560.0], [1440.0, 860.0], [700.0, 520.0]] {
            for page in Page::ALL {
                app.page = page;
                render_at(&mut app, &ctx, size);
            }
        }

        for (media, playlist, progress) in [
            (
                Media::Music,
                false,
                Progress {
                    phase: "Download complete",
                    title: "One Song".into(),
                    added: 1,
                    skipped: 0,
                    directory: Some(std::env::temp_dir()),
                    finished: true,
                    ..Progress::default()
                },
            ),
            (
                Media::Video,
                true,
                Progress {
                    phase: "Already up to date",
                    added: 0,
                    skipped: 2,
                    directory: Some(std::env::temp_dir()),
                    finished: true,
                    ..Progress::default()
                },
            ),
            (
                Media::Music,
                true,
                Progress {
                    phase: "Downloading",
                    title: "Track 51 - Long Playlist Test".into(),
                    item_index: Some(51),
                    item_total: Some(150),
                    percent: Some(0.55),
                    transferred: "3.10 MiB / 7.40 MiB".into(),
                    speed: "2.4MiB/s".into(),
                    added: 12,
                    skipped: 38,
                    saved_bytes: 72 * 1024 * 1024,
                    ..Progress::default()
                },
            ),
            (
                Media::Music,
                true,
                Progress {
                    phase: "Processing media",
                    title: "Track 52 - FFmpeg Postprocess".into(),
                    item_index: Some(52),
                    item_total: Some(150),
                    percent: None,
                    added: 13,
                    skipped: 38,
                    saved_bytes: 76 * 1024 * 1024,
                    ..Progress::default()
                },
            ),
            (
                Media::Video,
                false,
                Progress {
                    phase: "Download failed",
                    failed: 1,
                    diagnostic: "ERROR: Network timeout".into(),
                    finished: true,
                    error: true,
                    ..Progress::default()
                },
            ),
        ] {
            app.page = if media == Media::Music {
                Page::Music
            } else {
                Page::Video
            };
            app.download = Some(Download {
                media,
                playlist,
                progress: Arc::new(Mutex::new(progress)),
                cancel: Arc::new(AtomicBool::new(false)),
            });
            render_at(&mut app, &ctx, [1008.0, 560.0]);
        }

        app.install_kind = InstallKind::Installed;
        app.registry_stats = RegistryStats {
            folders: 3,
            playlists: 2,
            entries: 150,
            bytes: 7200,
        };
        app.music_link = "https://music.youtube.com/watch?v=abcdefghijk&list=PL_A01".to_owned();
        app.available_update = Some(ReleaseInfo {
            version: "9.9.9".into(),
            tag: "v9.9.9".into(),
            release_url: "https://github.com/Biraj2004/yt-rust-downloader/releases/tag/v9.9.9"
                .into(),
            setup: None,
            portable: None,
        });
        app.app_update_status = Some((false, "Version v9.9.9 is available.".into()));
        for page in [Page::Music, Page::About] {
            app.page = page;
            render_at(&mut app, &ctx, [1008.0, 560.0]);
        }
    }
}
