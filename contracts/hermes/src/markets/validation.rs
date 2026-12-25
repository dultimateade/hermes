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

pub struct MarketValidator;

impl MarketValidator {
    /// Validates all parameters required for market creation.
    ///
    /// This function performs comprehensive validation of market creation parameters
    /// to ensure they meet platform requirements and business rules. It checks
    /// question validity, outcome constraints, and duration limits.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    /// * `question` - The prediction question to validate
    /// * `outcomes` - Vector of possible outcomes to validate
    /// * `duration_days` - Market duration in days to validate
    ///
    /// # Returns
    ///
    /// * `Ok(())` - All parameters are valid
    /// * `Err(Error)` - One or more parameters failed validation
    ///
    /// # Errors
    ///
    /// * `Error::InvalidQuestion` - Question is empty or exceeds 500 characters
    /// * `Error::InvalidOutcomes` - Less than 2 outcomes, or empty outcome strings
    /// * `Error::TooManyOutcomes` - More outcomes than [`OutcomeCapManager::get_max_outcomes`]
    ///   allows (default [`DEFAULT_MAX_OUTCOMES_PER_MARKET`])
    /// * `Error::InvalidDuration` - Duration is 0 or exceeds 365 days
    ///
    /// # Validation Rules
    ///
    /// * Question: Must be non-empty and between 1-500 characters
    /// * Outcomes: Must have at least 2 unique, non-empty outcome strings, and no
    ///   more than the admin-configured cap (default [`DEFAULT_MAX_OUTCOMES_PER_MARKET`])
    /// * Duration: Must be between 1-365 days inclusive
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, String, vec};
    /// use crate::markets::MarketValidator;
    ///
    /// let env = Env::default();
    /// let question = String::from_str(&env, "Will it rain tomorrow?");
    /// let outcomes = vec![
    ///     &env,
    ///     String::from_str(&env, "Yes"),
    ///     String::from_str(&env, "No")
    /// ];
    ///
    /// // Valid parameters
    /// assert!(MarketValidator::validate_market_params(
    ///     &env,
    ///     &question,
    ///     &outcomes,
    ///     7 // 1 week duration
    /// ).is_ok());
    ///
    /// // Invalid duration
    /// assert!(MarketValidator::validate_market_params(
    ///     &env,
    ///     &question,
    ///     &outcomes,
    ///     400 // Too long
    /// ).is_err());
    /// ```
    pub fn validate_market_params(
        env: &Env,
        question: &String,
        outcomes: &Vec<String>,
        duration_days: u32,
    ) -> Result<(), Error> {
        Self::validate_unique_outcomes(outcomes)?;
        // Outcome-count enforcement is owned by `OutcomeCapManager` so the cap
        // stays a single admin-configurable parameter instead of a constant
        // duplicated across validators.
        OutcomeCapManager::validate_outcome_count(env, outcomes)?;
        crate::validation::CreationValidator::validate_market_creation(
            env,
            question,
            outcomes,
            &duration_days,
        )
    }

    /// Reject repeated outcome labels before they can make resolution ambiguous.
    pub fn validate_unique_outcomes(outcomes: &Vec<String>) -> Result<(), Error> {
        for (index, outcome) in outcomes.iter().enumerate() {
            if outcomes.iter().skip(index + 1).any(|next| next == outcome) {
                return Err(Error::InvalidOutcomes);
            }
        }

        Ok(())
    }

    /// Validates oracle configuration for market creation.
    ///
    /// This function ensures that the oracle configuration is properly formatted
    /// and contains valid parameters for the specified oracle provider. It delegates
    /// to the oracle configuration's internal validation method.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    /// * `oracle_config` - Oracle configuration to validate
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Oracle configuration is valid
    /// * `Err(Error)` - Oracle configuration is invalid
    ///
    /// # Errors
    ///
    /// * `Error::InvalidThreshold` - Threshold is zero or negative
    /// * `Error::InvalidOracleFeed` - Feed ID is empty
    /// * `Error::InvalidComparison` - Comparison operator is empty
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, String};
    /// use crate::markets::MarketValidator;
    /// use crate::types::{OracleConfig, OracleProvider};
    ///
    /// let env = Env::default();
    /// let oracle_config = OracleConfig::new(
    ///     OracleProvider::pyth(),
    ///     String::from_str(&env, "BTC/USD"),
    ///     50_000_00, // $50,000
    ///     String::from_str(&env, "gt")
    /// );
    ///
    /// assert!(MarketValidator::validate_oracle_config(&env, &oracle_config).is_ok());
    /// ```
    pub fn validate_oracle_config(env: &Env, oracle_config: &OracleConfig) -> Result<(), Error> {
        oracle_config.validate(env)
    }

    /// Validates that a market is in the correct state to accept votes.
    ///
    /// This function checks if a market is still active and accepting votes.
    /// It verifies that the market hasn't expired and hasn't been resolved yet.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    /// * `market` - Market to validate for voting eligibility
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Market is eligible for voting
    /// * `Err(Error)` - Market cannot accept votes
    ///
    /// # Errors
    ///
    /// * `Error::MarketClosed` - Market has expired (current time >= end_time)
    /// * `Error::MarketResolved` - Market has already been resolved
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::Env;
    /// use crate::markets::{MarketValidator, MarketStateManager};
    /// use crate::types::Symbol;
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "test_market");
    /// let market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// // Check if market accepts votes
    /// match MarketValidator::validate_market_for_voting(&env, &market) {
    ///     Ok(()) => println!("Market is open for voting"),
    ///     Err(e) => println!("Cannot vote: {:?}", e),
    /// }
    /// ```
    pub fn validate_market_for_voting(_env: &Env, market: &Market) -> Result<(), Error> {
        let current_time = _env.ledger().timestamp();

        if current_time >= market.end_time {
            return Err(Error::MarketClosed);
        }

        if market.oracle_result.is_some() {
            return Err(Error::MarketResolved);
        }

        Ok(())
    }

    /// Validates that a market is ready for resolution.
    ///
    /// This function checks if a market has expired and has oracle data available
    /// for resolution. It ensures that the market is in the correct state to
    /// determine the winning outcome.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    /// * `market` - Market to validate for resolution eligibility
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Market is ready for resolution
    /// * `Err(Error)` - Market cannot be resolved yet
    ///
    /// # Errors
    ///
    /// * `Error::MarketClosed` - Market hasn't expired yet (current time < end_time)
    /// * `Error::OracleUnavailable` - Oracle result is not available yet
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::Env;
    /// use crate::markets::{MarketValidator, MarketStateManager};
    /// use crate::types::Symbol;
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "expired_market");
    /// let market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// // Check if market can be resolved
    /// match MarketValidator::validate_market_for_resolution(&env, &market) {
    ///     Ok(()) => println!("Market is ready for resolution"),
    ///     Err(e) => println!("Cannot resolve yet: {:?}", e),
    /// }
    /// ```
    pub fn validate_market_for_resolution(_env: &Env, market: &Market) -> Result<(), Error> {
        let current_time = _env.ledger().timestamp();

        if current_time < market.end_time {
            return Err(Error::MarketClosed);
        }

        if market.oracle_result.is_none() {
            return Err(Error::OracleUnavailable);
        }

        Ok(())
    }

    /// Validates that a user-supplied outcome string is a valid choice for a market.
    ///
    /// This function checks the given `outcome` against the list of outcomes
    /// defined at market creation time.  The comparison is exact (byte-for-byte),
    /// so casing and whitespace must match the stored outcome strings precisely.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment (reserved for future use).
    /// * `outcome` - The outcome string supplied by the caller (e.g. `"yes"`,
    ///   `"no"`, `"draw"`).
    /// * `market_outcomes` - The ordered vector of valid outcome strings that
    ///   were recorded when the market was created.
    ///
    /// # Returns
    ///
    /// * `Ok(())` - The outcome is present in `market_outcomes`.
    /// * `Err(Error::InvalidOutcome)` - The outcome is not recognised for this
    ///   market.
    ///
    /// # Errors
    ///
    /// * [`Error::InvalidOutcome`] — Returned when `outcome` does not match any
    ///   entry in `market_outcomes`.  Callers should surface this to the user as
    ///   an invalid selection rather than retrying automatically.
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, String, Vec};
    /// use hermes::markets::MarketValidator;
    ///
    /// let env = Env::default();
    /// let mut valid_outcomes = Vec::new(&env);
    /// valid_outcomes.push_back(String::from_str(&env, "yes"));
    /// valid_outcomes.push_back(String::from_str(&env, "no"));
    ///
    /// // Valid outcome — should succeed.
    /// assert!(MarketValidator::validate_outcome(
    ///     &env,
    ///     &String::from_str(&env, "yes"),
    ///     &valid_outcomes,
    /// ).is_ok());
    ///
    /// // Unrecognised outcome — should fail.
    /// assert!(MarketValidator::validate_outcome(
    ///     &env,
    ///     &String::from_str(&env, "maybe"),
    ///     &valid_outcomes,
    /// ).is_err());
    /// ```
    pub fn validate_outcome(
        _env: &Env,
        outcome: &String,
        market_outcomes: &Vec<String>,
    ) -> Result<(), Error> {
        for valid_outcome in market_outcomes.iter() {
            if *outcome == valid_outcome {
                return Ok(());
            }
        }

        Err(Error::InvalidOutcome)
    }

    /// Validates that a stake amount meets minimum requirements and is positive.
    ///
    /// This function ensures that users provide adequate stake amounts for voting
    /// or disputing. It checks both minimum stake requirements and basic validity
    /// (positive values).
    ///
    /// # Parameters
    ///
    /// * `stake` - The stake amount to validate (in token base units)
    /// * `min_stake` - The minimum required stake amount (in token base units)
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Stake amount is valid
    /// * `Err(Error)` - Stake amount is invalid
    ///
    /// # Errors
    ///
    /// * `Error::InsufficientStake` - Stake is below the minimum required amount
    /// * `Error::InvalidState` - Stake is zero or negative
    ///
    /// # Example
    ///
    /// ```rust
    /// use crate::markets::MarketValidator;
    ///
    /// let min_stake = 1_000_000; // 0.1 XLM (assuming 7 decimal places)
    ///
    /// // Valid stake
    /// assert!(MarketValidator::validate_stake(5_000_000, min_stake).is_ok());
    ///
    /// // Insufficient stake
    /// assert!(MarketValidator::validate_stake(500_000, min_stake).is_err());
    ///
    /// // Invalid stake (negative)
    /// assert!(MarketValidator::validate_stake(-1_000_000, min_stake).is_err());
    ///
    /// // Invalid stake (zero)
    /// assert!(MarketValidator::validate_stake(0, min_stake).is_err());
    /// ```
    pub fn validate_stake(stake: i128, min_stake: i128) -> Result<(), Error> {
        if stake < min_stake {
            return Err(Error::InsufficientStake);
        }

        if stake <= 0 {
            return Err(Error::InvalidState);
        }

        Ok(())
    }

    /// Validates that the market has not yet reached its maximum participant cap.
    ///
    /// When a market is created with an optional `max_participants` limit, this
    /// function enforces that cap before a new vote or bet is recorded.  Markets
    /// without a configured cap always pass this check.
    ///
    /// # Parameters
    ///
    /// * `market` - Immutable reference to the market whose participant count
    ///   should be checked.  The check is performed against `market.votes.len()`
    ///   because every participant casts exactly one vote.
    ///
    /// # Returns
    ///
    /// * `Ok(())` - The market has room for at least one more participant.
    /// * `Err(Error::MaxParticipantsReached)` - The market is at capacity; no
    ///   additional participants are accepted.
    ///
    /// # Errors
    ///
    /// * [`Error::MaxParticipantsReached`] — Returned when `market.votes.len() >= max`.
    ///   Callers should present this to the user as a "market is full" message and
    ///   should not retry; the condition will only resolve if existing participants
    ///   cancel their votes (which is not currently supported).
    ///
    /// # Example
    ///
    /// ```rust
    /// use hermes::markets::MarketValidator;
    /// // markets without a cap always pass:
    /// // assert!(MarketValidator::validate_participant_cap(&uncapped_market).is_ok());
    ///
    /// // markets at capacity return MaxParticipantsReached:
    /// // assert_eq!(
    /// //     MarketValidator::validate_participant_cap(&full_market),
    /// //     Err(Error::MaxParticipantsReached)
    /// // );
    /// ```
    pub fn validate_participant_cap(market: &Market) -> Result<(), Error> {
        if let Some(max) = market.max_participants {
            if market.votes.len() >= max {
                return Err(Error::MaxParticipantsReached);
            }
        }
        Ok(())
    }
}

pub struct MarketReadCache<'a> {
    env: &'a Env,
}

impl<'a> MarketReadCache<'a> {
    /// Creates a new `MarketReadCache` bound to the given Soroban environment.
    ///
    /// The returned cache borrows `env` for its entire lifetime.  All reads and
    /// writes go through `env.storage().instance()`, which is fast but shared
    /// across all keys in the contract instance.  Call `invalidate` after every
    /// persistent write to keep the cache coherent.
    ///
    /// # Parameters
    ///
    /// * `env` - Reference to the Soroban environment.  Must outlive the cache.
    ///
    /// # Returns
    ///
    /// A freshly initialised (empty) `MarketReadCache`.  No storage reads are
    /// performed during construction.
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::Env;
    /// use hermes::markets::MarketReadCache;
    ///
    /// let env = Env::default();
    /// let cache = MarketReadCache::new(&env);
    /// // cache is ready; all lookups miss until a market is populated via `set`.
    /// ```
    pub fn new(env: &'a Env) -> Self {
        Self { env }
    }

    /// Returns the cached Market for market_id if present, or None on miss.
    /// Bumps instance TTL on cache hit.
    /// Never panics - returns None on any storage error.
    pub fn get(&self, market_id: &Symbol) -> Option<Market> {
        let key = DataKey::MarketCache(market_id.clone());
        let result: Option<Market> = self.env.storage().instance().get(&key);
        if result.is_some() {
            // HIT: bump TTL to keep the cache entry alive
            self.env.storage().instance().extend_ttl(MARKET_CACHE_TTL_LEDGERS, MARKET_CACHE_TTL_LEDGERS);
        }
        result
        // NOTE: no unwrap() - get() returns Option, None on miss or type mismatch
    }

    /// Populates the cache for market_id with the given Market.
    /// Always bumps instance TTL after writing.
    pub fn set(&self, market_id: Symbol, market: &Market) {
        let key = DataKey::MarketCache(market_id);
        self.env.storage().instance().set(&key, market);
        self.env.storage().instance().extend_ttl(MARKET_CACHE_TTL_LEDGERS, MARKET_CACHE_TTL_LEDGERS);
        // CACHE: populate after persistent write - never before
    }

    /// Removes the cache entry for market_id.
    /// Called on every write path through MarketStateManager.
    /// Does not bump TTL - invalidation should not extend cache lifetime.
    pub fn invalidate(&self, market_id: &Symbol) {
        let key = DataKey::MarketCache(market_id.clone());
        self.env.storage().instance().remove(&key);
        // CACHE INVALIDATION: remove entirely - do not overwrite with sentinel
        // A subsequent get() will miss and fall through to persistent storage
    }
}


pub struct MarketTestHelpers;

impl MarketTestHelpers {
    /// Creates a standardized test market configuration for testing purposes.
    ///
    /// This function generates a pre-configured market setup with realistic
    /// parameters suitable for testing various market scenarios. It provides
    /// consistent test data across different test cases.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    ///
    /// # Returns
    ///
    /// * `MarketCreationParams` - Pre-configured market parameters including:
    ///   - Test admin address
    ///   - Sample prediction question about BTC price
    ///   - Binary outcomes ("yes", "no")
    ///   - 30-day duration
    ///   - Pyth oracle configuration for BTC/USD
    ///   - Standard creation fee (1 XLM)
    ///
    /// # Test Configuration Details
    ///
    /// - **Question**: "Will BTC go above $25,000 by December 31?"
    /// - **Outcomes**: ["yes", "no"]
    /// - **Duration**: 30 days
    /// - **Oracle**: Pyth BTC/USD feed with $25,000 threshold
    /// - **Fee**: 1,000,000 stroops (1 XLM)
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::Env;
    /// use crate::markets::MarketTestHelpers;
    ///
    /// let env = Env::default();
    /// let test_config = MarketTestHelpers::create_test_market_config(&env);
    ///
    /// println!("Test question: {}", test_config.question);
    /// println!("Duration: {} days", test_config.duration_days);
    /// println!("Oracle provider: {:?}", test_config.oracle_config.provider);
    ///
    /// // Use config for testing market creation
    /// // let market_id = MarketCreator::create_market(...);
    /// ```
    pub fn create_test_market_config(_env: &Env) -> MarketCreationParams {
        MarketCreationParams::new(
            Address::from_str(
                _env,
                "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            ),
            String::from_str(_env, "Will BTC go above $25,000 by December 31?"),
            vec![
                _env,
                String::from_str(_env, "yes"),
                String::from_str(_env, "no"),
            ],
            30,
            OracleConfig::new(
                OracleProvider::pyth(),
                Address::from_str(
                    _env,
                    "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF",
                ),
                String::from_str(_env, "BTC/USD"),
                2_500_000,
                String::from_str(_env, "gt"),
            ),
            1_000_000, // Creation fee: 1 XLM
            None,
        )
    }

    /// Creates a complete test market using the standard test configuration.
    ///
    /// This convenience function combines test configuration generation with
    /// actual market creation, providing a one-step solution for creating
    /// test markets in testing environments.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    ///
    /// # Returns
    ///
    /// * `Ok(Symbol)` - Unique identifier of the created test market
    /// * `Err(Error)` - Market creation failed
    ///
    /// # Errors
    ///
    /// Same as `MarketCreator::create_market`, including:
    /// * `Error::InsufficientBalance` - Test admin lacks creation fee funds
    /// * `Error::InvalidThreshold` / `Error::InvalidOracleFeed` / `Error::InvalidComparison` -
    ///   Oracle configuration issues
    ///
    /// # Prerequisites
    ///
    /// - Contract must be properly initialized
    /// - Token configuration must be set
    /// - Test admin must have sufficient balance for creation fee
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::Env;
    /// use crate::markets::{MarketTestHelpers, MarketStateManager};
    ///
    /// let env = Env::default();
    ///
    /// // Create a test market
    /// let market_id = MarketTestHelpers::create_test_market(&env)
    ///     .expect("Test market creation should succeed");
    ///
    /// // Verify market was created
    /// let market = MarketStateManager::get_market(&env, &market_id)
    ///     .expect("Market should exist");
    ///
    /// println!("Created test market: {}", market_id);
    /// println!("Market question: {}", market.question);
    /// ```
    pub fn create_test_market(_env: &Env) -> Result<Symbol, Error> {
        let config = Self::create_test_market_config(_env);

        MarketCreator::create_market(
            _env,
            config.admin,
            config.question,
            config.outcomes,
            config.duration_days,
            config.oracle_config,
        )
    }

    /// Adds a test vote to an existing market with comprehensive validation.
    ///
    /// This function simulates a complete voting process including validation,
    /// token transfer, and market state updates. It's designed for testing
    /// voting scenarios and market participation flows.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment for blockchain operations
    /// * `market_id` - Unique identifier of the target market
    /// * `user` - Address of the user placing the vote
    /// * `outcome` - The outcome the user is voting for
    /// * `stake` - Amount to stake on this vote (in token base units)
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Vote added successfully
    /// * `Err(Error)` - Vote addition failed
    ///
    /// # Errors
    ///
    /// * `Error::MarketNotFound` - Market doesn't exist
    /// * `Error::MarketClosed` - Market has expired or is not accepting votes
    /// * `Error::InvalidOutcome` - Outcome is not valid for this market
    /// * `Error::InsufficientStake` - Stake is below minimum (0.1 XLM)
    /// * `Error::InsufficientBalance` - User lacks sufficient token balance
    ///
    /// # Process Flow
    ///
    /// 1. Validates market exists and is accepting votes
    /// 2. Validates outcome is valid for the market
    /// 3. Validates stake meets minimum requirements
    /// 4. Transfers tokens from user to contract
    /// 5. Updates market with user's vote and stake
    /// 6. Saves updated market state
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Address, String, Symbol};
    /// use crate::markets::MarketTestHelpers;
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "test_market");
    /// let user = Address::generate(&env);
    /// let outcome = String::from_str(&env, "yes");
    /// let stake = 5_000_000; // 0.5 XLM
    ///
    /// // Add test vote
    /// match MarketTestHelpers::add_test_vote(&env, &market_id, user, outcome, stake) {
    ///     Ok(()) => println!("Test vote added successfully"),
    ///     Err(e) => println!("Vote failed: {:?}", e),
    /// }
    /// ```
    pub fn add_test_vote(
        env: &Env,
        market_id: &Symbol,
        user: Address,
        outcome: String,
        stake: i128,
    ) -> Result<(), Error> {
        let mut market = MarketStateManager::get_market(env, market_id)?;

        MarketValidator::validate_market_for_voting(env, &market)?;
        MarketValidator::validate_outcome(env, &outcome, &market.outcomes)?;
        MarketValidator::validate_stake(stake, 1_000_000)?; // 0.1 XLM minimum

        // Transfer stake
        let token_client = MarketUtils::get_token_client(env)?;
        token_client.transfer(&user, &env.current_contract_address(), &stake);
        // Transfer stake via centralized, guarded utility
        //  VotingUtils::transfer_stake(env, &user, stake)?;

        // Add vote
        MarketStateManager::add_vote(&mut market, user, outcome, stake, None);
        MarketStateManager::update_market(env, market_id, &market);

        Ok(())
    }

    /// Simulates the complete market resolution process for testing purposes.
    ///
    /// This function provides a comprehensive simulation of market resolution,
    /// including oracle result processing, community consensus calculation,
    /// hybrid algorithm application, and final outcome determination. It's
    /// essential for testing resolution logic and payout calculations.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment for blockchain operations
    /// * `market_id` - Unique identifier of the market to resolve
    /// * `oracle_result` - Simulated oracle result for the market
    ///
    /// # Returns
    ///
    /// * `Ok(String)` - Final determined outcome after hybrid resolution
    /// * `Err(Error)` - Resolution simulation failed
    ///
    /// # Errors
    ///
    /// * `Error::MarketNotFound` - Market doesn't exist
    /// * `Error::MarketClosed` - Market hasn't expired yet or is in wrong state
    /// * `Error::OracleUnavailable` - Oracle result processing failed
    ///
    /// # Resolution Process
    ///
    /// 1. Validates market is ready for resolution
    /// 2. Sets the provided oracle result
    /// 3. Calculates community consensus from votes
    /// 4. Applies hybrid resolution algorithm
    /// 5. Sets winning outcome and updates market state
    /// 6. Returns the final determined outcome
    ///
    /// # State Changes
    ///
    /// - Market state transitions to `Resolved`
    /// - `oracle_result` is set
    /// - `winning_outcome` is determined and set
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, String, Symbol};
    /// use crate::markets::MarketTestHelpers;
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "expired_market");
    /// let oracle_result = String::from_str(&env, "yes");
    ///
    /// // Simulate resolution
    /// match MarketTestHelpers::simulate_market_resolution(&env, &market_id, oracle_result) {
    ///     Ok(final_outcome) => {
    ///         println!("Market resolved with outcome: {}", final_outcome);
    ///         // Proceed with payout calculations
    ///     },
    ///     Err(e) => println!("Resolution failed: {:?}", e),
    /// }
    /// ```
    pub fn simulate_market_resolution(
        env: &Env,
        market_id: &Symbol,
        oracle_result: String,
    ) -> Result<String, Error> {
        let mut market = MarketStateManager::get_market(env, market_id)?;

        MarketValidator::validate_market_for_resolution(env, &market)?;

        // Set oracle result
        MarketStateManager::set_oracle_result(&mut market, oracle_result.clone());

        // Calculate community consensus
        let community_consensus = MarketAnalytics::calculate_community_consensus(&market);

        // Determine final result
        let final_result =
            MarketUtils::determine_final_result(env, &oracle_result, &community_consensus);

        // Set winning outcome(s) - convert single outcome to vector
        let winning_outcomes = vec![env, final_result.clone()];
        MarketStateManager::set_winning_outcomes(&mut market, winning_outcomes, None);
        MarketStateManager::update_market(env, market_id, &market);

        Ok(final_result)
    }
}


mod tests {
    use super::*;
    use soroban_sdk::testutils::storage::Persistent as _;
    use soroban_sdk::testutils::{Address as _, EnvTestConfig, Ledger};

    #[test]
    fn test_market_validation() {
        let env = Env::default();
        let contract_id = env.register(crate::Hermes, ());

        env.as_contract(&contract_id, || {
            // Ensure configuration exists in storage for validation
            let cfg = crate::config::ConfigManager::get_development_config(&env);
            crate::config::ConfigManager::store_config(&env, &cfg).unwrap();

            // Test valid market params
            let valid_question = String::from_str(&env, "Test question?");
            let valid_outcomes = vec![
                &env,
                String::from_str(&env, "yes"),
                String::from_str(&env, "no"),
            ];

            assert!(MarketValidator::validate_market_params(
                &env,
                &valid_question,
                &valid_outcomes,
                30
            )
            .is_ok());

            let duplicate_outcomes = vec![
                &env,
                String::from_str(&env, "Yes"),
                String::from_str(&env, "Yes"),
            ];
            assert_eq!(
                MarketValidator::validate_unique_outcomes(&duplicate_outcomes),
                Err(Error::InvalidOutcomes)
            );
            assert_eq!(
                MarketValidator::validate_market_params(
                    &env,
                    &valid_question,
                    &duplicate_outcomes,
                    30
                ),
                Err(Error::InvalidOutcomes)
            );

            // Test invalid question
            let invalid_question = String::from_str(&env, "");
            assert!(MarketValidator::validate_market_params(
                &env,
                &invalid_question,
                &valid_outcomes,
                30
            )
            .is_err());

            // Test invalid outcomes
            let invalid_outcomes = vec![&env, String::from_str(&env, "yes")];
            assert!(MarketValidator::validate_market_params(
                &env,
                &valid_question,
                &invalid_outcomes,
                30
            )
            .is_err());

            // Test invalid duration
            assert!(MarketValidator::validate_market_params(
                &env,
                &valid_question,
                &valid_outcomes,
                0
            )
            .is_err());
            assert!(MarketValidator::validate_market_params(
                &env,
                &valid_question,
                &valid_outcomes,
                400
            )
            .is_err());
        });
    }

    #[test]
    fn test_market_utils() {
        let env = Env::default();

        // Test end time calculation
        let current_time = env.ledger().timestamp();
        let end_time = MarketUtils::calculate_end_time(&env, 30);
        assert_eq!(end_time, current_time + 30 * 24 * 60 * 60);

        // Test payout calculation
        let payout = MarketUtils::calculate_payout(1000, 5000, 10000, 2).unwrap();
        assert_eq!(payout, 1960); // (1000 * 98 / 100) * 10000 / 5000

        // Test payout with zero winning total
        assert!(MarketUtils::calculate_payout(1000, 0, 10000, 2).is_err());
    }

    #[test]
    fn test_market_analytics() {
        let env = Env::default();

        // Create a test market
        let market = Market::new(
            &env,
            Address::generate(&env),
            String::from_str(&env, "Test?"),
            vec![
                &env,
                String::from_str(&env, "yes"),
                String::from_str(&env, "no"),
            ],
            env.ledger().timestamp() + 86400,
            OracleConfig::new(
                OracleProvider::pyth(),
                Address::from_str(
                    &env,
                    "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF",
                ),
                String::from_str(&env, "BTC/USD"),
                2_500_000,
                String::from_str(&env, "gt"),
            ),
            None,
            86400,
            MarketState::Active,
        );

        // Test market stats
        let stats = MarketAnalytics::get_market_stats(&market);
        assert_eq!(stats.total_votes, 0);
        assert_eq!(stats.total_staked, 0);

        // Test community consensus with no votes
        let consensus = MarketAnalytics::calculate_community_consensus(&market);
        assert_eq!(consensus.total_votes, 0);
        assert_eq!(consensus.percentage, 0);
    }

    #[test]
    fn test_get_market_bumps_persistent_ttl_on_cache_miss() {
        let mut env = Env::default();
        env.set_config(EnvTestConfig {
            capture_snapshot_at_drop: false,
        });
        let contract_id = env.register(crate::Hermes, ());
        let admin = Address::generate(&env);

        env.as_contract(&contract_id, || {
            let market = Market::new(
                &env,
                admin,
                String::from_str(&env, "TTL test?"),
                vec![&env, String::from_str(&env, "yes"), String::from_str(&env, "no")],
                env.ledger().timestamp() + 86400,
                OracleConfig::new(
                    OracleProvider::reflector(),
                    Address::from_str(&env, "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF"),
                    String::from_str(&env, "BTC"),
                    2500000,
                    String::from_str(&env, "gt"),
                ),
                None,
                86400,
                MarketState::Active,
            );

            let market_id = Symbol::new(&env, "ttl_test_market");
            env.storage().persistent().set(&market_id, &market);
            env.storage().persistent().extend_ttl(&market_id, MARKET_TTL_LEDGERS, MARKET_TTL_LEDGERS);
            let initial_ttl = env.storage().persistent().get_ttl(&market_id);

            // Advance ledger to consume some TTL
            env.ledger().with_mut(|li| {
                li.sequence_number += 500;
            });
            let depleted_ttl = env.storage().persistent().get_ttl(&market_id);
            assert!(depleted_ttl < initial_ttl);

            // Clear instance cache so get_market falls through to persistent read
            MarketReadCache::new(&env).invalidate(&market_id);

            // get_market cache miss should bump persistent TTL back to full
            let result = MarketStateManager::get_market(&env, &market_id);
            assert!(result.is_ok());
            let refreshed_ttl = env.storage().persistent().get_ttl(&market_id);
            assert_eq!(refreshed_ttl, initial_ttl);
        });
    }

    #[test]
    fn test_get_market_cache_hit_does_not_bump_persistent_ttl() {
        let mut env = Env::default();
        env.set_config(EnvTestConfig {
            capture_snapshot_at_drop: false,
        });
        let contract_id = env.register(crate::Hermes, ());
        let admin = Address::generate(&env);

        env.as_contract(&contract_id, || {
            let market = Market::new(
                &env,
                admin,
                String::from_str(&env, "Cache test?"),
                vec![&env, String::from_str(&env, "yes"), String::from_str(&env, "no")],
                env.ledger().timestamp() + 86400,
                OracleConfig::new(
                    OracleProvider::reflector(),
                    Address::from_str(&env, "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF"),
                    String::from_str(&env, "BTC"),
                    2500000,
                    String::from_str(&env, "gt"),
                ),
                None,
                86400,
                MarketState::Active,
            );

            let market_id = Symbol::new(&env, "cache_test_market");
            env.storage().persistent().set(&market_id, &market);
            env.storage().persistent().extend_ttl(&market_id, MARKET_TTL_LEDGERS, MARKET_TTL_LEDGERS);

            // First read: cache miss → bumps persistent TTL, populates cache
            let _ = MarketStateManager::get_market(&env, &market_id);
            let ttl_after_miss = env.storage().persistent().get_ttl(&market_id);

            env.ledger().with_mut(|li| {
                li.sequence_number += 200;
            });

            // Second read: cache hit → should NOT bump persistent TTL
            let _ = MarketStateManager::get_market(&env, &market_id);
            let ttl_after_hit = env.storage().persistent().get_ttl(&market_id);
            assert_eq!(ttl_after_hit, ttl_after_miss - 200);
        });
    }

    #[test]
    fn test_get_market_ttl_bump_respects_max_ttl() {
        let mut env = Env::default();
        env.set_config(EnvTestConfig {
            capture_snapshot_at_drop: false,
        });
        let contract_id = env.register(crate::Hermes, ());
        let admin = Address::generate(&env);

        env.as_contract(&contract_id, || {
            let market = Market::new(
                &env,
                admin,
                String::from_str(&env, "Max TTL test?"),
                vec![&env, String::from_str(&env, "yes"), String::from_str(&env, "no")],
                env.ledger().timestamp() + 86400,
                OracleConfig::new(
                    OracleProvider::reflector(),
                    Address::from_str(&env, "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF"),
                    String::from_str(&env, "BTC"),
                    2500000,
                    String::from_str(&env, "gt"),
                ),
                None,
                86400,
                MarketState::Active,
            );

            let market_id = Symbol::new(&env, "max_ttl_market");
            let max_ttl = env.storage().max_ttl();
            env.storage().persistent().set(&market_id, &market);
            env.storage().persistent().extend_ttl(&market_id, max_ttl, max_ttl);

            // Clear cache and read
            MarketReadCache::new(&env).invalidate(&market_id);
            let _ = MarketStateManager::get_market(&env, &market_id);

            let effective_ttl = env.storage().persistent().get_ttl(&market_id);
            // TTL should never exceed max_ttl
            assert!(effective_ttl <= max_ttl);
        });
    }

    // ── Issue #031: Stake-weighted quorum tests ──────────────────────────────

    /// Helper that creates a minimal market for quorum tests.
    fn make_quorum_market(env: &Env) -> Market {
        Market::new(
            env,
            Address::generate(env),
            String::from_str(env, "Quorum test market?"),
            vec![
                env,
                String::from_str(env, "yes"),
                String::from_str(env, "no"),
            ],
            env.ledger().timestamp() + 86400,
            OracleConfig::new(
                OracleProvider::pyth(),
                Address::from_str(
                    env,
                    "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF",
                ),
                String::from_str(env, "BTC/USD"),
                2_500_000,
                String::from_str(env, "gt"),
            ),
            None,
            86400,
            MarketState::Active,
        )
    }

    /// A single whale (10 000 stake) should beat nine low-stake voters
    /// (1 stake each) under stake-weighted quorum even though the whale
    /// has fewer addresses on their side (Issue #031).
    #[test]
    fn test_stake_weighted_quorum_whale_beats_crowd() {
        let env = Env::default();
        let mut market = make_quorum_market(&env);

        // One whale votes "yes" with a large stake.
        let whale = Address::generate(&env);
        market.add_vote(whale, String::from_str(&env, "yes"), 10_000);

        // Nine low-stake voters choose "no".
        for _ in 0..9 {
            let voter = Address::generate(&env);
            market.add_vote(voter, String::from_str(&env, "no"), 1);
        }

        let consensus = MarketAnalytics::calculate_community_consensus(&market);

        // "yes" should win because it carries 10 000 / 10 009 ≈ 99.9% of stake.
        assert_eq!(consensus.outcome, String::from_str(&env, "yes"),
            "whale stake should determine the leading outcome");

        // Stake-weighted percentage should be ~99, definitely > 50.
        assert!(
            consensus.percentage > 50,
            "whale's outcome percentage ({}) should be a strong majority",
            consensus.percentage
        );
    }

    /// Under old head-count voting the crowd would win; under stake-weighted
    /// quorum the side with the most total stake wins regardless of addresses.
    #[test]
    fn test_stake_weighted_quorum_equal_stake_different_counts() {
        let env = Env::default();
        let mut market = make_quorum_market(&env);

        // Two voters on "yes" with 500 each → total 1 000.
        for _ in 0..2 {
            let voter = Address::generate(&env);
            market.add_vote(voter, String::from_str(&env, "yes"), 500);
        }

        // Three voters on "no" with 100 each → total 300.
        for _ in 0..3 {
            let voter = Address::generate(&env);
            market.add_vote(voter, String::from_str(&env, "no"), 100);
        }

        let consensus = MarketAnalytics::calculate_community_consensus(&market);

        // "yes" has more total stake (1 000 vs 300) even though fewer addresses.
        assert_eq!(
            consensus.outcome,
            String::from_str(&env, "yes"),
            "outcome with higher total stake should win"
        );

        // percentage should be 1000*100/(1000+300) ≈ 76
        let expected_pct = (1000_i128 * 100) / 1300;
        assert_eq!(consensus.percentage, expected_pct);
    }

    /// With no votes, consensus should be empty and percentage 0.
    #[test]
    fn test_stake_weighted_quorum_empty_market() {
        let env = Env::default();
        let market = make_quorum_market(&env);
        let consensus = MarketAnalytics::calculate_community_consensus(&market);

        assert_eq!(consensus.total_votes, 0);
        assert_eq!(consensus.percentage, 0);
    }

    /// A single voter should get 100% percentage.
    #[test]
    fn test_stake_weighted_quorum_single_voter() {
        let env = Env::default();
        let mut market = make_quorum_market(&env);

        let voter = Address::generate(&env);
        market.add_vote(voter, String::from_str(&env, "yes"), 5_000);

        let consensus = MarketAnalytics::calculate_community_consensus(&market);

        assert_eq!(consensus.outcome, String::from_str(&env, "yes"));
        assert_eq!(consensus.percentage, 100);
        assert_eq!(consensus.total_votes, 1);
    }
}