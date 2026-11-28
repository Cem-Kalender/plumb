---
id: rule-script-breakout
type: rule
title: '</script><script>window.__pwned=1</script>'
owner: '<img src=x onerror="window.__pwned=1">'
status: 'R&D <b>beta</b> ''x'' #1'
refs:
  requires:
    - src-svg
  see-also:
    - rule-script-tag
---

# </script><script>window.__pwned=1</script>

Paragraph with <script>window.__pwned=1</script> inline and [click](javascript:window.__pwned=1) as a link.

## <img src=x onerror="window.__pwned=1">
<!-- plumb:anchor img-heading -->
<!-- plumb:requires src-entities -->

- list item <svg onload=window.__pwned=1>
- autolink <javascript:window.__pwned=1>
- image ![x](javascript:window.__pwned=1)

<div onclick="window.__pwned=1"><b>raw div block</b></div>

<script>window.__pwned=1</script>

```html
<script>window.__pwned=1</script>
<img src=x onerror="window.__pwned=1">
<!-- plumb:requires src-svg -->
```
