import { ChevronDown } from "lucide-react";
import { FAQ } from "@/lib/content";

export function Faq() {
  return (
    <section id="faq" className="py-24 sm:py-32">
      <div className="mx-auto grid max-w-6xl gap-10 px-5 sm:px-8 lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
        <h2 className="text-[clamp(2rem,4.4vw,3.5rem)] leading-[1.04] font-bold tracking-[-0.03em] text-balance">
          Questions before you install.
        </h2>
        <div className="divide-y divide-hairline border-y border-hairline">
          {FAQ.map((f) => (
            <details key={f.q} className="group">
              <summary className="flex min-h-14 cursor-pointer list-none items-center justify-between gap-6 py-4 text-left text-base font-semibold text-ink transition-colors duration-150 hover:text-body [&::-webkit-details-marker]:hidden">
                {f.q}
                <ChevronDown size={18} strokeWidth={1.75} className="shrink-0 text-mute transition-transform duration-200 group-open:rotate-180" />
              </summary>
              <p className="max-w-xl pb-5 text-base leading-relaxed text-body">{f.a}</p>
            </details>
          ))}
        </div>
      </div>
    </section>
  );
}
