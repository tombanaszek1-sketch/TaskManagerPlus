// Scroll-time helpers, ported from the motion-kit video (KI-Tools/motion-kit/src/kit).
// Every element is a pure function of story time T, so one shape can become the next.

type Ease = (x: number) => number;

const bezier = (x1: number, y1: number, x2: number, y2: number): Ease => {
  const cx = 3 * x1, bx = 3 * (x2 - x1) - cx, ax = 1 - cx - bx;
  const cy = 3 * y1, by = 3 * (y2 - y1) - cy, ay = 1 - cy - by;
  const sx = (t: number) => ((ax * t + bx) * t + cx) * t;
  const sy = (t: number) => ((ay * t + by) * t + cy) * t;
  return (x) => {
    if (x <= 0) return 0;
    if (x >= 1) return 1;
    let t = x;
    for (let i = 0; i < 8; i++) {
      const d = 3 * ax * t * t + 2 * bx * t + cx;
      if (Math.abs(d) < 1e-6) break;
      t -= (sx(t) - x) / d;
    }
    return sy(Math.min(1, Math.max(0, t)));
  };
};

export const ease = {
  out: bezier(0.16, 1, 0.3, 1),
  inOut: bezier(0.83, 0, 0.17, 1),
  in: bezier(0.7, 0, 0.84, 0),
  lin: (x: number) => x,
};

export const clamp01 = (x: number) => Math.min(1, Math.max(0, x));

/** 0..1 progress of t through [from, from + dur]. */
export const prog = (t: number, from: number, dur: number, e: Ease = ease.out) => e(clamp01((t - from) / dur));

/** Piecewise keyframes [time, value], eased per segment. */
export const track = (t: number, keys: [number, number][], e: Ease = ease.inOut) => {
  if (t <= keys[0][0]) return keys[0][1];
  for (let i = 1; i < keys.length; i++) {
    const [t1, v1] = keys[i];
    const [t0, v0] = keys[i - 1];
    if (t <= t1) return v0 + (v1 - v0) * e((t - t0) / Math.max(1e-6, t1 - t0));
  }
  return keys[keys.length - 1][1];
};

export const lerp = (a: number, b: number, k: number) => a + (b - a) * k;

export type Rect = { x: number; y: number; w: number; h: number; r: number };

export const mixRect = (a: Rect, b: Rect, k: number): Rect => ({
  x: lerp(a.x, b.x, k),
  y: lerp(a.y, b.y, k),
  w: lerp(a.w, b.w, k),
  h: lerp(a.h, b.h, k),
  r: lerp(a.r, b.r, k),
});

export const rectStyle = (r: Rect): React.CSSProperties => ({
  position: "absolute",
  left: r.x,
  top: r.y,
  width: r.w,
  height: r.h,
  borderRadius: r.r,
});

export type Pt = [number, number];

/** Resample a polyline to n evenly spaced points, so two lines can morph point by point. */
export const resample = (pts: Pt[], n: number): Pt[] => {
  const seg = pts.slice(1).map((p, i) => Math.hypot(p[0] - pts[i][0], p[1] - pts[i][1]));
  const total = seg.reduce((a, b) => a + b, 0);
  const out: Pt[] = [];
  for (let k = 0; k < n; k++) {
    let d = (k / (n - 1)) * total;
    let i = 0;
    while (i < seg.length - 1 && d > seg[i]) d -= seg[i++];
    const f = seg[i] ? d / seg[i] : 0;
    out.push([lerp(pts[i][0], pts[i + 1][0], f), lerp(pts[i][1], pts[i + 1][1], f)]);
  }
  return out;
};

export const mixPoints = (a: Pt[], b: Pt[], k: number): Pt[] => a.map((p, i) => [lerp(p[0], b[i][0], k), lerp(p[1], b[i][1], k)]);

export const pathOf = (pts: Pt[]) => pts.map((p, i) => `${i ? "L" : "M"}${p[0].toFixed(1)} ${p[1].toFixed(1)}`).join(" ");

/** Deterministic wavy series (0..1); same seed, same line every frame. */
export const series = (n: number, seed: number, base = 0.45, amp = 0.3) =>
  Array.from({ length: n }, (_, i) => {
    const x = i / n;
    const v = base + amp * (0.55 * Math.sin(x * 9 + seed) + 0.3 * Math.sin(x * 23 + seed * 2.1) + 0.15 * Math.sin(x * 51 + seed * 3.7));
    return clamp01(v);
  });
