// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

// UVO documentation site.
//
// `site` is a placeholder (the ".example" TLD is reserved for exactly this) and
// must be replaced with the canonical domain once one is chosen. The name "UVO"
// is itself provisional — see docs/limitations.md.
export default defineConfig({
  site: 'https://uvo.example',
  integrations: [
    starlight({
      title: 'UVO',
      description:
        'Universal Value Object — an open, implementation-neutral standard for representing, owning, authorizing, transferring, exchanging and settling value.',
      sidebar: [
        { label: 'What is UVO', link: '/' },
        { label: 'Specifications', slug: 'specifications' },
        { label: 'Invariants', slug: 'invariants' },
        { label: 'Invariant status', slug: 'invariants-status' },
        { label: 'Conformance', slug: 'conformance' },
        { label: 'Conformance results', slug: 'conformance-results' },
        { label: 'Limitations', slug: 'limitations' },
      ],
    }),
  ],
});
