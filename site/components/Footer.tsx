import { Logo } from "./Logo";
import { DOWNLOAD, REPO } from "@/lib/content";

const LINKS = [
  { href: REPO, label: "Source code" },
  { href: DOWNLOAD, label: "Latest release" },
  { href: `${REPO}/issues`, label: "Report a problem" },
  { href: `${REPO}/blob/main/LICENSE`, label: "MIT license" },
];

export function Footer() {
  return (
    <footer className="border-t border-hairline">
      <div className="mx-auto flex max-w-6xl flex-col gap-6 px-5 py-10 sm:px-8 md:flex-row md:items-center md:justify-between">
        <div className="flex items-center gap-3">
          <Logo size={32} />
          <div>
            <div className="font-semibold">Task Manager+</div>
            <div className="text-sm text-mute">Free and open source for Windows.</div>
          </div>
        </div>
        <ul className="flex flex-wrap gap-x-2 gap-y-1">
          {LINKS.map((l) => (
            <li key={l.label}>
              <a href={l.href} className="flex min-h-11 items-center rounded-lg px-2 text-sm text-mute transition-colors duration-150 hover:text-ink">
                {l.label}
              </a>
            </li>
          ))}
        </ul>
      </div>
    </footer>
  );
}
