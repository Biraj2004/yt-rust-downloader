import { useState } from "react";
import { AnimatePresence, MotionConfig, motion } from "motion/react";
import {
  ArrowUpRight,
  BookOpen,
  CheckCircle,
  Cpu,
  DownloadSimple,
  FolderOpen,
  IconContext,
  Info,
  Lightning,
  List,
  LockKey,
  MusicNotes,
  ShieldCheck,
  SlidersHorizontal,
  VideoCamera,
  X,
} from "@phosphor-icons/react";

type ScreenKey = "music" | "video" | "tools" | "about";

interface ScreenTab {
  id: ScreenKey;
  label: string;
  caption: string;
  src: string;
  alt: string;
}

const SCREEN_TABS: ScreenTab[] = [
  {
    id: "music",
    label: "Music",
    caption: "Best MP3 quality (VBR 0) with metadata checked by default and live folder totals.",
    src: "assets/preview-music.png",
    alt: "YT Rust Downloader Music tab showing Single/Playlist toggle, destination size readout, and VBR 0 MP3 options",
  },
  {
    id: "video",
    label: "Video",
    caption: "MKV or MP4 up to 4K or best available, Auto stream copy or H.265, metadata on and subtitles optional.",
    src: "assets/preview-video.png",
    alt: "YT Rust Downloader Video tab showing format, resolution, codec, and metadata/subtitle checkboxes",
  },
  {
    id: "tools",
    label: "Tools",
    caption: "Auto-detects Windows PATH or fetches SHA-256 verified yt-dlp, FFmpeg, FFprobe, and Deno.",
    src: "assets/preview-tools.png",
    alt: "YT Rust Downloader Tools tab verifying yt-dlp, FFmpeg, and FFprobe paths",
  },
  {
    id: "about",
    label: "About",
    caption: "Native credits, open-source stack, and links aligned to the dark plum-rose theme.",
    src: "assets/preview-about.png",
    alt: "YT Rust Downloader About tab showing app version, capabilities, and project credits",
  },
];

const TELEMETRY = [
  {
    value: "4.49 MB",
    label: "Portable Windows x64 EXE",
    detail: "Single self-contained executable with embedded icon and RTSS overlay opt-out.",
  },
  {
    value: "29.3 MiB",
    label: "Idle private memory",
    detail: "61.4 MiB working set in Rust + egui vs 300–600+ MiB for Electron wrappers.",
  },
  {
    value: "0%",
    label: "Idle CPU draw",
    detail: "Event-driven egui rendering repaints only on input or worker progress events.",
  },
  {
    value: "~293 ms",
    label: "Cold window startup",
    detail: "Direct Win32 + glow OpenGL initialization with zero Chromium bootstrap.",
  },
];

const PIPELINE_STEPS = [
  {
    step: "01",
    title: "Event-driven egui frame",
    body: "The interface renders via glow OpenGL only when you interact or the worker posts progress, keeping idle CPU at 0% and preventing RTSS FPS overlay injection.",
  },
  {
    step: "02",
    title: "Strict URL & path checks",
    body: "Validates http/https schemes, official YouTube and YouTube Music hosts, 11-char video IDs, and public playlist IDs before spawning any process.",
  },
  {
    step: "03",
    title: "Isolated Win32 Job Object",
    body: "Launches yt-dlp with --ignore-config --no-plugin-dirs inside a Job Object that terminates the entire child tree instantly on Cancel or window close.",
  },
  {
    step: "04",
    title: "Lazy playlist & dual bars",
    body: "Streams per-item progress (percentage, MiB / MiB, speed) plus playlist item N / Total without preloading 150+ entries into memory.",
  },
  {
    step: "05",
    title: "Atomic .yt-rust-work staging",
    body: "Partial streams and FFmpeg muxing stay isolated inside .yt-rust-work until finished files pass processing and move cleanly to your folder.",
  },
  {
    step: "06",
    title: "ID-keyed refresh archive",
    body: "Playlist folders retain their [playlist_id] suffix so reruns rebuild a temporary skip archive from non-empty files on disk and fetch only additions.",
  },
];

const PLAYLIST_PRESETS = [
  {
    label: "Start (Item 1 / 150)",
    index: 1,
    total: 150,
    track: "01. Opening Theme — Studio Session",
    trackPct: 28,
    transferred: "2.10 MiB / 7.50 MiB",
    speed: "3.2 MiB/s",
    saved: 0,
    skipped: 0,
    savedBytes: "0 B",
  },
  {
    label: "Mid-run (Item 51 / 150)",
    index: 51,
    total: 150,
    track: "51. Midnight Horizon (Live Remaster)",
    trackPct: 64,
    transferred: "5.25 MiB / 8.20 MiB",
    speed: "4.1 MiB/s",
    saved: 12,
    skipped: 38,
    savedBytes: "89.4 MiB",
  },
  {
    label: "Complete (150 / 150)",
    index: 150,
    total: 150,
    track: "150. Encore Acoustic Finale",
    trackPct: 100,
    transferred: "",
    speed: "",
    saved: 112,
    skipped: 38,
    savedBytes: "842.6 MiB",
  },
];

const CREDITS = [
  {
    name: "Biraj Sarkar",
    role: "Creator & maintainer · YT Rust Downloader & simple-ytmusic-downloader",
    href: "https://github.com/Biraj2004",
  },
  {
    name: "ytm-rs",
    role: "by grapedjuice · Native Rust + egui architecture & efficiency direction",
    href: "https://github.com/grapedjuice/ytm-rs",
  },
  {
    name: "Seal",
    role: "by JunkFood02 · Focused media downloader UX inspiration",
    href: "https://github.com/JunkFood02/Seal",
  },
  {
    name: "yt-dlp",
    role: "Media & lazy playlist extraction engine",
    href: "https://github.com/yt-dlp/yt-dlp",
  },
  {
    name: "FFmpeg & Gyan Doshi",
    role: "Media muxing, tagging, H.265 encoding & verified Windows builds",
    href: "https://www.gyan.dev/ffmpeg/builds/",
  },
  {
    name: "Deno & egui",
    role: "YouTube JavaScript extraction runtime & immediate-mode desktop UI",
    href: "https://github.com/emilk/egui",
  },
];

const EASE = [0.22, 1, 0.36, 1] as const;
const RELEASES_URL = "https://github.com/Biraj2004/yt-rust-downloader/releases";
const REPO_URL = "https://github.com/Biraj2004/yt-rust-downloader";
const GUIDE_URL = "https://github.com/Biraj2004/yt-rust-downloader/blob/main/guide/USAGE.md";

export default function App() {
  const [activeTab, setActiveTab] = useState<ScreenKey>("music");
  const [playlistStage, setPlaylistStage] = useState(1);
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);

  const currentScreen = SCREEN_TABS.find((t) => t.id === activeTab) ?? SCREEN_TABS[0];
  const sim = PLAYLIST_PRESETS[playlistStage];
  const overallPct =
    sim.trackPct === 100
      ? 100
      : Math.round((((sim.index - 1) + sim.trackPct / 100) / sim.total) * 100);

  return (
    <MotionConfig reducedMotion="user">
      <IconContext.Provider value={{ size: 18, weight: "regular" }}>
        <div className="min-h-dvh bg-canvas text-ink font-sans">
          <header className="sticky top-0 z-40 border-b border-rule/80 bg-canvas/90 backdrop-blur-md">
            <div className="mx-auto flex h-17 max-w-7xl items-center justify-between gap-2 px-4 sm:gap-4 sm:px-6 lg:px-8">
              <a
                href="./"
                className="flex min-w-0 items-center gap-2 rounded-lg text-ink transition-opacity hover:opacity-90 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-rose sm:gap-3"
              >
                <img
                  src="assets/icon.svg"
                  alt=""
                  width={34}
                  height={34}
                  className="h-7.5 w-7.5 shrink-0 sm:h-8.5 sm:w-8.5"
                />
                <span className="truncate text-sm font-bold tracking-tight sm:text-base">
                  YT Rust Downloader
                </span>
              </a>

              <nav className="hidden items-center gap-7 text-sm font-medium text-muted lg:flex">
                <a href="#performance" className="transition-colors hover:text-ink">
                  Performance
                </a>
                <a href="#features" className="transition-colors hover:text-ink">
                  Features
                </a>
                <a href="#pipeline" className="transition-colors hover:text-ink">
                  Architecture
                </a>
                <a href="#security" className="transition-colors hover:text-ink">
                  Security
                </a>
              </nav>

              <div className="flex shrink-0 items-center gap-2 sm:gap-2.5">
                <a
                  href={REPO_URL}
                  className="hidden items-center gap-1.5 rounded-lg border border-rule bg-field px-3.5 py-2 text-sm font-semibold text-ink transition-colors hover:bg-surface-hover lg:inline-flex"
                >
                  GitHub
                  <ArrowUpRight size={15} />
                </a>
                <a
                  href={RELEASES_URL}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-rose px-2.5 py-1.5 text-xs font-bold text-canvas transition-colors hover:bg-rose-hover active:scale-[0.98] sm:gap-2 sm:px-4 sm:py-2 sm:text-sm"
                >
                  <DownloadSimple size={16} weight="bold" />
                  <span className="whitespace-nowrap">Download</span>
                </a>
                <button
                  type="button"
                  aria-label={mobileMenuOpen ? "Close menu" : "Open menu"}
                  onClick={() => setMobileMenuOpen((v) => !v)}
                  className="inline-flex h-8.5 w-8.5 items-center justify-center rounded-lg border border-rule bg-field text-ink lg:hidden sm:h-9 sm:w-9"
                >
                  {mobileMenuOpen ? <X size={18} /> : <List size={18} />}
                </button>
              </div>
            </div>

            <AnimatePresence>
              {mobileMenuOpen && (
                <motion.div
                  initial={{ opacity: 0, height: 0 }}
                  animate={{ opacity: 1, height: "auto" }}
                  exit={{ opacity: 0, height: 0 }}
                  transition={{ duration: 0.2, ease: EASE }}
                  className="overflow-hidden border-t border-rule bg-rail lg:hidden"
                >
                  <div className="flex flex-col gap-1 px-4 py-3 text-sm font-medium">
                    {[
                      ["#performance", "Performance"],
                      ["#features", "Features"],
                      ["#pipeline", "Architecture"],
                      ["#security", "Security"],
                    ].map(([href, label]) => (
                      <a
                        key={href}
                        href={href}
                        onClick={() => setMobileMenuOpen(false)}
                        className="rounded-lg px-3 py-2 text-muted transition-colors hover:bg-surface-hover hover:text-ink"
                      >
                        {label}
                      </a>
                    ))}
                    <a
                      href={REPO_URL}
                      className="mt-1 inline-flex items-center justify-between rounded-lg border border-rule bg-field px-3 py-2 text-ink"
                    >
                      <span>Project on GitHub</span>
                      <ArrowUpRight size={15} />
                    </a>
                  </div>
                </motion.div>
              )}
            </AnimatePresence>
          </header>

          <main>
            {/* Split Hero */}
            <section className="mx-auto max-w-7xl px-4 pt-10 pb-14 sm:px-6 lg:flex lg:min-h-[calc(100dvh-68px)] lg:items-center lg:gap-12 lg:px-8 lg:py-12">
              <motion.div
                initial={{ opacity: 0, y: 16 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.45, ease: EASE }}
                className="lg:w-[44%]"
              >
                <span className="inline-flex items-center gap-2 rounded-full border border-rose/30 bg-rose-bg/80 px-3 py-1 font-mono text-xs font-medium text-rose">
                  Windows 10 &amp; 11 · x64 · Native Rust
                </span>

                <h1 className="mt-4 text-4xl font-extrabold tracking-tight text-ink sm:text-5xl lg:text-[3.25rem] lg:leading-[1.08]">
                  Native speed for YouTube music and video.
                </h1>

                <p className="mt-4 max-w-[46ch] text-base leading-relaxed text-muted sm:text-lg">
                  A 4.49 MB Rust + egui app using 29 MiB idle RAM—saving best-quality MP3, 4K MKV,
                  and 150-track playlists cleanly to your folders.
                </p>

                <div className="mt-7 flex flex-wrap items-center gap-3">
                  <a
                    href={RELEASES_URL}
                    className="inline-flex items-center gap-2 rounded-lg bg-rose px-5 py-3 text-sm font-bold text-canvas transition-colors hover:bg-rose-hover active:scale-[0.98]"
                  >
                    <DownloadSimple size={18} weight="bold" />
                    <span>Download for Windows</span>
                  </a>
                  <a
                    href={GUIDE_URL}
                    className="inline-flex items-center gap-2 rounded-lg border border-rule bg-surface px-5 py-3 text-sm font-semibold text-ink transition-colors hover:bg-surface-hover active:scale-[0.98]"
                  >
                    <BookOpen size={18} />
                    <span>User guide</span>
                  </a>
                </div>
              </motion.div>

              <motion.div
                initial={{ opacity: 0, y: 20 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.55, delay: 0.08, ease: EASE }}
                className="mt-10 lg:mt-0 lg:w-[56%]"
              >
                <div className="rounded-xl border border-rule bg-surface p-3 shadow-2xl shadow-black/40 sm:p-4">
                  <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                    <div className="inline-flex rounded-lg border border-rule bg-field p-1">
                      {SCREEN_TABS.map((tab) => {
                        const selected = tab.id === activeTab;
                        return (
                          <button
                            key={tab.id}
                            type="button"
                            onClick={() => setActiveTab(tab.id)}
                            className={`cursor-pointer rounded-md px-3 py-1.5 text-xs font-semibold transition-colors sm:text-sm ${
                              selected
                                ? "bg-rose-bg text-rose ring-1 ring-rose/45"
                                : "text-muted hover:bg-surface-hover hover:text-ink"
                            }`}
                          >
                            {tab.label}
                          </button>
                        );
                      })}
                    </div>
                    <span className="font-mono text-xs text-muted">1008 × 560 · Solid Scrollbar</span>
                  </div>

                  <div className="relative aspect-[1278/747] overflow-hidden rounded-lg border border-rule bg-canvas">
                    <AnimatePresence mode="wait">
                      <motion.img
                        key={currentScreen.id}
                        src={currentScreen.src}
                        alt={currentScreen.alt}
                        initial={{ opacity: 0, scale: 0.99 }}
                        animate={{ opacity: 1, scale: 1 }}
                        exit={{ opacity: 0, scale: 0.99 }}
                        transition={{ duration: 0.2, ease: EASE }}
                        className="h-full w-full object-cover object-top"
                      />
                    </AnimatePresence>
                  </div>

                  <p className="mt-3 text-xs leading-relaxed text-muted sm:text-sm">
                    {currentScreen.caption}
                  </p>
                </div>
              </motion.div>
            </section>

            {/* Measured Performance & Native vs Electron Comparison */}
            <section id="performance" className="border-t border-rule/80 bg-rail/60 py-16 sm:py-20">
              <div className="mx-auto max-w-7xl px-4 sm:px-6 lg:px-8">
                <div className="max-w-2xl">
                  <h2 className="text-2xl font-bold tracking-tight text-ink sm:text-3xl">
                    Built in native Rust like ytm-rs—zero Chromium tax
                  </h2>
                  <p className="mt-3 text-sm leading-relaxed text-muted sm:text-base">
                    Inspired by the native <code className="font-mono text-rose">egui</code> architecture
                    of <a href="https://github.com/grapedjuice/ytm-rs" className="text-rose underline underline-offset-4 hover:text-rose-hover">ytm-rs</a>, every widget draws directly through GPU-accelerated OpenGL (<code className="font-mono text-ink">glow</code>) and native Win32 APIs.
                  </p>
                </div>

                <div className="mt-8 grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
                  {TELEMETRY.map((item) => (
                    <div
                      key={item.label}
                      className="rounded-xl border border-rule bg-surface p-5"
                    >
                      <div className="font-mono text-3xl font-bold tracking-tight text-rose">
                        {item.value}
                      </div>
                      <div className="mt-1.5 text-sm font-semibold text-ink">{item.label}</div>
                      <p className="mt-2 text-xs leading-relaxed text-muted">{item.detail}</p>
                    </div>
                  ))}
                </div>

                <div className="mt-8 grid grid-cols-1 gap-6 lg:grid-cols-2">
                  <div className="rounded-xl border border-rule bg-surface p-6">
                    <div className="flex items-center justify-between gap-2">
                      <h3 className="text-base font-bold text-ink">
                        Memory &amp; binary footprint on Windows x64
                      </h3>
                      <span className="rounded-full bg-green-bg px-2.5 py-0.5 font-mono text-xs font-semibold text-green">
                        Measured v1.0.2
                      </span>
                    </div>
                    <div className="mt-5 space-y-5">
                      <div>
                        <div className="mb-1.5 flex justify-between text-xs font-medium">
                          <span className="text-ink">YT Rust Downloader (Private RAM / Working Set)</span>
                          <span className="font-mono text-rose">29.3 / 61.4 MiB</span>
                        </div>
                        <div className="h-2.5 overflow-hidden rounded-full bg-field">
                          <div className="h-full w-[12%] rounded-full bg-rose" />
                        </div>
                      </div>
                      <div>
                        <div className="mb-1.5 flex justify-between text-xs font-medium">
                          <span className="text-muted">Typical Electron / WebView2 wrapper</span>
                          <span className="font-mono text-muted">350–600+ MiB</span>
                        </div>
                        <div className="h-2.5 overflow-hidden rounded-full bg-field">
                          <div className="h-full w-[88%] rounded-full bg-rule" />
                        </div>
                      </div>
                      <div>
                        <div className="mb-1.5 flex justify-between text-xs font-medium">
                          <span className="text-ink">Portable EXE size (YT Rust vs Electron bundle)</span>
                          <span className="font-mono text-rose">4.49 MB vs 140+ MB</span>
                        </div>
                        <div className="h-2.5 overflow-hidden rounded-full bg-field">
                          <div className="h-full w-[5%] rounded-full bg-green" />
                        </div>
                      </div>
                    </div>
                  </div>

                  <div className="rounded-xl border border-rule bg-surface p-6">
                    <h3 className="text-base font-bold text-ink">
                      Desktop polish inspired by native Rust apps
                    </h3>
                    <div className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2">
                      {[
                        [
                          "RTSS overlay opt-out",
                          "Exports RTSSHooksCompatibility = 0 so RivaTuner never draws FPS counters inside your window.",
                        ],
                        [
                          "DPI & screen bounds",
                          "Centers cleanly on the active monitor; expands up to work area without shrinking past 1008 × 560.",
                        ],
                        [
                          "Non-overlapping scrollbars",
                          "Solid ScrollStyle reserves dedicated gutter space so long tool lists and About cards never clip.",
                        ],
                        [
                          "Native COM dialogs",
                          "Uses Windows IFileOpenDialog for folder/tool picking and clean paths without verbatim prefixes.",
                        ],
                      ].map(([title, copy]) => (
                        <div key={title} className="rounded-lg border border-rule bg-field/80 p-3.5">
                          <div className="text-xs font-bold text-rose">{title}</div>
                          <p className="mt-1 text-xs leading-relaxed text-muted">{copy}</p>
                        </div>
                      ))}
                    </div>
                  </div>
                </div>
              </div>
            </section>

            {/* Features & Interactive 150-Song Playlist Progress Demo */}
            <section id="features" className="mx-auto max-w-7xl px-4 py-16 sm:px-6 sm:py-20 lg:px-8">
              <div className="max-w-2xl">
                <h2 className="text-2xl font-bold tracking-tight text-ink sm:text-3xl">
                  Built for single tracks and 150-song playlists alike
                </h2>
                <p className="mt-3 text-sm leading-relaxed text-muted sm:text-base">
                  Focused controls with smart defaults: metadata embedding enabled by default, subtitles optional, best MP3 VBR 0 quality, and dual progress tracking that stays compact.
                </p>
              </div>

              <div className="mt-8 grid grid-cols-1 gap-5 lg:grid-cols-12">
                {/* Interactive 150-Song Playlist Simulator */}
                <div className="rounded-xl border border-rule bg-surface p-6 lg:col-span-7">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div>
                      <span className="font-mono text-xs font-semibold text-rose">
                        Dual-Bar Playlist Telemetry
                      </span>
                      <h3 className="mt-1 text-lg font-bold text-ink">
                        How 150-song playlist progress renders cleanly
                      </h3>
                    </div>
                    <div className="inline-flex flex-wrap gap-1.5">
                      {PLAYLIST_PRESETS.map((preset, idx) => (
                        <button
                          key={preset.label}
                          type="button"
                          onClick={() => setPlaylistStage(idx)}
                          className={`cursor-pointer rounded-md border px-2.5 py-1 text-xs font-semibold transition-colors ${
                            playlistStage === idx
                              ? "border-rose/50 bg-rose-bg text-rose"
                              : "border-rule bg-field text-muted hover:text-ink"
                          }`}
                        >
                          {preset.label}
                        </button>
                      ))}
                    </div>
                  </div>

                  <p className="mt-2.5 text-xs leading-relaxed text-muted sm:text-sm">
                    yt-dlp streams <code className="font-mono text-ink">playlist_index</code>,{" "}
                    <code className="font-mono text-ink">n_entries</code>, downloaded bytes, and speed inside a single lazy pass—no 150-row UI bloat or extra API calls.
                  </p>

                  {/* Live Status Card Simulation */}
                  <div className="mt-5 rounded-xl border border-rule bg-rail p-4 sm:p-5">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex flex-wrap items-center gap-2">
                        {sim.trackPct === 100 ? (
                          <CheckCircle size={18} className="text-green" />
                        ) : (
                          <DownloadSimple size={18} className="text-rose" />
                        )}
                        <span
                          className={`text-sm font-bold ${
                            sim.trackPct === 100 ? "text-green" : "text-rose"
                          }`}
                        >
                          {sim.trackPct === 100 ? "Download complete" : "Downloading"}
                        </span>
                        <span className="rounded border border-rule bg-field px-2 py-0.5 text-xs font-semibold text-muted">
                          Music playlist
                        </span>
                        {sim.trackPct < 100 && (
                          <span className="rounded border border-rose/40 bg-rose-bg px-2 py-0.5 text-xs font-semibold text-rose">
                            Item {sim.index} / {sim.total}
                          </span>
                        )}
                      </div>

                      <span className="inline-flex items-center gap-1.5 rounded-lg border border-rule bg-field px-3 py-1 text-xs font-semibold text-ink">
                        {sim.trackPct === 100 ? (
                          <>
                            <FolderOpen size={14} /> Open folder
                          </>
                        ) : (
                          "Cancel"
                        )}
                      </span>
                    </div>

                    <div className="mt-2.5 truncate text-sm text-ink">
                      {sim.trackPct === 100
                        ? "Playlist folder: Late Night Mix [PL_960656]"
                        : sim.track}
                    </div>

                    {sim.trackPct < 100 && (
                      <>
                        <div className="mt-3 flex items-center gap-3">
                          <div className="h-2 flex-1 overflow-hidden rounded-full bg-field">
                            <motion.div
                              animate={{ width: `${sim.trackPct}%` }}
                              transition={{ duration: 0.35, ease: EASE }}
                              className="h-full rounded-full bg-rose"
                            />
                          </div>
                          <span className="w-10 text-right font-mono text-xs text-ink">
                            {sim.trackPct}%
                          </span>
                        </div>

                        <div className="mt-2 flex items-center gap-3">
                          <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-field">
                            <motion.div
                              animate={{ width: `${overallPct}%` }}
                              transition={{ duration: 0.35, ease: EASE }}
                              className="h-full rounded-full bg-rose/75"
                            />
                          </div>
                          <span className="font-mono text-[11px] text-muted whitespace-nowrap">
                            Playlist {overallPct}% ({sim.saved + sim.skipped} / {sim.total})
                          </span>
                        </div>
                      </>
                    )}

                    <div className="mt-3 flex flex-wrap gap-2">
                      {sim.saved > 0 && (
                        <span className="rounded border border-green/40 bg-green-bg px-2.5 py-0.5 text-xs font-semibold text-green">
                          {sim.saved} {sim.saved === 1 ? "file" : "files"} saved ({sim.savedBytes})
                        </span>
                      )}
                      {sim.skipped > 0 && (
                        <span className="rounded border border-rule bg-field px-2.5 py-0.5 text-xs font-semibold text-muted">
                          {sim.skipped} files already present
                        </span>
                      )}
                      {sim.transferred && (
                        <span className="rounded border border-rule bg-field px-2.5 py-0.5 font-mono text-xs text-muted">
                          {sim.transferred}
                        </span>
                      )}
                      {sim.speed && (
                        <span className="rounded border border-rose/40 bg-rose-bg px-2.5 py-0.5 font-mono text-xs text-rose">
                          {sim.speed}
                        </span>
                      )}
                    </div>
                  </div>
                </div>

                {/* Music & Video Capabilities */}
                <div className="flex flex-col gap-5 lg:col-span-5">
                  <div className="rounded-xl border border-rule bg-surface p-6">
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-2.5">
                        <MusicNotes size={20} className="text-rose" />
                        <h3 className="text-base font-bold text-ink">Music — Best MP3 (VBR 0)</h3>
                      </div>
                      <span className="rounded bg-green-bg px-2 py-0.5 text-xs font-semibold text-green">
                        Audio quality 0
                      </span>
                    </div>
                    <p className="mt-2.5 text-sm leading-relaxed text-muted">
                      Extracts audio at yt-dlp&apos;s highest VBR MP3 quality (<code className="font-mono text-ink">--audio-quality 0</code>). Choose <strong className="text-ink">Title – Artist</strong> or <strong className="text-ink">Title only</strong>, with <strong className="text-ink">Embed metadata</strong> enabled by default for tags and cover art.
                    </p>
                  </div>

                  <div className="rounded-xl border border-rule bg-surface p-6">
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-2.5">
                        <VideoCamera size={20} className="text-rose" />
                        <h3 className="text-base font-bold text-ink">Video — MKV &amp; MP4 up to 4K</h3>
                      </div>
                      <span className="rounded bg-field px-2 py-0.5 text-xs font-semibold text-muted">
                        Auto / H.265
                      </span>
                    </div>
                    <p className="mt-2.5 text-sm leading-relaxed text-muted">
                      Remuxes original streams cleanly by default or transcodes to H.265 via FFmpeg. <strong className="text-ink">Embed metadata</strong> (chapters &amp; thumbnails) defaults on; <strong className="text-ink">Embed subtitles</strong> defaults off.
                    </p>
                  </div>

                  <div className="rounded-xl border border-rule bg-surface p-6">
                    <div className="flex items-center gap-2.5">
                      <FolderOpen size={20} className="text-rose" />
                      <h3 className="text-base font-bold text-ink">Live folder sizes &amp; separate paths</h3>
                    </div>
                    <p className="mt-2.5 text-sm leading-relaxed text-muted">
                      Music and Video remember independent folders and scan media file counts and total size on disk asynchronously without blocking the UI.
                    </p>
                  </div>
                </div>
              </div>
            </section>

            {/* Architecture & Pipeline */}
            <section id="pipeline" className="border-t border-rule/80 bg-rail/60 py-16 sm:py-20">
              <div className="mx-auto max-w-7xl px-4 sm:px-6 lg:px-8">
                <div className="max-w-2xl">
                  <h2 className="text-2xl font-bold tracking-tight text-ink sm:text-3xl">
                    How rendering, workers, and disk state interact
                  </h2>
                  <p className="mt-3 text-sm leading-relaxed text-muted sm:text-base">
                    One responsive UI thread, one bounded background worker per active download, and explicit Windows process ownership.
                  </p>
                </div>

                <div className="mt-8 overflow-hidden rounded-xl border border-rule bg-canvas p-3 sm:p-5">
                  <img
                    src="assets/flows.svg"
                    alt="Architecture flow diagram from native Windows UI through Job Object worker, yt-dlp, FFmpeg, and atomic staging"
                    className="mx-auto h-auto w-full max-w-4xl"
                  />
                </div>

                <div className="mt-8 grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
                  {PIPELINE_STEPS.map((item) => (
                    <div
                      key={item.step}
                      className="rounded-xl border border-rule bg-surface p-5"
                    >
                      <div className="flex items-center gap-2.5">
                        <span className="font-mono text-xs font-bold text-rose">{item.step}</span>
                        <h3 className="text-sm font-bold text-ink">{item.title}</h3>
                      </div>
                      <p className="mt-2 text-xs leading-relaxed text-muted sm:text-sm">
                        {item.body}
                      </p>
                    </div>
                  ))}
                </div>
              </div>
            </section>

            {/* Security & Privacy + Setup */}
            <section id="security" className="mx-auto max-w-7xl px-4 py-16 sm:px-6 sm:py-20 lg:px-8">
              <div className="grid grid-cols-1 gap-8 lg:grid-cols-12">
                <div className="lg:col-span-7">
                  <h2 className="text-2xl font-bold tracking-tight text-ink sm:text-3xl">
                    Hardened for daily Windows use
                  </h2>
                  <p className="mt-3 max-w-[58ch] text-sm leading-relaxed text-muted sm:text-base">
                    Zero accounts, zero background daemons, and verifiable binaries at every step.
                  </p>

                  <div className="mt-6 grid grid-cols-1 gap-4 sm:grid-cols-2">
                    {[
                      [
                        ShieldCheck,
                        "SHA-256 verified engine installs",
                        "Managed yt-dlp, FFmpeg, and Deno downloads use HTTPS-only curl and certutil SHA-256 verification before atomic activation.",
                      ],
                      [
                        LockKey,
                        "Strict URL & argument isolation",
                        "Rejects non-YouTube hosts, credentials, and extra ports; always passes -- before URLs and --ignore-config --no-plugin-dirs.",
                      ],
                      [
                        Cpu,
                        "Job Object process cleanup",
                        "Cancelling or closing the app immediately terminates yt-dlp, FFmpeg, and Deno child processes via Win32 Job Objects.",
                      ],
                      [
                        Lightning,
                        "Directory lock & safe names",
                        "Exclusive file locks coordinate simultaneous instances; playlist folder titles sanitize reserved Windows characters.",
                      ],
                    ].map(([IconComp, title, copy]) => {
                      const IconElement = IconComp as typeof ShieldCheck;
                      return (
                        <div key={title as string} className="rounded-xl border border-rule bg-surface p-4.5">
                          <div className="flex items-center gap-2 text-sm font-bold text-ink">
                            <IconElement size={18} className="text-rose" />
                            <span>{title as string}</span>
                          </div>
                          <p className="mt-2 text-xs leading-relaxed text-muted">{copy as string}</p>
                        </div>
                      );
                    })}
                  </div>
                </div>

                <div className="rounded-xl border border-rule bg-surface p-6 lg:col-span-5">
                  <div className="flex items-center gap-2 text-rose">
                    <SlidersHorizontal size={20} />
                    <span className="text-xs font-semibold">Quick Start</span>
                  </div>
                  <h3 className="mt-2 text-xl font-bold text-ink">Ready in under a minute</h3>
                  <ol className="mt-4 space-y-3 text-sm text-muted">
                    <li className="flex gap-3">
                      <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-rose-bg font-mono text-xs font-bold text-rose">
                        1
                      </span>
                      <span>
                        Download the portable <strong className="text-ink">Windows x64 EXE</strong> or per-user installer from GitHub Releases.
                      </span>
                    </li>
                    <li className="flex gap-3">
                      <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-rose-bg font-mono text-xs font-bold text-rose">
                        2
                      </span>
                      <span>
                        Open <strong className="text-ink">Tools</strong> to verify existing Windows PATH binaries or click <strong className="text-ink">Set up missing tools</strong>.
                      </span>
                    </li>
                    <li className="flex gap-3">
                      <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-rose-bg font-mono text-xs font-bold text-rose">
                        3
                      </span>
                      <span>
                        Paste any public YouTube or YouTube Music link, pick your folder, and press <strong className="text-ink">Enter</strong>.
                      </span>
                    </li>
                  </ol>

                  <div className="mt-6 flex flex-wrap gap-3">
                    <a
                      href={RELEASES_URL}
                      className="inline-flex items-center gap-2 rounded-lg bg-rose px-4 py-2.5 text-sm font-bold text-canvas transition-colors hover:bg-rose-hover"
                    >
                      <DownloadSimple size={17} weight="bold" />
                      <span>Get Windows x64</span>
                    </a>
                    <a
                      href={GUIDE_URL}
                      className="inline-flex items-center gap-2 rounded-lg border border-rule bg-field px-4 py-2.5 text-sm font-semibold text-ink transition-colors hover:bg-surface-hover"
                    >
                      <Info size={17} />
                      <span>Read full guide</span>
                    </a>
                  </div>
                </div>
              </div>
            </section>

            {/* Credits & Open Source */}
            <section id="credits" className="border-t border-rule/80 bg-rail/60 py-14 sm:py-16">
              <div className="mx-auto max-w-7xl px-4 sm:px-6 lg:px-8">
                <div className="flex flex-col justify-between gap-2 sm:flex-row sm:items-end">
                  <div>
                    <h2 className="text-xl font-bold tracking-tight text-ink sm:text-2xl">
                      Credits &amp; Open Source
                    </h2>
                    <p className="mt-1.5 text-sm text-muted">
                      Built and maintained by{" "}
                      <a
                        href="https://github.com/Biraj2004"
                        className="font-semibold text-rose hover:underline"
                      >
                        Biraj Sarkar
                      </a>{" "}
                      under the MIT License, standing on open-source tools and inspiration.
                    </p>
                  </div>
                  <a
                    href="https://github.com/Biraj2004/simple-ytmusic-downloader"
                    className="inline-flex items-center gap-1.5 text-xs font-semibold text-rose hover:underline"
                  >
                    <span>Original simple-ytmusic-downloader</span>
                    <ArrowUpRight size={14} />
                  </a>
                </div>

                <div className="mt-6 grid grid-cols-1 gap-3.5 sm:grid-cols-2 lg:grid-cols-3">
                  {CREDITS.map((credit) => (
                    <a
                      key={credit.name}
                      href={credit.href}
                      className="group flex items-center justify-between gap-3 rounded-xl border border-rule bg-surface px-4 py-3.5 transition-colors hover:border-muted/60 hover:bg-surface-hover"
                    >
                      <div className="min-w-0">
                        <div className="truncate text-sm font-bold text-ink group-hover:text-rose">
                          {credit.name}
                        </div>
                        <div className="mt-0.5 truncate text-xs text-muted">{credit.role}</div>
                      </div>
                      <ArrowUpRight
                        size={16}
                        className="shrink-0 text-muted transition-colors group-hover:text-rose"
                      />
                    </a>
                  ))}
                </div>
              </div>
            </section>
          </main>

          <footer className="border-t border-rule/80 bg-rail py-8">
            <div className="mx-auto flex max-w-7xl flex-col justify-between gap-4 px-4 text-xs text-muted sm:flex-row sm:items-center sm:px-6 lg:px-8">
              <div className="flex items-center gap-2.5">
                <img src="assets/icon.svg" alt="" width={22} height={22} />
                <span>
                  YT Rust Downloader · © 2026{" "}
                  <a href="https://github.com/Biraj2004" className="text-rose hover:underline">
                    Biraj Sarkar
                  </a>{" "}
                  · Inspired by{" "}
                  <a
                    href="https://github.com/grapedjuice/ytm-rs"
                    className="text-rose hover:underline"
                  >
                    ytm-rs
                  </a>{" "}
                  and{" "}
                  <a
                    href="https://github.com/JunkFood02/Seal"
                    className="text-rose hover:underline"
                  >
                    Seal
                  </a>
                </span>
              </div>
              <div className="flex flex-wrap gap-5">
                <a href={REPO_URL} className="hover:text-ink">
                  Source
                </a>
                <a href={GUIDE_URL} className="hover:text-ink">
                  User guide
                </a>
                <a
                  href="https://github.com/Biraj2004/yt-rust-downloader/blob/main/LICENSE"
                  className="hover:text-ink"
                >
                  MIT License
                </a>
                <a
                  href="https://github.com/Biraj2004/yt-rust-downloader/blob/main/guide/THIRD_PARTY.md"
                  className="hover:text-ink"
                >
                  Third-party licenses
                </a>
              </div>
            </div>
          </footer>
        </div>
      </IconContext.Provider>
    </MotionConfig>
  );
}
