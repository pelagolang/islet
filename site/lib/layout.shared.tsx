import type { BaseLayoutProps } from 'fumadocs-ui/layouts/shared';
import { appName, basePath, gitConfig } from './shared';

export function baseOptions(): BaseLayoutProps {
  return {
    nav: {
      title: (
        <>
          {/* eslint-disable-next-line @next/next/no-img-element */}
          <img src={`${basePath}/brand/islet-horizontal.svg`} alt={appName} height={28} className="block h-7 w-auto dark:hidden" />
          {/* eslint-disable-next-line @next/next/no-img-element */}
          <img src={`${basePath}/brand/islet-horizontal-dark.svg`} alt="" height={28} className="hidden h-7 w-auto dark:block" />
        </>
      ),
      url: '/docs',
    },
    githubUrl: `https://github.com/${gitConfig.user}/${gitConfig.repo}`,
    links: [
      { text: 'Pelago docs', url: 'https://pelagolang.github.io/', external: true },
      { text: 'Pelago', url: 'https://github.com/pelagolang/pelago', external: true },
    ],
  };
}
