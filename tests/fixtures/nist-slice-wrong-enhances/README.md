# nist-slice-wrong-enhances (003 T016)

`../nist-slice/` with two wrong `enhances` references from the control `ctl-qx-17` to the
controls `ctl-qx-18` and `ctl-qx-19`, added with `plumb link ctl-qx-17 enhances <target>`
(frontmatter, `controls/qx/qx-17.md` lines 14 and 15), then re-locked. `plumb validate` reports no
findings: no schema constraint forbids a control → control `enhances` reference. With the clean
slice's `forbid` suggestion for that pair added to `plumb.toml`, the two references are
`constraint.forbid` findings.
