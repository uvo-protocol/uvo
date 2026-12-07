# UVO documentation site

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

## Content is derived — keep it in sync

Nothing on this site is a primary source. Every page mirrors a document in the
repository (`site/` is a subdirectory of the UVO repo root):

| Site page | Source of truth |
|---|---|
| `src/content/docs/index.mdx` | `../README.md` |
| `src/content/docs/specifications.mdx` | `../spec/README.md` |
| `src/content/docs/invariants.mdx` | `../docs/invariants-status.md` |
| `src/content/docs/conformance.mdx` | `../conformance/harness/run.mjs`, `../conformance/harness/implementations.json` |
| `src/content/docs/limitations.mdx` | `../docs/limitations.md` |

When a source document changes, update the matching page here in the same commit.
The site must never claim more than the repository docs: where the docs say a
thing is *not demonstrated*, this site repeats that wording rather than smoothing
it over.

## Layout

```
astro.config.mjs     Starlight integration: title "UVO", the five-page sidebar
src/content.config.ts  the `docs` collection Starlight requires (not optional)
src/content/docs/    the five documentation pages (MDX)
package.json         astro + @astrojs/starlight
```

## Notes

- The name "UVO" is provisional and collides with an automotive mark (see
  `../docs/limitations.md`). The `site` value in `astro.config.mjs` is a
  placeholder and must be replaced when a canonical domain is chosen.
