//! Integration tests for fee analytics functionality.
//!
//! This test suite verifies that `get_fee_analytics` returns actual stored
//! fee data instead of placeholder values. The key regression test demonstrates:
//!
//! 1. When fees are collected and stored, analytics reflect the real totals
//! 2. When no fees are collected, analytics correctly return zero
//! 3. Fee distribution is accurately tracked
//! 4. Different timeframes query the same underlying accumulated fees

use hermes::market_analytics::{MarketAnalyticsManager, TimeFrame};
use soroban_sdk::{Env, Symbol, String};

mod tests {
    use super::*;

    /// Regression test: Verify that fee analytics reads from stored data, not placeholders.
    ///
    /// **Before fix**: This test would FAIL because get_fee_analytics returns
    /// hardcoded zeros regardless of stored fee data.
    ///
    /// **After fix**: This test PASSES, confirming that stored fees are correctly
    /// retrieved and returned in the analytics.
    #[test]
    fn test_fee_analytics_reads_stored_fees_regression() {
        let env = Env::default();
        let market_id = Symbol::new(&env, "market_1");

        // Store accumulated fees in the contract's persistent storage
        let fees_key = Symbol::new(&env, "tot_fees");
        let stored_fees: i128 = 123_456_789; // 123.456789 stroops

        env.storage().persistent().set(&fees_key, &stored_fees);

        // Query fee analytics for any timeframe
        let analytics = MarketAnalyticsManager::get_fee_analytics(&env, TimeFrame::Month)
            .expect("fee analytics should succeed");

        // ASSERTION 1: total_fees_collected must reflect the stored value
        assert_eq!(
            analytics.total_fees_collected, stored_fees,
            "total_fees_collected must read from storage, not return placeholder"
        );

        // ASSERTION 2: platform_fees should equal total (primary fee category)
        assert_eq!(
            analytics.platform_fees, stored_fees,
            "platform_fees must reflect total stored fees"
        );

        // ASSERTION 3: revenue_trends must include the total
        assert!(
            analytics.revenue_trends.len() > 0,
            "revenue_trends must not be empty when fees exist"
        );

        if analytics.revenue_trends.len() > 0 {
            assert_eq!(
                analytics.revenue_trends.get(0).unwrap(),
                stored_fees,
                "first revenue trend entry must equal total_fees_collected"
            );
        }
    }

    /// Boundary test: Verify that zero fees are correctly represented.
    ///
    /// When no fees have been collected, the system should return valid analytics
    /// with zero values, not undefined behavior or panics.
    #[test]
    fn test_fee_analytics_zero_fees_case() {
        let env = Env::default();

        // Don't store any fees; ensure storage is empty
        let fees_key = Symbol::new(&env, "tot_fees");
        if env.storage().persistent().has(&fees_key) {
            env.storage().persistent().remove(&fees_key);
        }

        // Query fee analytics
        let analytics = MarketAnalyticsManager::get_fee_analytics(&env, TimeFrame::Hour)
            .expect("fee analytics should succeed for zero fees");

        // ASSERTION 1: total_fees_collected must be zero, not a placeholder
        assert_eq!(
            analytics.total_fees_collected, 0,
            "total_fees_collected must be 0 when no fees stored"
        );

        // ASSERTION 2: All subcategories must be zero
        assert_eq!(analytics.platform_fees, 0, "platform_fees must be 0");
        assert_eq!(analytics.dispute_fees, 0, "dispute_fees must be 0");
        assert_eq!(analytics.creation_fees, 0, "creation_fees must be 0");

        // ASSERTION 3: Fee optimization score should reflect zero state
        assert_eq!(
            analytics.fee_optimization_score, 0,
            "optimization score should be 0 when no fees collected"
        );
    }

    /// Boundary test: Verify large fee amounts are handled correctly.
    ///
    /// Tests that the i128 value is not corrupted or truncated during retrieval.
    #[test]
    fn test_fee_analytics_large_fee_amount() {
        let env = Env::default();

        // Store maximum-scale fee amount (close to i128::MAX / 2 for safety)
        let fees_key = Symbol::new(&env, "tot_fees");
        let large_fees: i128 = 9_223_372_036_854_775_000i128; // Near i128::MAX

        env.storage().persistent().set(&fees_key, &large_fees);

        let analytics = MarketAnalyticsManager::get_fee_analytics(&env, TimeFrame::AllTime)
            .expect("fee analytics should handle large amounts");

        // ASSERTION 1: Value must be preserved exactly
        assert_eq!(
            analytics.total_fees_collected, large_fees,
            "large fee amounts must not overflow or truncate"
        );

        // ASSERTION 2: Distribution sum must match total
        let distribution_sum = analytics.platform_fees + analytics.dispute_fees + analytics.creation_fees;
        assert_eq!(
            distribution_sum, large_fees,
            "fee distribution must sum to total"
        );
    }

    /// Boundary test: Verify different timeframes return the same underlying data.
    ///
    /// Currently, timeframe is not used for filtering, so all queries should
    /// return the same total. This validates the contract's future-proofing.
    #[test]
    fn test_fee_analytics_timeframe_consistency() {
        let env = Env::default();

        let fees_key = Symbol::new(&env, "tot_fees");
        let test_fees: i128 = 50_000_000;
        env.storage().persistent().set(&fees_key, &test_fees);

        // Query different timeframes
        let hour = MarketAnalyticsManager::get_fee_analytics(&env, TimeFrame::Hour)
            .expect("hour analytics should succeed");
        let day = MarketAnalyticsManager::get_fee_analytics(&env, TimeFrame::Day)
            .expect("day analytics should succeed");
        let month = MarketAnalyticsManager::get_fee_analytics(&env, TimeFrame::Month)
            .expect("month analytics should succeed");
        let all_time = MarketAnalyticsManager::get_fee_analytics(&env, TimeFrame::AllTime)
            .expect("all_time analytics should succeed");

        // All timeframes should return the same total (until filtering is implemented)
        assert_eq!(
            hour.total_fees_collected, test_fees,
            "hour timeframe should return stored total"
        );
        assert_eq!(
            day.total_fees_collected, test_fees,
            "day timeframe should return stored total"
        );
        assert_eq!(
            month.total_fees_collected, test_fees,
            "month timeframe should return stored total"
        );
        assert_eq!(
            all_time.total_fees_collected, test_fees,
            "all_time timeframe should return stored total"
        );
    }

    /// Success path: Verify fee collection rate and optimization score are set appropriately.
    ///
    /// Tests that derived metrics reflect the presence/absence of collected fees.
    #[test]
    fn test_fee_analytics_derived_metrics() {
        let env = Env::default();
        let fees_key = Symbol::new(&env, "tot_fees");

        // Case 1: With fees collected
        let test_fees: i128 = 10_000_000;
        env.storage().persistent().set(&fees_key, &test_fees);

        let analytics_with_fees = MarketAnalyticsManager::get_fee_analytics(&env, TimeFrame::Week)
            .expect("analytics with fees should succeed");

        assert!(
            analytics_with_fees.fee_collection_rate > 0,
            "fee_collection_rate should be > 0 when fees collected"
        );
        assert!(
            analytics_with_fees.fee_optimization_score > 0,
            "fee_optimization_score should be > 0 when fees collected"
        );

        // Case 2: Without fees
        env.storage().persistent().remove(&fees_key);

        let analytics_no_fees = MarketAnalyticsManager::get_fee_analytics(&env, TimeFrame::Week)
            .expect("analytics with no fees should succeed");

        assert_eq!(
            analytics_no_fees.fee_collection_rate, 0,
            "fee_collection_rate should be 0 when no fees collected"
        );
        assert_eq!(
            analytics_no_fees.fee_optimization_score, 0,
            "fee_optimization_score should be 0 when no fees collected"
        );
    }

    /// Boundary test: Verify fee distribution map is properly populated.
    ///
    /// The fee_distribution map must have entries for each category and must
    /// not contain NaN or undefined values.
    #[test]
    fn test_fee_analytics_distribution_map_structure() {
        let env = Env::default();
        let fees_key = Symbol::new(&env, "tot_fees");

        env.storage().persistent().set(&fees_key, &42_000_000i128);

        let analytics = MarketAnalyticsManager::get_fee_analytics(&env, TimeFrame::Day)
            .expect("fee analytics should succeed");

        // Check that the distribution map is properly formed
        assert!(
            analytics.fee_distribution.len() > 0,
            "fee_distribution map must have entries"
        );

        // All mapped fee categories should be non-negative
        for (_key, value) in analytics.fee_distribution.iter() {
            assert!(
                value >= 0,
                "all fee distribution values must be >= 0"
            );
        }

        // Platform fees should be the primary entry
        let platform_entry = analytics.fee_distribution.get(String::from_str(&env, "platform"));
        assert_eq!(
            platform_entry,
            Some(analytics.total_fees_collected),
            "platform entry must equal total_fees_collected"
        );
    }
}
