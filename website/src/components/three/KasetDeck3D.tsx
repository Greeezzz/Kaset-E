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

   Model space (glTF, Y-up): width X = 0.10, height Y = 0.064, depth Z = 0.0125
   — the file is authored in metres, so the scene is normalised to 1.0 wide on
   load and every camera/light number below keeps working unchanged.
   Front face looks toward +Z, so a camera on +Z sees the label head-on.

   Reel nodes are baked in world space (geometry carries the offset), so each
   hub is re-parented onto a pivot at its own centre; rotating that pivot spins
   the reel in place instead of orbiting around the model origin.
   =========================================================================== */

const MODEL_URL = "/models/kaset_hero.glb";
const BASE_SPIN = 1.15;      // rad/s at idle
const HOVER_BOOST = 1.45;    // pointer-hover multiplier
const FFWD_MULT = 3;         // FFWD button multiplier
const D2R = Math.PI / 180;

type DeckMode = "SPINNING" | "FFWD 3.0X" | "PAUSED";

/** Per-material fixes for the lookdev export (Forma + Blender). */
type MaterialPatch = {
  readonly color?: string;
  readonly roughness?: number;
  readonly metalness?: number;
  readonly opacity?: number;
  readonly transparent?: boolean;
  readonly depthWrite?: boolean;
  readonly transmission?: number;
  readonly thickness?: number;
  readonly ior?: number;
  readonly envMapIntensity?: number;
};

const MATERIAL_PATCHES: Readonly<Record<string, MaterialPatch>> = {
  // Crystal-clear acrylic: no transmission at all. Three.js would otherwise run
  // a full-scene transmissionRenderTarget pass every frame (frosted look + a
  // second scene render); a 14% alpha shell reads just as glassy for ~free.
  glass_acrylic: {
    color: "#ffffff",
    transparent: true,
    opacity: 0.14,
    roughness: 0.08,
    metalness: 0.08,
    envMapIntensity: 0.9,
    transmission: 0,
    thickness: 0,
    depthWrite: false,
  },
  // Brand yellow, lifted from the satin export tone to the Kaset accent.
  label_yellow: { color: "#ffe600", roughness: 0.44 },
  reel_yellow: { color: "#ffe600", roughness: 0.78 },
  // Molded ABS shell + window bezel.
  shell_abs: { color: "#26262c", roughness: 0.5 },
  bezel_black: { color: "#070709", roughness: 0.72 },
  screw_metal: { color: "#151518", roughness: 0.3, metalness: 0.9 },
  tape_dark: { color: "#25252d", roughness: 0.55, metalness: 0 },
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

      // HDRI is a subtle fill here; full-strength reflections blow out the hubs.
      if ("envMapIntensity" in material) {
        (material as THREE.MeshStandardMaterial).envMapIntensity = patch.envMapIntensity ?? 0.45;
      }

      if (material instanceof THREE.MeshPhysicalMaterial) {
        // Transmission off: no transmissionRenderTarget pass, no frosted pane.
        if (patch.transmission !== undefined) material.transmission = patch.transmission;
        if (patch.thickness !== undefined) material.thickness = patch.thickness;
        if (patch.ior !== undefined) material.ior = patch.ior;
        if (patch.transmission === 0) {
          material.clearcoat = 0;
          material.clearcoatRoughness = 1;
        }
      }
      material.needsUpdate = true;
    }
  });
}

function KasetModel({
  playing,
  fast,
  hovered,
  reduceMotion,
  active,
}: {
  readonly playing: boolean;
  readonly fast: boolean;
  readonly hovered: boolean;
  readonly reduceMotion: boolean;
  readonly active: boolean;
}) {
  const { scene } = useGLTF(MODEL_URL);
  const { viewport } = useThree();

  // The clone is immutable to us: reel rotations are applied through refs, which
  // keeps the React Compiler's immutability rule satisfied.
  const clonedScene = useMemo(() => {
    const cloned = scene.clone(true);
    detachMaterials(cloned);
    applyMaterialPatches(cloned);
    // Flat printed parts must not receive their own shadow: a shadow-acne
    // crease across the yellow label is the classic symptom.
    const FLAT_PARTS = new Set(["label", "strip", "backing", "glass"]);
    cloned.traverse((object) => {
      if (!(object instanceof THREE.Mesh)) return;
      const flat = FLAT_PARTS.has(object.name);
      object.castShadow = !flat;
      object.receiveShadow = !flat;
    });

    // The export is authored at 100 mm wide; normalise to 1.0 so the camera,
    // lights and contact shadow below keep their original framing.
    const box = new THREE.Box3().setFromObject(cloned);
    const size = box.getSize(new THREE.Vector3());
    const centre = box.getCenter(new THREE.Vector3());
    const unit = size.x > 1e-6 ? 1 / size.x : 1;
    cloned.scale.setScalar(unit);
    cloned.position.set(-centre.x * unit, -centre.y * unit, -centre.z * unit);

    return cloned;
  }, [scene]);

  const reels = useRef<{ left: THREE.Object3D | null; right: THREE.Object3D | null }>({
    left: null,
    right: null,
  });

  useEffect(() => {
    // Hubs carry their position in the mesh data, so swap in a pivot at the
    // geometry centre: rotating the pivot spins the reel in place.
    const toPivot = (name: string): THREE.Object3D | null => {
      const mesh = clonedScene.getObjectByName(name);
      if (!(mesh instanceof THREE.Mesh) || !mesh.parent) return null;

      mesh.geometry.computeBoundingBox();
      const bounds = mesh.geometry.boundingBox;
      if (!bounds) return null;

      const offset = bounds.getCenter(new THREE.Vector3());
      const pivot = new THREE.Object3D();
      pivot.position.copy(offset);
      mesh.parent.add(pivot);
      mesh.position.sub(offset);
      pivot.add(mesh);
      return pivot;
    };

    const hubs = ["hub", "hub.001", "hub001", "Reel_Right"];
    const resolved = hubs.map(toPivot).filter((o): o is THREE.Object3D => o !== null);
    const left = resolved[0] ?? null;
    const right = resolved[1] ?? null;
    reels.current = { left, right };
    return () => {
      reels.current = { left: null, right: null };
    };
  }, [clonedScene]);

  const floatRef = useRef<THREE.Group>(null);
  const velocity = useRef(0);
  const clock = useRef(0);

  // Cloned materials belong to this component: drop them on unmount so HMR and
  // route changes do not accumulate VRAM. Geometries stay shared with useGLTF.
  useEffect(
    () => () => {
      clonedScene.traverse((object) => {
        if (!(object instanceof THREE.Mesh)) return;
        const materials = Array.isArray(object.material) ? object.material : [object.material];
        for (const material of materials) material.dispose();
      });
    },
    [clonedScene],
  );

  // Fit the normalised 1.0 × 0.64 model to whichever side of the panel binds
  // first, so the deck reads as a hero on desktop and never clips on mobile.
  const fit = Math.min(
    (viewport.width * 0.92) / 1.0,
    (viewport.height * 0.78) / 0.64,
  );

  useFrame((_, delta) => {
    if (!active) return;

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
  const [inView, setInView] = useState(true);

  const controlsRef = useRef<OrbitControlsImpl | null>(null);
  const shellRef = useRef<HTMLDivElement | null>(null);

  // Stop the render loop when the deck scrolls away: no GPU work, no reel spin.
  useEffect(() => {
    const element = shellRef.current;
    if (!element || typeof IntersectionObserver === "undefined") return;

    const observer = new IntersectionObserver(
      (entries) => setInView(entries[0]?.isIntersecting ?? true),
      { rootMargin: "200px 0px" },
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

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
      ref={shellRef}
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
            dpr={[1, 1.5]}
            frameloop={inView ? "always" : "never"}
            gl={{ antialias: true, alpha: true, powerPreference: "high-performance" }}
            camera={{ position: [0, 0, 1.75], fov: 34, near: 0.1, far: 20 }}
            className="!absolute inset-0"
          >
            <ambientLight intensity={0.55} />
            <directionalLight
              position={[1.6, 1.9, 2.2]}
              intensity={1.15}
              castShadow
              shadow-mapSize-width={1024}
              shadow-mapSize-height={1024}
              shadow-camera-near={0.5}
              shadow-camera-far={8}
              shadow-camera-left={-1.1}
              shadow-camera-right={1.1}
              shadow-camera-top={1.1}
              shadow-camera-bottom={-1.1}
              shadow-bias={-0.0004}
              shadow-normalBias={0.02}
            />
            {/* Cool fill from the front-right keeps the charcoal readable. */}
            <pointLight position={[-1.7, 0.4, 1.5]} intensity={1.6} color="#cfe2ff" />
            {/* Warm rim separates the shell from the panel behind it. */}
            <pointLight position={[0.9, -1.4, -1.6]} intensity={2.2} color="#ffd9a0" />

            <Suspense fallback={null}>
              <KasetModel
                playing={playing}
                fast={fast}
                hovered={hovered}
                reduceMotion={reduceMotion}
                active={inView}
              />
              {/* HDRI is only a subtle fill; a CDN hiccup must not blank the deck. */}
              <Suspense fallback={null}>
                <Environment preset="studio" environmentIntensity={0.45} resolution={128} frames={1} />
              </Suspense>
              <ContactShadows
                position={[0, -0.325, 0]}
                opacity={0.85}
                scale={2.0}
                blur={1.9}
                far={0.9}
                resolution={256}
                frames={1}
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
            100×64×12.5MM {"//"} 25.6K TRIS
          </span>
        </div>
      </div>
    </div>
  );
}

useGLTF.preload(MODEL_URL);