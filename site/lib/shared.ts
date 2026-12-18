// Set when the site is served below a path, as a GitHub Pages project site is (/islet). Empty in a local build.
export const basePath = process.env.NEXT_PUBLIC_BASE_PATH ?? '';
export const appName = 'Islet';
export const docsRoute = '/docs';

export const gitConfig = {
  user: 'pelagolang',
  repo: 'islet',
  branch: 'main',
};
