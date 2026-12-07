"use client";

import { Canvas, useFrame } from "@react-three/fiber";
import { Suspense, useRef } from "react";
import * as THREE from "three";
import { Prop, PropName, Studio } from "./Prop";

const PROPS: { name: PropName; pos: [number, number, number]; scale: number; phase: number }[] = [
  { name: "gpu", pos: [-0.3, 0.9, -0.6], scale: 1.25, phase: 0 },
  { name: "cpu", pos: [0.95, -0.55, 0.3], scale: 0.85, phase: 1.7 },
  { name: "ram", pos: [-1.05, -0.95, -0.2], scale: 0.9, phase: 3.1 },
];

function Drift({ still }: { still: boolean }) {
  const refs = useRef<(THREE.Group | null)[]>([]);
  useFrame(({ clock }) => {
    const t = still ? 0 : clock.elapsedTime;
    PROPS.forEach((p, i) => {
      const g = refs.current[i];
      if (!g) return;
      g.position.y = p.pos[1] + Math.sin(t * 0.6 + p.phase) * 0.08;
      g.rotation.y = Math.sin(t * 0.35 + p.phase) * 0.5 - 0.2;
      g.rotation.z = Math.sin(t * 0.25 + p.phase) * 0.12;
    });
  });
  return (
    <>
      {PROPS.map((p, i) => (
        <group key={p.name} ref={(g) => { refs.current[i] = g; }} position={p.pos} scale={p.scale}>
          <Prop name={p.name} />
        </group>
      ))}
    </>
  );
}

/** The video's end card: the hardware props drifting slowly around the download. */
export default function DownloadScene({ still = false, active = true }: { still?: boolean; active?: boolean }) {
  return (
    <Canvas camera={{ position: [0, 0, 5], fov: 40 }} dpr={[1, 1.75]} gl={{ antialias: true, alpha: true }} frameloop={active && !still ? "always" : "demand"}>
      <Suspense fallback={null}>
        <Studio />
        <Drift still={still} />
      </Suspense>
    </Canvas>
  );
}
