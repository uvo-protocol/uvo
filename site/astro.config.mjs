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
        { label: 'Threat model', slug: 'threat-model' },
        { label: 'Trust model', slug: 'trust-model' },
        { label: 'Decision log', slug: 'decisions' },
        {
          label: 'Decision records',
          collapsed: true,
          items: [
            { label: 'GD-0001 - The decision log', slug: 'decisions/0001-decision-log' },
            {
              label: 'GD-0002 - Monetary scope: a native-asset profile is permitted, and nothing is issued',
              slug: 'decisions/0002-native-asset-profile',
            },
            {
              label: 'GD-0003 - The specification registry carries two independent axes',
              slug: 'decisions/0003-registry-status-axes',
            },
            { label: 'GD-0004 - BURN and CONSUME are engine instructions', slug: 'decisions/0004-burn-and-consume' },
            { label: 'GD-0005 - REDEEM is an engine instruction', slug: 'decisions/0005-redeem' },
            { label: 'GD-0006 - EXCHANGE (alias SWAP) is an engine instruction', slug: 'decisions/0006-exchange' },
            { label: 'GD-0007 - LEASE is an engine instruction', slug: 'decisions/0007-lease' },
            { label: 'GD-0008 - PLEDGE is an engine instruction', slug: 'decisions/0008-pledge' },
            { label: 'GD-0009 - LEND becomes an engine instruction', slug: 'decisions/0009-lend' },
            { label: 'GD-0010 - ATTEST becomes an engine instruction', slug: 'decisions/0010-attest' },
            { label: 'GD-0011 - PROVE becomes an engine instruction', slug: 'decisions/0011-prove' },
            {
              label: 'GD-0012 - The networked prototype is crates/uvo-net, and it deploys nothing',
              slug: 'decisions/0012-network-prototype',
            },
            {
              label: 'GD-0013 - Escrow and conditional settlement are a protocol, not an instruction',
              slug: 'decisions/0013-escrow-and-conditional-settlement',
            },
            {
              label: 'GD-0014 - The security programme: its conditions, and what it does not claim',
              slug: 'decisions/0014-security-programme',
            },
            {
              label: 'GD-0015 - The name stays provisional; the site address is uvo.apps.codwen.com',
              slug: 'decisions/0015-name-stays-provisional-and-the-site-address',
            },
            { label: 'GD-0016 - No monetary policy is chosen, deliberately', slug: 'decisions/0016-monetary-policy-deliberately-unchosen' },
            {
              label: 'GD-0017 - The hardware-held key lives in one secure element that holds both halves',
              slug: 'decisions/0017-hardware-key-platform',
            },
            {
              label: 'GD-0018 - The private-cash programme is a separate repository, and its six axes are decided',
              slug: 'decisions/0018-private-cash-programme',
            },
            {
              label: "GD-0019 - The network layer's protocol is HotStuff, and its proof here is a bounded model",
              slug: 'decisions/0019-hotstuff',
            },
            {
              label: 'GD-0020 - The clock is supplied through an explicit seam, and the policy names who supplies it per profile',
              slug: 'decisions/0020-time-source-and-clock-policy',
            },
            {
              label: 'GD-0021 - State growth is controlled by opt-in, commitment-preserving compaction, and the one refusal code that moves is named',
              slug: 'decisions/0021-state-growth-control',
            },
            {
              label: "GD-0022 - Wave B's prototypes and operator surface: what exists, and the claims each one does not carry",
              slug: 'decisions/0022-wave-b-prototypes-and-operator-surface',
            },
            {
              label: "GD-0023 - The wire exists: a loopback TCP transport and the named protocol's driver over it",
              slug: 'decisions/0023-wire-transport-and-driver',
            },
          ],
        },
        { label: 'Programmes', slug: 'programmes' },
      ],
    }),
  ],
});
