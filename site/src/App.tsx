import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { ArrowDown } from "@phosphor-icons/react/dist/csr/ArrowDown";
import { ArrowDownRight } from "@phosphor-icons/react/dist/csr/ArrowDownRight";
import { ArrowUpRight } from "@phosphor-icons/react/dist/csr/ArrowUpRight";
import { ArrowsOut } from "@phosphor-icons/react/dist/csr/ArrowsOut";
import { CaretLeft } from "@phosphor-icons/react/dist/csr/CaretLeft";
import { CaretRight } from "@phosphor-icons/react/dist/csr/CaretRight";
import { Check } from "@phosphor-icons/react/dist/csr/Check";
import { DownloadSimple } from "@phosphor-icons/react/dist/csr/DownloadSimple";
import { FilmStrip } from "@phosphor-icons/react/dist/csr/FilmStrip";
import { FolderOpen } from "@phosphor-icons/react/dist/csr/FolderOpen";
import { GithubLogo } from "@phosphor-icons/react/dist/csr/GithubLogo";
import { Info } from "@phosphor-icons/react/dist/csr/Info";
import { List } from "@phosphor-icons/react/dist/csr/List";
import { MagnifyingGlassMinus } from "@phosphor-icons/react/dist/csr/MagnifyingGlassMinus";
import { MagnifyingGlassPlus } from "@phosphor-icons/react/dist/csr/MagnifyingGlassPlus";
import { MusicNote } from "@phosphor-icons/react/dist/csr/MusicNote";
import { SlidersHorizontal } from "@phosphor-icons/react/dist/csr/SlidersHorizontal";
import { X } from "@phosphor-icons/react/dist/csr/X";
import { MotionConfig, motion, useReducedMotion } from "motion/react";

const REPO = "https://github.com/Biraj2004/yt-rust-downloader";
const GUIDE = REPO + "/blob/main/guide/USAGE.md";

const screens = [
  { name: "Music", icon: MusicNote, file: "music", description: "MP3 extraction with optional tags and square cover art. Choose a folder and a naming preset." },
  { name: "Video", icon: FilmStrip, file: "video", description: "Choose MKV or MP4, a resolution limit, and whether to embed captions." },
  { name: "Tools", icon: SlidersHorizontal, file: "tools", description: "See which binaries are active, recheck PATH, and update app-managed copies." },
  { name: "About", icon: Info, file: "about", description: "Find the release version, project links, and the people and tools behind the app." },
];
const screenshotSize = { width: 1488, height: 903 };

function ScreenshotImage({ file, name, priority = false }: {
  file: string;
  name: string;
  priority?: boolean;
}) {
  const [failed, setFailed] = useState(false);
  if (failed) return <p className="preview-error" role="status">The {name} screenshot couldn’t load.</p>;
  return <img className="app-shot" src={`assets/preview-${file}.webp`}
    {...screenshotSize} alt={`YT Rust Downloader ${name} screen`}
    fetchPriority={priority ? "high" : "auto"} decoding="async" onError={() => setFailed(true)} />;
}

const matrix = [
  ["Output", "MP3 with VBR quality 0", "MKV or MP4"],
  ["Controls", "Title or title and artist", "720p, 1080p, 4K or best available"],
  ["Metadata", "Optional tags and square cover art", "Optional tags, chapters, thumbnail, and captions"],
  ["Video codec", "—", "Stream copy or H.265 encode"],
  ["Save location", "Remembered Music folder", "Remembered Video folder"],
];

const credits = [
  ["Biraj Sarkar", "Creator and maintainer", "https://github.com/Biraj2004"],
  ["ytm-rs", "Native Rust interface and site inspiration", "https://github.com/grapedjuice/ytm-rs"],
  ["Seal", "Audio/video workflow inspiration", "https://github.com/JunkFood02/Seal"],
  ["simple-ytmusic-downloader", "Original project by Biraj", "https://github.com/Biraj2004/simple-ytmusic-downloader"],
  ["yt-dlp", "Retrieval and post-processing pipeline", "https://github.com/yt-dlp/yt-dlp"],
  ["FFmpeg / FFprobe", "Inspect, convert, and remux media", "https://ffmpeg.org/"],
  ["Gyan Doshi", "Managed Windows FFmpeg builds", "https://www.gyan.dev/ffmpeg/builds/"],
  ["Deno", "JavaScript runtime for YouTube extraction", "https://deno.com/"],
  ["egui / eframe", "Native desktop UI", "https://github.com/emilk/egui"],
  ["Motion", "Screenshot transition", "https://motion.dev/"],
  ["React Bits", "Fade Content animation reference", "https://reactbits.dev/"],
];

function ReleaseLink() {
  return <a className="button primary" href={REPO + "/releases"}><DownloadSimple aria-hidden="true" />View Windows releases</a>;
}

function Navigation() {
  const [open, setOpen] = useState(false);
  const menu = useRef<HTMLButtonElement>(null);
  return (
    <header className="site-header" onKeyDown={(event) => {
      if (event.key === "Escape" && open) { setOpen(false); menu.current?.focus(); }
    }}>
      <div className="shell header-inner">
        <a className="brand" href="./"><img src="assets/icon.svg" alt="" width="35" height="35" />YT Rust Downloader</a>
        <button ref={menu} className="menu-toggle" aria-controls="site-nav" aria-expanded={open}
          aria-label={open ? "Close menu" : "Open menu"} onClick={(event) => {
            event.currentTarget.focus({ preventScroll: true });
            setOpen((value) => !value);
          }}>
          {open ? <X aria-hidden="true" /> : <List aria-hidden="true" />}
        </button>
        <nav id="site-nav" aria-label="Main" className={open ? "nav-links open" : "nav-links"}>
          <a href="#features" onClick={() => setOpen(false)}>Features</a>
          <a href="#workflow" onClick={() => setOpen(false)}>Workflow</a>
          <a href="#setup" onClick={() => setOpen(false)}>Setup</a>
          <a href={REPO}><GithubLogo aria-hidden="true" /> GitHub</a>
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

  const adjacent = (index: number, step: number) => (index + step + screens.length) % screens.length;

  useEffect(() => {
    const sections = [...document.querySelectorAll<HTMLElement>("[data-preview-screen]")];
    const figure = preview.current;
    const showcase = figure?.closest<HTMLElement>(".showcase");
    const sizeObserver = new ResizeObserver(() => {
      if (figure && showcase) {
        showcase.style.setProperty("--gallery-height", `${figure.getBoundingClientRect().height}px`);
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
      const next = screens.findIndex((screen) => screen.file === section?.dataset.previewScreen);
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
      case "ArrowRight": next = adjacent(index, 1); break;
      case "ArrowLeft": next = adjacent(index, -1); break;
      case "Home": next = 0; break;
      case "End": next = screens.length - 1; break;
      default: return;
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
    <figure ref={preview} className="preview">
      <div className="preview-tabs" role="tablist" aria-label="Windows app screens">
        {screens.map(({ name, icon: Icon, file }, i) => (
          <button key={file} ref={(element) => { tabs.current[i] = element; }}
            id={`tab-${file}`} type="button" role="tab" aria-selected={i === active}
            aria-controls={`screen-${file}`} tabIndex={i === active ? 0 : -1}
            onClick={() => setActive(i)} onKeyDown={(event) => moveTab(event, i)}>
            <Icon aria-hidden="true" />{name}
          </button>
        ))}
      </div>
      <div className="preview-stage">
      {screens.map((screen) => (
        <div key={screen.file} role="tabpanel" id={`screen-${screen.file}`} aria-labelledby={`tab-${screen.file}`}
          hidden={screen.file !== current.file} tabIndex={screen.file === current.file ? 0 : -1}>
          {screen.file === current.file && (
            <motion.div className="preview-frame" initial={reduce ? false : { opacity: 0.72 }}
              animate={{ opacity: 1 }} transition={{ duration: 0.12 }}>
              <ScreenshotImage {...screen} priority={active === 0} />
            </motion.div>
          )}
        </div>
      ))}
      </div>
      <figcaption>
        <div className="preview-captions" aria-live="polite">
          {screens.map((screen) => (
            <span key={screen.file} aria-hidden={screen.file !== current.file}>
              {screen.description}
            </span>
          ))}
        </div>
        <button ref={opener} type="button" className="preview-expand" aria-haspopup="dialog"
          aria-controls="screenshot-viewer" onClick={() => {
            dialog.current?.showModal();
            setViewing(true);
            closeButton.current?.focus({ preventScroll: true });
          }}>
          <ArrowsOut aria-hidden="true" /> Fullscreen
        </button>
      </figcaption>
    </figure>
    <dialog ref={dialog} id="screenshot-viewer" className="viewer" aria-labelledby="viewer-title"
      onClose={() => {
        setViewing(false);
        setZoomed(false);
        opener.current?.focus({ preventScroll: true });
      }}
      onKeyDown={(event) => {
        if ((zoomed && event.target instanceof HTMLElement && event.target.matches(".viewer-stage"))
          || (event.key !== "ArrowLeft" && event.key !== "ArrowRight")) return;
        event.preventDefault();
        selectInViewer(event.key === "ArrowLeft" ? -1 : 1);
      }}>
      <header className="viewer-toolbar">
        <h2 id="viewer-title" aria-live="polite">{current.name}<span>{active + 1} / {screens.length}</span></h2>
        <div className="viewer-actions">
          <button type="button" aria-label="Previous screenshot" title="Previous screenshot"
            onClick={() => selectInViewer(-1)}><CaretLeft aria-hidden="true" /></button>
          <button type="button" aria-label="Next screenshot" title="Next screenshot"
            onClick={() => selectInViewer(1)}><CaretRight aria-hidden="true" /></button>
          <button type="button" aria-label="Actual size" title={zoomed ? "Fit to screen" : "Actual size"}
            aria-pressed={zoomed} onClick={() => setZoomed(!zoomed)}>
            {zoomed ? <MagnifyingGlassMinus aria-hidden="true" /> : <MagnifyingGlassPlus aria-hidden="true" />}
          </button>
          <button ref={closeButton} type="button" aria-label="Close screenshot viewer" title="Close screenshot viewer"
            onClick={() => dialog.current?.close()}><X aria-hidden="true" /></button>
        </div>
      </header>
      <div className={zoomed ? "viewer-stage zoomed" : "viewer-stage"} tabIndex={zoomed ? 0 : -1}
        role="region" aria-label={zoomed ? "Screenshot at actual size. Scroll to pan." : "Screenshot"}
        onClick={(event) => {
          if (!zoomed && event.target === event.currentTarget) dialog.current?.close();
        }}>
        {viewing && <ScreenshotImage key={current.file} {...current} />}
      </div>
    </dialog>
    </>
  );
}

function PlaylistExample() {
  const [stage, setStage] = useState(0);
  const remaining = stage === 1 ? 50 : 0;
  const saved = stage === 2 ? 50 : stage === 0 ? 100 : 0;
  const complete = stage !== 1;

  return (
    <div className="playlist-example">
      <div className="example-top"><FolderOpen aria-hidden="true" /><strong>Weekend playlist</strong><span>Example</span></div>
      <div className="example-content" aria-live="polite">
        <p className="example-title">{["Initial download complete", "Playlist grew to 150 tracks", "Playlist refresh complete"][stage]}</p>
        <progress aria-label="Playlist progress" value={stage === 0 ? 100 : stage === 1 ? 100 : 150} max={stage === 0 ? 100 : 150} />
        <dl className="example-counts">
          <div><dt>Already on disk</dt><dd>{stage > 0 ? 100 : 0}</dd></div>
          <div><dt>Left to download</dt><dd>{remaining}</dd></div>
          <div><dt>New files</dt><dd>{saved} newly saved</dd></div>
        </dl>
      </div>
      <button className="button secondary" type="button" onClick={() => setStage((stage + 1) % 3)}>
        {["Rerun playlist", "Finish download", "Start over"][stage]}
        {complete ? <ArrowDownRight aria-hidden="true" /> : <Check aria-hidden="true" />}
      </button>
    </div>
  );
}

export default function App() {
  return (
    <MotionConfig reducedMotion="user">
      <a className="skip-link" href="#main">Skip to content</a>
      <Navigation />
      <main id="main">
        <div className="shell showcase">
          <section className="hero-copy" aria-labelledby="hero-title" data-preview-screen="music">
            <h1 id="hero-title">Save YouTube music and video on Windows.</h1>
            <p>Download a single link or refresh an entire playlist. Save MP3, MKV, or MP4 to folders you choose.</p>
            <div className="actions"><ReleaseLink /><a className="button ghost" href="#features">Explore features <ArrowDown aria-hidden="true" /></a></div>
            <p className="platform">Portable EXE · Windows 10 and 11 x64 · MIT licensed</p>
          </section>
          <div className="showcase-gallery"><ScreenshotPreview /></div>
          <div className="showcase-sections">
        <section id="features" className="section" data-preview-screen="video">
          <h2>Choose what to save.</h2>
          <p className="section-intro">Both modes support single links and playlists. Music and Video remember their own folders.</p>
          <table className="matrix">
            <thead><tr><th scope="col">Option</th><th scope="col"><MusicNote aria-hidden="true" /> Music</th><th scope="col"><FilmStrip aria-hidden="true" /> Video</th></tr></thead>
            <tbody>{matrix.map(([option, music, video]) => <tr key={option}><th scope="row">{option}</th><td>{music}</td><td>{video}</td></tr>)}</tbody>
          </table>
        </section>

        <section id="workflow" className="section" data-preview-screen="music">
          <div>
            <h2>Pick up where you left off.</h2>
            <p className="section-intro">Run a playlist again and the app checks the existing files by YouTube ID. If a 100-track playlist grows to 150, it can keep the 100 you saved and fetch the 50 additions.</p>
            <p>See the current transfer and the playlist progress separately. Existing media stays in the playlist folder when entries disappear from YouTube.</p>
          </div>
          <PlaylistExample />
        </section>

        <section id="setup" className="section" data-preview-screen="tools">
          <div>
            <h2>Get the Windows app.</h2>
            <ol className="steps">
              <li>Open the Windows x64 portable EXE from GitHub Releases.</li>
              <li>Open <strong>Tools</strong> to confirm yt-dlp, FFmpeg and FFprobe. Choose <strong>Set up missing tools</strong> when needed.</li>
              <li>Paste a supported public link, pick a save folder, and start the download.</li>
            </ol>
            <div className="actions"><ReleaseLink /><a className="button ghost" href={GUIDE}>Read the user guide <ArrowUpRight aria-hidden="true" /></a></div>
          </div>
          <aside className="engineering" aria-labelledby="engineering-title">
            <h3 id="engineering-title">Under the hood</h3>
            <dl>
              <dt>Desktop UI</dt><dd>Rust, egui and Win32. The renderer redraws on interaction and progress events.</dd>
              <dt>Download worker</dt><dd>One job at a time. A Windows Job Object owns the download subprocesses.</dd>
              <dt>Tool updates</dt><dd>App-managed tools are verified with SHA-256 before activation. System tools follow their own updater.</dd>
            </dl>
            <a href={REPO + "/blob/main/guide/HANDOFF.md"}>Architecture and diagram <ArrowUpRight aria-hidden="true" /></a>
          </aside>
        </section>
          </div>
        </div>

        <section className="shell metrics" aria-label="Release details">
          <dl>
            <div><dt>4.27 MiB</dt><dd>Portable app size</dd></div>
            <div><dt>30.8 MiB</dt><dd>Idle private memory</dd></div>
            <div><dt>3 formats</dt><dd>MP3, MKV and MP4</dd></div>
            <div><dt>Up to 4K</dt><dd>Video resolution preset</dd></div>
          </dl>
          <p>Measured on one Windows 10 x64 PC with v1.0.3, 12 seconds after launch with no active download. Executable size excludes external tools.</p>
        </section>

        <section className="shell section" id="credits">
          <h2>Built in the open.</h2>
          <ul className="credits">{credits.map(([name, role, url]) => <li key={name}><a href={url}>{name}<ArrowUpRight aria-hidden="true" /></a><span>{role}</span></li>)}</ul>
        </section>
      </main>
      <footer className="shell site-footer"><span>YT Rust Downloader</span><a href={REPO + "/blob/main/LICENSE"}>MIT license</a><a href={REPO + "/blob/main/guide/THIRD_PARTY.md"}>Third-party notices</a></footer>
    </MotionConfig>
  );
}
