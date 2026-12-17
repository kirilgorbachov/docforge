import { source } from '@/lib/source';
import { createFromSource } from 'fumadocs-core/search/server';

// Static export: emit the built-in ZBSearch index as a static file and run
// search entirely in the browser via useStaticSearch().
export const revalidate = false;

export const { staticGET: GET } = createFromSource(source, {
  // Same language/tokenizer configuration as Fumadocs' Next static example.
  language: 'english',
});
