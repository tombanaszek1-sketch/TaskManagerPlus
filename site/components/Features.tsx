"use client";

import { Gauge as GaugeIcon, Layers, Power, ShieldAlert, Thermometer, Zap } from "lucide-react";
import { useState } from "react";
import { C, FEATURES, GAUGES, PROCESSES } from "@/lib/content";

function Card({ icon: Icon, title, sub, className = "", children }: { icon: typeof Layers; title: string; sub: string; className?: string; children: React.ReactNode }) {
  return (
    <article className={`flex min-w-0 flex-col rounded-3xl border border-hairline bg-card p-5 sm:p-6 ${className}`}>
      <div className="flex items-center gap-2.5 text-sm font-semibold text-ink">
        <Icon size={18} strokeWidth={1.75} className="text-mute" />
        {title}
      </div>
      <p className="mt-2 max-w-sm text-sm leading-relaxed text-mute">{sub}</p>
      <div className="mt-5 flex-1">{children}</div>
    </article>
  );
}

const pill = (ok: boolean) =>
  `inline-flex shrink-0 items-center rounded-full px-2.5 py-1 text-xs font-semibold ${ok ? "bg-green/12 text-green" : "bg-red/14 text-red"}`;

function MiniGauge({ value, color, label }: { value: number; color: string; label: string }) {
  const r = 22;
  const c = 2 * Math.PI * r;
  return (
    <div className="flex flex-col items-center gap-1.5">
      <svg width={56} height={56} viewBox="0 0 56 56" className="-rotate-90">
        <circle cx={28} cy={28} r={r} fill="none" stroke={C.hairline} strokeWidth={5} />
        <circle cx={28} cy={28} r={r} fill="none" stroke={color} strokeWidth={5} strokeLinecap="round" strokeDasharray={`${(c * value) / 100} ${c}`} />
      </svg>
      <span className="font-mono text-xs font-semibold text-mute">{label}</span>
    </div>
  );
}

export function Features() {
  const [auto, setAuto] = useState(FEATURES.autostart.map((a) => a.on));
  const [lite, setLite] = useState(true);
  return (
    <section id="features" className="relative py-24 sm:py-32">
      <div className="mx-auto max-w-6xl px-5 sm:px-8">
        <h2 className="max-w-3xl text-[clamp(2rem,4.4vw,3.5rem)] leading-[1.04] font-bold tracking-[-0.03em] text-balance">
          Everything the Windows Task Manager leaves out.
          <span className="text-mute"> Nine pages of detail in one window.</span>
        </h2>

        <div className="mt-12 grid grid-cols-1 gap-4 lg:grid-cols-12">
          <Card icon={Layers} title="Programs per device" sub="Apps, background programs and Windows parts in their own groups, with what each one uses right now." className="lg:col-span-7">
            <div className="overflow-x-auto rounded-2xl border border-hairline">
              <table className="w-full min-w-120 text-left text-sm">
                <thead className="font-mono text-xs text-mute">
                  <tr className="border-b border-hairline">
                    <th className="px-4 py-2.5 font-medium">Process</th>
                    <th className="px-3 py-2.5 font-medium">CPU</th>
                    <th className="px-3 py-2.5 font-medium">GPU</th>
                    <th className="px-3 py-2.5 font-medium">Disk</th>
                    <th className="px-4 py-2.5 font-medium">Network</th>
                  </tr>
                </thead>
                <tbody className="tabular-nums">
                  {FEATURES.processes.map((p) => (
                    <tr key={p.name} className="border-b border-hairline/70 last:border-0">
                      <td className="px-4 py-3">
                        <div className="font-medium text-ink">{p.name}</div>
                        <div className="text-xs text-mute">{p.kind}</div>
                      </td>
                      <td className="px-3 py-3">
                        <div className="flex items-center gap-2">
                          <div className="h-1.5 w-14 overflow-hidden rounded-full bg-hairline">
                            <div className="h-full rounded-full bg-blue" style={{ width: `${Math.min(100, p.cpu * 2.5)}%` }} />
                          </div>
                          <span className="text-body">{p.cpu.toFixed(1)}%</span>
                        </div>
                      </td>
                      <td className="px-3 py-3 text-body">{p.gpu}%</td>
                      <td className="px-3 py-3 text-body">{p.disk}</td>
                      <td className="px-4 py-3 text-body">{p.net}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </Card>

          <Card icon={GaugeIcon} title="Overlay for games" sub="FPS, temperatures and load in a click-through window over windowed and borderless games." className="lg:col-span-5">
            <div className="flex h-full min-h-40 items-center justify-center rounded-2xl border border-hairline bg-surface p-4">
              <div className="flex flex-wrap justify-center gap-4 rounded-2xl border border-hairline bg-card/80 px-4 py-3">
                {GAUGES.map((g) => (
                  <MiniGauge key={g.label} value={g.value} color={g.color} label={g.label} />
                ))}
              </div>
            </div>
          </Card>

          <Card icon={ShieldAlert} title="Signature check" sub="Unsigned, broken or suspicious programs are flagged before you have to go looking." className="lg:col-span-5">
            <ul className="space-y-2">
              {PROCESSES.slice(0, 3).map((p) => (
                <li key={p.name} className={`flex items-center justify-between gap-3 rounded-xl border px-3.5 py-2.5 ${p.ok ? "border-hairline" : "border-red/40 bg-red/8"}`}>
                  <div className="min-w-0">
                    <div className="truncate text-sm font-medium text-ink">{p.name}</div>
                    <div className="truncate text-xs text-mute">{p.note}</div>
                  </div>
                  <span className={pill(p.ok)}>{p.ok ? "Signed" : "Unsigned"}</span>
                </li>
              ))}
            </ul>
          </Card>

          <Card icon={Power} title="Autostart and services" sub="Switch entries off without deleting anything. Try it." className="lg:col-span-7">
            <ul className="divide-y divide-hairline rounded-2xl border border-hairline">
              {FEATURES.autostart.map((a, i) => (
                <li key={a.name} className="flex items-center justify-between gap-4 px-4 py-3">
                  <div className="min-w-0">
                    <div className="truncate text-sm font-medium text-ink">{a.name}</div>
                    <div className="truncate text-xs text-mute">{a.publisher}</div>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={auto[i]}
                    aria-label={`Start ${a.name} with Windows`}
                    onClick={() => setAuto((s) => s.map((v, j) => (j === i ? !v : v)))}
                    className={`relative flex h-11 w-14 shrink-0 items-center rounded-full transition-colors duration-150`}
                  >
                    <span className={`absolute inset-x-1 h-7 rounded-full transition-colors duration-150 ${auto[i] ? "bg-lime" : "bg-hairline"}`} />
                    <span className={`absolute h-5 w-5 rounded-full bg-ink transition-transform duration-200 ${auto[i] ? "translate-x-8" : "translate-x-2"}`} />
                  </button>
                </li>
              ))}
            </ul>
          </Card>

          <Card icon={Thermometer} title="Temperatures, clocks, fans" sub="Sensor detail per device, through the open-source PawnIO driver." className="lg:col-span-6">
            <ul className="space-y-3">
              {FEATURES.sensors.map((s) => (
                <li key={s.label}>
                  <div className="flex justify-between text-sm">
                    <span className="text-body">{s.label}</span>
                    <span className="font-mono text-ink tabular-nums">{s.value}</span>
                  </div>
                  <div className="mt-1.5 h-1.5 overflow-hidden rounded-full bg-hairline">
                    <div className="h-full rounded-full" style={{ width: `${s.fill * 100}%`, background: s.color }} />
                  </div>
                </li>
              ))}
            </ul>
          </Card>

          <Card icon={Zap} title="Performance mode" sub="Renders the window without the graphics card, so the game keeps it." className="lg:col-span-6">
            <div className="flex items-center justify-between gap-4 rounded-2xl border border-hairline px-4 py-3">
              <span className="text-sm font-medium text-ink">Render without the GPU</span>
              <button
                type="button"
                role="switch"
                aria-checked={lite}
                aria-label="Performance mode"
                onClick={() => setLite((v) => !v)}
                className="relative flex h-11 w-14 shrink-0 items-center rounded-full"
              >
                <span className={`absolute inset-x-1 h-7 rounded-full transition-colors duration-150 ${lite ? "bg-lime" : "bg-hairline"}`} />
                <span className={`absolute h-5 w-5 rounded-full bg-ink transition-transform duration-200 ${lite ? "translate-x-8" : "translate-x-2"}`} />
              </button>
            </div>
            <div className="mt-4 grid grid-cols-2 gap-3">
              <div className="rounded-2xl border border-hairline px-4 py-3">
                <div className="font-mono text-xs text-mute">Window GPU</div>
                <div className="mt-1 text-2xl font-bold tabular-nums">{lite ? "0%" : "3%"}</div>
              </div>
              <div className="rounded-2xl border border-hairline px-4 py-3">
                <div className="font-mono text-xs text-mute">App CPU</div>
                <div className="mt-1 text-2xl font-bold tabular-nums">~2%</div>
              </div>
            </div>
          </Card>
        </div>
      </div>
    </section>
  );
}
