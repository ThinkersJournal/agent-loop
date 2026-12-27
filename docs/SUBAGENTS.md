# Sub-agents (design, ROADMAP S1)

Status: design text only. No code. Read at `origin/main` bbd369a and this branch; sources are named per claim. The first code row is S2
and waits until this text has been read.

## 1. What a sub-agent is here

A sub-agent is a **second `Driver` run, started by a tool call of the parent's `ToolHost`**, with its own session, its own model and tools
and hooks, and its own turn and token limits. It is the sixth principle of `docs/LOOP-CORE.md` section 4 ("sub-agents are runs started by a
tool, each with its own conversation and budget, reported to the parent as events"), made concrete over the types that exist:

* A `Driver` is built from a session id, a `Model`, a `ToolHost`, a `SessionStore` and a `RunConfig` (`src/driver.rs`), and a run is
  `open(prompt, max_turns)` then `drive(&mut run)`, which ends `End::Done(answer)` or `End::Stopped`.
* The parent sees a child as **one tool call**: the call's `ToolOutcome` carries the child's final answer (`End::Done`) or an error
  (`End::Stopped`, a `DriverError`, a refused write-back). The parent's model never sees the child's messages.
* The child is not a thread of the parent's conversation: it has its own `SessionStore` entry, so it resumes on its own (below).

## 2. Spawn and join

Version 1 is synchronous: **spawn is the tool call and join is its outcome.** `SubAgentTool` implements `ToolHost`; its definition is
`agent_run { task: string, role: string }`. `role` names a host-registered recipe (model, tools, hooks, limits); the model cannot pass a
model name, a tool list or a limit, only a recipe name the host registered. `call` builds the child `Driver` from the recipe, opens it with
`task`, drives it to the end and returns the outcome.

Parallel children: the driver runs the calls of one step together when the host implements `ToolHost::call_shared` (`docs/CONCURRENT-CALLS.md`), and `SubAgentTool` does. Two `agent_run` calls in one step are in flight together; their events and recorded answers stay in call order (`tests/subagent_shared.rs`). Each child takes a slice of the parent's pool when it starts (`docs/SPENDPOOL-SLICES.md`), so together they cannot spend more than what the parent has left plus one call each. A child whose recipe sets no cap takes the whole remainder, so its sibling in the same step is declined: give recipes a `token_cap` when children should run side by side. `agent_start`/`agent_wait` (an id returned, a later join) is not built; no need for it is stated.

A parent `ToolHost` that offers the model its own tools beside `agent_run` routes by tool name (a plain `ToolHost` of the host's that holds the
`SubAgentTool` and its own tools; `docs` of `StagedWriteBackTool` shows the pattern).

## 3. Session ids, resume, and no double work

* The child's session id is `<parent session id>/<tool call id>`. The tool call id is the provider's; the parent's `Journal` already keys
  tool outcomes by it (`src/journal.rs`).
* If the parent restarts after a child finished, the journal returns the recorded outcome and the child does not run again.
* If the parent restarts while a child was mid-run, the parent's call is re-issued, the same child session id is built over the same store, and
  `open` loads the child's saved run (`Driver::open`: "resume the stored run, or start one from `prompt`"). The child continues; the task text
  is used only when nothing is saved.
* Children are stored in the same `SessionStore` as the parent under the derived id, so one backup covers both.

### 3a. The session id is a provider-chosen string

* **Over the blob-backed stores the id is safe as it stands.** The snapshot store, the inbox and the record log name a session through
  one function (`src/names.rs`): lowercase ASCII letters, digits, `-` and `_` are kept and every other byte, `/`, `.`, `\`, a space,
  uppercase and a NUL included, becomes `%XX`, with an `s_` prefix. So `parent/../../x` is stored as one plain name with no separator and no
  dot, and two different ids never share a name (`%` is encoded too). An empty id is refused. `tests/subagent_ids.rs` pins this for nine
  ids, over the snapshot store and the record log, and checks that every stored key is one plain name and that each id reads back its own
  data.
* **`MemoryStore` accepts any id as a map key**; it touches no file. A host's own `SessionStore` is the host's: the rule for it is "does not
  use the id as a path without encoding", and the host's recipe is where to say so.

### 3b. A child that died mid-run and a write-back that may have applied

What exists today (`src/stagedwriteback.rs`, `docs/RUN-RECORD.md`): `write_back_staged_recorded` appends a `writeback.intent` (the set's hash
and paths) **before** it sends `apply`, and a `writeback.done` after every outcome; if the intent cannot be recorded, nothing is applied. An
intent with no `done` is an unfinished write-back, which `check_resume` reports and does not retry.

A restarted child gets a **new `spawn` session** (the old process is gone), so the copy it works on is taken from the real tree as it stands
now, partly applied or not; a re-issued `workspace_writeback` therefore computes a different set, and what was already applied is not in it.
The same set sent twice in one record session is refused, fail-closed (built; `crate::writeback::repeat_refusal`, used by `write_back_recorded` and `write_back_staged_recorded`):

* Before sending `apply`, the recorded write-back reads the child's records (keyed by the child's session id). If it finds a `writeback.done`
  with outcome `applied` for the set's hash, the outcome is `Refused("this set was already applied")`; if it finds a `writeback.intent` for
  that hash with no `done`, the outcome is `Refused("an earlier write-back of this set did not finish; a person must check the real tree")`.
  A record that cannot be read (damaged, listed as torn) refuses too: the same "damage is reported, never trusted" rule as `check_resume`.
* Tests (`tests/writeback_repeat.rs`, `tests/stagedwriteback_repeat.rs`; written first): a repeated intent is not re-applied (the fake session counts `apply` ops: one, not two); an unfinished intent
  blocks the next write-back and the message says why; a damaged record refuses; the control: a different set under the same session still
  applies.

## 4. Budget and turn-limit inheritance

* **Turns.** The child's turn limit is set by its recipe (the argument of its own `open`), never by the model. A recipe's limit is the most the
  child gets. The parent's remaining turns are not exposed by `Driver` today and are not inherited; the host sizes recipes.
* **Tokens.** The child's cap is the smaller of its recipe's `token_cap` and what the parent has left (`SpendPool::remaining`: the parent's cap, minus its own
  spend at its last model-call boundary, minus what its earlier children spent). The parent's `PooledCap::capped(cap, pool)` tells the pool the cap and publishes
  its own spend at every check, so the tool reads both from the pool and the `Driver` is unchanged. The figure is **stale by at most one boundary**: the model call
  that issued the tool call is not in it. A parent with nothing left (zero, never below) declines the call as an error without building the child. The model cannot
  set the cap. A child's own pool gets the same treatment, so its sub-agents are sized to what it has left. After the child ends,
  **the child's `Spent` is added to the parent's pool**, so
  the parent's cap counts what its children spent. A tool cannot call a method on the driver that is running it (`ToolHost::call` has no
  access to it), so this is a shared `SpendPool` instead: the host clones one pool into the `SubAgentTool` and into a `PooledCap` that wraps the parent's
  policy (`Driver::set_budget(PooledCap::new(TokenCap::new(n), pool), Spent::default())`); the tool adds the child's `Spent` to the pool and the cap
  adds the pool to the run's own spend at the next model-call boundary. No change to `Driver`; `SpendPool` and `PooledCap` are the new public items,
  `tests/spend_pool.rs`. The pool holds only what children spent, once; the run's own spend stays in the driver, and the run's total is its own plus
  the pool (`SpendPool::combined`). A pool whose lock was poisoned (a thread panicked while updating it) is unknown spend, not zero: `add` and
  `spent` return `PoolPoisoned` and `PooledCap` stops the run. The lock is held only inside non-`async` methods, never across an `.await`.
  **Nesting:** a sub-agent that starts its own sub-agents gets a pool of its own; when it ends, its total (its own spend plus its pool) is added once
  to its parent's pool. Each level's cap therefore counts that level and everything below it, not its siblings or its parents.
* **The worst case, in numbers (sub-agents run one after another in version 1).** With `PooledCap::capped`, a child stops at the first boundary at or over what the
  parent had left, so the parent's total is at most **its cap + one parent model call + one child model call (and that call's tools)**. Example, `tests/subagent.rs`: cap 30,
  every model call 10 tokens, a child able to spend 60: the child stops at 30, the parent's total is 40, the bound is 50. With `PooledCap::new` (the pool was not told a cap)
  a child is bounded only by its recipe's cap, so the parent's total is at most **its cap + one boundary + the sum of the children's recipe caps**.
* **Unreported usage fails closed.** A child that ends with `StopReason::UsageUnreported` (a provider that reports no usage under a cap)
  returns an error outcome to the parent; the parent's budget does not treat the child's spend as zero.
* A child's budget stop returns an error outcome naming the reason; the parent decides what to do with it. It does not stop the parent.

## 5. Approval stays with a person (fail-closed)

* **No child can approve.** `WritePolicy` has no `Allow`; every write-back goes through an `Approver` the host wrote. A child never gets an
  approver of its own: the recipe either offers the child no write-back tool, or hands it the host's one `Approver` (shared; the same
  object that answers for the parent). With nobody at a terminal the host's approver is the one that returns `Decision::Deny`.
* **Hooks only tighten.** A child's hooks are the parent's hooks (`PathPolicy`, `CommandPolicy`, `NetworkPolicy`, `SecretPolicy`) plus the
  recipe's. A `Hook` can deny a tool call; no hook of a recipe can allow what the parent's denied. This needs a way to run two hooks in order
  (S3: a `HookChain` that returns the first `Deny` or stop), which does not exist today (`Driver::set_hook` takes one `Hook`).
* **A child's `agent_run` is off by default.** A recipe may list `agent_run` among its own tools, but the host sets a depth limit (default 1:
  a child cannot start children); a call past the limit returns an error outcome.
* **A refused write-back is an ordinary tool error** in the child; it never propagates as an approval.
* **A declined write-back reaches the parent as an error.** The write-back tool answers a decline with an error outcome inside the child
  (`the person declined the write-back`), and the child's model may still finish with an ordinary answer. The host therefore wraps the ledger of the
  child's write-back tool in a `CountingLedger` over a `DeclineCounter` and puts the same counter in the recipe (`Recipe::declines`). The ledger passes every line on and counts
  those whose outcome is `denied`, `policy-deny` or `not-copy-back`; if the count rose during the child's run and the child finished, the parent's
  outcome is an **error** whose text says the sub-agent's write-back was declined and the real project is untouched, followed by the child's answer.
  Only the increase during this child's run counts, so one counter can serve several children. A recipe with no counter is not checked: the tool can
  count only what the host wired through. With nobody present the host's approver returns `Decision::Deny`, so a child that asks always lands here.
  `tests/subagent_decline.rs`: a decline-all approver is asked once, the parent's outcome is an error naming the decline and carrying the child's answer, the real tree is
  unchanged; an approving approver gives an ordinary answer. (A policy that refuses write-back hides the tool from the model, so those ledger
  lines come only from a direct call; the ledger test covers every outcome.)

## 6. What a parent sees of a child

* **Ledger.** The audit lines of a child's write-backs go to the **same `Ledger`** as the parent's, one line each. `LedgerLine` has no field for
  who wrote, so a line from a child cannot be told from one of the parent's; the fix is a field `agent: Option<String>` (the child's session
  id), which changes a public struct and so is a breaking change; it rides with W14 (the fail-closed `Ledger`), whose own change to the
  `Ledger` trait is already breaking, so one release carries both.
* **Events.** The child's `Event`s are forwarded to the parent's `EventSink` wrapped with the child's id. `Event` is an enum without
  `#[non_exhaustive]`, so the new variant `Event::Child { agent, event }` is a breaking change; it rides in the same release. A recipe with a
  sink (`Recipe::events`) gets each of its child's events wrapped with the child's session id; a recipe without one gets none. A `Status`
  does not fold `Child` events: the child's tokens reach the parent through the pool, not through events.
* **Run record.** Write-back intents and outcomes of a child go to the run record under the child's session id (`Records` is keyed by
  session), not the parent's.

## 7. What this design does not decide

* Concurrent children (S4, needs a driver change).
* A child that uses a different engine from the parent: a saved session belongs to the engine that wrote it (crate docs), so a child of a
  different engine resumes only with that engine.
* Cost across providers: tokens only; a money cap is H1 (fleet cap, blocked).

## 8. Sources

`docs/LOOP-CORE.md` section 4 (sub-agents are runs started by a tool); `docs/GOOSE-ASSESSMENT.md` (goose has a `subagent` module: the names
only were read, not its code, so nothing here is borrowed from it); `src/driver.rs` (`open`, `drive`, `set_budget`, `spent`, `set_hook`, the
`CallTools` step); `src/journal.rs`; `src/budget.rs`; `src/hook.rs`; `src/writeback.rs` (`WritePolicy`, `Approver`, `Ledger`,
`LedgerLine`); `src/stagedwriteback.rs`; `src/events.rs`; `ROADMAP.md` W14.

## README claims and the tests behind them

Each behaviour sentence of the README's **Sub-agents** paragraph, with the test that fails if it stops being true (checked against the code at the commit that adds this table; a test named here is not a proof of the whole sentence).

| README sentence | Test |
|---|---|
| `agent_run` runs a second `Driver` and returns its answer as the tool outcome; the session is `<parent>/<call id>` | `tests/subagent.rs::the_childs_answer_is_the_tool_outcome_and_its_session_is_parent_slash_call_id` |
| the model chooses only the task and the role; an unknown role, wrong tool name or missing argument is an error and starts nothing | `tests/subagent.rs::an_unknown_role_a_wrong_tool_and_missing_arguments_are_errors_and_no_child_runs` |
| a repeated call over the same store resumes the saved child | `tests/subagent.rs::a_repeated_call_over_the_same_session_resumes_the_saved_child` |
| a child's cap is the smaller of its recipe's and what the parent has left | `tests/subagent.rs::a_childs_cap_shrinks_to_what_the_parent_has_left`, `a_recipe_cap_below_what_the_parent_has_left_still_applies` |
| a parent with nothing left declines the call without starting a child | `tests/subagent.rs::a_parent_with_nothing_left_declines_the_child_without_starting_it` |
| a child's spend reaches the pool once and counts toward the parent's cap | `tests/subagent.rs::what_the_child_spent_reaches_the_pool_once`, `a_parent_capped_through_the_pool_stops_after_its_children_spend` |
| a child's own `agent_run` is refused unless `with_max_depth` is raised (default 1) | `tests/subagent_depth.rs::a_tool_one_level_down_is_refused_with_the_default_limit_and_starts_nothing`, `a_raised_limit_allows_exactly_that_many_levels` |
| a declined child write-back is an error for the parent that carries the answer, with a counting ledger | `tests/subagent_decline.rs::a_declined_write_back_is_an_error_for_the_parent_that_still_carries_the_childs_answer`, `a_recipe_with_no_counter_reports_the_childs_answer_as_it_is` |
| a recipe with an event sink sends its child's events wrapped as `Event::Child` | `tests/subagent_events.rs::a_childs_events_reach_the_sink_wrapped_with_its_session_id`, `with_no_sink_on_the_recipe_the_parents_stream_has_no_child_events` |
| `AgentLedger` names the child's session on each audit line | `tests/ledger_agent.rs::the_agent_ledger_stamps_every_line_with_its_agent_and_passes_the_rest_through` |
| two `agent_run` calls in one step run together, each over its own slice of what the parent has left | `tests/subagent_shared.rs::two_sub_agent_calls_in_one_step_are_in_flight_together`, `the_second_child_is_cut_to_what_the_first_left_even_when_its_recipe_allows_more` |
| a recipe with no `token_cap` takes the whole remainder and its sibling in the same step is declined | `tests/subagent_shared.rs::a_child_with_no_cap_of_its_own_takes_the_whole_remainder_and_its_sibling_is_declined` |

