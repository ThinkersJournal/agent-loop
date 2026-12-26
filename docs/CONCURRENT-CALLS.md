# Concurrent tool calls in one step (ROADMAP S4): design, not built

Status: the driver change is built (`ToolHost::call_shared`, default `None`) and tested in `tests/concurrent_calls.rs`. No host in this crate implements it yet. `SubAgentTool` is not made shared on purpose: its `recipes` closure is `FnMut` (a `Mutex` around it would fix that), but a child's cap is the smaller of its recipe's cap and what the parent has left *when the child starts*, and a child's spend reaches the shared pool only when it ends (`src/subagent.rs`). Two children started together would each be sized to the same remainder, so together they could spend up to twice what the parent has left and the parent's cap would not hold. Sharing needs a reservation first (for example `SpendPool` hands each child a slice at start and takes back the unused part), and that is a decision for the PM, not a code change.

## What blocks it

The `CallTools` step of `Driver::drive` (`src/driver.rs`) takes the step's calls one at a time and awaits each `ToolHost::call` before the next.
`ToolHost::call` takes `&mut self`, so two calls cannot be in flight at once on one host: the borrow checker, not only the loop, forbids it.
Two `agent_run` children in one step therefore run one after the other (`docs/SUBAGENTS.md` section 2).

## The driver change (the thing S4 waits on)

Add to `ToolHost` a second method with a default, so every existing host is unchanged:

    fn call_shared(&self, id: &str, name: &str, args: &Value) -> Option<impl Future<Output = ToolOutcome>>
    // default: None = "this call needs &mut self, run it in order"

A host that can run a call without `&mut self` (a `SubAgentTool` whose children each own their `Driver`) returns `Some`. The driver then:

1. runs `before_tool` for every call of the step **in call order** (hooks stay sequential and single-threaded);
2. starts every call that returned `Some` together and awaits them with a join; runs the `None` ones in order, as today;
3. runs `after_tool`, emits `ToolFinished`, calls `run.answer` and `snapshot` **in call order**, after the join.

So the recorded run, the events' `ToolStarted` order and the journal keys are the same as for sequential calls; only the wall time differs.

## Open questions to settle before code

* **Cancel and stop:** a soft stop or a cap reached while children run. Proposal: the step is joined to the end (a child already holds its own budget through `PooledCap`), and the stop is taken at the next model-call boundary, as now.
* **Crash mid-step:** the write-ahead snapshot already precedes the step; on resume the journal returns finished calls' outcomes and re-issues the rest (`docs/SUBAGENTS.md` section 3), unchanged.
* **Ledger order:** `Ledger::record` is called by children concurrently; `FsLedger` must serialise appends (check before building).
* **Then `agent_start`/`agent_wait`:** a model-visible split (start returns an id, wait joins) is only needed if a parent must do other work between start and join. With in-step concurrency, several `agent_run` calls in one model reply already overlap, so `agent_start`/`agent_wait` stay a later row with a stated need.

## Tests (`tests/concurrent_calls.rs`)

`two_calls_in_one_step_overlap`, `answers_and_events_are_in_call_order_whichever_finishes_first`, `a_hook_deny_on_one_call_does_not_stop_the_other`, `a_host_without_call_shared_runs_in_order_one_at_a_time`. Resume mid-step needs no new test: the write-ahead snapshot and the per-answer snapshot are the existing ones (`tests/journal.rs`), and the step still saves after each answer in call order.

A host's shared future must do nothing until polled: the driver builds one call's future as a probe, before any hook has run, and drops it unpolled.
