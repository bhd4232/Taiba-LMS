# Course seed data

Public course content, read from the old site's WordPress REST API (`training_course`).

- `courses_ar.json`, `courses_en.json`: 95 courses in each language. `modules` and `objectives` are one item per line.
- `pairs.csv`: which Arabic course matches which English course. Matched by hand from titles and fields, so review it.
- `fields.json`: the 8 categories. The English names were translated here; the old site returns them in Arabic.

Mobile numbers found in the source text are replaced with `[phone removed]`.
