#![cfg(test)]

//! Integration tests for markets module refactoring
//!
//! Verifies that the split of markets.rs into lifecycle, pricing, liquidity, and validation
//! modules maintains existing behavior and API compatibility.

#[cfg(test)]
mod refactor_tests {
    use crate::markets::{
        MarketCreator, MarketStateManager, MarketAnalytics, MarketUtils, MarketValidator,
        MarketReadCache, MarketTestHelpers, OutcomeCapManager, MarketPauseManager, MarketStateLogic,
        MAX_QUESTION_LENGTH, DEFAULT_MAX_OUTCOMES_PER_MARKET, MIN_OUTCOMES_PER_MARKET,
        MAX_OUTCOMES_PER_MARKET_CEILING,
    };
    use soroban_sdk::{Env, String, Symbol, vec, Address};

    /// Test that all public types are accessible from the markets module
    #[test]
    fn test_markets_module_exports() {
        // This test verifies that the re-exports in mod.rs are correct
        // and all major types from the split modules are publicly accessible

        // Lifecycle exports
        let _creator = MarketCreator {};
        let _state_mgr = MarketStateManager {};
        let _state_logic = MarketStateLogic {};
        let _pause_mgr = MarketPauseManager {};
        let _cap_mgr = OutcomeCapManager {};

        // Pricing exports
        let _utils = MarketUtils {};

        // Liquidity exports
        let _analytics = MarketAnalytics {};

        // Validation exports
        let _validator = MarketValidator {};
        let _helpers = MarketTestHelpers {};

        // Constants are accessible
        assert_eq!(MAX_QUESTION_LENGTH, 500);
        assert_eq!(DEFAULT_MAX_OUTCOMES_PER_MARKET, 10);
        assert_eq!(MIN_OUTCOMES_PER_MARKET, 2);
        assert_eq!(MAX_OUTCOMES_PER_MARKET_CEILING, 20);
    }

    /// Test that MarketValidator can be accessed from the split module
    #[test]
    fn test_validator_public_access() {
        let env = Env::default();
        let question = String::from_str(&env, "Test question?");
        let outcomes = vec![
            &env,
            String::from_str(&env, "yes"),
            String::from_str(&env, "no"),
        ];

        // This should not panic - validates the public API is preserved
        let _result = MarketValidator::validate_market_params(
            &env,
            &question,
            &outcomes,
            30
        );
    }

    /// Test that outcome cap manager constants are accessible
    #[test]
    fn test_outcome_cap_constants() {
        assert!(MIN_OUTCOMES_PER_MARKET >= 2);
        assert!(DEFAULT_MAX_OUTCOMES_PER_MARKET <= MAX_OUTCOMES_PER_MARKET_CEILING);
        assert!(MAX_OUTCOMES_PER_MARKET_CEILING <= 20);
    }

    /// Test that cross-module dependencies work (lifecycle → validation)
    #[test]
    fn test_lifecycle_uses_validation() {
        // MarketValidator and MarketReadCache are imported in lifecycle.rs
        // This test ensures the cross-module imports compile correctly
        let env = Env::default();
        let question = String::from_str(&env, "Will it happen?");
        let outcomes = vec![
            &env,
            String::from_str(&env, "Yes"),
            String::from_str(&env, "No"),
        ];

        // This validates that lifecycle.rs can call validation methods
        let result = MarketValidator::validate_market_params(
            &env,
            &question,
            &outcomes,
            90
        );

        // Should succeed with valid params
        assert!(result.is_ok());
    }
}
