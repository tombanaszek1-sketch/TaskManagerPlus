import type { Metadata, Viewport } from "next";
import { Inter, JetBrains_Mono } from "next/font/google";
import "./globals.css";

const inter = Inter({ variable: "--font-inter", subsets: ["latin"] });
const mono = JetBrains_Mono({ variable: "--font-mono", subsets: ["latin"] });

export const metadata: Metadata = {
  title: "Task Manager+ - a free, open-source Task Manager for Windows",
  description:
    "Task Manager+ shows every part of your PC and which programs use it: per-process GPU, disk and network, signature checks, autostart, history and an always-on-top overlay for games. Free and MIT licensed.",
  openGraph: {
    title: "Task Manager+",
    description: "Your PC is slow. Task Manager+ shows you why. Free and open source for Windows 10 and 11.",
    type: "website",
  },
};

export const viewport: Viewport = { themeColor: "#07080a" };

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={`${inter.variable} ${mono.variable}`}>
      <body>{children}</body>
    </html>
  );
}
