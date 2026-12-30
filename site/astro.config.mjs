// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

// UVO documentation site.
//
// `site` is the public address of this site. It is currently the Codwen-managed
// subdomain `uvo.apps.codwen.com` (owner decision, 2026-12-10), used until a
// canonical domain is chosen; the name "UVO" is itself provisional - see
// docs/limitations.md. Change this value and `site/README.md` together.
//
// Everything the pages load is served from this origin (the CSP in
// public/_headers allows nothing else): the favicon, the social image and the
// theme stylesheet are local files, and the fonts are the files in src/fonts.
const SITE = 'https://uvo.apps.codwen.com';
const REPOSITORY = 'https://github.com/uvo-protocol/uvo';
const SOCIAL_IMAGE = `${SITE}/social-card.png`;

export default defineConfig({
  site: SITE,
  integrations: [
    starlight({
      title: 'UVO',
      description:
        'Universal Value Object - an open, implementation-neutral standard for representing, owning, authorizing, transferring, exchanging and settling value.',
      favicon: '/favicon.svg',
      head: [
        { tag: 'link', attrs: { rel: 'icon', href: '/favicon.ico', sizes: '32x32' } },
        { tag: 'meta', attrs: { name: 'theme-color', content: '#101718' } },
        { tag: 'meta', attrs: { property: 'og:image', content: SOCIAL_IMAGE } },
        { tag: 'meta', attrs: { property: 'og:image:width', content: '1200' } },
        { tag: 'meta', attrs: { property: 'og:image:height', content: '630' } },
        { tag: 'meta', attrs: { property: 'og:image:alt', content: 'UVO Protocol - Universal Value Object' } },
        { tag: 'meta', attrs: { name: 'twitter:image', content: SOCIAL_IMAGE } },
      ],
      customCss: ['./src/fonts/fonts.css', './src/styles/theme.css'],
      components: { Footer: './src/styles/SiteFooter.astro' },
      social: [{ icon: 'github', label: 'Repository', href: REPOSITORY }],
      editLink: { baseUrl: `${REPOSITORY}/edit/main/site/` },
      sidebar: [
        { label: 'Overview', link: '/' },
        { label: 'Specifications', slug: 'specifications' },
        { label: 'Invariants', slug: 'invariants' },
        { label: 'Invariant status', slug: 'invariants-status' },
        { label: 'Conformance', slug: 'conformance' },
        { label: 'Conformance results', slug: 'conformance-results' },
        { label: 'Limitations', slug: 'limitations' },
        { label: 'Threat model', slug: 'threat-model' },
        { label: 'Trust model', slug: 'trust-model' },
        { label: 'Decision log', slug: 'decisions' },
        {
          label: 'Decision records',
          collapsed: true,
          items: [
            // Short labels: the id and the subject. The full title is the page's own heading.
            { label: 'GD-0001 Decision log', slug: 'decisions/0001-decision-log' },
            { label: 'GD-0002 Native-asset profile', slug: 'decisions/0002-native-asset-profile' },
            { label: 'GD-0003 Registry status axes', slug: 'decisions/0003-registry-status-axes' },
            { label: 'GD-0004 BURN and CONSUME', slug: 'decisions/0004-burn-and-consume' },
            { label: 'GD-0005 REDEEM', slug: 'decisions/0005-redeem' },
            { label: 'GD-0006 EXCHANGE', slug: 'decisions/0006-exchange' },
            { label: 'GD-0007 LEASE', slug: 'decisions/0007-lease' },
            { label: 'GD-0008 PLEDGE', slug: 'decisions/0008-pledge' },
            { label: 'GD-0009 LEND', slug: 'decisions/0009-lend' },
            { label: 'GD-0010 ATTEST', slug: 'decisions/0010-attest' },
            { label: 'GD-0011 PROVE', slug: 'decisions/0011-prove' },
            { label: 'GD-0012 Network prototype', slug: 'decisions/0012-network-prototype' },
            { label: 'GD-0013 Escrow and settlement', slug: 'decisions/0013-escrow-and-conditional-settlement' },
            { label: 'GD-0014 Security programme', slug: 'decisions/0014-security-programme' },
            { label: 'GD-0015 Name and site address', slug: 'decisions/0015-name-stays-provisional-and-the-site-address' },
            { label: 'GD-0016 Monetary policy unchosen', slug: 'decisions/0016-monetary-policy-deliberately-unchosen' },
            { label: 'GD-0017 Hardware key platform', slug: 'decisions/0017-hardware-key-platform' },
            { label: 'GD-0018 Private-cash programme', slug: 'decisions/0018-private-cash-programme' },
            { label: 'GD-0019 HotStuff', slug: 'decisions/0019-hotstuff' },
            { label: 'GD-0020 Time source and clock', slug: 'decisions/0020-time-source-and-clock-policy' },
            { label: 'GD-0021 State growth control', slug: 'decisions/0021-state-growth-control' },
            { label: 'GD-0022 Wave B prototypes', slug: 'decisions/0022-wave-b-prototypes-and-operator-surface' },
            { label: 'GD-0023 Wire transport and driver', slug: 'decisions/0023-wire-transport-and-driver' },
          ],
        },
        { label: 'Programmes', slug: 'programmes' },
      ],
    }),
  ],
});
