---
literal:
  - |
    x
  - y
folded:
  - >-
    first line
    second line

      more indented
explicit:
  - &value |2- # keep the indicator and the comment
     leading space
    x
  - *value
nested:
  - - >-1
     x
own-line:
  -
    &multiline
    |1
   x
  - *multiline
compact-map:
  - text: |1
     x
  - next: y
keep:
  - |+
    x


---

Body
