# UVO documentation site

[![Site liveness](https://github.com/uvo-protocol/uvo/actions/workflows/site-liveness.yml/badge.svg)](https://github.com/uvo-protocol/uvo/actions/workflows/site-liveness.yml)

An [Astro Starlight](https://starlight.astro.build/) site that publishes the UVO
protocol documentation. English only.

## Run it

```
pnpm install
pnpm dev        # dev server at http://localhost:4321
pnpm build      # static output in dist/
pnpm preview    # serve the built output
```

Use `pnpm` (the rest of `E:\gh` does). `pnpm install` is the only install step;
there is no other build input.

## Publish it

The site is published to **Cloudflare Pages**, project `uvo` (account
`7942d4ad172e1f27f69a007ee67026fc`), and served at `https://uvo.apps.codwen.com`
through one record in the `codwen.com` zone: `CNAME uvo.apps →
uvo-8v0.pages.dev`, proxied. The Pages custom domain owns the certificate, so no
separate TLS step exists.

```
pnpm gen-status                     # only when a source document changed
pnpm build                          # static output in dist/
npx wrangler pages deploy dist --project-name uvo
```

**You normally do not run that by hand.** `.github/workflows/site-deploy.yml`
publishes on every push to `main` that touches `site/**`, with `wrangler` pinned
to the version the deployment was verified with; it authenticates with the
repository secret `CLOUDFLARE_API_TOKEN` (scoped to Cloudflare Pages: Edit on the
owning account, one-year expiry) and the repository variable
`CLOUDFLARE_ACCOUNT_ID`. Trigger it manually from the Actions tab, or use the
`wrangler` command above from a machine with a `pages:write` credential — the
dashboard flow (Workers & Pages → `uvo` → Create deployment → upload a zip of
`dist/`) is what created the project on 2026-12-11 and needs no credential at all.

`public/` holds the four files the edge reads from the build output, and they
take effect **on a deployment**, not in this repository:

| File | What it does |
|---|---|
| `public/_headers` | The response headers Cloudflare Pages applies: a CSP, `X-Frame-Options: DENY`, `Referrer-Policy`, `Permissions-Policy`, the two cross-origin policies. `Strict-Transport-Security` is left to the zone, which already sets it. |
| `public/_redirects` | `/UVO-*` (the specification registry's document ids) to the specifications index, and `/sitemap.xml` to the sitemap index. |
| `public/robots.txt` | The crawl policy, with `Disallow: /pagefind/` and the `Sitemap:` line. It replaces the default the edge injects when an origin serves none. |
| `public/.well-known/security.txt` | The RFC 9116 contact file: the same address and policy as `../SECURITY.md`. |

`public/` also holds the four image files the pages reference, all served from
this origin because the CSP allows no other: `favicon.svg` and `favicon.ico`
(a neutral three-letter glyph; the UVO Cash mark is deliberately not used), and
`social-card.svg` with its 1200 x 630 rendering `social-card.png`, the image
behind `og:image` and `twitter:image`. The `.ico` (16, 32 and 48 px) and the
`.png` are rendered from the two SVG files; re-render both when an SVG changes.

`scripts/check-site-live.mjs` (run by `.github/workflows/site-liveness.yml`,
daily and on demand) proves the deployment is still healthy: every page the
published sitemap lists answers 200 (the eight pages named in the script are the
floor, so a truncated sitemap cannot shrink the probe), the
home page still the UVO site with its canonical address, an unknown path still
404, `http://` still redirected, and the certificate valid, covering the host and
more than 14 days from expiry.

`_headers` deliberately **excludes the CSP from `/pagefind/*`**, and that is not
an oversight. A cached response keeps the headers it was stored with, and these
files are cached for four hours. Measured on 2026-12-11: after the CSP was added,
`/pagefind/pagefind-worker.js` was still served with the previous policy, so the
search worker inherited a policy without `'wasm-unsafe-eval'`,
`WebAssembly.instantiate()` was refused, and search returned nothing while every
page still answered 200. Detaching the CSP there means no stale copy can impose a
superseded policy; the document policy that governs the page is unaffected.

Two related facts, both measured, so nobody re-derives them: Cloudflare Pages
pins its own `Cache-Control: max-age=14400` on the `.js` assets and `_headers`
cannot take it over, even using the documented `! Cache-Control` detach (it does
work on the index and the `.pagefind` wasm); and a header set twice in `_headers`
is **joined**, with caches using the first value for conflicting directives, which
is why every override must detach first.

The daily probe compares the headers the edge *serves* with the ones
`site/public/_headers` *declares*, per path — including the detached ones, which
must be absent — so a regression is caught the next morning.

`scripts/check-edge-files.mjs` (a step in `ci.yml`'s `site` job, and runnable by
hand) validates all three files without touching the network: the block and
header shapes in `_headers`, the rule shape and duplicate sources in
`_redirects` — including that every destination the build does not produce is a
failure — and the `Contact`/`Expires` rules of `security.txt`, so that file
cannot quietly expire.

## Content is derived — keep it in sync

Nothing on this site is a primary source. Every page mirrors a document in the
repository (`site/` is a subdirectory of the UVO repo root):

| Site page | Source of truth |
|---|---|
| `src/content/docs/index.mdx` | `../README.md` |
| `src/content/docs/specifications.mdx` | `../spec/README.md` |
| `src/content/docs/invariants.mdx` | `../docs/invariants-status.md` (hand-curated overview) |
| `src/content/docs/conformance.mdx` | `../conformance/harness/run.mjs`, `../conformance/harness/implementations.json`, `../conformance/vectors/`, `../conformance/scenarios/` |
| `src/content/docs/limitations.mdx` | `../docs/limitations.md` |
| `src/content/docs/programmes.mdx` | `../docs/status/2026-12-11-uvo-final-build/WP-programmes.md` |
| `src/content/docs/threat-model.mdx` | `../docs/threat-model.md` |
| `src/content/docs/trust-model.mdx` | `../docs/trust-model.md` |
| `src/content/docs/decisions/index.mdx` | `../governance/DECISIONS.md` |
| `src/content/docs/decisions/<id>.mdx` | `../docs/decisions/<id>.md` (one page per decision record) |
| `src/content/docs/invariants-status.mdx` | **GENERATED** from `../docs/invariants-status.md` |
| `src/content/docs/conformance-results.mdx` | **GENERATED** from `node ../conformance/harness/run.mjs --json` |

When a source document changes, update the matching page here in the same commit.
The site must never claim more than the repository docs: where the docs say a
thing is *not demonstrated*, this site repeats that wording rather than smoothing
it over.

The pages added for the audit trail (the threat model, the trust model, the
decision log and the decision records) carry a banner at the top naming the
repository file they mirror; that file is the source of truth, the page is
updated in the same commit as the source, and where the two differ the source
wins.

The last two pages are not copied by hand — `scripts/gen-status.mjs` writes them
from the sources above, and each says so in its own body. Never hand-edit them:
re-run the generator (`pnpm gen-status`, or `node site/scripts/gen-status.mjs`
from the repository root) and commit what it emits. The generator is
deterministic, so a page that changes on every run is a defect in the generator,
not a reason to edit the output.

CI enforces both halves of this: the `conformance` job regenerates the two pages
into a temporary directory and fails if they differ from the committed ones, and
the `site` job runs `pnpm install --frozen-lockfile` and `pnpm build`, so a page
that no longer builds cannot be merged.

## Layout

```
astro.config.mjs     Starlight integration: title "UVO", the head tags (favicon,
                     social image, theme colour), the repository and edit links,
                     and the full sidebar
public/              the edge files and the images Astro copies into dist/
                     verbatim (see above)
src/styles/theme.css       the look: colours for both schemes, the hero and cards,
                           the cross-page view transition and its
                           `prefers-reduced-motion` rule; system fonts only
src/styles/SiteFooter.astro  Starlight's footer plus the licence and the security
                           contact, on every page
src/content.config.ts  the `docs` collection Starlight requires (not optional)
src/content/docs/    the documentation pages (MDX): thirty-two written here,
                     two generated by scripts/gen-status.mjs
src/content/docs/decisions/  the decision log and one page per decision record
package.json         astro + @astrojs/starlight
```

## Notes

- The name "UVO" is provisional; the earlier automotive-collision claim is
  recorded **UNVERIFIED** by the 2026-12-11 register reading (see
  `../docs/limitations.md`). The `site` value in `astro.config.mjs` is the public
  address of this site: `https://uvo.apps.codwen.com` (a Codwen-managed
  subdomain, owner decision 2026-12-10), live since 2026-12-11 and to be replaced
  when a canonical domain is chosen. Change it there, here, and in the `codwen.com`
  zone's record together.
