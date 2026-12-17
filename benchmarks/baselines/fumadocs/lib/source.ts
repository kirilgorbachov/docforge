import { defineDocs } from 'fumadocs-mdx/macro';
import { loader } from 'fumadocs-core/source';
import { metaSchema, pageSchema } from 'fumadocs-core/source/schema';

const docs = defineDocs({
  dir: 'content/docs',
  docs: {
    schema: pageSchema,
  },
  meta: {
    schema: metaSchema,
  },
});

// Mount at `/` so route URLs line up with docforge's default routing
// (`docs/index.md` -> `/`, `docs/guide/index.md` -> `/guide/`). `baseUrl` is
// an officially documented loader option; only the mount point differs from
// Fumadocs' example (/docs).
export const source = loader(docs.toFumadocsSource(), {
  baseUrl: '/',
});
