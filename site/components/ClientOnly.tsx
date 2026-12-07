"use client";

import dynamic from "next/dynamic";
import { useEffect, useRef, useState, useSyncExternalStore } from "react";

// WebGL only runs in the browser; the static export renders nothing in its place.
export const HeroScene = dynamic(() => import("./three/HeroScene"), { ssr: false });
export const DownloadScene = dynamic(() => import("./three/DownloadScene"), { ssr: false });

const QUERY = "(prefers-reduced-motion: reduce)";
const subscribe = (on: () => void) => {
  const m = window.matchMedia(QUERY);
  m.addEventListener("change", on);
  return () => m.removeEventListener("change", on);
};

export function useReducedMotion() {
  return useSyncExternalStore(subscribe, () => window.matchMedia(QUERY).matches, () => false);
}

/** True while the element is on screen, so canvases off screen stop rendering. */
function useInView<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  const [inView, setInView] = useState(true);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const io = new IntersectionObserver(([e]) => setInView(e.isIntersecting), { rootMargin: "200px" });
    io.observe(el);
    return () => io.disconnect();
  }, []);
  return { ref, inView };
}

/** Depth of field by layer: the far and near props are blurred, the CPU stays sharp. */
export function HeroVisual() {
  const reduced = useReducedMotion();
  const { ref, inView } = useInView<HTMLDivElement>();
  return (
    <div ref={ref} className="absolute inset-0">
      <div className="absolute inset-0 blur-[3px]">
        <HeroScene layer="far" still={reduced} active={inView} />
      </div>
      <div className="absolute inset-0">
        <HeroScene layer="focus" still={reduced} active={inView} />
      </div>
      <div className="absolute inset-0 blur-sm">
        <HeroScene layer="near" still={reduced} active={inView} />
      </div>
    </div>
  );
}

export function DownloadVisual() {
  const reduced = useReducedMotion();
  const { ref, inView } = useInView<HTMLDivElement>();
  return (
    <div ref={ref} className="absolute inset-0">
      <DownloadScene still={reduced} active={inView} />
    </div>
  );
}
