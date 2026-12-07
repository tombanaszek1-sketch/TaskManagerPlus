import { Download } from "lucide-react";
import { GithubMark } from "./GithubMark";
import { Logo } from "./Logo";
import { DOWNLOAD, REPO } from "@/lib/content";

const LINKS = [
  { href: "#story", label: "Tour" },
  { href: "#features", label: "Features" },
  { href: "#download", label: "Download" },
  { href: "#faq", label: "FAQ" },
];

export function Nav() {
  return (
    <header className="fixed inset-x-0 top-3 z-50 px-3 sm:top-4">
      <nav
        aria-label="Main"
        className="mx-auto flex h-14 max-w-6xl items-center justify-between gap-4 rounded-2xl border border-hairline bg-surface/75 pl-3 pr-2 backdrop-blur-xl"
      >
        <a href="#top" className="flex min-h-11 items-center gap-2.5 rounded-lg px-1 text-base font-semibold tracking-tight">
          <Logo size={28} />
          Task Manager+
        </a>
        <ul className="hidden items-center gap-1 md:flex">
          {LINKS.map((l) => (
            <li key={l.href}>
              <a href={l.href} className="flex min-h-11 items-center rounded-lg px-3 text-sm text-mute transition-colors duration-150 hover:text-ink">
                {l.label}
              </a>
            </li>
          ))}
        </ul>
        <div className="flex items-center gap-1.5">
          <a
            href={REPO}
            aria-label="Source code on GitHub"
            className="hidden min-h-11 min-w-11 items-center justify-center rounded-xl text-mute transition-colors duration-150 hover:bg-hover hover:text-ink sm:flex"
          >
            <GithubMark size={18} />
          </a>
          <a
            href={DOWNLOAD}
            className="flex min-h-10 items-center gap-2 rounded-xl bg-ink px-3.5 text-sm font-semibold text-canvas transition-transform duration-150 hover:-translate-y-px active:translate-y-px"
          >
            <Download size={16} strokeWidth={2} />
            Download
          </a>
        </div>
      </nav>
    </header>
  );
}
