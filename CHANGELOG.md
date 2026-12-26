# Changelog

## 0.2.0

- `apply_delta` lost the line after a changed one. It now rebuilds the text exactly and checks the checksums.
- `validate_payload` passed assertions it could not read, and an empty list. Both are now violations. "must be" bullets are no longer guessed at.
- `extract_assertions` deleted every `-` and `*`, and stopped at the first section.
- `three_way_merge` compared by line number. It now aligns the texts first.
- `cmd_actuator` has stricter names and returns `Option`; `apply_delta` returns `Result`.
- `hydrate_tree` no longer overwrites taken cells.
