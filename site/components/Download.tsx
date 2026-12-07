import { ArrowUpRight, FileArchive, Package, Terminal } from "lucide-react";
import { DownloadVisual } from "./ClientOnly";
import { DOWNLOAD, INSTALL, REPO, VERSION } from "@/lib/content";

const ICON = { ".msi": Package, ".exe": Terminal, ".zip": FileArchive } as const;

export function Download() {
  return (
    <section id="download" className="relative isolate overflow-hidden py-24 sm:py-32">
      <div className="aurora -z-10 opacity-60" />
      <div className="mx-auto grid max-w-6xl items-center gap-10 px-5 sm:px-8 lg:grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)]">
        <div>
          <h2 className="text-[clamp(2rem,4.4vw,3.5rem)] leading-[1.04] font-bold tracking-[-0.03em] text-balance">
            Download Task Manager+.
            <span className="block text-mute">Version {VERSION}, free.</span>
          </h2>
          <ul className="mt-10 space-y-3">
            {INSTALL.map((i) => {
              const Icon = ICON[i.file as keyof typeof ICON];
              return (
                <li key={i.file}>
                  <a
                    href={DOWNLOAD}
                    className="group flex items-center gap-4 rounded-2xl border border-hairline bg-card/80 px-4 py-4 transition-[transform,border-color] duration-150 hover:-translate-y-0.5 hover:border-mute/50 sm:px-5"
                  >
                    <span className="grid h-11 w-11 shrink-0 place-items-center rounded-xl bg-hover text-ink">
                      <Icon size={20} strokeWidth={1.75} />
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="flex items-baseline gap-2">
                        <span className="font-semibold text-ink">{i.label}</span>
                        <span className="font-mono text-xs text-mute">{i.file}</span>
                      </span>
                      <span className="mt-0.5 block text-sm leading-relaxed text-mute">{i.note}</span>
                    </span>
                    <ArrowUpRight size={18} strokeWidth={1.75} className="shrink-0 text-mute transition-transform duration-150 group-hover:translate-x-0.5 group-hover:-translate-y-0.5 group-hover:text-ink" />
                  </a>
                </li>
              );
            })}
          </ul>
          <p className="mt-6 max-w-lg text-sm leading-relaxed text-mute">
            The builds are not code-signed, so SmartScreen asks once: <span className="text-body">More info, then Run anyway.</span> Prefer to build it
            yourself? Clone the{" "}
            <a href={REPO} className="text-ink underline decoration-hairline underline-offset-4 transition-colors duration-150 hover:decoration-ink">
              repository
            </a>{" "}
            and run <code className="rounded-md bg-hover px-1.5 py-0.5 font-mono text-xs text-body">./build.ps1</code>.
          </p>
        </div>
        <div className="relative h-[42svh] min-h-72 lg:h-[64svh]" aria-hidden="true">
          <DownloadVisual />
        </div>
      </div>
    </section>
  );
}
