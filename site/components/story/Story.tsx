"use client";

import { useMotionValueEvent, useScroll } from "framer-motion";
import dynamic from "next/dynamic";
import { Download } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { CHAPTERS, DOWNLOAD } from "@/lib/content";
import { prog } from "@/lib/motion";
import { useReducedMotion } from "../ClientOnly";
import type { StoryClock } from "../three/FlyScene";

// same windows as FLIGHTS in FlyScene (kept here so the page does not load three.js for numbers)
const FLY: [number, number][] = [
  [5.3, 7],
  [9.8, 11.3],
  [13.9, 15.4],
];
import { shieldAnchor, Stage, STORY_END } from "./Stage";

const FlyScene = dynamic(() => import("../three/FlyScene"), { ssr: false });

const ALL = [...CHAPTERS, { at: 28, n: "07", title: "One app for all of it.", sub: "Free and open source for Windows 10 and 11. No account, no telemetry." }];

/**
 * The promo video as a scroll scene: the section is tall, its inner frame is pinned, and the
 * scroll position inside it is story time T. Text on the left, the 1000 x 1000 stage on the right
 * (stacked on phones), the 3D props in one canvas on top.
 */
export function Story() {
  const section = useRef<HTMLElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const clock = useRef<StoryClock>({ T: 0, shield: null });
  const flyLayer = useRef<HTMLDivElement>(null);
  const [T, setT] = useState(0);
  const [scale, setScale] = useState(0.5);
  const still = useReducedMotion();
  const { scrollYProgress } = useScroll({ target: section, offset: ["start start", "end end"] });

  const place = (t: number, s = scale) => {
    clock.current.T = t;
    // depth of field: a prop passing the lens is out of focus, most in the middle of its pass where it is biggest
    const pass = FLY.find(([a, b]) => t > a && t < b);
    if (flyLayer.current) {
      const k = pass ? (t - pass[0]) / (pass[1] - pass[0]) : 0;
      flyLayer.current.style.filter = pass ? `blur(${(6 + 8 * Math.sin(Math.PI * k)).toFixed(1)}px)` : "none";
    }
    const a = shieldAnchor(t);
    const f = frame.current?.getBoundingClientRect();
    const b = box.current?.getBoundingClientRect();
    if (!f || !b || t < 19.4 || t > 24.2) {
      clock.current.shield = null;
      return;
    }
    const ox = b.left - f.left + (b.width - 1000 * s) / 2;
    const oy = b.top - f.top + (b.height - 1000 * s) / 2;
    const fade = 1 - prog(t, 23.8, 0.4);
    clock.current.shield = { x: ox + a.x * s, y: oy + a.y * s, size: a.size * s * fade, k: a.k, turn: a.turn };
  };

  useMotionValueEvent(scrollYProgress, "change", (v) => {
    const t = v * STORY_END;
    setT(t);
    place(t);
  });

  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const fit = () => {
      const s = Math.min(el.clientWidth, el.clientHeight) / 1000;
      setScale(s);
      place(clock.current.T, s);
    };
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(el);
    return () => ro.disconnect();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    // a reload in the middle of the story starts at the right frame
    const id = requestAnimationFrame(() => {
      const t = scrollYProgress.get() * STORY_END;
      setT(t);
      place(t);
    });
    return () => cancelAnimationFrame(id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const active = ALL.reduce((n, c, i) => (T >= c.at - 0.4 ? i : n), 0);

  return (
    <section id="story" ref={section} aria-label="Tour of Task Manager+" className="relative h-[820svh] lg:h-[900svh]">
      <div ref={frame} className="sticky top-0 h-svh overflow-hidden">
        <div className="aurora opacity-40" />
        <div className="relative mx-auto grid h-full max-w-7xl grid-rows-[auto_minmax(0,1fr)] gap-2 px-5 pt-24 pb-6 sm:px-8 lg:grid-cols-[minmax(0,4fr)_minmax(0,7fr)] lg:grid-rows-1 lg:items-center lg:gap-10 lg:pt-20 lg:pb-10">
          <div className="relative min-h-44 sm:min-h-48 lg:min-h-80">
            <ol className="mb-5 flex gap-1.5" aria-hidden="true">
              {ALL.map((c, i) => (
                <li key={c.n} className="h-1 flex-1 overflow-hidden rounded-full bg-hairline">
                  <div
                    className="h-full rounded-full bg-ink"
                    style={{ width: `${Math.round(100 * (i < active ? 1 : i === active ? Math.min(1, (T - c.at + 0.4) / Math.max(0.5, (ALL[i + 1]?.at ?? STORY_END) - c.at)) : 0))}%` }}
                  />
                </li>
              ))}
            </ol>
            {ALL.map((c, i) => {
              const on = i === active;
              return (
                <div
                  key={c.n}
                  className="absolute inset-x-0 top-6 transition-[opacity,transform] duration-300 ease-out"
                  style={{ opacity: on ? 1 : 0, transform: `translateY(${on ? 0 : i < active ? -14 : 14}px)`, pointerEvents: on ? "auto" : "none" }}
                  aria-hidden={!on}
                >
                  <p className="font-mono text-xs text-mute">{c.n} / 07</p>
                  <h2 className="mt-3 text-[clamp(1.75rem,3.6vw,3rem)] leading-[1.05] font-bold tracking-[-0.03em] text-balance">{c.title}</h2>
                  <p className="mt-3 max-w-md text-base leading-relaxed text-body sm:text-lg">{c.sub}</p>
                  {c.n === "07" ? (
                    <a
                      href={DOWNLOAD}
                      tabIndex={on ? 0 : -1}
                      className="mt-6 inline-flex min-h-12 items-center gap-2.5 rounded-2xl bg-lime px-6 text-base font-semibold text-canvas transition-transform duration-150 hover:-translate-y-0.5 active:translate-y-0"
                    >
                      <Download size={18} strokeWidth={2} />
                      Download for Windows
                    </a>
                  ) : null}
                </div>
              );
            })}
          </div>
          <div ref={box} className="relative h-full min-h-0 w-full" aria-hidden="true">
            <div className="absolute top-1/2 left-1/2" style={{ width: 1000, height: 1000, transform: `translate(-50%, -50%) scale(${scale})` }}>
              <Stage T={T} still={still} />
            </div>
          </div>
        </div>
        <div className="pointer-events-none absolute inset-0" aria-hidden="true">
          <FlyScene clock={clock} only="shield" />
        </div>
        <div ref={flyLayer} className="pointer-events-none absolute inset-0" aria-hidden="true">
          <FlyScene clock={clock} only="flights" />
        </div>
      </div>
    </section>
  );
}
