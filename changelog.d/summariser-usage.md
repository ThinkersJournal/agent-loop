kind: test: summary-call usage counts toward a token cap, and is tested
---
Adds tests that a summariser's model calls are counted in `Driver::spent()` and can reach a token cap that the main calls alone would not. Dropping the count at the summariser's call site made both new tests fail; dropping it at the main-turn site fails 10 existing budget tests. The `exec_in` refusal fake now also refuses an empty and any colon-bearing `cwd` and returns AntSpawn's observed refusal text. ROADMAP W12 records the antspawn lane's real copy-mode session on Windows (bind, Linux and macOS not run).
