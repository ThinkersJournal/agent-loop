# Upgrading

Built from `CHANGELOG.md` (the entries named below), not from a diff of the API. Where the changelog does not say, the entry says **not classified**. Older breaking releases (0.7.0, 0.6.0) are in `CHANGELOG.md`.

## 0.7.x to 0.8.0

Breaking: two new variants.

- `Event` gained `Event::BudgetWarning { reason }`. An exhaustive `match` on `Event` no longer compiles; add an arm (a status fold can ignore it).
- `StopReason` gained `StopReason::Budget(String)`. Same for an exhaustive `match` on `StopReason`, such as an `on_stop` hook.

Additive, nothing to do unless you want it: `BudgetPolicy`, `BudgetDecision`, `TokenCap`, `Spent`, `Driver::set_budget`, `Driver::spent`. No budget is set by default, so an existing run behaves as before.

## 0.8.x to 0.9.0

Breaking: a new variant, a new field, and a changed default for capped runs.

- `StopReason` gained `StopReason::UsageUnreported`. An exhaustive `match` on `StopReason` needs another arm.
- `Spent` gained a public field (`unsplit`). A struct literal of `Spent` no longer compiles; build it with `Spent::default()` and set fields, or use the constructors the crate offers (**not classified**: the changelog does not list which).
- Behaviour, only for a driver with a budget set: a run now stops (saved, resumable) at the next boundary after the first model response that reports no usage at all. If your provider reports nothing, call `Driver::allow_unreported_usage()` to keep it running; that provider's spend is then never counted.
- Behaviour: `TokenCap` now counts a provider's `total_tokens` when it reports no input/output split, so a cap that never fired on such a provider can now fire.

An uncapped run is unaffected by this release.

## 0.9.0 to 0.9.2

Not breaking (additive): `AntSpawnSession::exec_in(cmd, Some(cwd))`; `exec` is unchanged. `cwd` is relative to the session workspace only.

## 0.9.x to the next minor release

Breaking: `RunConfig::max_turns` is removed. Delete the `.max_turns(n)` call from your `RunConfig`; the turn limit of a run is the `max_turns` argument of `Driver::open`.

## 0.10.x to the next minor release

Breaking: `Ledger::record` returns `Result<(), LedgerError>`, and `Recorded` has a new field.

- A `Ledger` of your own: change `fn record(&mut self, line: LedgerLine)` to `fn record(&mut self, line: LedgerLine) -> Result<(), LedgerError>` and return `Err(LedgerError(why))` when the line could not be written. `MemoryLedger` returns `Ok(())` every time.
- A write-back writes a ledger line with outcome `approved` (event `writeback.set`) after the person says yes and before the real tree changes. If that line cannot be written the outcome is `WriteBack::Refused` and nothing is applied. A ledger that compares its whole list of lines in a test sees one more line per applied write-back.
- `Recorded` has a field `ledger_error: Option<String>`: the first ledger error of the call (also set when the `approved` line was the one that failed). A struct literal of `Recorded` needs it; reading `outcome` and `record_error` is unchanged. A line that cannot be written after the apply does not undo it; the tools add a warning to their result.
- New: `FsLedger::open(path)` appends one JSON line per `LedgerLine` and calls `sync_all` after each. `LedgerLine` derives `Serialize` and `Deserialize`.

## 0.11.x to the next minor release

Breaking: `LedgerLine` has a new field, and `Event` has a new variant.

- `LedgerLine` has `agent: Option<String>`: the session id of the sub-agent a line belongs to, `None` for the top-level agent. A struct literal of `LedgerLine` needs `agent: None`. A line with no agent is written without the key, and a line written before this field existed reads back with `None`, so existing ledger files still read. `AgentLedger::new(session_id, inner)` names the agent on each line it passes on.
- `Event` has a variant `Child { agent, event }`: an event of a sub-agent, sent only to a sink the host gave the sub-agent's `Recipe::events`. A `match` on `Event` with no wildcard arm needs an arm for it; a `Status` ignores it.
- New: `SubAgentTool`, `Recipe`, `SpendPool` and `PooledCap` (see `docs/SUBAGENTS.md`).
