"use client";

import { Environment, ContactShadows, OrbitControls, useGLTF } from "@react-three/drei";
import { Canvas, useFrame, useThree } from "@react-three/fiber";
import { useReducedMotion } from "motion/react";
import { Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import type { OrbitControls as OrbitControlsImpl } from "three-stdlib";

import { cn } from "@/lib/cn";

/* ===========================================================================
   KasetDeck3D — interactive 3D cassette hardware inspection block.

   Model space (glTF, Y-up): width X = 1.00, height Y = 0.64, depth Z = 0.085.
   Front face looks toward +Z, so a camera on +Z sees the label head-on.

   Reel spin axis is Z (verified from the export): in Blender the reels rotate
   about +Y, and Blender (x, y, z) maps to glTF (x, z, -y), so Blender +Y
   becomes glTF -Z. Each reel mesh is centred on its own origin, so setting
   rotation.z spins it in place with no orbital drift.
   =========================================================================== */

const MODEL_URL = "/models/kaset.glb";
const BASE_SPIN = 1.15;      // rad/s at idle
const HOVER_BOOST = 1.45;    // pointer-hover multiplier
const FFWD_MULT = 3;         // FFWD button multiplier
const D2R = Math.PI / 180;

type DeckMode = "SPINNING" | "FFWD 3.0X" | "PAUSED";

/** Per-material fixes for the three defects baked into the Blender export. */
type MaterialPatch = {
  readonly color?: string;
  readonly roughness?: number;
  readonly metalness?: number;
  readonly opacity?: number;
  readonly transparent?: boolean;
  readonly depthWrite?: boolean;
};

const MATERIAL_PATCHES: Readonly<Record<string, MaterialPatch>> = {
  // Washed the window interior to grey and muddied the sprockets.
  Mat_Window_Glass: {
    transparent: true,
    opacity: 0.08,
    roughness: 0.28,
    metalness: 0.05,
    depthWrite: false,
  },
  // Keep the brand yellow vivid instead of the pastel the export produced.
  Mat_Accent_Yellow: { color: "#ffe600", roughness: 0.36 },
  // Deepen the five trapezoid recesses so they read as real holes.
  Mat_Recess_Black: { color: "#070709", roughness: 0.72 },
};

/**
 * Clone every material on the cloned scene so patching one instance never
 * mutates the shared source (scene.clone(true) shares material references,
 * which would leak across Strict Mode remounts).
 */
function detachMaterials(root: THREE.Object3D): void {
  const cache = new Map<string, THREE.Material>();

  root.traverse((object) => {
    if (!(object instanceof THREE.Mesh)) return;

    const adopt = (material: THREE.Material): THREE.Material => {
      const cached = cache.get(material.uuid);
      if (cached) return cached;
      const copy = material.clone();
      cache.set(material.uuid, copy);
      return copy;
    };

    object.material = Array.isArray(object.material)
      ? object.material.map(adopt)
      : adopt(object.material);
  });
}

function applyMaterialPatches(root: THREE.Object3D): void {
  root.traverse((object) => {
    if (!(object instanceof THREE.Mesh)) return;

    const materials: THREE.Material[] = Array.isArray(object.material)
      ? object.material
      : [object.material];

    for (const material of materials) {
      const patch = MATERIAL_PATCHES[material.name];
      if (!patch) continue;

      if (patch.color && material instanceof THREE.MeshStandardMaterial) {
        material.color.set(patch.color);
      }
      if (patch.roughness !== undefined && material instanceof THREE.MeshStandardMaterial) {
        material.roughness = patch.roughness;
      }
      if (patch.metalness !== undefined && material instanceof THREE.MeshStandardMaterial) {
        material.metalness = patch.metalness;
      }
      if (patch.transparent !== undefined) material.transparent = patch.transparent;
      if (patch.opacity !== undefined) material.opacity = patch.opacity;
      if (patch.depthWrite !== undefined) material.depthWrite = patch.depthWrite;
      material.needsUpdate = true;
    }
  });
}

function KasetModel({
  playing,
  fast,
  hovered,
  reduceMotion,
}: {
  readonly playing: boolean;
  readonly fast: boolean;
  readonly hovered: boolean;
  readonly reduceMotion: boolean;
}) {
  const { scene } = useGLTF(MODEL_URL);
  const { viewport } = useThree();

  // The clone is immutable to us: reel rotations are applied through refs, which
  // keeps the React Compiler's immutability rule satisfied.
  const clonedScene = useMemo(() => {
    const cloned = scene.clone(true);
    detachMaterials(cloned);
    applyMaterialPatches(cloned);
    cloned.traverse((object) => {
      if (object instanceof THREE.Mesh) {
        object.castShadow = true;
        object.receiveShadow = true;
      }
    });
    return cloned;
  }, [scene]);

  const reels = useRef<{ left: THREE.Object3D | null; right: THREE.Object3D | null }>({
    left: null,
    right: null,
  });

  useEffect(() => {
    reels.current = {
      left: clonedScene.getObjectByName("Reel_Left") ?? null,
      right: clonedScene.getObjectByName("Reel_Right") ?? null,
    };
    return () => {
      reels.current = { left: null, right: null };
    };
  }, [clonedScene]);

  const floatRef = useRef<THREE.Group>(null);
  const velocity = useRef(0);
  const clock = useRef(0);

  // Fit the 1.0-wide model inside ~86% of whatever width the viewport allows.
  const fit = Math.min(1, viewport.width / 1.18);

  useFrame((_, delta) => {
    const dt = Math.min(delta, 1 / 20);
    clock.current += dt;

    let target = 0;
    if (playing) target = BASE_SPIN * (fast ? FFWD_MULT : 1) * (hovered ? HOVER_BOOST : 1);

    // Mechanical inertia: ease the angular velocity rather than snapping.
    velocity.current += (target - velocity.current) * Math.min(1, dt * 3.2);
    const spin = velocity.current * dt;

    const { left, right } = reels.current;
    if (left) left.rotation.z -= spin;
    if (right) right.rotation.z -= spin;

    // Subtle idle drift so the deck feels suspended, not pasted on.
    const group = floatRef.current;
    if (group) {
      if (reduceMotion) {
        group.position.y = 0;
        group.rotation.x = 0;
      } else {
        group.position.y = Math.sin(clock.current * 0.85) * 0.012;
        group.rotation.x = Math.sin(clock.current * 0.55) * 0.022;
      }
    }
  });

  return (
    <group scale={fit}>
      <group ref={floatRef}>
        <primitive object={clonedScene} />
      </group>
    </group>
  );
}

/** Dark tactical LED readout strip. */
function TelemetryBar({
  mode,
  tone,
}: {
  readonly mode: DeckMode;
  readonly tone: "live" | "fast" | "idle";
}) {
  return (
    <div className="flex min-w-0 items-center gap-2 border-b border-line px-3 py-2.5 sm:px-4">
      <span
        aria-hidden="true"
        className={cn(
          "inline-block h-2 w-2 shrink-0 ring-1",
          tone === "live" && "bg-ok ring-ok/40",
          tone === "fast" && "bg-accent ring-accent/40",
          tone === "idle" && "bg-ink-muted ring-ink-muted/30",
        )}
      />
      <span className="mono-label truncate text-ink">
        UNIT-01 {"//"} TYPE-II CHROME
      </span>
      <span
        className={cn(
          "mono-label ml-auto shrink-0 px-1.5 py-0.5",
          tone === "fast" ? "bg-accent text-accent-ink" : "border border-line text-ink-muted",
        )}
      >
        {mode}
      </span>
    </div>
  );
}

/** Four L-shaped corner ticks, matching the existing card language. */
function DeckTicks() {
  const base = "pointer-events-none absolute h-2.5 w-2.5 border-accent";
  return (
    <span aria-hidden="true" className="pointer-events-none absolute inset-0 z-10">
      <span className={cn(base, "left-0 top-0 border-l border-t")} />
      <span className={cn(base, "right-0 top-0 border-r border-t")} />
      <span className={cn(base, "bottom-0 left-0 border-b border-l")} />
      <span className={cn(base, "bottom-0 right-0 border-b border-r")} />
    </span>
  );
}

export function KasetDeck3D({ className }: { readonly className?: string }) {
  const reduceMotion = useReducedMotion() ?? false;

  // Honour the OS motion preference: start paused when motion is reduced.
  const [playing, setPlaying] = useState<boolean>(() => {
    if (typeof window === "undefined") return true;
    return !window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  });
  const [fast, setFast] = useState(false);
  const [hovered, setHovered] = useState(false);

  const controlsRef = useRef<OrbitControlsImpl | null>(null);

  const mode: DeckMode = !playing ? "PAUSED" : fast ? "FFWD 3.0X" : "SPINNING";
  const tone: "live" | "fast" | "idle" = !playing ? "idle" : fast ? "fast" : "live";

  const handlePlayToggle = useCallback(() => {
    setPlaying((prev) => {
      if (prev) setFast(false);
      return !prev;
    });
  }, []);

  const handleFfwd = useCallback(() => {
    setFast((prev) => {
      const next = !prev;
      if (next) setPlaying(true);
      return next;
    });
  }, []);

  const handleReset = useCallback(() => {
    controlsRef.current?.reset();
  }, []);

  const buttonBase =
    "inline-flex min-h-9 items-center justify-center gap-1.5 border border-line px-2.5 font-mono text-[10px] font-medium uppercase tracking-[0.14em] transition-colors duration-[120ms] ease-tactical";
  const buttonIdle = "bg-transparent text-ink-muted hover:border-line-strong hover:text-ink";

  return (
    <div
      className={cn(
        "relative p-px chamfer-md bg-line",
        className,
      )}
      onPointerEnter={() => setHovered(true)}
      onPointerLeave={() => setHovered(false)}
    >
      <div className="chamfer-md relative overflow-hidden bg-panel-2">
        <DeckTicks />
        <TelemetryBar mode={mode} tone={tone} />

        <div className="relative h-[380px] w-full sm:h-[440px] lg:h-[520px]">
          <Canvas
            flat
            shadows
            dpr={[1, 1.75]}
            gl={{ antialias: true, alpha: true, powerPreference: "high-performance" }}
            camera={{ position: [0, 0, 1.75], fov: 34, near: 0.1, far: 20 }}
            className="!absolute inset-0"
          >
            <ambientLight intensity={0.55} />
            <directionalLight
              position={[1.6, 1.9, 2.2]}
              intensity={2.1}
              castShadow
              shadow-mapSize-width={1024}
              shadow-mapSize-height={1024}
              shadow-camera-near={0.5}
              shadow-camera-far={8}
              shadow-camera-left={-1.1}
              shadow-camera-right={1.1}
              shadow-camera-top={1.1}
              shadow-camera-bottom={-1.1}
              shadow-bias={-0.0008}
            />
            {/* Cool fill from the front-right keeps the charcoal readable. */}
            <pointLight position={[-1.7, 0.4, 1.5]} intensity={3.2} color="#cfe2ff" />
            {/* Warm rim separates the shell from the panel behind it. */}
            <pointLight position={[0.9, -1.4, -1.6]} intensity={4.5} color="#ffd9a0" />

            <Suspense fallback={null}>
              <KasetModel
                playing={playing}
                fast={fast}
                hovered={hovered}
                reduceMotion={reduceMotion}
              />
              {/* HDRI is only a subtle fill; a CDN hiccup must not blank the deck. */}
              <Suspense fallback={null}>
                <Environment preset="studio" environmentIntensity={0.45} />
              </Suspense>
              <ContactShadows
                position={[0, -0.325, 0]}
                opacity={0.85}
                scale={2.0}
                blur={1.9}
                far={0.9}
                resolution={512}
                color="#000000"
              />
            </Suspense>

            <OrbitControls
              ref={controlsRef}
              makeDefault
              enableZoom={false}
              enablePan={false}
              enableDamping
              dampingFactor={0.07}
              rotateSpeed={0.65}
              minPolarAngle={(90 - 24) * D2R}
              maxPolarAngle={(90 + 24) * D2R}
            />
          </Canvas>

          {/* Inspect hint — non-interactive, fades with the deck. */}
          <p
            aria-hidden="true"
            className="mono-label pointer-events-none absolute bottom-2 left-1/2 -translate-x-1/2 text-ink-muted/60"
          >
            DRAG TO INSPECT 360°
          </p>
        </div>

        {/* Hardware control row */}
        <div className="flex flex-wrap items-center gap-2 border-t border-line px-3 py-2.5 sm:px-4">
          <button
            type="button"
            onClick={handlePlayToggle}
            aria-pressed={playing}
            className={cn(
              buttonBase,
              playing ? "bg-accent text-accent-ink hover:bg-accent/90" : buttonIdle,
            )}
          >
            {playing ? "PAUSE" : "PLAY"}
          </button>

          <button
            type="button"
            onClick={handleFfwd}
            aria-pressed={fast}
            className={cn(buttonBase, fast ? "bg-accent text-accent-ink" : buttonIdle)}
          >
            FFWD {">>"}
          </button>

          <button type="button" onClick={handleReset} className={cn(buttonBase, buttonIdle)}>
            RESET CAM
          </button>

          <span className="mono-label ml-auto hidden text-ink-muted sm:inline">
            100×64×8.5MM {"//"} 23.9K TRIS
          </span>
        </div>
      </div>
    </div>
  );
}

useGLTF.preload(MODEL_URL);