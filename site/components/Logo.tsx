import { C } from "@/lib/content";

/** The Task Manager+ mark: a pulse line and a plus on a dark tile (same points as in the video). */
export const LOGO_LINE: [number, number][] = [
  [38, 152],
  [80, 152],
  [106, 88],
  [150, 206],
  [180, 140],
];

export function Logo({ size = 32, className }: { size?: number; className?: string }) {
  return (
    <svg width={size} height={size} viewBox="0 0 256 256" className={className} aria-hidden="true">
      <rect width={256} height={256} rx={64} fill="#111214" />
      <path d={`M${LOGO_LINE.map((p) => p.join(" ")).join(" L")}`} fill="none" stroke={C.lime} strokeWidth={26} strokeLinecap="round" strokeLinejoin="round" />
      <path d="M190 38v52M164 64h52" stroke="white" strokeWidth={22} strokeLinecap="round" />
    </svg>
  );
}
