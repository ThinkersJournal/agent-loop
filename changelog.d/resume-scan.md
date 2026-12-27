kind: feature: resume now scans every intent for unfinished sets
---
`check_resume` and `ResumeFacts::unfinished` now report the last `writeback.intent` that has no later `writeback.done` for the same set, even when a different set started and finished after it; when another unfinished set remains after one is settled, `check_resume` says so in its notes. See `docs/RUN-RECORD.md`.
