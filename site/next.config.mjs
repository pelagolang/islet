import { createMDX } from 'fumadocs-mdx/next';

const withMDX = createMDX();

// The site is exported as plain files for GitHub Pages and served from /islet. The deploy workflow sets
// NEXT_PUBLIC_BASE_PATH from configure-pages; a local build leaves it empty.
const basePath = process.env.NEXT_PUBLIC_BASE_PATH ?? '';

/** @type {import('next').NextConfig} */
const config = {
  reactStrictMode: true,
  output: 'export',
  trailingSlash: true,
  images: { unoptimized: true },
  ...(basePath ? { basePath, assetPrefix: basePath } : {}),
};

export default withMDX(config);
