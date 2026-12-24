import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { ArrowDown } from "@phosphor-icons/react/dist/csr/ArrowDown";
import { ArrowDownRight } from "@phosphor-icons/react/dist/csr/ArrowDownRight";
import { ArrowUpRight } from "@phosphor-icons/react/dist/csr/ArrowUpRight";
import { ArrowsOut } from "@phosphor-icons/react/dist/csr/ArrowsOut";
import { CaretLeft } from "@phosphor-icons/react/dist/csr/CaretLeft";
import { CaretRight } from "@phosphor-icons/react/dist/csr/CaretRight";
import { Check } from "@phosphor-icons/react/dist/csr/Check";
import { Copy } from "@phosphor-icons/react/dist/csr/Copy";
import { Desktop } from "@phosphor-icons/react/dist/csr/Desktop";
import { DownloadSimple } from "@phosphor-icons/react/dist/csr/DownloadSimple";
import { FilmStrip } from "@phosphor-icons/react/dist/csr/FilmStrip";
import { FolderOpen } from "@phosphor-icons/react/dist/csr/FolderOpen";
import { GithubLogo } from "@phosphor-icons/react/dist/csr/GithubLogo";
import { Info } from "@phosphor-icons/react/dist/csr/Info";
import { List } from "@phosphor-icons/react/dist/csr/List";
import { MagnifyingGlassMinus } from "@phosphor-icons/react/dist/csr/MagnifyingGlassMinus";
import { MagnifyingGlassPlus } from "@phosphor-icons/react/dist/csr/MagnifyingGlassPlus";
import { MusicNote } from "@phosphor-icons/react/dist/csr/MusicNote";
import { ShieldCheck } from "@phosphor-icons/react/dist/csr/ShieldCheck";
import { SlidersHorizontal } from "@phosphor-icons/react/dist/csr/SlidersHorizontal";
import { X } from "@phosphor-icons/react/dist/csr/X";
import { MotionConfig, motion, useReducedMotion } from "motion/react";

const REPO = "https://github.com/Biraj2004/yt-rust-downloader";
const GUIDE = REPO + "/blob/main/guide/USAGE.md";
const RELEASES_API =
  "https://api.github.com/repos/Biraj2004/yt-rust-downloader/releases/latest";
const EASE_OUT: [number, number, number, number] = [0.23, 1, 0.32, 1];
const BUILD_VERSION = __APP_VERSION__;

interface ReleaseState {
  version: string;
  releaseUrl: string;
}

function compareSemver(a: string, b: string): number {
  const pa = a.split(".").map(Number);
  const pb = b.split(".").map(Number);
  for (let i = 0; i < 3; i++) {
    const diff = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

function useLatestRelease(): ReleaseState {
  const [release, setRelease] = useState<ReleaseState>({
    version: BUILD_VERSION,
    releaseUrl: `${REPO}/releases/latest`,
  });

  useEffect(() => {
    const cacheKey = "ytrd-latest-release";
    try {
      const cached = sessionStorage.getItem(cacheKey);
      if (cached) {
        const parsed = JSON.parse(cached) as ReleaseState;
        if (
          parsed.version &&
          compareSemver(parsed.version, BUILD_VERSION) >= 0
        ) {
          setRelease(parsed);
          return;
        }
      }
    } catch {
      // Ignore storage failures in restricted contexts.
    }

    const controller = new AbortController();
    fetch(RELEASES_API, {
      signal: controller.signal,
      headers: { Accept: "application/vnd.github+json" },
    })
      .then((res) => (res.ok ? res.json() : null))
      .then((data) => {
        if (!data || typeof data.tag_name !== "string") return;
        const match = data.tag_name.trim().match(/^v?(\d+\.\d+\.\d+)$/);
        if (!match) return;
        const nextVersion = match[1];
        const htmlUrl =
          typeof data.html_url === "string" &&
          data.html_url.startsWith(`${REPO}/releases/`)
            ? data.html_url
            : `${REPO}/releases/latest`;
        if (compareSemver(nextVersion, BUILD_VERSION) >= 0) {
          const next = { version: nextVersion, releaseUrl: htmlUrl };
          setRelease(next);
          try {
            sessionStorage.setItem(cacheKey, JSON.stringify(next));
          } catch {
            // Ignore storage failures.
          }
        }
      })
      .catch(() => {
        // Offline or rate-limited: silently retain build version from Cargo.toml.
      });

    return () => controller.abort();
  }, []);

  return release;
}

const screens = [
  {
    name: "Music",
    icon: MusicNote,
    file: "music",
    description:
      "MP3 VBR 0 extraction with optional tags and square cover art, saved to media-only folders",
  },
  {
    name: "Video",
    icon: FilmStrip,
    file: "video",
    description:
      "MKV or MP4 up to 4K or best available, with stream copy or H.265 and optional captions",
  },
  {
    name: "Tools",
    icon: SlidersHorizontal,
    file: "tools",
    description:
      "Inspect PATH engines, add managed tools to Windows User PATH, and verify SHA-256 checksums",
  },
  {
    name: "About",
    icon: Info,
    file: "about",
    description:
      "Release details, verified in-app updates, local registry metrics, and open-source credits",
  },
];
const screenshotSize = { width: 1488, height: 903 };

function ScreenshotImage({
  file,
  name,
  priority = false,
}: {
  file: string;
  name: string;
  priority?: boolean;
}) {
  const [failed, setFailed] = useState(false);
  if (failed) {
    return (
      <p className="p-3 text-center text-sm text-muted" role="status">
        The {name} screenshot couldn’t load.
      </p>
    );
  }
  return (
    <img
      className="app-shot"
      src={`assets/preview-${file}.webp`}
      {...screenshotSize}
      alt={`YT Rust Downloader ${name} screen`}
      fetchPriority={priority ? "high" : "low"}
      loading="eager"
      decoding="async"
      onError={() => setFailed(true)}
    />
  );
}

const matrix = [
  ["Output", "MP3 with VBR quality 0", "MKV or MP4"],
  ["Controls", "Title – Artist, or Title", "720p, 1080p, 4K, or Best"],
  [
    "Metadata",
    "ID3 tags & square cover art",
    "Tags, chapters, cover & captions",
  ],
  ["Video codec", "—", "Auto stream copy or H.265"],
  [
    "Folder hygiene",
    "Media-only · C:\u00A0drive registry",
    "Media-only · C:\u00A0drive registry",
  ],
];

const credits = [
  ["Biraj Sarkar", "Creator and maintainer", "https://github.com/Biraj2004"],
  ["Rust", "Core language and Cargo toolchain", "https://www.rust-lang.org/"],
  [
    "ytm-rs",
    "Native Rust interface and site inspiration",
    "https://github.com/grapedjuice/ytm-rs",
  ],
  [
    "Seal",
    "Audio/video workflow inspiration",
    "https://github.com/JunkFood02/Seal",
  ],
  [
    "simple-ytmusic-downloader",
    "Original project by Biraj",
    "https://github.com/Biraj2004/simple-ytmusic-downloader",
  ],
  [
    "yt-dlp",
    "Retrieval and post-processing pipeline",
    "https://github.com/yt-dlp/yt-dlp",
  ],
  [
    "FFmpeg / FFprobe",
    "Inspect, convert, and remux media",
    "https://ffmpeg.org/",
  ],
  [
    "Gyan Doshi",
    "Managed Windows FFmpeg builds",
    "https://www.gyan.dev/ffmpeg/builds/",
  ],
  ["Deno", "Primary JS runtime for YouTube extraction (>= v2.3)", "https://deno.com/"],
  ["Node.js", "Fallback JS runtime (>= v22)", "https://nodejs.org/"],
  ["egui / eframe", "Native desktop UI", "https://github.com/emilk/egui"],
  [
    "Inno Setup",
    "Per-user Windows installer & unins000.exe",
    "https://jrsoftware.org/inno-setup/",
  ],
  ["Motion", "UI & screenshot transitions", "https://motion.dev/"],
  [
    "Rustyard",
    "Verified build listing & Rust app distribution",
    "https://rustyard.store/apps/yt-rust-downloader/",
  ],
];

function ReleaseLink({
  href,
  label,
}: {
  href: string;
  label: string;
}) {
  return (
    <a
      className="inline-flex min-h-11 w-fit items-center justify-center gap-2 rounded-lg bg-rose px-4 py-2 text-[0.91rem] font-semibold text-[#2c1820] tabular-nums transition-[background-color,transform] duration-150 ease-out hover:bg-rose-hover active:scale-[0.97]"
      href={href}
    >
      <DownloadSimple aria-hidden="true" />
      {label}
    </a>
  );
}

function Navigation() {
  const [open, setOpen] = useState(false);
  const menu = useRef<HTMLButtonElement>(null);
  return (
    <header
      className="border-b border-rule bg-rail"
      onKeyDown={(event) => {
        if (event.key === "Escape" && open) {
          setOpen(false);
          menu.current?.focus();
        }
      }}
    >
      <div className="shell relative flex min-h-16 items-center justify-between gap-6">
        <a
          className="flex items-center gap-2.5 font-semibold leading-snug text-ink transition-colors hover:text-rose"
          href="./"
        >
          <img
            src="assets/icon.svg"
            alt=""
            width="34"
            height="34"
            className="flex-none"
          />
          YT Rust Downloader
        </a>
        <button
          ref={menu}
          className="inline-flex min-h-11 min-w-11 items-center justify-center rounded-lg border border-rule bg-surface text-ink md:hidden"
          aria-controls="site-nav"
          aria-expanded={open}
          aria-label={open ? "Close menu" : "Open menu"}
          onClick={(event) => {
            event.currentTarget.focus({ preventScroll: true });
            setOpen((value) => !value);
          }}
        >
          {open ? <X aria-hidden="true" /> : <List aria-hidden="true" />}
        </button>
        <nav
          id="site-nav"
          aria-label="Main"
          className={
            open
              ? "absolute top-full right-0 z-30 grid w-[min(100%,260px)] gap-0.5 rounded-b-xl border border-rule bg-rail p-2 md:static md:flex md:w-auto md:items-center md:gap-7 md:border-0 md:bg-transparent md:p-0"
              : "hidden md:flex md:items-center md:gap-7"
          }
        >
          <a
            href="#features"
            onClick={() => setOpen(false)}
            className="inline-flex min-h-11 items-center gap-1.5 rounded-lg px-3 text-muted transition-colors hover:text-rose md:px-0"
          >
            Features
          </a>
          <a
            href="#workflow"
            onClick={() => setOpen(false)}
            className="inline-flex min-h-11 items-center gap-1.5 rounded-lg px-3 text-muted transition-colors hover:text-rose md:px-0"
          >
            Clean folders
          </a>
          <a
            href="#setup"
            onClick={() => setOpen(false)}
            className="inline-flex min-h-11 items-center gap-1.5 rounded-lg px-3 text-muted transition-colors hover:text-rose md:px-0"
          >
            Install
          </a>
          <a
            href={REPO}
            className="inline-flex min-h-11 items-center gap-1.5 rounded-lg px-3 text-muted transition-colors hover:text-rose md:px-0"
          >
            <GithubLogo aria-hidden="true" /> GitHub
          </a>
        </nav>
      </div>
    </header>
  );
}

function ScreenshotPreview() {
  const [active, setActive] = useState(0);
  const [viewing, setViewing] = useState(false);
  const [zoomed, setZoomed] = useState(false);
  const reduce = useReducedMotion();
  const tabs = useRef<Array<HTMLButtonElement | null>>([]);
  const preview = useRef<HTMLElement>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const opener = useRef<HTMLButtonElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const current = screens[active];

  const adjacent = (index: number, step: number) =>
    (index + step + screens.length) % screens.length;

  useEffect(() => {
    const sections = [
      ...document.querySelectorAll<HTMLElement>("[data-preview-screen]"),
    ];
    const figure = preview.current;
    const showcase = figure?.closest<HTMLElement>(".showcase");
    const sizeObserver = new ResizeObserver(() => {
      if (figure && showcase) {
        showcase.style.setProperty(
          "--gallery-height",
          `${figure.getBoundingClientRect().height}px`
        );
      }
    });
    if (figure) sizeObserver.observe(figure);
    let previous: HTMLElement | undefined;
    let frame = 0;
    function update() {
      frame = 0;
      if (dialog.current?.open) return;
      const line = window.innerHeight * 0.62;
      let section: HTMLElement | undefined;
      for (const item of sections) {
        if (item.getBoundingClientRect().top > line) break;
        section = item;
      }
      if (section === previous) return;
      previous = section;
      const next = screens.findIndex(
        (screen) => screen.file === section?.dataset.previewScreen
      );
      setActive(next < 0 ? 0 : next);
    }
    function schedule() {
      if (!frame) frame = window.requestAnimationFrame(update);
    }
    update();
    window.addEventListener("scroll", schedule, { passive: true });
    window.addEventListener("resize", schedule);
    return () => {
      sizeObserver.disconnect();
      window.removeEventListener("scroll", schedule);
      window.removeEventListener("resize", schedule);
      window.cancelAnimationFrame(frame);
    };
  }, []);

  function moveTab(event: KeyboardEvent<HTMLButtonElement>, index: number) {
    let next: number;
    switch (event.key) {
      case "ArrowRight":
        next = adjacent(index, 1);
        break;
      case "ArrowLeft":
        next = adjacent(index, -1);
        break;
      case "Home":
        next = 0;
        break;
      case "End":
        next = screens.length - 1;
        break;
      default:
        return;
    }
    event.preventDefault();
    setActive(next);
    tabs.current[next]?.focus();
  }

  function selectInViewer(step: number) {
    setZoomed(false);
    setActive((index) => adjacent(index, step));
  }

  return (
    <>
      <figure
        ref={preview}
        className="min-w-0 rounded-2xl border border-rule bg-rail p-2"
      >
        <div
          className="mb-2 grid grid-cols-4 gap-1"
          role="tablist"
          aria-label="Windows app screens"
        >
          {screens.map(({ name, icon: Icon, file }, i) => {
            const selected = i === active;
            return (
              <button
                key={file}
                ref={(element) => {
                  tabs.current[i] = element;
                }}
                id={`tab-${file}`}
                type="button"
                role="tab"
                aria-selected={selected}
                aria-controls={`screen-${file}`}
                tabIndex={selected ? 0 : -1}
                onClick={() => setActive(i)}
                onKeyDown={(event) => moveTab(event, i)}
                className={`relative inline-flex min-h-11 items-center justify-center gap-1.5 rounded-lg border text-[0.86rem] font-medium transition-colors duration-150 ${
                  selected
                    ? "border-transparent text-rose-hover"
                    : "border-transparent text-muted hover:bg-surface hover:text-ink"
                }`}
              >
                {selected && (
                  <motion.span
                    layoutId="preview-tab-pill"
                    aria-hidden="true"
                    className="absolute inset-0 rounded-lg border border-rose/45 bg-rose-bg"
                    transition={
                      reduce
                        ? { duration: 0 }
                        : { duration: 0.2, ease: EASE_OUT }
                    }
                  />
                )}
                <Icon
                  aria-hidden="true"
                  className="relative z-10 max-[380px]:hidden"
                />
                <span className="relative z-10">{name}</span>
              </button>
            );
          })}
        </div>

        <div className="preview-stage">
          {screens.map((screen, index) => {
            const isActive = screen.file === current.file;
            return (
              <div
                key={screen.file}
                role="tabpanel"
                id={`screen-${screen.file}`}
                aria-labelledby={`tab-${screen.file}`}
                aria-hidden={!isActive}
                tabIndex={isActive ? 0 : -1}
                className={`transition-opacity duration-150 ease-out ${
                  isActive
                    ? "z-10 opacity-100"
                    : "pointer-events-none z-0 opacity-0"
                }`}
              >
                <div className="preview-frame">
                  <ScreenshotImage {...screen} priority={index === 0} />
                </div>
              </div>
            );
          })}
        </div>

        <figcaption className="grid grid-cols-1 items-center gap-x-3 gap-y-2 px-1 pt-2 text-[0.85rem] text-muted min-[460px]:grid-cols-[minmax(0,1fr)_auto]">
          <div className="preview-captions" aria-live="polite">
            {screens.map((screen) => (
              <span
                key={screen.file}
                aria-hidden={screen.file !== current.file}
              >
                {screen.description}
              </span>
            ))}
          </div>
          <button
            ref={opener}
            type="button"
            className="inline-flex min-h-11 items-center justify-center gap-2 justify-self-end whitespace-nowrap rounded-lg border border-rule bg-surface px-3 font-semibold text-ink transition-[background-color,border-color,color,transform] duration-150 hover:border-rose hover:bg-rose-bg hover:text-rose-hover active:scale-[0.97]"
            aria-haspopup="dialog"
            aria-controls="screenshot-viewer"
            onClick={() => {
              dialog.current?.showModal();
              setViewing(true);
              closeButton.current?.focus({ preventScroll: true });
            }}
          >
            <ArrowsOut aria-hidden="true" /> Fullscreen
          </button>
        </figcaption>
      </figure>

      <dialog
        ref={dialog}
        id="screenshot-viewer"
        className="viewer"
        aria-labelledby="viewer-title"
        onClose={() => {
          setViewing(false);
          setZoomed(false);
          opener.current?.focus({ preventScroll: true });
        }}
        onKeyDown={(event) => {
          if (
            (zoomed &&
              event.target instanceof HTMLElement &&
              event.target.matches(".viewer-stage")) ||
            (event.key !== "ArrowLeft" && event.key !== "ArrowRight")
          )
            return;
          event.preventDefault();
          selectInViewer(event.key === "ArrowLeft" ? -1 : 1);
        }}
      >
        <header className="flex items-center justify-between gap-2 border-b border-rule bg-rail px-3 py-2">
          <h2
            id="viewer-title"
            aria-live="polite"
            className="flex items-baseline gap-2 whitespace-nowrap text-base font-semibold"
          >
            {current.name}
            <span className="text-xs font-normal text-muted tabular-nums">
              {active + 1} / {screens.length}
            </span>
          </h2>
          <div className="flex gap-1">
            {[
              {
                label: "Previous screenshot",
                onClick: () => selectInViewer(-1),
                icon: <CaretLeft aria-hidden="true" />,
              },
              {
                label: "Next screenshot",
                onClick: () => selectInViewer(1),
                icon: <CaretRight aria-hidden="true" />,
              },
            ].map((btn) => (
              <button
                key={btn.label}
                type="button"
                aria-label={btn.label}
                title={btn.label}
                onClick={btn.onClick}
                className="inline-flex min-h-11 w-11 items-center justify-center rounded-lg border border-rule bg-surface text-ink transition-colors hover:border-rose hover:bg-rose-bg hover:text-rose-hover"
              >
                {btn.icon}
              </button>
            ))}
            <button
              type="button"
              aria-label="Actual size"
              title={zoomed ? "Fit to screen" : "Actual size"}
              aria-pressed={zoomed}
              onClick={() => setZoomed(!zoomed)}
              className={`inline-flex min-h-11 w-11 items-center justify-center rounded-lg border transition-colors ${
                zoomed
                  ? "border-rose bg-rose-bg text-rose-hover"
                  : "border-rule bg-surface text-ink hover:border-rose hover:bg-rose-bg hover:text-rose-hover"
              }`}
            >
              {zoomed ? (
                <MagnifyingGlassMinus aria-hidden="true" />
              ) : (
                <MagnifyingGlassPlus aria-hidden="true" />
              )}
            </button>
            <button
              ref={closeButton}
              type="button"
              aria-label="Close screenshot viewer"
              title="Close screenshot viewer"
              onClick={() => dialog.current?.close()}
              className="ms-1 inline-flex min-h-11 w-11 items-center justify-center rounded-lg border border-rule bg-surface text-ink transition-colors hover:border-rose hover:bg-rose-bg hover:text-rose-hover"
            >
              <X aria-hidden="true" />
            </button>
          </div>
        </header>
        <div
          className={zoomed ? "viewer-stage zoomed" : "viewer-stage"}
          tabIndex={zoomed ? 0 : -1}
          role="region"
          aria-label={
            zoomed
              ? "Screenshot at actual size. Scroll to pan."
              : "Screenshot"
          }
          onClick={(event) => {
            if (!zoomed && event.target === event.currentTarget)
              dialog.current?.close();
          }}
        >
          {viewing && <ScreenshotImage key={current.file} {...current} />}
        </div>
      </dialog>
    </>
  );
}

function PlaylistExample() {
  const [stage, setStage] = useState(0);
  const stages = [
    {
      title: "Initial download complete",
      trackPct: 100,
      playlistPct: 100,
      done: 100,
      total: 100,
      onDisk: 100,
      remaining: 0,
      saved: "100 newly saved",
      registrySize: "4.6 KiB",
      button: "Simulate playlist growth",
    },
    {
      title: "Downloading item 118 / 150",
      trackPct: 64,
      playlistPct: 78,
      done: 117,
      total: 150,
      onDisk: 100,
      remaining: 33,
      saved: "17 saved · 100 skipped",
      registrySize: "5.4 KiB",
      button: "Finish playlist refresh",
    },
    {
      title: "Playlist refresh complete",
      trackPct: 100,
      playlistPct: 100,
      done: 150,
      total: 150,
      onDisk: 150,
      remaining: 0,
      saved: "50 newly saved",
      registrySize: "6.9 KiB",
      button: "Start over",
    },
  ];
  const s = stages[stage];

  return (
    <div className="mt-6 rounded-xl border border-rule bg-rail p-4">
      <div className="flex flex-wrap items-center gap-2 border-b border-rule pb-3">
        <FolderOpen aria-hidden="true" className="text-rose" />
        <strong className="text-ink">Weekend playlist</strong>
        <span className="rounded border border-green/40 bg-green-bg px-2 py-0.5 text-xs font-medium text-green">
          Media-only folder
        </span>
        <span className="ms-auto text-xs text-muted tabular-nums">
          C: registry · {s.registrySize}
        </span>
      </div>

      <div className="space-y-3 py-4" aria-live="polite">
        <p className="min-h-6 font-medium text-ink">{s.title}</p>

        {/* Track progress bar — high-contrast tabular readout beside track */}
        <div className="flex items-center gap-3">
          <div className="h-2 flex-1 overflow-hidden rounded-full border border-rule bg-field">
            <motion.div
              className="h-full rounded-full bg-rose"
              initial={false}
              animate={{ width: `${s.trackPct}%` }}
              transition={{ duration: 0.24, ease: EASE_OUT }}
            />
          </div>
          <span className="w-11 text-right text-xs font-medium text-rose tabular-nums">
            {s.trackPct}%
          </span>
        </div>

        {/* Overall playlist progress bar */}
        <div className="flex items-center gap-3">
          <div className="h-1.5 flex-1 overflow-hidden rounded-full border border-rule bg-field">
            <motion.div
              className="h-full rounded-full bg-rose/75"
              initial={false}
              animate={{ width: `${s.playlistPct}%` }}
              transition={{ duration: 0.24, ease: EASE_OUT }}
            />
          </div>
          <span className="w-36 text-right text-xs text-muted tabular-nums">
            Playlist {s.playlistPct}% ({s.done} / {s.total})
          </span>
        </div>

        <dl className="grid grid-cols-3 gap-2 pt-1 text-[0.84rem] max-[460px]:text-xs">
          <div>
            <dt className="text-muted">Already on disk</dt>
            <dd className="font-medium text-ink tabular-nums">{s.onDisk}</dd>
          </div>
          <div>
            <dt className="text-muted">Remaining</dt>
            <dd className="font-medium text-ink tabular-nums">{s.remaining}</dd>
          </div>
          <div>
            <dt className="text-muted">Session</dt>
            <dd className="truncate font-medium text-ink tabular-nums">
              {s.saved}
            </dd>
          </div>
        </dl>
      </div>

      <button
        className="inline-flex min-h-10 items-center gap-2 rounded-lg border border-rule bg-surface px-3.5 py-2 text-sm font-medium text-ink transition-[border-color,color,transform] duration-150 hover:border-rose hover:text-rose active:scale-[0.97]"
        type="button"
        onClick={() => setStage((stage + 1) % stages.length)}
      >
        {s.button}
        {stage === 1 ? (
          <Check aria-hidden="true" />
        ) : (
          <ArrowDownRight aria-hidden="true" />
        )}
      </button>
    </div>
  );
}

function CopyPathField({
  label,
  value,
}: {
  label: string;
  value: string;
}) {
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 1800);
    return () => window.clearTimeout(timer);
  }, [copied]);

  async function handleCopy() {
    try {
      await navigator.clipboard.writeText(value);
      setCopied(true);
    } catch {
      // Ignore clipboard failures in restricted contexts.
    }
  }

  return (
    <div className="flex flex-col gap-1.5">
      <dt className="text-xs text-muted">{label}</dt>
      <dd className="flex items-center justify-between gap-2 rounded-lg border border-rule/80 bg-field px-3 py-2">
        <code className="min-w-0 break-words font-mono text-[0.74rem] leading-snug text-ink sm:text-[0.78rem]">
          {value}
        </code>
        <button
          type="button"
          onClick={handleCopy}
          aria-label={copied ? `Copied ${value}` : `Copy ${value}`}
          className="inline-flex h-7 w-16 shrink-0 items-center justify-center gap-1 rounded-md border border-rule bg-surface text-[0.72rem] font-medium text-muted transition-colors hover:border-rose/50 hover:text-ink active:scale-[0.97]"
        >
          {copied ? (
            <>
              <Check aria-hidden="true" className="size-3.5 text-green" />
              <span className="text-green">Copied</span>
            </>
          ) : (
            <>
              <Copy aria-hidden="true" className="size-3.5" />
              <span>Copy</span>
            </>
          )}
        </button>
      </dd>
    </div>
  );
}

export default function App() {
  const reduce = useReducedMotion();
  const { version, releaseUrl } = useLatestRelease();

  return (
    <MotionConfig reducedMotion="user">
      <a className="skip-link" href="#main">
        Skip to content
      </a>
      <Navigation />
      <main id="main">
        <div className="shell showcase">
          <motion.section
            className="hero-copy"
            aria-labelledby="hero-title"
            data-preview-screen="music"
            initial={reduce ? false : { opacity: 0.92, y: 6 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.22, ease: EASE_OUT }}
          >
            <h1
              id="hero-title"
              className="text-[clamp(2.35rem,4.4vw,4.15rem)] font-semibold leading-[1.06] tracking-[-0.03em] text-balance"
            >
              Save YouTube music and video on Windows
            </h1>
            <p className="mt-5 max-w-[46ch] text-[clamp(1rem,1.35vw,1.125rem)] text-muted">
              Download a single track or sync an entire playlist as MP3, MKV, or
              MP4. Keep your media folders spotless while tracking lives in a
              tiny C: drive log registry.
            </p>
            <div className="my-6 flex flex-wrap items-center gap-3">
              <ReleaseLink
                href={releaseUrl}
                label={`Download v${version} for Windows`}
              />
              <a
                className="inline-flex min-h-11 items-center gap-2 rounded-lg px-3.5 py-2 text-[0.91rem] font-medium text-ink transition-colors hover:bg-surface hover:text-rose"
                href="#features"
              >
                Explore features <ArrowDown aria-hidden="true" />
              </a>
            </div>
            <p className="text-[0.83rem] text-muted tabular-nums">
              Per-user Setup (native unins000.exe) &amp; Portable EXE · Verified
              on Rustyard · Windows 10 &amp; 11 x64 · MIT licensed
            </p>
          </motion.section>

          <div className="showcase-gallery">
            <ScreenshotPreview />
          </div>

          <div className="showcase-sections">
            <section
              id="features"
              className="border-b border-rule"
              data-preview-screen="video"
            >
              <h2 className="text-[clamp(1.9rem,3.3vw,3.1rem)] font-semibold leading-[1.06] tracking-[-0.035em] text-balance">
                Choose what to save
              </h2>
              <p className="mt-4 mb-5 max-w-[62ch] text-base text-muted">
                Both modes support single links and playlists. Music and Video
                remember separate destination folders and embed clean artwork
                and tags by default.
              </p>
              <table className="w-full table-fixed border-collapse text-start">
                <thead>
                  <tr>
                    <th
                      scope="col"
                      className="w-[24%] border-b border-rule bg-surface p-3.5 text-start font-medium text-ink max-[680px]:p-2 max-[680px]:text-xs"
                    >
                      Option
                    </th>
                    <th
                      scope="col"
                      className="border-b border-rule bg-surface p-3.5 text-start font-medium text-ink max-[680px]:p-2 max-[680px]:text-xs"
                    >
                      <MusicNote
                        aria-hidden="true"
                        className="me-1.5 inline-block align-[-0.16em] max-[680px]:hidden"
                      />
                      Music
                    </th>
                    <th
                      scope="col"
                      className="border-b border-rule bg-surface p-3.5 text-start font-medium text-ink max-[680px]:p-2 max-[680px]:text-xs"
                    >
                      <FilmStrip
                        aria-hidden="true"
                        className="me-1.5 inline-block align-[-0.16em] max-[680px]:hidden"
                      />
                      Video
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {matrix.map(([option, music, video]) => (
                    <tr key={option}>
                      <th
                        scope="row"
                        className="border-b border-rule p-3.5 text-start align-top font-medium text-ink max-[680px]:p-2 max-[680px]:text-xs"
                      >
                        {option}
                      </th>
                      <td className="border-b border-rule p-3.5 text-start align-top text-muted max-[680px]:p-2 max-[680px]:text-xs">
                        {music}
                      </td>
                      <td className="border-b border-rule p-3.5 text-start align-top text-muted max-[680px]:p-2 max-[680px]:text-xs">
                        {video}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </section>

            <section
              id="workflow"
              className="border-b border-rule"
              data-preview-screen="music"
            >
              <div>
                <h2 className="text-[clamp(1.9rem,3.3vw,3.1rem)] font-semibold leading-[1.06] tracking-[-0.035em] text-balance">
                  Decluttered folders, smart sync
                </h2>
                <p className="mt-4 mb-3 max-w-[62ch] text-base text-muted">
                  Your Music and Video folders stay 100% media-only with zero
                  hidden dot-files, locks, or partial folders inside your
                  playlists. Even if you rename a playlist folder in Explorer,
                  the app matches its Windows File ID and picks up where it left
                  off.
                </p>
                <p className="max-w-[62ch] text-base text-muted">
                  Track indexes and temporary staging live in{" "}
                  <code className="rounded bg-field px-1.5 py-0.5 text-[0.85em] text-ink">
                    %LOCALAPPDATA%\YT Rust Downloader\registry.log
                  </code>{" "}
                  via O(1) appends (~46 bytes per track), staying under 0.6 MiB
                  at 10,000 tracks.
                </p>
              </div>
              <PlaylistExample />
            </section>

            <section id="setup" data-preview-screen="tools">
              <div>
                <h2 className="text-[clamp(1.9rem,3.3vw,3.1rem)] font-semibold leading-[1.06] tracking-[-0.035em] text-balance">
                  Install or run portable
                </h2>
                <div className="mt-5 grid gap-3 sm:grid-cols-2">
                  <div className="flex min-w-0 flex-col rounded-xl border border-rule bg-surface p-4">
                    <div className="flex items-center gap-2 font-medium text-ink">
                      <Desktop aria-hidden="true" className="text-rose" />
                      <span>Per-user Installer</span>
                    </div>
                    <p className="mt-1 text-xs font-medium text-rose">
                      Recommended · No admin required
                    </p>
                    <p className="mt-2 text-sm leading-relaxed text-muted">
                      Adds Start Menu shortcuts, native{" "}
                      <code className="text-ink">unins000.exe</code>, and silent
                      in-place auto-updates.
                    </p>
                  </div>
                  <div className="flex min-w-0 flex-col rounded-xl border border-rule bg-surface p-4">
                    <div className="flex items-center gap-2 font-medium text-ink">
                      <ShieldCheck aria-hidden="true" className="text-rose" />
                      <span>Portable EXE</span>
                    </div>
                    <p className="mt-1 text-xs font-medium text-muted">
                      Zero install · Run anywhere
                    </p>
                    <p className="mt-2 text-sm leading-relaxed text-muted">
                      Single self-contained executable with SHA-256 self-updates
                      and one-click tool setup.
                    </p>
                  </div>
                </div>

                <dl className="mt-3 space-y-3 rounded-xl border border-rule bg-surface p-4">
                  <CopyPathField
                    label="Default app install (shown in Setup & reused by auto-updates)"
                    value="%LOCALAPPDATA%\Programs\YT Rust Downloader"
                  />
                  <CopyPathField
                    label="Settings, registry & app-managed tools"
                    value="%LOCALAPPDATA%\YT Rust Downloader"
                  />
                  <CopyPathField
                    label="Install via Rustyard CLI (Verified build)"
                    value="rustyard install yt-rust-downloader"
                  />
                </dl>

                <ol className="my-5 list-decimal space-y-2 ps-6 text-base text-muted">
                  <li>
                    Run the Windows x64{" "}
                    <strong className="font-medium text-ink">Setup</strong> or{" "}
                    <strong className="font-medium text-ink">
                      Portable EXE
                    </strong>{" "}
                    from GitHub Releases.
                  </li>
                  <li>
                    Open{" "}
                    <strong className="font-medium text-ink">Tools</strong> to
                    verify yt-dlp, FFmpeg, FFprobe, and Deno — or install
                    missing copies in one click.
                  </li>
                  <li>
                    Paste any public YouTube or YouTube Music link, choose your
                    folder, and start the download.
                  </li>
                </ol>
                <div className="flex flex-wrap items-center gap-3">
                  <ReleaseLink
                    href={releaseUrl}
                    label={`Get v${version} on GitHub`}
                  />
                  <a
                    className="inline-flex min-h-11 items-center gap-1.5 rounded-lg px-3.5 py-2 text-[0.91rem] font-medium text-ink transition-colors hover:bg-surface hover:text-rose"
                    href="https://rustyard.store/apps/yt-rust-downloader/"
                  >
                    Verified on Rustyard <ArrowUpRight aria-hidden="true" />
                  </a>
                  <a
                    className="inline-flex min-h-11 items-center gap-1.5 rounded-lg px-3.5 py-2 text-[0.91rem] font-medium text-ink transition-colors hover:bg-surface hover:text-rose"
                    href={GUIDE}
                  >
                    Read the user guide <ArrowUpRight aria-hidden="true" />
                  </a>
                </div>
              </div>

              <aside
                className="mt-8 border-t border-rule pt-4"
                aria-labelledby="engineering-title"
              >
                <h3
                  id="engineering-title"
                  className="text-lg font-semibold text-ink"
                >
                  Under the hood
                </h3>
                <dl className="mt-3 space-y-3">
                  <div>
                    <dt className="font-medium text-ink">
                      Event-driven native UI
                    </dt>
                    <dd className="text-base text-muted">
                      Rust, egui, and Win32 with zero Chromium or WebView2
                      overhead. Smoothly animates transitions and progress, then
                      drops to near-zero idle CPU.
                    </dd>
                  </div>
                  <div>
                    <dt className="font-medium text-ink">
                      Compact C: drive log registry
                    </dt>
                    <dd className="text-base text-muted">
                      O(1) append-only log tracking playlist bindings, Windows
                      File IDs, and saved tracks with automatic compaction and
                      safe stale-folder pruning.
                    </dd>
                  </div>
                  <div>
                    <dt className="font-medium text-ink">
                      Process &amp; checksum safety
                    </dt>
                    <dd className="text-base text-muted">
                      Windows Job Object subprocess isolation, strict URL/ID
                      allowlists, and SHA-256 verification before activating
                      tools or app updates.
                    </dd>
                  </div>
                </dl>
                <a
                  href={REPO + "/blob/main/guide/HANDOFF.md"}
                  className="mt-3 inline-flex items-center gap-1.5 text-rose hover:underline hover:underline-offset-4"
                >
                  Architecture and diagram{" "}
                  <ArrowUpRight aria-hidden="true" />
                </a>
              </aside>
            </section>
          </div>
        </div>

        <section
          className="shell border-y border-rule py-6"
          aria-label="Measured footprint and performance"
        >
          <dl className="grid grid-cols-2 gap-5 md:grid-cols-4">
            <div>
              <dt className="text-[clamp(1.25rem,3vw,2.15rem)] font-semibold leading-tight tracking-[-0.034em] text-ink tabular-nums">
                4.52 MiB
              </dt>
              <dd className="mt-1 text-sm text-muted">
                Standalone x64 executable
              </dd>
            </div>
            <div>
              <dt className="text-[clamp(1.25rem,3vw,2.15rem)] font-semibold leading-tight tracking-[-0.034em] text-ink tabular-nums">
                36.0 MiB
              </dt>
              <dd className="mt-1 text-sm text-muted">
                Idle private memory (WS: 76.7 MiB)
              </dd>
            </div>
            <div>
              <dt className="text-[clamp(1.25rem,3vw,2.15rem)] font-semibold leading-tight tracking-[-0.034em] text-ink tabular-nums">
                &lt; 0.6 MiB
              </dt>
              <dd className="mt-1 text-sm text-muted">
                Registry log at 10,000 tracks
              </dd>
            </div>
            <div>
              <dt className="text-[clamp(1.25rem,3vw,2.15rem)] font-semibold leading-tight tracking-[-0.034em] text-ink tabular-nums">
                0 dot-files
              </dt>
              <dd className="mt-1 text-sm text-muted">
                Left in your Music or Video folders
              </dd>
            </div>
          </dl>
          <p className="mt-3.5 text-[0.82rem] text-muted tabular-nums">
            Measured on Windows 10 Build 19045 x64 (v{BUILD_VERSION} baseline),
            12 seconds after launch with no active download. Executable size
            excludes external tools.
          </p>
        </section>

        <section className="shell border-b border-rule py-12" id="credits">
          <h2 className="text-[clamp(1.9rem,3.3vw,3.1rem)] font-semibold leading-[1.06] tracking-[-0.035em] text-balance">
            Built in the open
          </h2>
          <ul className="mt-6 grid grid-cols-1 gap-x-7 md:grid-cols-2">
            {credits.map(([name, role, url]) => (
              <li
                key={name}
                className="grid content-center border-b border-rule py-2.5"
              >
                <a
                  href={url}
                  className="inline-flex min-h-10 w-fit items-center gap-1.5 text-rose hover:underline hover:underline-offset-4"
                >
                  {name}
                  <ArrowUpRight aria-hidden="true" />
                </a>
                <span className="text-[0.9rem] text-muted">{role}</span>
              </li>
            ))}
          </ul>
        </section>
      </main>
      <footer className="shell flex flex-wrap items-center gap-x-5 gap-y-2 py-5 text-[0.86rem] text-muted">
        <span className="me-auto text-ink tabular-nums">
          YT Rust Downloader · v{version}
        </span>
        <a
          href="https://rustyard.store/apps/yt-rust-downloader/"
          className="inline-flex min-h-9 items-center transition-colors hover:text-rose"
        >
          Rustyard
        </a>
        <a
          href={REPO + "/issues/new/choose"}
          className="inline-flex min-h-9 items-center transition-colors hover:text-rose"
        >
          Report an issue
        </a>
        <a
          href={REPO + "/blob/main/LICENSE"}
          className="inline-flex min-h-9 items-center transition-colors hover:text-rose"
        >
          MIT license
        </a>
        <a
          href={REPO + "/blob/main/guide/THIRD_PARTY.md"}
          className="inline-flex min-h-9 items-center transition-colors hover:text-rose"
        >
          Third-party notices
        </a>
      </footer>
    </MotionConfig>
  );
}
