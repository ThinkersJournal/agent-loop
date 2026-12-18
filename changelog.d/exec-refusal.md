kind: test: a refused `exec_in` cwd is surfaced, not swallowed or retried
---
Adds a test fake that applies the `cwd` rule relayed from the antspawn lane (relative to the session workspace only; absolute paths, drive letters and `..` refused) and a test that `exec_in` returns the refusal as an error, sends one request, and does not retry without the `cwd`. The fake follows the relayed rule, not a real session. Two mutants (retry without `cwd`; swallow the refusal) each make the new test fail. ROADMAP W12 records the real-session run as open work.

ROADMAP W10 records the path-dependency trial: a fresh crate on a `git archive` of main builds and runs the quickstart once its example-only dependencies are added; the README does not name them.
