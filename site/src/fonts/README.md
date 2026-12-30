# Fonts: IBM Plex Sans and IBM Plex Mono

The two type families the site draws its text in, served from the site's own origin.

- Source: the official releases of https://github.com/IBM/plex, under the SIL Open Font
  License 1.1 (`LICENSE.txt` beside this file; its copyright sign is written `(c)`).
- IBM Plex Sans: release `@ibm/plex-sans@1.3.6`, archive `ibm-plex-sans.zip`,
  SHA-256 `a52bd405930040a6bfdb5c8aff67f1b7205538999986e2186d8f8895ca6a5de1`;
  weights 400, 500, 600, 700.
- IBM Plex Mono: release `@ibm/plex-mono@2.5.0`, archive `ibm-plex-mono.zip`,
  SHA-256 `6d23f01257663d8cc49a0d64c22ced630b79e0e2a0ac08a0da86e9a38bbc481c`;
  weights 400, 500, 600, 700.
- Files: the release's own `fonts/split/woff2` subsets Latin1, Latin2 and Latin3 (Latin
  and Latin Extended), byte for byte, upright only: 24 files, 339844 bytes.
- `fonts.css` declares each file with the unicode range of the release's own stylesheet
  and `font-display: swap`, so text shows in the system face until a file arrives and a
  browser fetches only the faces a page draws.
- The Content-Security-Policy in `public/_headers` already allows `font-src 'self'`;
  no other origin is named anywhere.

To update: unpack the two release archives, copy the same 24 files from
`fonts/split/woff2`, and copy each file's `unicode-range` from the release's stylesheet
into `fonts.css`.
