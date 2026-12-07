"use client";

import { Canvas, useFrame } from "@react-three/fiber";
import { Suspense, useRef } from "react";
import * as THREE from "three";
import { Prop, Studio } from "./Prop";

export type HeroLayer = "far" | "focus" | "near";

/**
 * Hero props on one shared camera, split into three canvases so the page can give each depth
 * its own CSS blur: the graphics card far behind, the CPU in focus, the RAM stick right at the lens.
 */
function Rig({ still, layer }: { still: boolean; layer: HeroLayer }) {
  const g = useRef<THREE.Group>(null);
  useFrame(({ clock, pointer }) => {
    const t = still ? 0 : clock.elapsedTime;
    const o = g.current;
    if (!o) return;
    if (layer === "focus") {
      // CPU lid faces the camera at rotation 0; swing around it instead of spinning to the edge
      o.rotation.y = THREE.MathUtils.lerp(o.rotation.y, Math.sin(t * 0.45) * 0.45 + pointer.x * 0.35, 0.06);
      o.rotation.x = THREE.MathUtils.lerp(o.rotation.x, -pointer.y * 0.2, 0.06);
      o.position.y = Math.sin(t * 0.8) * 0.06;
    } else if (layer === "far") {
      o.rotation.y = -0.5 + Math.sin(t * 0.3) * 0.25;
      o.position.y = 1.25 + Math.sin(t * 0.6 + 1) * 0.08;
    } else {
      o.rotation.y = 0.15 + Math.sin(t * 0.35 + 2) * 0.15;
      o.position.y = -0.95 + Math.sin(t * 0.7 + 3) * 0.05;
    }
  });
  if (layer === "far")
    return (
      <group ref={g} position={[-1.75, 1.25, -2.6]} scale={1.05}>
        <Prop name="gpu" />
      </group>
    );
  if (layer === "near")
    return (
      <group ref={g} position={[1.25, -0.95, 1.5]} rotation={[0.2, 0, 0.62]} scale={0.95}>
        <Prop name="ram" />
      </group>
    );
  return (
    <group ref={g} scale={1.35}>
      <Prop name="cpu" />
    </group>
  );
}

export default function HeroScene({ still = false, active = true, layer = "focus" }: { still?: boolean; active?: boolean; layer?: HeroLayer }) {
  return (
    <Canvas camera={{ position: [0, 0, 5.2], fov: 38 }} dpr={[1, 1.75]} gl={{ antialias: true, alpha: true }} frameloop={active && !still ? "always" : "demand"}>
      <Suspense fallback={null}>
        <Studio />
        <Rig still={still} layer={layer} />
      </Suspense>
    </Canvas>
  );
}
