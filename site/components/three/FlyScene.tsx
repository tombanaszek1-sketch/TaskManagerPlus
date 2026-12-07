"use client";

import { Canvas, useFrame, useThree } from "@react-three/fiber";
import { Suspense, useRef } from "react";
import * as THREE from "three";
import { Prop, PropName, Studio } from "./Prop";
import { lerp } from "@/lib/motion";

export type StoryClock = {
  /** story time, updated by the scroll listener without re-rendering the canvas */
  T: number;
  /** screen position (px, relative to the canvas) and size of the shield badge, or null */
  shield: { x: number; y: number; size: number; k: number; turn: number } | null;
};

type Flight = { name: PropName; from: number; to: number; a: [number, number]; b: [number, number]; r: number; spin: number; roll: number };

// The video's fly-bys as scroll moments: a prop whips past the lens on each hand-off.
// Positions are fractions of the stage (x from the left, y from the top), r is the radius in stage heights.
export const FLIGHTS: Flight[] = [
  { name: "cpu", from: 5.3, to: 7, a: [1.2, 1.25], b: [-0.25, -0.25], r: 0.42, spin: 1.1, roll: 0.4 },
  { name: "gpu", from: 9.8, to: 11.3, a: [1.3, 0.95], b: [-0.35, 0.55], r: 0.46, spin: 0.8, roll: -0.25 },
  { name: "ram", from: 13.9, to: 15.4, a: [-0.3, 1.05], b: [1.3, 0.05], r: 0.5, spin: 0.9, roll: 0.6 },
];

function Flyer({ f, clock }: { f: Flight; clock: React.RefObject<StoryClock> }) {
  const g = useRef<THREE.Group>(null);
  const { viewport } = useThree();
  useFrame(() => {
    const T = clock.current.T;
    const on = T > f.from && T < f.to;
    if (!g.current) return;
    g.current.visible = on;
    if (!on) return;
    const k = (T - f.from) / (f.to - f.from);
    const fx = lerp(f.a[0], f.b[0], k);
    const fy = lerp(f.a[1], f.b[1], k);
    g.current.position.set((fx - 0.5) * viewport.width, (0.5 - fy) * viewport.height, 0.5);
    g.current.scale.setScalar(f.r * Math.min(viewport.height, viewport.width * 1.1));
    g.current.rotation.set(0.15, -0.6 + k * f.spin * Math.PI, f.roll);
  });
  return (
    <group ref={g} visible={false}>
      <Prop name={f.name} />
    </group>
  );
}

/** The shield follows the badge anchor on the security card, sized in pixels. */
function Shield({ clock }: { clock: React.RefObject<StoryClock> }) {
  const g = useRef<THREE.Group>(null);
  const { viewport, size } = useThree();
  useFrame(({ clock: c }) => {
    const s = clock.current.shield;
    if (!g.current) return;
    g.current.visible = !!s && s.size > 1;
    if (!s || s.size <= 1) return;
    const px = viewport.width / size.width;
    g.current.position.set((s.x - size.width / 2) * px, (size.height / 2 - s.y) * px, 0);
    g.current.scale.setScalar((s.size / 2) * px);
    // turn 0 faces the camera; flip half a turn while it grows, then a small wobble
    g.current.rotation.set(0, (s.turn + 0.05 * Math.sin(c.elapsedTime * 2.4) * s.k) * Math.PI * 2, 0);
  });
  return (
    <group ref={g} visible={false}>
      <Prop name="shield" />
    </group>
  );
}

/** `flights` holds the fly-bys (the page blurs that canvas, they pass right at the lens), `shield` the sharp badge. */
export default function FlyScene({ clock, only }: { clock: React.RefObject<StoryClock>; only: "flights" | "shield" }) {
  return (
    <Canvas orthographic camera={{ position: [0, 0, 20], zoom: 100, near: 0.1, far: 100 }} dpr={[1, 1.75]} gl={{ antialias: true, alpha: true }}>
      <Suspense fallback={null}>
        <Studio />
        {only === "flights" ? FLIGHTS.map((f) => <Flyer key={f.name} f={f} clock={clock} />) : <Shield clock={clock} />}
      </Suspense>
    </Canvas>
  );
}
