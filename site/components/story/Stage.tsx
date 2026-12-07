"use client";

import React from "react";
import { C, CARDS, GAUGES, PROCESSES, SIDEBAR } from "@/lib/content";
import { ease, lerp, mixPoints, mixRect, pathOf, prog, Pt, Rect, rectStyle, resample, series, track } from "@/lib/motion";
import { LOGO_LINE } from "../Logo";

// The video's one take, re-laid out on a 1000 x 1000 artboard. T is story time (0..30),
// driven by scroll. Each step is a shape becoming the next one: the CPU ring splits into
// gauges, the gauges stack into the overlay bar, the bar grows into the app window, the
// security chip lifts off into its card, the flagged row stretches into the chart, and
// the chart line folds into the logo.

const out = ease.out;
const FONT = "var(--font-inter), system-ui, sans-serif";

// ---------- layout ----------
const rowX = (i: number) => 100 + i * 200;
const STACK_X = 880;
const stackY = (i: number) => 190 + i * 155;
const sideY = (i: number) => 268 + i * 52;

const PILL: Rect = { x: 815, y: 95, w: 130, h: 790, r: 65 };
const SIDE: Rect = { x: 40, y: 140, w: 250, h: 720, r: 28 };
const WIN: Rect = { x: 40, y: 140, w: 920, h: 720, r: 28 };
const CHIP: Rect = { x: 650, y: 226, w: 280, h: 46, r: 23 };
const CHIP_C = { x: CHIP.x + CHIP.w / 2, y: CHIP.y + CHIP.h / 2 };
const SEC: Rect = { x: 110, y: 190, w: 780, h: 620, r: 32 };
const rowRect = (i: number): Rect => ({ x: SEC.x + 26, y: SEC.y + 124 + i * 114, w: SEC.w - 52, h: 98, r: 20 });
const CHART: Rect = { x: 80, y: 190, w: 840, h: 620, r: 32 };
const LOGO: Rect = { x: 380, y: 300, w: 240, h: 240, r: 58 };

/** Where the shield badge sits, for the 3D layer (artboard units). */
export const shieldAnchor = (T: number) => {
  const rect = secRect(T);
  const sc = Math.max(rect.w / SEC.w, 0.35);
  const k = prog(T, 19.4, 21 - 19.4, ease.inOut);
  return { x: rect.x + rect.w - 74 * sc, y: rect.y + 62 * sc, size: 120 * k, k, turn: -(1 - k) * 0.5 };
};

// ---------- security hand-off ----------
const lift = (T: number) => track(T, [[19, 0], [19.7, 1]], out);
const grow = (T: number) => track(T, [[19.7, 0], [21, 1]]);
const chipLifted = (k: number): Rect => {
  const s = 1 + 0.14 * k;
  return { x: CHIP_C.x - (CHIP.w * s) / 2, y: CHIP_C.y - (CHIP.h * s) / 2 - 16 * k, w: CHIP.w * s, h: CHIP.h * s, r: (CHIP.h * s) / 2 };
};
const secRect = (T: number) => mixRect(chipLifted(lift(T)), SEC, grow(T));

// ---------- chart and logo lines ----------
const N = 90;
const chartRaw = (): Pt[] => {
  const v = series(60, 2.2, 0.32, 0.22);
  v[44] = 0.95;
  v[43] = 0.7;
  v[45] = 0.74;
  const px0 = CHART.x + 46;
  const pw = CHART.w - 92;
  const py0 = CHART.y + 190;
  const ph = 330;
  return v.map((y, i) => [px0 + (i / (v.length - 1)) * pw, py0 + (1 - y) * ph]);
};
const CHART_PTS = resample(chartRaw(), N);
const LOGO_PTS = resample(
  LOGO_LINE.map(([x, y]) => [LOGO.x + (x * LOGO.w) / 256, LOGO.y + (y * LOGO.w) / 256] as Pt),
  N,
);

// ---------- pieces ----------
const Text: React.FC<{ children: React.ReactNode; style?: React.CSSProperties }> = ({ children, style }) => (
  <div style={{ position: "absolute", fontFamily: FONT, color: C.ink, whiteSpace: "nowrap", ...style }}>{children}</div>
);

const Gauge: React.FC<{ value: number; label: string; color: string; size: number; unit?: string; text?: string; labelOpacity: number }> = ({
  value,
  label,
  color,
  size,
  unit = "%",
  text,
  labelOpacity,
}) => {
  const sw = size * 0.085;
  const r = size / 2 - sw;
  const c = 2 * Math.PI * r;
  return (
    <div style={{ position: "relative", width: size, height: size }}>
      <svg width={size} height={size} style={{ position: "absolute", inset: 0, transform: "rotate(-90deg)" }}>
        <circle cx={size / 2} cy={size / 2} r={r} fill="none" stroke={C.hairline} strokeWidth={sw} />
        <circle cx={size / 2} cy={size / 2} r={r} fill="none" stroke={color} strokeWidth={sw} strokeLinecap="round" strokeDasharray={`${c * Math.min(1, value / 100)} ${c}`} />
      </svg>
      {size > 60 ? (
        <div style={{ position: "absolute", inset: 0, display: "grid", placeItems: "center", fontFamily: FONT, color: C.ink }}>
          <div style={{ fontSize: size * 0.3, fontWeight: 700, letterSpacing: "-0.03em", fontVariantNumeric: "tabular-nums", lineHeight: 1 }}>
            {text ?? Math.round(value)}
            <span style={{ fontSize: size * 0.13, verticalAlign: "super", color: C.mute, marginLeft: size * 0.01 }}>{unit}</span>
          </div>
        </div>
      ) : null}
      <div style={{ position: "absolute", left: -20, right: -20, top: size * 1.06, textAlign: "center", fontFamily: FONT, fontWeight: 700, fontSize: Math.max(size * 0.15, 14), letterSpacing: "0.06em", color: C.mute, opacity: labelOpacity }}>
        {label}
      </div>
    </div>
  );
};

const gaugeState = (i: number, T: number) => {
  const first = i === 0;
  const appear = first ? prog(T, -1, 1) : prog(T, 6.1 + i * 0.12, 0.8, out);
  const x = track(T, [
    [6, 500],
    [7.2, rowX(i)],
    [10, rowX(i)],
    [11.2 + i * 0.06, STACK_X],
    [14, STACK_X],
    [15 + i * 0.05, 78],
  ]);
  const y = track(T, [
    [10, 500],
    [11.2 + i * 0.06, stackY(i)],
    [14, stackY(i)],
    [15 + i * 0.05, sideY(i)],
  ]);
  const size = track(T, [
    [6, first ? 420 : 150],
    [7.2, 150],
    [10, 150],
    [11.2, 112],
    [14, 112],
    [15 + i * 0.05, 26],
  ]);
  return { x, y, size, appear };
};

const Gauges: React.FC<{ T: number; still: boolean }> = ({ T, still }) => {
  if (T > 16.5) return null;
  const cpuRaw = track(T, [[0.4, 12], [5.6, 97]], ease.in);
  const cpu = T < 6 ? cpuRaw : track(T, [[6, 97], [6.6, GAUGES[0].value]], out);
  const panic = T < 6 && !still ? prog(T, 4.4, 1.2) : 0;
  return (
    <>
      {GAUGES.map((g, i) => {
        const s = gaugeState(i, T);
        if (s.appear <= 0) return null;
        const value = i === 0 ? cpu : g.value * prog(T, 6.3 + i * 0.1, 1, ease.inOut);
        const color = i === 0 && T < 6 && cpu > 72 ? C.red : g.color;
        const shake = panic * Math.sin(T * 60) * 5;
        const fadeIcons = 1 - prog(T, 15.4, 0.8);
        return (
          <div
            key={g.label}
            style={{
              position: "absolute",
              left: s.x - s.size / 2 + shake,
              top: s.y - s.size / 2,
              transform: `scale(${s.appear})`,
              opacity: Math.min(1, s.appear * 1.5) * fadeIcons,
            }}
          >
            <Gauge value={value} label={g.label} color={color} size={s.size} unit={g.unit} text={s.size > 90 && i === 4 ? g.text : undefined} labelOpacity={s.size > 90 ? 1 : 0} />
          </div>
        );
      })}
      {T < 7 ? (
        <div
          style={{
            position: "absolute",
            left: 0,
            right: 0,
            top: 745,
            textAlign: "center",
            fontFamily: FONT,
            fontSize: 26,
            color: cpu > 72 && T < 6 ? C.red : C.mute,
            opacity: 1 - prog(T, 6, 0.6),
          }}
        >
          {T < 6 ? (cpu > 72 ? "Not responding" : "Working…") : "Found it."}
        </div>
      ) : null}
    </>
  );
};

const Sparkline: React.FC<{ w: number; h: number; color: string; seed: number; draw: number }> = ({ w, h, color, seed, draw }) => {
  const v = series(40, seed, 0.4, 0.25);
  const pts: Pt[] = v.map((y, i) => [(i / (v.length - 1)) * w, (1 - y) * h]);
  const shown = pts.slice(0, Math.max(2, Math.round(pts.length * draw)));
  const area = `${pathOf(shown)} L${shown[shown.length - 1][0]} ${h} L0 ${h} Z`;
  return (
    <svg width={w} height={h} style={{ overflow: "visible" }}>
      <defs>
        <linearGradient id={`spark${seed}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={color} stopOpacity={0.35} />
          <stop offset="100%" stopColor={color} stopOpacity={0} />
        </linearGradient>
      </defs>
      <path d={area} fill={`url(#spark${seed})`} />
      <path d={pathOf(shown)} fill="none" stroke={color} strokeWidth={3} strokeLinejoin="round" />
    </svg>
  );
};

const Overlay: React.FC<{ T: number }> = ({ T }) => {
  const show = prog(T, 10.6, 0.8, out);
  if (show <= 0 || T > 16) return null;
  const toSide = track(T, [[14, 0], [15, 1]]);
  const toWin = track(T, [[14.8, 0], [16, 1]]);
  const rect = mixRect(mixRect(PILL, SIDE, toSide), WIN, toWin);
  return <div style={{ ...rectStyle(rect), background: "rgba(13,13,13,0.86)", border: `1.5px solid ${C.hairline}`, opacity: show, boxShadow: "0 40px 100px rgba(0,0,0,0.6)" }} />;
};

const AppWindow: React.FC<{ T: number }> = ({ T }) => {
  if (T < 15.8) return null;
  const side = prog(T, 15, 0.8);
  const main = (k: number) => prog(T, 15.8 + k * 0.16, 0.7);
  return (
    <>
      <div style={{ ...rectStyle(WIN), background: C.surface, border: `1.5px solid ${C.hairline}`, boxShadow: "0 40px 100px rgba(0,0,0,0.6)" }} />
      <div style={{ position: "absolute", left: SIDE.x + SIDE.w, top: WIN.y + 1, width: 1.5, height: WIN.h - 2, background: C.hairline }} />
      <div style={{ opacity: side }}>
        <Text style={{ left: 70, top: 172, fontWeight: 700, fontSize: 24 }}>Task Manager+</Text>
        <Text style={{ left: 66, top: 226, fontSize: 15, fontWeight: 600, letterSpacing: "0.08em", color: C.ash }}>HARDWARE</Text>
        {SIDEBAR.map((r, i) => (
          <React.Fragment key={r.label}>
            <div style={{ position: "absolute", left: 66, top: sideY(i) - 12, width: 24, height: 24, borderRadius: 12, border: `4px solid ${r.color}` }} />
            <Text style={{ left: 104, top: sideY(i) - 13, fontSize: 19, fontWeight: 500, color: C.body }}>{r.label}</Text>
            <Text style={{ left: 196, width: 80, top: sideY(i) - 12, fontSize: 16, textAlign: "right", color: C.mute }}>{r.value}</Text>
          </React.Fragment>
        ))}
        <Text style={{ left: 66, top: 560, fontSize: 15, fontWeight: 600, letterSpacing: "0.08em", color: C.ash }}>MANAGE</Text>
        {["Autostart", "Services", "Security"].map((l, i) => (
          <Text key={l} style={{ left: 66, top: 594 + i * 52, fontSize: 19, fontWeight: 500, color: C.body }}>
            {l}
            {l === "Security" ? (
              <span style={{ marginLeft: 56, display: "inline-grid", placeItems: "center", width: 26, height: 26, borderRadius: 13, background: C.red, color: "white", fontSize: 15, fontWeight: 700 }}>2</span>
            ) : null}
          </Text>
        ))}
      </div>
      <div style={{ opacity: main(0), transform: `translateY(${(1 - main(0)) * 20}px)` }}>
        <Text style={{ left: 322, top: 160, fontSize: 36, fontWeight: 700, letterSpacing: "-0.02em" }}>Overview</Text>
        <Text style={{ left: 322, top: 205, fontSize: 16, color: C.mute }}>Every device in this PC.</Text>
      </div>
      <div style={{ opacity: main(1), transform: `translateY(${(1 - main(1)) * 20}px)` }}>
        <Text style={{ left: 322, top: 240, fontSize: 17, color: C.mute }}>
          Processes <b style={{ color: C.ink }}>287</b>
        </Text>
        {T < 19 ? (
          <div style={{ ...rectStyle(CHIP), display: "flex", alignItems: "center", justifyContent: "center", gap: 10, fontFamily: FONT, fontSize: 17, fontWeight: 600, color: C.red, background: "rgba(255,97,97,0.1)" }}>
            <span style={{ width: 10, height: 10, borderRadius: 5, background: C.red }} />2 security findings
          </div>
        ) : null}
      </div>
      {CARDS.map((c, k) => {
        const m = main(2 + k);
        const x = 322 + (k % 2) * 318;
        const y = 296 + Math.floor(k / 2) * 236;
        return (
          <div
            key={c.tag}
            style={{ position: "absolute", left: x, top: y, width: 300, height: 220, borderRadius: 20, background: C.card, border: `1.5px solid ${C.hairline}`, opacity: m, transform: `translateY(${(1 - m) * 40}px) scale(${0.95 + 0.05 * m})`, fontFamily: FONT, overflow: "hidden" }}
          >
            <div style={{ position: "absolute", left: 20, top: 18, fontSize: 15, fontWeight: 700, letterSpacing: "0.05em", color: c.color }}>{c.tag}</div>
            <div style={{ position: "absolute", right: 20, top: 12, fontSize: 30, fontWeight: 700, color: C.ink }}>{c.value}</div>
            <div style={{ position: "absolute", left: 20, top: 48, fontSize: 16, color: C.body }}>{c.name}</div>
            <div style={{ position: "absolute", left: 20, bottom: 20 }}>
              <Sparkline w={260} h={90} color={c.color} seed={c.seed} draw={prog(T, 16.2 + k * 0.15, 1.6, ease.inOut)} />
            </div>
          </div>
        );
      })}
      <div style={{ opacity: main(6), transform: `translateY(${(1 - main(6)) * 30}px)` }}>
        <div style={{ position: "absolute", left: 322, top: 772, width: 618, height: 68, borderRadius: 18, background: C.card, border: `1.5px solid ${C.hairline}` }} />
        <Text style={{ left: 342, top: 795, fontSize: 17, color: C.body }}>Game.exe</Text>
        <div style={{ position: "absolute", left: 470, top: 803, width: 440, height: 8, borderRadius: 4, background: C.hairline }} />
        <div style={{ position: "absolute", left: 470, top: 803, width: 440 * 0.62 * prog(T, 16.8, 1), height: 8, borderRadius: 4, background: C.blue }} />
      </div>
    </>
  );
};

const Security: React.FC<{ T: number }> = ({ T }) => {
  if (T < 19 || T > 24.6) return null;
  const l = lift(T);
  const k = grow(T);
  const rect = secRect(T);
  const toChart = track(T, [[24, 0], [24.6, 1]]);
  const pulse = T > 22 ? 0.5 + 0.5 * Math.sin((T - 22) * 5) : 0;
  const chipText = 1 - prog(T, 19.7, 0.3);
  const glow = l * (1 - k);
  const header = prog(T, 20.5, 0.6);
  return (
    <>
      <div
        style={{
          ...rectStyle(rect),
          background: `color-mix(in srgb, #2A1416 ${(1 - k) * 100}%, ${C.card})`,
          border: `1.5px solid ${k < 1 ? `rgba(255,97,97,${0.5 * (1 - k)})` : C.hairline}`,
          boxShadow: `0 ${20 + 30 * l}px ${60 + 50 * l}px rgba(0,0,0,0.6), 0 0 ${70 * glow}px rgba(255,97,97,${0.45 * glow})`,
        }}
      >
        {chipText > 0 ? (
          <div style={{ position: "absolute", inset: 0, display: "flex", alignItems: "center", justifyContent: "center", gap: 10, fontFamily: FONT, fontSize: 17 * (rect.h / CHIP.h) * 0.9, fontWeight: 600, color: C.red, opacity: chipText, whiteSpace: "nowrap" }}>
            <span style={{ width: 10, height: 10, borderRadius: 5, background: C.red }} />2 security findings
          </div>
        ) : null}
      </div>
      <div style={{ opacity: header, transform: `translateY(${(1 - header) * 16}px)` }}>
        <Text style={{ left: SEC.x + 34, top: SEC.y + 36, fontSize: 36, fontWeight: 700, letterSpacing: "-0.02em" }}>Security</Text>
        <Text style={{ left: SEC.x + 220, top: SEC.y + 48, fontSize: 22, fontWeight: 600, color: C.red }}>2 findings</Text>
      </div>
      {PROCESSES.map((p, i) => {
        const r = rowRect(i);
        const a = prog(T, 20.8 + i * 0.18, 0.7);
        const bad = !p.ok;
        if (bad && toChart > 0) return null; // the chart takes over this row
        return (
          <div
            key={p.name}
            style={{
              ...rectStyle(r),
              opacity: a * (bad ? 1 : 1 - toChart),
              transform: `translateX(${(1 - a) * 60}px)`,
              background: bad ? `rgba(255,97,97,${0.08 + 0.1 * pulse})` : "transparent",
              border: `1.5px solid ${bad ? `rgba(255,97,97,${0.3 + 0.4 * pulse})` : C.hairline}`,
              fontFamily: FONT,
            }}
          >
            <div style={{ position: "absolute", left: 26, top: 20, fontSize: 26, fontWeight: 600, color: C.ink }}>{p.name}</div>
            <div style={{ position: "absolute", left: 26, top: 58, fontSize: 18, color: C.mute }}>{p.note}</div>
            <div style={{ position: "absolute", right: 22, top: 30, padding: "7px 16px", borderRadius: 20, fontSize: 18, fontWeight: 700, color: bad ? C.red : C.green, background: bad ? "rgba(255,97,97,0.14)" : "rgba(89,212,153,0.12)" }}>
              {bad ? "Unsigned" : "Signed"}
            </div>
          </div>
        );
      })}
    </>
  );
};

const History: React.FC<{ T: number }> = ({ T }) => {
  const k = track(T, [[24, 0], [25.2, 1]]);
  if (k <= 0) return null;
  const toLogo = track(T, [[28, 0], [29.4, 1]]);
  const rect = mixRect(mixRect(rowRect(2), CHART, k), LOGO, toLogo);
  const draw = prog(T, 25, 2.2, ease.inOut);
  const content = prog(T, 25, 0.6) * (1 - prog(T, 27.8, 0.4));
  const pts = mixPoints(CHART_PTS, LOGO_PTS, toLogo);
  const shown = toLogo > 0 ? pts : pts.slice(0, Math.max(2, Math.round(N * draw)));
  const stroke = lerp(5, 24, toLogo);
  const marker = CHART_PTS[Math.round((44 / 59) * (N - 1))];
  const mk = prog(T, 26.4, 0.5) * (1 - prog(T, 27.8, 0.3));
  const plus = prog(T, 29.3, 0.5);
  const red = 1 - k;
  const s = LOGO.w / 256;
  return (
    <>
      <div
        style={{
          ...rectStyle(rect),
          background: red > 0 ? `rgb(${Math.round(18 + 30 * red)},18,${Math.round(18 + 2 * red)})` : toLogo > 0.5 ? "#111214" : C.card,
          border: `1.5px solid ${red > 0.2 ? "rgba(255,97,97,0.6)" : C.hairline}`,
          boxShadow: "0 40px 100px rgba(0,0,0,0.6)",
        }}
      />
      <div style={{ opacity: content }}>
        <Text style={{ left: CHART.x + 36, top: CHART.y + 34, fontSize: 36, fontWeight: 700, letterSpacing: "-0.02em" }}>History</Text>
        <Text style={{ left: CHART.x + 36, top: CHART.y + 84, fontSize: 19, color: C.mute }}>CPU · last 24 hours</Text>
        {[0, 1, 2, 3].map((g) => (
          <div key={g} style={{ position: "absolute", left: CHART.x + 46, top: CHART.y + 190 + g * 110, width: CHART.w - 92, height: 1.5, background: C.hairline }} />
        ))}
        {["00:00", "06:00", "12:00", "18:00", "now"].map((l, i) => (
          <Text key={l} style={{ left: CHART.x + 36 + i * 186, top: CHART.y + 556, fontSize: 16, color: C.ash }}>
            {l}
          </Text>
        ))}
      </div>
      <svg width={1000} height={1000} style={{ position: "absolute", inset: 0, overflow: "visible" }}>
        <path d={pathOf(shown)} fill="none" stroke={toLogo > 0.4 ? C.lime : C.blue} strokeWidth={stroke} strokeLinecap="round" strokeLinejoin="round" />
        {plus > 0 ? (
          <g transform={`translate(${LOGO.x + 190 * s} ${LOGO.y + 64 * s}) scale(${plus})`}>
            <path d={`M0 ${-26 * s}v${52 * s}M${-26 * s} 0h${52 * s}`} stroke="white" strokeWidth={22 * s} strokeLinecap="round" />
          </g>
        ) : null}
      </svg>
      {mk > 0 ? (
        <div style={{ position: "absolute", left: marker[0], top: marker[1], opacity: mk }}>
          <div style={{ position: "absolute", left: -10, top: -10, width: 20, height: 20, borderRadius: 10, background: C.red, boxShadow: "0 0 0 6px rgba(255,97,97,0.25)", transform: `scale(${mk})` }} />
          <div
            style={{ position: "absolute", right: 20, top: -66, whiteSpace: "nowrap", padding: "10px 16px", borderRadius: 14, background: "#1A1B1D", border: `1.5px solid ${C.hairline}`, fontFamily: FONT, fontSize: 19, color: C.ink, transform: `translateY(${(1 - mk) * 14}px)` }}
          >
            <b style={{ color: C.red }}>updater_x64.exe</b> started 03:12
          </div>
        </div>
      ) : null}
      {T > 29.4 ? (
        <Text style={{ left: 0, width: 1000, top: 590, textAlign: "center", fontSize: 64, fontWeight: 700, letterSpacing: "-0.035em", opacity: prog(T, 29.4, 0.5), transform: `translateY(${(1 - prog(T, 29.4, 0.5)) * 24}px)` }}>
          Task Manager+
        </Text>
      ) : null}
    </>
  );
};

/** Everything on the artboard at story time T. The window layer recedes while the security card grows out of it. */
export function Stage({ T, still }: { T: number; still: boolean }) {
  const recede = track(T, [[19.1, 0], [21, 1]], ease.inOut);
  return (
    <div style={{ position: "relative", width: 1000, height: 1000 }}>
      {recede < 1 ? (
        <div
          style={{
            position: "absolute",
            inset: 0,
            transformOrigin: "500px 500px",
            transform: `scale(${1 - 0.12 * recede})`,
            opacity: 1 - recede,
            filter: recede > 0.01 ? `blur(${10 * recede}px)` : undefined,
          }}
        >
          <Overlay T={T} />
          <AppWindow T={T} />
          <Gauges T={T} still={still} />
        </div>
      ) : null}
      <Security T={T} />
      <History T={T} />
    </div>
  );
}

export const STORY_END = 30;
