import { createMDX } from 'fumadocs-mdx/next';

const withMDX = createMDX();

/**
 * Production benchmark configuration:
 * - `output: 'export'` is the official Fumadocs static-export setting.
 * - Next's default trailing-slash policy is kept, exactly as in the official
 *   Fumadocs next-static example. Fumadocs page URLs omit the trailing slash
 *   (`/group-01/page-001`), while docforge uses `/group-01/page-001/`. The
 *   logical route count is identical; this path-shape difference is recorded
 *   in README.md.
 * - No remote fonts or network fetches are used, so builds are reproducible offline.
 *
 * @type {import('next').NextConfig}
 */
const config = {
  output: 'export',
  reactStrictMode: true,
};

export default withMDX(config);
