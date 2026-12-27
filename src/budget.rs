// SPDX-License-Identifier: MIT OR Apache-2.0
//! The in-run budget cap (`docs/BUDGET-GOVERNOR.md`, slice 1): tokens only, no money, no price table.
//!
//! A [`BudgetPolicy`] is a value the host gives the driver. It is asked at each model-call boundary that already happens
//! (no timer, no background task) with the cumulative [`Spent`] and answers [`BudgetDecision`]. `Stop` takes the existing soft-stop
//! path: the run is saved and can be resumed. **Overshoot:** the check runs before a model call, on what earlier calls reported, so
//! a run can exceed a cap by the one call that crossed it plus that call's tool batch. A cap is a ceiling with that slack.
//!
//! **Resume:** nothing is added to saved state. The host reads [`crate::Driver::spent`] when a drive ends, keeps it, and passes it
//! back as `carried` to [`crate::Driver::set_budget`] on the next drive.
#![deny(clippy::await_holding_lock)]

/// Cumulative tokens. A counter the provider never reported is `None`: unknown, not zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Spent {
    pub input: Option<u64>,
    pub output: Option<u64>,
    /// Tokens a provider reported only as a total, with no input/output split (at least what it did not attribute).
    pub unsplit: Option<u64>,
}

impl Spent {
    /// Input plus output plus the unsplit part; `None` only when nothing was ever reported.
    pub fn total(&self) -> Option<u64> {
        match (self.input, self.output, self.unsplit) {
            (None, None, None) => None,
            (a, b, c) => Some(
                a.unwrap_or(0)
                    .saturating_add(b.unwrap_or(0))
                    .saturating_add(c.unwrap_or(0)),
            ),
        }
    }

    /// Count one model call. What a call reports:
    /// - input and output both: they are the spend, and a `total` that disagrees is ignored;
    /// - only a total, or one of input/output and a larger total: what the total adds over the counters that are present
    ///   goes in `unsplit` (spend is at least the total);
    /// - nothing: nothing is added (unknown, not zero).
    pub(crate) fn add_call(&mut self, input: Option<u64>, output: Option<u64>, total: Option<u64>) {
        fn plus(t: Option<u64>, n: Option<u64>) -> Option<u64> {
            match (t, n) {
                (t, None) => t,
                (None, n) => n,
                (Some(t), Some(n)) => Some(t.saturating_add(n)),
            }
        }
        self.input = plus(self.input, input);
        self.output = plus(self.output, output);
        if input.is_none() || output.is_none() {
            let known = input.unwrap_or(0).saturating_add(output.unwrap_or(0));
            if let Some(extra) = total.filter(|t| *t > known).map(|t| t - known) {
                self.unsplit = plus(self.unsplit, Some(extra));
            }
        }
    }
}

/// A [`SpendPool`] whose lock was poisoned: a thread panicked while it held the lock, so what was spent is no longer known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolPoisoned;

impl std::fmt::Display for PoolPoisoned {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the spend pool is poisoned (a thread panicked while updating it); what was spent is unknown")
    }
}
impl std::error::Error for PoolPoisoned {}

/// Tokens a run's tools spent on its behalf (a sub-agent's model calls), shared with the run's budget by cloning: every clone is the
/// same pool. A tool adds what it spent with [`Self::add`]; a [`PooledCap`] over the same pool counts it toward the run's cap at the
/// next model-call boundary. Counters are summed as [`Spent`] counts them: one never reported stays `None`.
///
/// **What goes in:** only what a tool spent, once. The run's own spend is not added to the pool (the driver keeps it), so the run's total
/// is its own spend plus the pool ([`Self::combined`]). **A pool that cannot be read is not zero:** a poisoned lock makes [`Self::add`]
/// and [`Self::spent`] return [`PoolPoisoned`], and a [`PooledCap`] stops the run on it. **Nesting:** a sub-agent that starts its own
/// sub-agents gets a pool of its own; when it ends, its total ([`Self::combined`] with its own spend) is added once to its parent's pool, so each
/// level's cap counts that level and below, not its siblings or its parents.
///
/// The lock is held only inside these methods, which are not `async`; it is never held across an `.await`.
#[derive(Clone, Debug, Default)]
pub struct SpendPool(std::sync::Arc<std::sync::Mutex<PoolState>>);

/// What a pool holds: what tools added, the run's own spend as its cap last saw it, and the cap if the pool was told one.
#[derive(Debug, Default)]
struct PoolState {
    pooled: Spent,
    own: Spent,
    cap: Option<u64>,
    /// Handed out to children that have started and not yet settled ([`SpendPool::reserve`]).
    reserved: u64,
}

impl SpendPool {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add `other` to the pool.
    pub fn add(&self, other: &Spent) -> Result<(), PoolPoisoned> {
        let mut state = self.0.lock().map_err(|_| PoolPoisoned)?;
        let pooled = &mut state.pooled;
        pooled.input = sum(pooled.input, other.input);
        pooled.output = sum(pooled.output, other.output);
        pooled.unsplit = sum(pooled.unsplit, other.unsplit);
        Ok(())
    }

    /// What has been added so far.
    pub fn spent(&self) -> Result<Spent, PoolPoisoned> {
        self.0.lock().map(|g| g.pooled).map_err(|_| PoolPoisoned)
    }

    /// Record the run's own spend, as its cap saw it at a model-call boundary ([`PooledCap`] does this at every check).
    pub fn publish_own(&self, own: &Spent) -> Result<(), PoolPoisoned> {
        self.0.lock().map_err(|_| PoolPoisoned)?.own = *own;
        Ok(())
    }

    /// Tell the pool the cap the run is under ([`PooledCap::capped`] does this), so [`Self::remaining`] can say what is left.
    pub fn set_cap(&self, cap: u64) -> Result<(), PoolPoisoned> {
        self.0.lock().map_err(|_| PoolPoisoned)?.cap = Some(cap);
        Ok(())
    }

    /// The cap minus the run's own spend at its last boundary minus what the pool holds minus what running children hold as slices
    /// ([`Self::reserve`]), never below zero; `None` when the pool was not told a cap. **Stale by at most one boundary:** the run's own
    /// spend is the figure at its last check, so the model call since then is not in it.
    pub fn remaining(&self) -> Result<Option<u64>, PoolPoisoned> {
        let state = self.0.lock().map_err(|_| PoolPoisoned)?;
        Ok(state.cap.map(|cap| {
            let used = state
                .own
                .total()
                .unwrap_or(0)
                .saturating_add(state.pooled.total().unwrap_or(0))
                .saturating_add(state.reserved);
            cap.saturating_sub(used)
        }))
    }

    /// Hand a starting child its slice of what is left (`docs/SPENDPOOL-SLICES.md`): `up_to` is the child's own cap, if its recipe has
    /// one. The slice is `min(up_to, remaining)`, and while a pool cap is set it counts against [`Self::remaining`] until the
    /// [`Slice`] is settled, so a sibling started meanwhile sees only what is left of it. With no pool cap the slice is `up_to` and
    /// holds nothing.
    pub fn reserve(&self, up_to: Option<u64>) -> Result<Slice, PoolPoisoned> {
        let mut state = self.0.lock().map_err(|_| PoolPoisoned)?;
        let left = state.cap.map(|cap| {
            let used = state
                .own
                .total()
                .unwrap_or(0)
                .saturating_add(state.pooled.total().unwrap_or(0))
                .saturating_add(state.reserved);
            cap.saturating_sub(used)
        });
        let amount = match (up_to, left) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let held = if left.is_some() {
            amount.unwrap_or(0)
        } else {
            0
        };
        state.reserved = state.reserved.saturating_add(held);
        Ok(Slice {
            pool: self.clone(),
            amount,
            held,
            settled: false,
        })
    }

    /// `own` plus the pool: the total of a run and what its tools spent.
    pub fn combined(&self, own: &Spent) -> Result<Spent, PoolPoisoned> {
        let pooled = self.spent()?;
        Ok(Spent {
            input: sum(own.input, pooled.input),
            output: sum(own.output, pooled.output),
            unsplit: sum(own.unsplit, pooled.unsplit),
        })
    }
}

/// What a starting child may spend, taken from a [`SpendPool`] by [`SpendPool::reserve`]. Give the child [`Self::amount`] as its cap, and when it
/// ends call [`Self::settle`] with what it spent: the spend joins the pool and the slice is released in one step. **A slice dropped without
/// `settle`** (the child's future was dropped, or it panicked) is charged to the pool whole, because what such a child spent is unknown.
#[derive(Debug)]
pub struct Slice {
    pool: SpendPool,
    amount: Option<u64>,
    held: u64,
    settled: bool,
}

impl Slice {
    /// The child's cap: `None` when neither the recipe nor the pool set one.
    pub fn amount(&self) -> Option<u64> {
        self.amount
    }

    /// The child ended having spent `spent`: add it to the pool and release the slice, under one lock.
    pub fn settle(mut self, spent: &Spent) -> Result<(), PoolPoisoned> {
        self.settled = true;
        let mut state = self.pool.0.lock().map_err(|_| PoolPoisoned)?;
        state.reserved = state.reserved.saturating_sub(self.held);
        let pooled = &mut state.pooled;
        pooled.input = sum(pooled.input, spent.input);
        pooled.output = sum(pooled.output, spent.output);
        pooled.unsplit = sum(pooled.unsplit, spent.unsplit);
        Ok(())
    }
}

impl Drop for Slice {
    fn drop(&mut self) {
        // A slice that holds nothing (no pool cap) charges nothing: "never reported" must not become "zero reported".
        if self.settled || self.held == 0 {
            return;
        }
        if let Ok(mut state) = self.pool.0.lock() {
            state.reserved = state.reserved.saturating_sub(self.held);
            state.pooled.unsplit = sum(state.pooled.unsplit, Some(self.held));
        }
    }
}

fn sum(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0).saturating_add(b.unwrap_or(0))),
    }
}

/// A [`BudgetPolicy`] that asks `inner` about the run's own spend plus a [`SpendPool`]'s: a cap on the run counts what its tools
/// spent. Install it with [`crate::Driver::set_budget`]; the tool adds to the same pool. **If the pool is poisoned the run stops**
/// (`BudgetDecision::Stop`), because what was spent can no longer be known.
pub struct PooledCap<P> {
    inner: P,
    pool: SpendPool,
}

impl<P: BudgetPolicy> PooledCap<P> {
    pub fn new(inner: P, pool: SpendPool) -> Self {
        Self { inner, pool }
    }
}

impl PooledCap<TokenCap> {
    /// A [`TokenCap`] of `cap` over the run's own spend plus the pool, and the cap told to the pool, so a [`crate::SubAgentTool`] over the same pool can
    /// size a child to what is left ([`SpendPool::remaining`]).
    pub fn capped(cap: u64, pool: SpendPool) -> Self {
        let _ = pool.set_cap(cap); // a poisoned pool is reported by the first check, which stops the run
        Self::new(TokenCap::new(cap), pool)
    }
}

impl<P: BudgetPolicy> BudgetPolicy for PooledCap<P> {
    fn check(&mut self, spent: &Spent) -> BudgetDecision {
        let _ = self.pool.publish_own(spent); // a poisoned pool is reported just below
        match self.pool.combined(spent) {
            Ok(all) => self.inner.check(&all),
            Err(e) => BudgetDecision::Stop(e.to_string()),
        }
    }
}

/// What a policy decides at a model-call boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BudgetDecision {
    Continue,
    /// Go on, and emit `Event::BudgetWarning` with this reason.
    Warn(String),
    /// Stop here by the soft-stop path (saved, resumable).
    Stop(String),
}

/// Host-supplied. Evaluated only at model-call boundaries.
pub trait BudgetPolicy {
    fn check(&mut self, spent: &Spent) -> BudgetDecision;
}

/// A cap on input plus output tokens (and any unsplit total). This policy itself does not stop on unknown spend
/// (`Spent::total() == None`); the driver does, once a response reports no usage (`StopReason::UsageUnreported`).
///
/// `Stop` when `total >= cap`; `Warn` when `total >= warn_at` (if set) and below the cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenCap {
    cap: u64,
    warn_at: Option<u64>,
}

impl TokenCap {
    pub fn new(cap: u64) -> Self {
        Self { cap, warn_at: None }
    }

    pub fn warn_at(mut self, tokens: u64) -> Self {
        self.warn_at = Some(tokens);
        self
    }
}

impl BudgetPolicy for TokenCap {
    fn check(&mut self, spent: &Spent) -> BudgetDecision {
        let Some(total) = spent.total() else {
            return BudgetDecision::Continue;
        };
        if total >= self.cap {
            BudgetDecision::Stop(format!("token cap {} reached ({total} used)", self.cap))
        } else if self.warn_at.is_some_and(|w| total >= w) {
            BudgetDecision::Warn(format!("{total} of {} tokens used", self.cap))
        } else {
            BudgetDecision::Continue
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Poison `pool`'s lock the way a panicking tool would: a thread panics while holding it.
    fn poison(pool: &SpendPool) {
        let p = pool.clone();
        let _ = std::thread::spawn(move || {
            let _guard = p.0.lock().unwrap();
            panic!("a tool panicked while holding the pool");
        })
        .join();
    }

    #[test]
    fn a_poisoned_pool_stops_the_run_and_does_not_read_as_zero() {
        let pool = SpendPool::new();
        poison(&pool);
        assert_eq!(pool.spent(), Err(PoolPoisoned));
        assert_eq!(pool.add(&Spent::default()), Err(PoolPoisoned));
        let mut cap = PooledCap::new(crate::TokenCap::new(1_000_000), pool);
        assert!(matches!(
            cap.check(&Spent::default()),
            BudgetDecision::Stop(why) if why.contains("poisoned")
        ));
    }

    #[test]
    fn a_pool_that_was_never_poisoned_does_not_stop_the_run() {
        // The control for the test above: the same cap and spend with a healthy pool.
        let mut cap = PooledCap::new(crate::TokenCap::new(1_000_000), SpendPool::new());
        assert_eq!(cap.check(&Spent::default()), BudgetDecision::Continue);
    }
}
