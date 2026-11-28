---
id: rule-script-tag
type: rule
title: '<script>window.__pwned=1</script>'
owner: '"Bob" & ''Alice'' <b>'
status: active
refs:
  see-also:
    - src-img
---

# Script tag

## </script><script>window.__pwned=1</script>
<!-- plumb:anchor breakout -->
<!-- plumb:requires src-img -->

Entities in text: Tom &amp; Jerry &lt;b&gt; and "double" 'single' quotes.

Inline code: `<script>window.__pwned=1</script>` and `&amp; &lt;`.

<!-- not a plumb marker <script>window.__pwned=1</script> -->

1. first <img src=x onerror="window.__pwned=1">
2. second [click](javascript:window.__pwned=1)
