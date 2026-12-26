//! Bound dedicated provider point calls after cached identity eligibility.
//! This model does not issue COM calls, read text, or grant input authority.

const MAX_LIVE_POINT_CALLS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PointPlan {
    MissingIdentity,
    NoCall,
    CallProvider,
    BudgetExhausted,
}

#[derive(Default)]
pub(super) struct PointBudget {
    pub(super) calls: usize,
    pub(super) missing_id: usize,
}

impl PointBudget {
    pub(super) fn plan(&mut self, has_runtime_id: bool, needs_live_point: bool) -> PointPlan {
        if !has_runtime_id {
            self.missing_id += 1;
            return PointPlan::MissingIdentity;
        }
        if !needs_live_point {
            return PointPlan::NoCall;
        }
        if self.calls == MAX_LIVE_POINT_CALLS {
            return PointPlan::BudgetExhausted;
        }
        self.calls += 1;
        PointPlan::CallProvider
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fifty_missing_identity_rows_spend_zero_calls_and_do_not_starve_later_targets() {
        let mut budget = PointBudget::default();
        for _ in 0..50 {
            assert_eq!(budget.plan(false, true), PointPlan::MissingIdentity);
        }
        assert_eq!(budget.calls, 0);
        assert_eq!(budget.missing_id, 50);
        for _ in 0..50 {
            assert_eq!(budget.plan(true, true), PointPlan::CallProvider);
        }
        assert_eq!(budget.calls, 50);
    }

    #[test]
    fn ready_points_and_read_only_regions_never_spend_the_live_provider_budget() {
        let mut budget = PointBudget::default();
        for _ in 0..100 {
            assert_eq!(budget.plan(true, false), PointPlan::NoCall);
        }
        assert_eq!(budget.calls, 0);
        for _ in 0..64 {
            assert_eq!(budget.plan(true, true), PointPlan::CallProvider);
        }
        assert_eq!(budget.plan(true, true), PointPlan::BudgetExhausted);
        assert_eq!(budget.plan(false, true), PointPlan::MissingIdentity);
        assert_eq!(budget.plan(true, false), PointPlan::NoCall);
        assert_eq!(budget.calls, 64);
    }
}
