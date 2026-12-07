import type { NextConfig } from "next";

// GitHub Pages serves the project site under /TaskManagerPlus
const base = "/TaskManagerPlus";

const nextConfig: NextConfig = {
  // static export, deployed to the gh-pages branch of the public repo
  output: "export",
  basePath: base,
  env: { NEXT_PUBLIC_BASE_PATH: base },
  images: { unoptimized: true },
  turbopack: {
    rules: {
      "*.css": {
        loaders: ["@tailwindcss/turbopack"],
        as: "*.css",
      },
    },
  },
};

export default nextConfig;
