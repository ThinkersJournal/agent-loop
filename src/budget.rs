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

/// Cumulative tokens. A counter the provider never reported is `None`: unknown, not zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Spent {
    pub input: Option<u64>,
    pub output: Option<u64>,
}

impl Spent {
    /// Input plus output over what is known; `None` only when neither counter was ever reported.
    pub fn total(&self) -> Option<u64> {
        match (self.input, self.output) {
            (None, None) => None,
            (a, b) => Some(a.unwrap_or(0).saturating_add(b.unwrap_or(0))),
        }
    }

    pub(crate) fn add(&mut self, input: Option<u64>, output: Option<u64>) {
        fn plus(t: Option<u64>, n: Option<u64>) -> Option<u64> {
            match (t, n) {
                (t, None) => t,
                (None, n) => n,
                (Some(t), Some(n)) => Some(t.saturating_add(n)),
            }
        }
        self.input = plus(self.input, input);
        self.output = plus(self.output, output);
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

/// A cap on input plus output tokens. Unknown spend (`Spent::total() == None`) never stops a run.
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
