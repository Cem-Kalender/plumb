---
id: rule-code
type: rule
title: Markers in code
---
# Markers in code

## Real section
<!-- plumb:anchor real -->

A fenced block:

```markdown
## Example
<!-- plumb:anchor example -->
<!-- plumb:requires rule-unknown -->
```

An indented block:

    <!-- plumb:requires rule-unknown#x -->
    <!-- plumb:anchor indented -->

Inline: write `<!-- plumb:anchor inline -->` under the heading.

~~~
<!-- plumb:bogus -->
~~~
