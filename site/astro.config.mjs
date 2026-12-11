// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

// UVO documentation site.
//
// `site` is the public address of this site. It is currently the Codwen-managed
// subdomain `uvo.apps.codwen.com` (owner decision, 2026-12-10), used until a
// canonical domain is chosen; the name "UVO" is itself provisional — see
// docs/limitations.md. Change this value and `site/README.md` together.
export default defineConfig({
  site: 'https://uvo.apps.codwen.com',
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
        { label: 'Programmes', slug: 'programmes' },
      ],
    }),
  ],
});
