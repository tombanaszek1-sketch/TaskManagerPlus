"use client";

import { useGLTF, Environment, Lightformer } from "@react-three/drei";
import { useFrame } from "@react-three/fiber";
import { useMemo, useRef } from "react";
import * as THREE from "three";
import { C } from "@/lib/content";

export type PropName = "cpu" | "gpu" | "ram" | "shield";

const url = (name: PropName) => `${process.env.NEXT_PUBLIC_BASE_PATH ?? ""}/models/${name}.glb`;

/**
 * One hardware prop from the motion-kit Blender script (scripts/export-glb.py).
 * Normalised so its bounding sphere has radius 1 and sits on the origin; the
 * caller places and scales the outer group. GPU fans keep spinning.
 */
export function Prop({ name, ...group }: { name: PropName } & React.ComponentProps<"group">) {
  const { scene } = useGLTF(url(name));
  const spin = useRef<THREE.Group>(null);
  const root = useMemo(() => {
    const root = scene.clone(true);
    const sphere = new THREE.Box3().setFromObject(root).getBoundingSphere(new THREE.Sphere());
    root.position.sub(sphere.center);
    const holder = new THREE.Group();
    holder.add(root);
    holder.scale.setScalar(1 / sphere.radius);
    root.traverse((o) => {
      const m = (o as THREE.Mesh).material as THREE.MeshStandardMaterial | undefined;
      if (m && "envMapIntensity" in m) m.envMapIntensity = 1.1;
    });
    return holder;
  }, [scene]);

  useFrame((_, dt) => {
    // Blender's local Z (the fan axis) is glTF's Y
    if (name !== "gpu") return;
    spin.current?.traverse((o) => {
      if (/^gpu_fan\d$/.test(o.name)) o.rotation.y += dt * 9;
    });
  });

  return (
    <group ref={spin} {...group}>
      <primitive object={root} />
    </group>
  );
}

/** Studio light built from light formers, so no HDR file is fetched from a CDN. */
export function Studio() {
  return (
    <>
      <ambientLight intensity={0.35} />
      <directionalLight position={[3, 4, 5]} intensity={1.6} />
      <directionalLight position={[-4, -2, 2]} intensity={0.5} color={C.blue} />
      <Environment resolution={256} frames={1}>
        <Lightformer form="rect" intensity={3} position={[0, 4, 3]} scale={[8, 2, 1]} />
        <Lightformer form="rect" intensity={1.6} color={C.lime} position={[-5, -1, 2]} scale={[2, 6, 1]} />
        <Lightformer form="rect" intensity={1.8} color={C.blue} position={[5, 0, 2]} scale={[2, 6, 1]} />
        <Lightformer form="ring" intensity={2} position={[0, -4, 4]} scale={3} />
      </Environment>
    </>
  );
}

for (const n of ["cpu", "gpu", "ram", "shield"] as PropName[]) useGLTF.preload(url(n));
