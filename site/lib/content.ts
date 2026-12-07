// Copy and demo data. Hardware is neutral demo hardware, never a real machine.

export const REPO = "https://github.com/tombanaszek1-sketch/TaskManagerPlus";
export const DOWNLOAD = `${REPO}/releases/latest`;
export const VERSION = "1.5.1";

export const C = {
  canvas: "#07080A",
  surface: "#0D0D0D",
  card: "#121212",
  hairline: "#242728",
  ink: "#F4F4F6",
  body: "#CDCDCD",
  mute: "#9C9C9D",
  ash: "#6A6B6C",
  blue: "#57C1FF",
  green: "#59D499",
  yellow: "#FFC533",
  lime: "#B8F35A",
  red: "#FF6161",
  neutral: "#D3D3D4",
};

export const GAUGES = [
  { label: "CPU", value: 17, color: C.blue },
  { label: "GPU", value: 25, color: C.green },
  { label: "RAM", value: 48, color: C.yellow },
  { label: "DISK", value: 8, color: C.neutral },
  { label: "NET", value: 32, text: "3.2", unit: "M", color: C.lime },
];

export const SIDEBAR = [
  { label: "CPU", value: "17%", color: C.blue },
  { label: "GPU 0", value: "25%", color: C.green },
  { label: "Memory", value: "48%", color: C.yellow },
  { label: "Disk 0 (C:)", value: "8%", color: C.neutral },
  { label: "Ethernet", value: "3.2 Mbit/s", color: C.lime },
];

export const CARDS = [
  { tag: "CPU", name: "AMD Ryzen 7 7700", value: "17%", color: C.blue, seed: 1.2 },
  { tag: "GPU 0", name: "GeForce RTX 3060", value: "25%", color: C.green, seed: 2.7 },
  { tag: "MEMORY", name: "32 GB · 5200 MT/s", value: "48%", color: C.yellow, seed: 4.1 },
  { tag: "ETHERNET", name: "Intel I225-V", value: "3.2 Mb", color: C.lime, seed: 5.3 },
];

export const PROCESSES = [
  { name: "chrome.exe", note: "Signed · Google LLC", ok: true },
  { name: "Discord.exe", note: "Signed · Discord Inc.", ok: true },
  { name: "updater_x64.exe", note: "Unsigned · AppData\\Temp", ok: false },
  { name: "svchost.exe", note: "Microsoft Windows", ok: true },
];

/** Story chapters: the copy on the left while the stage runs. `at` is story time. */
export const CHAPTERS = [
  { at: 0, n: "01", title: "Something is eating your CPU.", sub: "Windows shows 97 % and a list of names. Not what they are doing." },
  { at: 6, n: "02", title: "See every device.", sub: "CPU, every GPU engine, memory, each disk and network adapter, live." },
  { at: 10, n: "03", title: "Stays on top. Even mid-game.", sub: "A click-through overlay with five gauges that sits over fullscreen games." },
  { at: 14.5, n: "04", title: "Every device. Every process.", sub: "For each device the programs using it, down to per-process disk and network traffic." },
  { at: 19, n: "05", title: "Flags what shouldn't run.", sub: "Every program is signature checked. Unsigned, broken or odd ones are marked red." },
  { at: 24, n: "06", title: "Remembers every minute.", sub: "History of every resource, recorded each minute, even with the window closed." },
];

export const FEATURES = {
  processes: [
    { name: "Game.exe", kind: "App", cpu: 31.4, gpu: 62, disk: "1.2 MB/s", net: "4.8 Mb/s" },
    { name: "chrome.exe", kind: "App", cpu: 6.1, gpu: 3, disk: "0.4 MB/s", net: "1.1 Mb/s" },
    { name: "Discord.exe", kind: "Background", cpu: 1.8, gpu: 1, disk: "0 MB/s", net: "0.3 Mb/s" },
    { name: "SearchIndexer.exe", kind: "Windows", cpu: 0.9, gpu: 0, disk: "2.6 MB/s", net: "0 Mb/s" },
  ],
  autostart: [
    { name: "Discord", publisher: "Discord Inc.", on: true },
    { name: "Steam Client Bootstrapper", publisher: "Valve Corp.", on: false },
    { name: "updater_x64", publisher: "Unknown publisher", on: false },
  ],
  sensors: [
    { label: "CPU Package", value: "61 °C", fill: 0.61, color: C.yellow },
    { label: "GPU Core", value: "54 °C", fill: 0.54, color: C.green },
    { label: "CPU Clock", value: "4.9 GHz", fill: 0.82, color: C.blue },
    { label: "GPU Fan", value: "1 340 rpm", fill: 0.4, color: C.neutral },
  ],
};

export const INSTALL = [
  { file: ".msi", label: "Installer", note: "Start menu shortcut, updates older versions, installs the temperature driver." },
  { file: ".exe", label: "Portable", note: "One file. Run it from anywhere, nothing to install." },
  { file: ".zip", label: "Portable, zipped", note: "The same exe, for networks that block .exe downloads." },
];

export const FAQ = [
  {
    q: "Why does it ask for administrator rights?",
    a: "Per-process network and disk data, services and ending elevated processes all need them. Without them Windows hides those numbers from every program.",
  },
  {
    q: "Does it send anything over the internet?",
    a: "No telemetry. The only network traffic is a ping to your router and to 1.1.1.1, so the network page can show your latency. Settings and history stay in %LOCALAPPDATA%\\TaskManagerPlus.",
  },
  {
    q: "Windows SmartScreen warns me. Is it safe?",
    a: "The builds are not code-signed, so SmartScreen asks once: More info, then Run anyway. The full source is on GitHub under the MIT license, and every release is built from it.",
  },
  {
    q: "How do I get CPU temperatures?",
    a: "They need the open-source PawnIO driver. The MSI installs it, the portable exe offers a one-click button in the app.",
  },
  {
    q: "Does the overlay cost frames in games?",
    a: "The overlay is a native click-through window, not a browser. Performance mode also renders the main window without the graphics card.",
  },
];
