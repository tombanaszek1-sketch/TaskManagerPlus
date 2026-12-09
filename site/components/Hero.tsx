import { ArrowRight, Download } from "lucide-react";
import { HeroVisual } from "./ClientOnly";
import { DOWNLOAD, REPO, VERSION } from "@/lib/content";
import { GithubMark } from "./GithubMark";
import { Enter } from "./Enter";

export function Hero() {
  return (
    <section id="top" className="relative isolate flex min-h-svh items-center overflow-hidden pt-24 pb-10">
      <div className="aurora -z-10 opacity-70" />
      <div className="mx-auto grid w-full max-w-6xl items-center gap-6 px-5 sm:px-8 lg:grid-cols-[minmax(0,1.15fr)_minmax(0,0.85fr)] lg:gap-4">
        <Enter className="relative z-10">
          <p className="font-mono text-xs tracking-wide text-mute">
            v{VERSION} · MIT license · Windows 10 and 11
          </p>
          <h1 className="mt-5 text-[clamp(2.5rem,5.2vw,4.5rem)] leading-[1.02] font-bold tracking-[-0.035em] text-balance">
            Your PC is slow.
            <span className="block text-mute">Task Manager+ shows you why.</span>
          </h1>
          <p className="mt-6 max-w-md text-lg leading-relaxed text-body">
            A free, open-source replacement for the Windows Task Manager. Every device, every program using it, and the ones that
            shouldn&apos;t be running.
          </p>
          <div className="mt-8 flex flex-col gap-3 sm:flex-row">
            <a
              href={DOWNLOAD}
              className="group flex min-h-12 items-center justify-center gap-2.5 rounded-2xl bg-lime px-6 text-base font-semibold text-canvas transition-transform duration-150 hover:-translate-y-0.5 active:translate-y-0"
            >
              <Download size={18} strokeWidth={2} />
              Download for Windows
            </a>
            <a
              href={REPO}
              className="group flex min-h-12 items-center justify-center gap-2.5 rounded-2xl border border-hairline px-6 text-base font-semibold text-ink transition-colors duration-150 hover:border-mute/60 hover:bg-hover"
            >
              <GithubMark size={18} />
              Read the source
              <ArrowRight size={16} strokeWidth={2} className="transition-transform duration-150 group-hover:translate-x-0.5" />
            </a>
          </div>
          <p className="mt-4 font-mono text-xs text-mute">Portable .exe · .zip · written in Rust</p>
        </Enter>
        <div className="relative -mx-5 h-[52svh] min-h-80 sm:mx-0 lg:h-[78svh]" aria-hidden="true">
          <HeroVisual />
        </div>
      </div>
    </section>
  );
}
