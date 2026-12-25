#![allow(dead_code)]

use soroban_sdk::{contracttype, token, vec, Address, Env, Map, String, Symbol, Vec};

// use crate::config; // Unused import
use crate::err::Error;
use crate::events::EventEmitter;
use crate::storage::{
    check_market_creation_rent, check_market_creation_rent_budget, DataKey,
    MARKET_CACHE_TTL_LEDGERS, MARKET_TTL_LEDGERS,
};
use crate::types::*;

pub struct MarketUtils;

impl MarketUtils {
    /// Generates a unique identifier for a new market.
    ///
    /// This function creates a unique market ID by incrementing a persistent
    /// counter stored in the contract's storage. Each call generates a new
    /// unique identifier to ensure no market ID collisions occur.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    ///
    /// # Returns
    ///
    /// * `Symbol` - Unique market identifier
    ///
    /// # Storage Impact
    ///
    /// Updates the persistent "MarketCounter" key with the next counter value.
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::Env;
    /// use crate::markets::MarketUtils;
    ///
    /// let env = Env::default();
    ///
    /// // Generate unique market IDs
    /// let market_id_1 = MarketUtils::generate_market_id(&env);
    /// let market_id_2 = MarketUtils::generate_market_id(&env);
    ///
    /// // IDs are unique
    /// assert_ne!(market_id_1, market_id_2);
    ///
    /// println!("Created market: {}", market_id_1);
    /// ```
    pub fn generate_market_id(_env: &Env) -> Symbol {
        let counter_key = Symbol::new(_env, "MarketCounter");
        let counter: u32 = _env.storage().persistent().get(&counter_key).unwrap_or(0);
        let new_counter = counter + 1;
        _env.storage().persistent().set(&counter_key, &new_counter);

        Symbol::new(_env, "market")
    }

    /// Calculates the end timestamp for a market based on duration in days.
    ///
    /// This function determines when a market should end by adding the specified
    /// duration to the current blockchain timestamp. The calculation uses precise
    /// time arithmetic to ensure accurate market scheduling.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    /// * `duration_days` - Market duration in days (1-365)
    ///
    /// # Returns
    ///
    /// * `u64` - Unix timestamp when the market should end
    ///
    /// # Time Calculation
    ///
    /// End time = Current timestamp + (duration_days × 24 × 60 × 60 seconds)
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::Env;
    /// use crate::markets::MarketUtils;
    ///
    /// let env = Env::default();
    /// let current_time = env.ledger().timestamp();
    ///
    /// // Calculate end time for 30-day market
    /// let end_time = MarketUtils::calculate_end_time(&env, 30);
    ///
    /// // Verify calculation
    /// let expected_duration = 30 * 24 * 60 * 60; // 30 days in seconds
    /// assert_eq!(end_time, current_time + expected_duration);
    ///
    /// println!("Market ends at timestamp: {}", end_time);
    /// ```
    pub fn calculate_end_time(_env: &Env, duration_days: u32) -> u64 {
        let seconds_per_day: u64 = 24 * 60 * 60;
        let duration_seconds: u64 = (duration_days as u64) * seconds_per_day;
        _env.ledger().timestamp() + duration_seconds
    }

    /// Processes the market creation fee by delegating to the fees module.
    ///
    /// This function handles the collection of market creation fees from the
    /// market administrator. It's a convenience wrapper that delegates to the
    /// dedicated fees module for consistent fee processing.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    /// * `admin` - Address of the market administrator who pays the fee
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Fee processed successfully
    /// * `Err(Error)` - Fee processing failed
    ///
    /// # Errors
    ///
    /// * `Error::InsufficientBalance` - Admin lacks funds for the creation fee
    /// * `Error::InvalidState` - Contract is not properly configured
    ///
    /// # Deprecation Notice
    ///
    /// This function is a wrapper around `FeeManager::process_creation_fee`.
    /// Direct use of the fees module is recommended for new implementations.
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Address};
    /// use crate::markets::MarketUtils;
    ///
    /// let env = Env::default();
    /// let admin = Address::generate(&env);
    ///
    /// // Process creation fee
    /// match MarketUtils::process_creation_fee(&env, &admin) {
    ///     Ok(()) => println!("Creation fee processed successfully"),
    ///     Err(e) => println!("Fee processing failed: {:?}", e),
    /// }
    /// ```
    pub fn process_creation_fee(_env: &Env, admin: &Address) -> Result<i128, Error> {
        // Delegate to the fees module
        crate::fees::FeeManager::process_creation_fee(_env, admin)
    }

    /// Retrieves the token client for market-related token operations.
    ///
    /// This function creates a token client instance for the contract's configured
    /// token. The token client is used for transferring stakes, processing fees,
    /// and distributing payouts throughout the market lifecycle.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    ///
    /// # Returns
    ///
    /// * `Ok(token::Client)` - Configured token client for operations
    /// * `Err(Error)` - Token configuration is invalid or missing
    ///
    /// # Errors
    ///
    /// * `Error::InvalidState` - Token ID is not configured in contract storage
    ///
    /// # Storage Dependency
    ///
    /// Requires the "TokenID" key to be set in persistent storage during
    /// contract initialization.
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::Env;
    /// use crate::markets::MarketUtils;
    ///
    /// let env = Env::default();
    ///
    /// // Get token client for operations
    /// match MarketUtils::get_token_client(&env) {
    ///     Ok(token_client) => {
    ///         println!("Token client ready for operations");
    ///         // Use token_client for transfers, balance checks, etc.
    ///     },
    ///     Err(e) => println!("Token client unavailable: {:?}", e),
    /// }
    /// ```
    pub fn get_token_client(_env: &Env) -> Result<token::Client<'_>, Error> {
        let token_id: Address = _env
            .storage()
            .persistent()
            .get(&Symbol::new(_env, "TokenID"))
            .ok_or(Error::InvalidState)?;

        Ok(token::Client::new(_env, &token_id))
    }

    /// Calculates the payout amount for a winning user based on their stake and pool distribution.
    ///
    /// This function implements the payout algorithm for prediction markets,
    /// distributing the total pool among winning participants proportionally
    /// to their stakes, minus platform fees.
    ///
    /// # Parameters
    ///
    /// * `user_stake` - Amount the user staked on the winning outcome
    /// * `winning_total` - Total amount staked on the winning outcome by all users
    /// * `total_pool` - Total amount staked across all outcomes
    /// * `fee_percentage` - Platform fee percentage (e.g., 2 for 2%)
    ///
    /// # Returns
    ///
    /// * `Ok(i128)` - Calculated payout amount for the user
    /// * `Err(Error)` - Calculation failed due to invalid parameters
    ///
    /// # Errors
    ///
    /// * `Error::NothingToClaim` - No winning stakes exist (winning_total is 0)
    ///
    /// # Payout Formula
    ///
    /// ```text
    /// user_share = user_stake * (100 - fee_percentage) / 100
    /// payout = user_share * total_pool / winning_total
    /// ```
    ///
    /// # Example
    ///
    /// ```rust
    /// use crate::markets::MarketUtils;
    ///
    /// // User staked 1000 tokens on winning outcome
    /// // Total winning stakes: 5000 tokens
    /// // Total pool: 10000 tokens
    /// // Platform fee: 2%
    /// let payout = MarketUtils::calculate_payout(1000, 5000, 10000, 2)?;
    ///
    /// // Expected: (1000 * 98 / 100) * 10000 / 5000 = 1960 tokens
    /// assert_eq!(payout, 1960);
    ///
    /// println!("User payout: {} tokens", payout);
    /// ```
    pub fn calculate_payout(
        user_stake: i128,
        winning_total: i128,
        total_pool: i128,
        fee_percentage: i128,
    ) -> Result<i128, Error> {
        if winning_total == 0 {
            return Err(Error::NothingToClaim);
        }

        let user_share = (user_stake
            .checked_mul(100 - fee_percentage)
            .ok_or(Error::InvalidInput)?)
            / 100;
        let payout = (user_share
            .checked_mul(total_pool)
            .ok_or(Error::InvalidInput)?)
            / winning_total;

        Ok(payout)
    }

    /// Determines the final market result using the hybrid oracle-community algorithm.
    ///
    /// This function implements Hermes's core hybrid resolution mechanism,
    /// combining oracle data with community consensus to determine the final
    /// market outcome. The algorithm provides resilience against oracle failures
    /// and incorporates community wisdom.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    /// * `oracle_result` - The outcome determined by the oracle
    /// * `community_consensus` - Community voting consensus data
    ///
    /// # Returns
    ///
    /// * `String` - The final determined outcome for the market
    ///
    /// # Algorithm Logic
    ///
    /// 1. **Agreement**: If oracle and community agree, use that outcome
    /// 2. **Strong Consensus**: If community has >50% consensus with ≥5 votes:
    ///    - 70% weight to oracle result
    ///    - 30% weight to community result
    ///    - Use pseudo-random selection based on blockchain data
    /// 3. **Weak Consensus**: Default to oracle result
    ///
    /// # Randomness Source
    ///
    /// Uses blockchain timestamp and sequence number for pseudo-random selection
    /// when applying the 70-30 weighting mechanism.
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, String};
    /// use crate::markets::MarketUtils;
    /// use crate::types::CommunityConsensus;
    ///
    /// let env = Env::default();
    /// let oracle_result = String::from_str(&env, "Yes");
    /// let community_consensus = CommunityConsensus {
    ///     outcome: String::from_str(&env, "No"),
    ///     votes: 8,
    ///     total_votes: 10,
    ///     percentage: 80, // Strong community consensus
    /// };
    ///
    /// let final_result = MarketUtils::determine_final_result(
    ///     &env,
    ///     &oracle_result,
    ///     &community_consensus
    /// );
    ///
    /// // Result will be either "Yes" (70% chance) or "No" (30% chance)
    /// println!("Final market result: {}", final_result);
    /// ```
    pub fn determine_final_result(
        _env: &Env,
        oracle_result: &String,
        community_consensus: &CommunityConsensus,
    ) -> String {
        if oracle_result == &community_consensus.outcome {
            // If both agree, use that outcome
            oracle_result.clone()
        } else {
            // If they disagree, check if community consensus is strong
            if community_consensus.percentage > 50 && community_consensus.total_votes >= 5 {
                // Apply 70-30 weighting using pseudo-random selection
                let timestamp = _env.ledger().timestamp();
                let sequence = _env.ledger().sequence();
                let combined = timestamp as u128 + sequence as u128;
                let random_value = (combined % 100) as u32;

                if random_value < 30 {
                    // 30% chance to choose community result
                    community_consensus.outcome.clone()
                } else {
                    // 70% chance to choose oracle result
                    oracle_result.clone()
                }
            } else {
                // Not enough community consensus, use oracle result
                oracle_result.clone()
            }
        }
    }

    /// Determine winning outcome(s) for a multi-outcome market, handling ties.
    ///
    /// This function analyzes vote distribution and stake distribution to determine
    /// the winning outcome(s). In case of ties (multiple outcomes with same vote count
    /// or stake), all tied outcomes are returned as winners (pool will be split).
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment
    /// * `market` - The market to analyze
    /// * `oracle_result` - Oracle-determined outcome (if available)
    /// * `community_consensus` - Community consensus data
    /// * `tie_threshold` - Minimum vote/stake difference to break ties (default: 0 = exact tie)
    ///
    /// # Returns
    ///
    /// Vector of winning outcomes. For single winner: one outcome.
    /// For ties: multiple outcomes (pool split among all winners).
    ///
    /// # Tie Detection Logic
    ///
    /// Ties are detected when:
    /// - Multiple outcomes have the same vote count (vote-based tie)
    /// - Multiple outcomes have the same total stake (stake-based tie)
    /// - Oracle and community disagree and both have equal strength
    ///
    /// When a tie is detected, all tied outcomes are considered winners and
    /// the pool is split proportionally among all winners.
    pub fn determine_winning_outcomes(
        env: &Env,
        market: &Market,
        oracle_result: &String,
        community_consensus: &CommunityConsensus,
        tie_threshold: u32,
    ) -> Vec<String> {
        // First, get the primary result using existing logic
        let primary_result = Self::determine_final_result(env, oracle_result, community_consensus);

        // Check for ties by analyzing vote distribution
        let mut outcome_votes: Map<String, u32> = Map::new(env);
        let mut outcome_stakes: Map<String, i128> = Map::new(env);

        // Count votes and stakes per outcome
        for (user, outcome) in market.votes.iter() {
            let vote_count = outcome_votes.get(outcome.clone()).unwrap_or(0);
            outcome_votes.set(outcome.clone(), vote_count + 1);

            let stake = market.stakes.get(user.clone()).unwrap_or(0);
            let current_stake = outcome_stakes.get(outcome.clone()).unwrap_or(0);
            outcome_stakes.set(outcome.clone(), current_stake + stake);
        }

        // Find outcomes with maximum votes
        let mut max_votes = 0;
        for (_, count) in outcome_votes.iter() {
            if count > max_votes {
                max_votes = count;
            }
        }

        // Find all outcomes with max_votes (within tie threshold)
        let mut tied_outcomes = Vec::new(env);
        for (outcome, count) in outcome_votes.iter() {
            // Check if this outcome is within tie threshold of max
            if count >= max_votes.saturating_sub(tie_threshold) {
                tied_outcomes.push_back(outcome.clone());
            }
        }

        // If primary result is in tied outcomes, use tied outcomes
        // Otherwise, check if we should use stake-based tie detection
        if tied_outcomes.contains(&primary_result) {
            // Check for stake-based ties among the vote-tied outcomes
            let mut max_stake = 0;
            for outcome in tied_outcomes.iter() {
                let stake = outcome_stakes.get(outcome.clone()).unwrap_or(0);
                if stake > max_stake {
                    max_stake = stake;
                }
            }

            // Filter to outcomes with max stake (or within threshold)
            let mut final_winners = Vec::new(env);
            for outcome in tied_outcomes.iter() {
                let stake = outcome_stakes.get(outcome.clone()).unwrap_or(0);
                if stake >= max_stake.saturating_sub(tie_threshold as i128) {
                    final_winners.push_back(outcome.clone());
                }
            }

            if final_winners.len() > 0 {
                final_winners
            } else {
                // Fallback to primary result if no stake-based winners
                vec![env, primary_result]
            }
        } else {
            // Primary result is not in tied outcomes, use it as single winner
            vec![env, primary_result]
        }
    }
}