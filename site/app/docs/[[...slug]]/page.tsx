import { source } from '@/lib/source';
import { DocsBody, DocsDescription, DocsPage, DocsTitle } from 'fumadocs-ui/layouts/docs/page';
import { notFound } from 'next/navigation';
import { getMDXComponents } from '@/components/mdx';
import type { Metadata } from 'next';
import defaultMdxComponents from 'fumadocs-ui/mdx';
import { dirname } from 'node:path';
import { StatusBadge } from '@/components/status-badge';
import { basePath } from '@/lib/shared';

export default async function Page(props: PageProps<'/docs/[[...slug]]'>) {
  const params = await props.params;
  const page = source.getPage(params.slug);
  if (!page) notFound();

  const status = page.data.status;
  const MDX = page.data.body;
  // A relative link must name the Markdown file it points at (`[The store](./store.md)`): a bare `./store` is resolved
  // by the browser against the page URL, which is a folder, and gives a 404. A link to a file that does not exist
  // stops the build.
  const resolveDocLink = (href: string) => {
    const target = source.getPageByHref(href, { dir: dirname(page.path) });
    if (!target) throw new Error(`${page.path}: the link "${href}" does not point at a docs page; link to the file, such as ./name.md`);
    return target.hash ? `${target.page.url}#${target.hash}` : target.page.url;
  };

  return (
    <DocsPage
      toc={page.data.toc}
      full={page.data.full}
      tableOfContent={{ header: status ? <StatusBadge status={status} className="mb-3 w-fit" /> : undefined }}
      tableOfContentPopover={{ header: status ? <StatusBadge status={status} className="mb-3 w-fit" /> : undefined }}
    >
      <DocsTitle>
        {page.data.title}
        {status ? <StatusBadge status={status} className="ms-3 align-middle" /> : null}
      </DocsTitle>
      <DocsDescription>{page.data.description}</DocsDescription>
      <DocsBody>
        <MDX
          components={getMDXComponents({
            a: (props) => {
              const href = props.href;
              const Link = defaultMdxComponents.a;
              // `/docs/...` is a page of this site; any other `/path` is outside it and gets a plain link under the base path.
              if (href?.startsWith('/docs')) return <Link {...props} href={href} />;
              if (href?.startsWith('/') && !href.startsWith('//')) return <a {...props} href={`${basePath}${href}`} />;
              if (href?.startsWith('./') || href?.startsWith('../')) return <Link {...props} href={resolveDocLink(href)} />;
              return <Link {...props} />;
            },
          })}
        />
      </DocsBody>
    </DocsPage>
  );
}

export async function generateStaticParams() {
  return source.generateParams();
}

export async function generateMetadata(props: PageProps<'/docs/[[...slug]]'>): Promise<Metadata> {
  const params = await props.params;
  const page = source.getPage(params.slug);
  if (!page) notFound();
  return { title: page.data.title, description: page.data.description };
}
