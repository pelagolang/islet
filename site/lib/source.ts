import { loader } from 'fumadocs-core/source';
import { statusBadgesPlugin } from 'fumadocs-core/source/plugins/status-badges';
import { createElement } from 'react';
import { z } from 'zod';
import { StatusBadge } from '@/components/status-badge';
import { docsRoute } from './shared';
import { defineDocs } from 'fumadocs-mdx/macro';
import { metaSchema, pageSchema } from 'fumadocs-core/source/schema';
import { applyMdxPreset } from 'fumadocs-mdx/config';
import pelagoGrammar from './pelago.tmLanguage.json';

const docs = defineDocs({
  dir: 'content/docs',
  docs: {
    // `status: planned` (or experimental, new, beta, deprecated) in the front matter puts a badge in the sidebar,
    // the page header and the table of contents. Use it for anything that is not built yet.
    schema: pageSchema.extend({ status: z.string().optional() }),
    // `pelago` code blocks use the same TextMate grammar as the editors; `yaml`, `sh` and `text` are built in.
    mdxOptions: applyMdxPreset({
      rehypeCodeOptions: {
        themes: { light: 'github-light', dark: 'github-dark' },
        langs: [{ ...(pelagoGrammar as object), name: 'pelago' } as never],
      },
    }),
  },
  meta: {
    schema: metaSchema,
  },
});

export const source = loader({
  baseUrl: docsRoute,
  source: docs.toFumadocsSource(),
  plugins: [
    statusBadgesPlugin({
      renderBadge: (status) => createElement(StatusBadge, { status, className: 'ms-2 align-middle' }),
    }),
  ],
});
