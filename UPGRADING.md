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

Breaking: `RunConfig::max_turns` is removed. Delete the `.max_turns(n)` call from your `RunConfig`; the turn limit of a run is the `max_turns` argument of `Driver::open`, as before.
