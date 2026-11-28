# Embedded web fonts

These font files are embedded in the page served by `plumb view`. They are
inlined as base64 woff2 in `@font-face` rules, so the page matches the look of
the approved prototype and works offline, with no request to Google Fonts.

The files are unmodified copies of what Google Fonts serves to a current
desktop Chrome for this request:

    https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600&family=Source+Serif+4:opsz,wght@8..60,400;8..60,600&display=swap

Only the `latin` subset is kept. Both families are variable fonts: every
requested weight's `latin` block points at the same file, so there is one file
per family. Only the normal (upright) style is included; no italics.

Retrieved on 2026-11-28.

Latin subset `unicode-range` (same for both files):

    U+0000-00FF, U+0131, U+0152-0153, U+02BB-02BC, U+02C6, U+02DA, U+02DC, U+0304, U+0308, U+0329, U+2000-206F, U+20AC, U+2122, U+2191, U+2193, U+2212, U+2215, U+FEFF, U+FFFD

## Inter-latin.woff2

- Family: Inter, normal style
- Axes in the file: `wght` 100 to 900 (the page uses 400, 500 and 600).
  The `opsz` axis is not in this file (it was not requested), so optical
  size is fixed at the font's default.
- Subset: latin
- Source: https://fonts.gstatic.com/s/inter/v20/UcC73FwrK3iLTeHuS_nVMrMxCp50SjIa1ZL7W0Q5nw.woff2
- Font version: 4.001 (`head.fontRevision` 4.001; name ID 5 "Version 4.001;git-66647c0bb")
- Size: 48432 bytes
- SHA-256: `c940764593d0fe5d596be327ca7558855e018039fb78509aa21921fd3644c3e4`
- Licence: SIL Open Font License 1.1, see `Inter-OFL.txt`, copied from
  https://raw.githubusercontent.com/google/fonts/main/ofl/inter/OFL.txt
  (upstream project: https://github.com/rsms/inter)

## SourceSerif4-latin.woff2

- Family: Source Serif 4, normal style
- Axes in the file: `opsz` 8 to 60, `wght` 200 to 900 (the page uses
  weights 400 and 600)
- Subset: latin
- Source: https://fonts.gstatic.com/s/sourceserif4/v15/vEFI2_tTDB4M7-auWDN0ahZJW1gb8te1Xb7G.woff2
- Font version: 4.004 (`head.fontRevision` 4.004; name ID 5 "Version 4.004;hotconv 1.0.116;makeotfexe 2.5.65601")
- Size: 122168 bytes
- SHA-256: `2a24bad466f09b88b8e9cbc488bf774117c912e66374c57bf4716855849143f8`
- Licence: SIL Open Font License 1.1, see `SourceSerif4-OFL.txt`, copied from
  https://raw.githubusercontent.com/google/fonts/main/ofl/sourceserif4/OFL.txt
  (upstream project: https://github.com/adobe-fonts/source-serif)
