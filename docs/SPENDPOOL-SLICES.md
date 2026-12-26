# `SpendPool` slices: a child's budget when children run together (design, not built)

Status: built (`SpendPool::reserve`, `Slice`; tests in `tests/spend_slices.rs`). `SubAgentTool` takes a slice and implements `ToolHost::call_shared` (`docs/CONCURRENT-CALLS.md`, `tests/subagent_shared.rs`).

## The problem

`SubAgentTool::call` sizes a child's cap from `SpendPool::remaining()` when the child **starts**, and the child's spend reaches the pool
only when it **ends** (`pool.add`). With children in flight together, each reads the same remainder, so together they can spend up to
`n` times it and the parent's cap does not hold.

## The change

`SpendPool` gains a reservation: a `reserved` amount in its state, and

    pub fn reserve(&self, up_to: Option<u64>) -> Result<Slice, PoolPoisoned>   // up_to = the recipe's own cap, if any

* `remaining()` becomes `cap - own - pooled - reserved`, so a second child sees what the first took.
* `reserve` takes `min(up_to, remaining)` (or all of `remaining` when `up_to` is `None`), adds it to `reserved`, and returns a `Slice`
  holding that amount. When the pool has no cap (`remaining()` is `None`) a slice is `None`-sized: nothing is reserved and nothing is limited, as today.
* `Slice::settle(self, spent: &Spent)` adds `spent` to `pooled` and subtracts the slice from `reserved` **in one lock**, so no reader sees the spend counted twice or not at all.
* **If a `Slice` is dropped without `settle`** (the child's future was dropped, or it panicked), the whole slice is charged to `pooled` as spent. The spend of such a child is unknown (it lives inside its `Driver`), so the cap is held by assuming the worst. The unused part is not given back; that is the price of an aborted child.

## What a child sees

Its cap is `min(recipe.token_cap, slice)`, as today but from the slice, not from a stale remainder. A child with no recipe cap takes all that is left, so
**a sibling started after it is refused** ("the parent has no tokens left under its cap") until the first settles. That is the fail-closed answer; fan-out needs recipes that carry their own caps, which the host sets.
The child's own pool (for its own sub-agents) is separate and unchanged.

## What returns

At the child's end (any ending) `settle(&own_and_pool_total)` returns the unused part: `reserved` falls by the whole slice, `pooled` rises by what was spent. Sequential use is unchanged: one child at a time reserves and settles before the next starts, so `remaining()` equals today's value at every start.

## Tests (to write, red first)

* `two_children_together_spend_at_most_the_parent_remainder` (`tests/spend_slices.rs`). To force concurrency before `SubAgentTool` is shared, the test file has its own host that implements `call_shared` over two `SubAgentTool`s sharing one pool, each behind its own `tokio::sync::Mutex` (one per tool call id), so both children are in flight in one step. Cap 100; each child makes two calls of 30 tokens (60). Today the two children are each sized to 100 and together spend 120: the test fails. With slices the first takes 100, the second is refused, and the total is 60.
* `a_slice_dropped_without_settle_is_charged_whole`, `settle_returns_the_unused_part_in_one_step`, `a_sibling_with_a_capped_recipe_fits_beside_another` (two recipes capped at 40 each under 100 both run), `sequential_children_see_the_same_remainder_as_before`.
