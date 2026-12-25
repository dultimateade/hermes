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

// Import from sibling modules
use super::validation::{MarketValidator, MarketReadCache};
use super::pricing::MarketUtils;

pub struct MarketCreator;

impl MarketCreator {
    /// Creates a new prediction market with comprehensive configuration options.
    ///
    /// This is the primary market creation function that supports all oracle types
    /// and validates all input parameters before creating the market. The function
    /// automatically generates a unique market ID, processes creation fees, and
    /// stores the market in persistent storage.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment for blockchain operations
    /// * `admin` - Address of the market administrator (must have sufficient balance for fees)
    /// * `question` - The prediction question (1-500 characters, cannot be empty)
    /// * `outcomes` - Vector of possible outcomes (minimum 2, maximum
    ///   [`OutcomeCapManager::get_max_outcomes`], default [`DEFAULT_MAX_OUTCOMES_PER_MARKET`])
    /// * `duration_days` - Market duration in days (1-365 days)
    /// * `oracle_config` - Oracle configuration specifying data source and resolution criteria
    ///
    /// # Returns
    ///
    /// * `Ok(Symbol)` - Unique market identifier for the created market
    /// * `Err(Error)` - Creation failed due to validation or processing errors
    ///
    /// # Errors
    ///
    /// * `Error::InvalidQuestion` - Question is empty or exceeds character limits
    /// * `Error::InvalidOutcomes` - Less than 2 outcomes or empty outcome strings
    /// * `Error::InvalidDuration` - Duration is 0 or exceeds 365 days
    /// * `Error::InsufficientBalance` - Admin lacks funds for creation fee
    /// * `Error::InvalidThreshold` - Oracle threshold is zero or negative
    /// * `Error::InvalidOracleFeed` - Oracle feed ID is empty
    /// * `Error::InvalidComparison` - Oracle comparison operator is empty
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Address, String, vec};
    /// use crate::markets::MarketCreator;
    /// use crate::types::{OracleConfig, OracleProvider};
    ///
    /// let env = Env::default();
    /// let admin = Address::generate(&env);
    /// let question = String::from_str(&env, "Will Bitcoin reach $100,000 by end of 2024?");
    /// let outcomes = vec![
    ///     &env,
    ///     String::from_str(&env, "Yes"),
    ///     String::from_str(&env, "No")
    /// ];
    /// let oracle_config = OracleConfig::new(
    ///     OracleProvider::pyth(),
    ///     String::from_str(&env, "BTC/USD"),
    ///     100_000_00, // $100,000 with 2 decimal places
    ///     String::from_str(&env, "gte")
    /// );
    ///
    /// let market_id = MarketCreator::create_market(
    ///     &env,
    ///     admin,
    ///     question,
    ///     outcomes,
    ///     90, // 90 days duration
    ///     oracle_config
    /// ).expect("Market creation should succeed");
    /// ```
    pub fn create_market(
        env: &Env,
        admin: Address,
        question: String,
        outcomes: Vec<String>,
        duration_days: u32,
        oracle_config: OracleConfig,
    ) -> Result<Symbol, Error> {
        // Validate market parameters
        MarketValidator::validate_market_params(env, &question, &outcomes, duration_days)?;

        // Validate oracle configuration
        MarketValidator::validate_oracle_config(env, &oracle_config)?;

        // Generate unique market ID
        let market_id = MarketUtils::generate_market_id(env);

        // Calculate end time
        let end_time = MarketUtils::calculate_end_time(env, duration_days);

        // Create market instance
        let market = Market::new(
            env,
            admin.clone(),
            question,
            outcomes,
            end_time,
            oracle_config,
            None,  // fallback_oracle_config
            86400, // resolution_timeout (1 day)
            MarketState::Active,
        );

        // Process market creation fee
        // Market creator flow does not have the generated market id yet in this helper path.
        // Use the generated id after creation in higher-level flows when event metadata is required.
       let _ = MarketUtils::process_creation_fee(env, &admin)?;

        // Pre-flight checks: ensure sufficient storage rent budget.
        // The single-key check guards the market record itself; the aggregate
        // check additionally covers every persistent entry a full creation
        // flow writes, so a caller cannot get partway through and strand a
        // market record whose companion entries could not be given a TTL.
        check_market_creation_rent(env)?;
        check_market_creation_rent_budget(env)?;

        // Store market
        env.storage().persistent().set(&market_id, &market);
        env.storage().persistent().extend_ttl(&market_id, MARKET_TTL_LEDGERS, MARKET_TTL_LEDGERS);

        // CACHE INVALIDATION: ensure cache is empty for new market
        MarketReadCache::new(env).invalidate(&market_id);

        // Emit structured market created event with schema registry
        EventEmitter::emit_market_created(env, &market_id, &question, &outcomes, &admin, end_time);

        Ok(market_id)
    }

    /// Create a market with Reflector oracle

    /// Creates a prediction market using Reflector oracle as the data source.
    ///
    /// Reflector oracle provides real-time price feeds for various cryptocurrency
    /// and traditional assets. This convenience method automatically configures
    /// the oracle settings and delegates to the main create_market function.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    /// * `admin` - Address of the market administrator
    /// * `question` - The prediction question (1-500 characters)
    /// * `outcomes` - Vector of possible outcomes (minimum 2, maximum
    ///   [`OutcomeCapManager::get_max_outcomes`], default [`DEFAULT_MAX_OUTCOMES_PER_MARKET`])
    /// * `duration_days` - Market duration in days (1-365 days)
    /// * `asset_symbol` - Reflector asset symbol (e.g., "BTC", "ETH", "XLM")
    /// * `threshold` - Price threshold for comparison (in asset's base units)
    /// * `comparison` - Comparison operator ("gt", "gte", "lt", "lte", "eq")
    ///
    /// # Returns
    ///
    /// * `Ok(Symbol)` - Unique market identifier for the created market
    /// * `Err(Error)` - Creation failed due to validation or processing errors
    ///
    /// # Errors
    ///
    /// Same as `create_market`.
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Address, String, vec};
    /// use crate::markets::MarketCreator;
    ///
    /// let env = Env::default();
    /// let admin = Address::generate(&env);
    /// let question = String::from_str(&env, "Will XLM price exceed $1.00 this month?");
    /// let outcomes = vec![
    ///     &env,
    ///     String::from_str(&env, "Yes"),
    ///     String::from_str(&env, "No")
    /// ];
    ///
    /// let market_id = MarketCreator::create_reflector_market(
    ///     &env,
    ///     admin,
    ///     question,
    ///     outcomes,
    ///     30, // 30 days
    ///     String::from_str(&env, "XLM"),
    ///     1_00, // $1.00 with 2 decimal places
    ///     String::from_str(&env, "gt")
    /// ).expect("Reflector market creation should succeed");
    /// ```
    pub fn create_reflector_market(
        _env: &Env,
        admin: Address,
        oracle_address: Address,
        question: String,
        outcomes: Vec<String>,
        duration_days: u32,
        asset_symbol: String,
        threshold: i128,
        comparison: String,
    ) -> Result<Symbol, Error> {
        let oracle_config = OracleConfig {
            provider: OracleProvider::reflector(),
            oracle_address,
            feed_id: asset_symbol,
            threshold,
            comparison,
        };

        Self::create_market(
            _env,
            admin,
            question,
            outcomes,
            duration_days,
            oracle_config,
        )
    }

    /// Creates a prediction market using Pyth Network oracle as the data source.
    ///
    /// Pyth Network provides high-frequency, high-fidelity market data from
    /// professional trading firms and exchanges. This method configures a market
    /// to use Pyth's price feeds for automated resolution.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    /// * `admin` - Address of the market administrator
    /// * `question` - The prediction question (1-500 characters)
    /// * `outcomes` - Vector of possible outcomes (minimum 2, maximum
    ///   [`OutcomeCapManager::get_max_outcomes`], default [`DEFAULT_MAX_OUTCOMES_PER_MARKET`])
    /// * `duration_days` - Market duration in days (1-365 days)
    /// * `feed_id` - Pyth price feed identifier (e.g., "BTC/USD", "ETH/USD")
    /// * `threshold` - Price threshold for comparison (in feed's base units)
    /// * `comparison` - Comparison operator ("gt", "gte", "lt", "lte", "eq")
    ///
    /// # Returns
    ///
    /// * `Ok(Symbol)` - Unique market identifier for the created market
    /// * `Err(Error)` - Creation failed due to validation or processing errors
    ///
    /// # Errors
    ///
    /// Same as `create_market`.
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Address, String, vec};
    /// use crate::markets::MarketCreator;
    ///
    /// let env = Env::default();
    /// let admin = Address::generate(&env);
    /// let question = String::from_str(&env, "Will ETH break $5,000 before year end?");
    /// let outcomes = vec![
    ///     &env,
    ///     String::from_str(&env, "Yes"),
    ///     String::from_str(&env, "No")
    /// ];
    ///
    /// let market_id = MarketCreator::create_pyth_market(
    ///     &env,
    ///     admin,
    ///     question,
    ///     outcomes,
    ///     60, // 60 days
    ///     String::from_str(&env, "ETH/USD"),
    ///     5_000_00, // $5,000 with 2 decimal places
    ///     String::from_str(&env, "gte")
    /// ).expect("Pyth market creation should succeed");
    /// ```
    pub fn create_pyth_market(
        _env: &Env,
        admin: Address,
        oracle_address: Address,
        question: String,
        outcomes: Vec<String>,
        duration_days: u32,
        feed_id: String,
        threshold: i128,
        comparison: String,
    ) -> Result<Symbol, Error> {
        let oracle_config = OracleConfig {
            provider: OracleProvider::pyth(),
            oracle_address,
            feed_id,
            threshold,
            comparison,
        };

        Self::create_market(
            _env,
            admin,
            question,
            outcomes,
            duration_days,
            oracle_config,
        )
    }

    /// Creates a prediction market using Reflector oracle for specific asset types.
    ///
    /// This is a specialized version of `create_reflector_market` that provides
    /// additional validation and configuration for specific asset classes. It's
    /// particularly useful for markets focused on specific cryptocurrency or
    /// commodity price predictions.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    /// * `admin` - Address of the market administrator
    /// * `question` - The prediction question (1-500 characters)
    /// * `outcomes` - Vector of possible outcomes (minimum 2, maximum
    ///   [`OutcomeCapManager::get_max_outcomes`], default [`DEFAULT_MAX_OUTCOMES_PER_MARKET`])
    /// * `duration_days` - Market duration in days (1-365 days)
    /// * `asset_symbol` - Specific asset symbol (e.g., "BTC", "ETH", "GOLD")
    /// * `threshold` - Price threshold for comparison (in asset's base units)
    /// * `comparison` - Comparison operator ("gt", "gte", "lt", "lte", "eq")
    ///
    /// # Returns
    ///
    /// * `Ok(Symbol)` - Unique market identifier for the created market
    /// * `Err(Error)` - Creation failed due to validation or processing errors
    ///
    /// # Errors
    ///
    /// Same as `create_reflector_market`
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Address, String, vec};
    /// use crate::markets::MarketCreator;
    ///
    /// let env = Env::default();
    /// let admin = Address::generate(&env);
    /// let question = String::from_str(&env, "Will Bitcoin dominance exceed 50% this quarter?");
    /// let outcomes = vec![
    ///     &env,
    ///     String::from_str(&env, "Yes"),
    ///     String::from_str(&env, "No")
    /// ];
    ///
    /// let market_id = MarketCreator::create_reflector_asset_market(
    ///     &env,
    ///     admin,
    ///     question,
    ///     outcomes,
    ///     90, // 90 days
    ///     String::from_str(&env, "BTC"),
    ///     50_00, // 50% with 2 decimal places
    ///     String::from_str(&env, "gt")
    /// ).expect("Asset market creation should succeed");
    /// ```
    pub fn create_reflector_asset_market(
        _env: &Env,
        admin: Address,
        oracle_address: Address,
        question: String,
        outcomes: Vec<String>,
        duration_days: u32,
        asset_symbol: String,
        threshold: i128,
        comparison: String,
    ) -> Result<Symbol, Error> {
        Self::create_reflector_market(
            _env,
            admin,
            oracle_address,
            question,
            outcomes,
            duration_days,
            asset_symbol,
            threshold,
            comparison,
        )
    }
}

// ===== MARKET VALIDATION =====

/// Market validation utilities for ensuring data integrity and business rules.
///
/// This struct provides comprehensive validation functions for market creation,
/// voting operations, and state transitions. All validation functions follow
/// strict business rules to maintain platform integrity and user experience.
// ===== OUTCOME COUNT LIMITS =====

/// Default cap on the number of outcomes a market may declare.
///
/// This is the value the contract used to hard-code. It is now only the
/// fallback used until governance calls
/// [`OutcomeCapManager::set_max_outcomes`], so the effective cap can move
/// without a contract upgrade.
pub const DEFAULT_MAX_OUTCOMES_PER_MARKET: u32 = 10;

/// Smallest cap an admin may configure.
///
/// A market needs at least two mutually exclusive outcomes for resolution and
/// payout accounting to mean anything, so the cap can never go below two.
pub const MIN_OUTCOMES_PER_MARKET: u32 = 2;

/// Largest cap an admin may configure.
///
/// Resolution, disputed resolution and claiming all iterate the outcome list
/// (`resolve_market`, `resolve_market_multiple`, `claim_winnings`). Bounding
/// the configured cap keeps a single resolution inside the ledger's
/// instruction budget and keeps the per-market record small, so a mistyped
/// (or compromised) admin key cannot create markets that are too expensive to
/// resolve.
pub const MAX_OUTCOMES_PER_MARKET_CEILING: u32 = 20;

/// Manages the runtime-configurable cap on outcomes per market.
///
/// The cap replaces the previously hard-coded `10` with a value stored in
/// persistent storage under [`DataKey::MaxOutcomesPerMarket`], so governance
/// can raise or lower it without redeploying the contract.
pub struct OutcomeCapManager;

impl OutcomeCapManager {
    /// Returns the configured maximum number of outcomes per market.
    ///
    /// Falls back to [`DEFAULT_MAX_OUTCOMES_PER_MARKET`] when the admin has
    /// never configured a cap, so existing behaviour is unchanged.
    pub fn get_max_outcomes(env: &Env) -> u32 {
        env.storage()
            .persistent()
            .get::<DataKey, u32>(&DataKey::MaxOutcomesPerMarket)
            .unwrap_or(DEFAULT_MAX_OUTCOMES_PER_MARKET)
    }

    /// Stores a new cap on outcomes per market (admin only).
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment
    /// * `caller` - The admin address; must authorize the call
    /// * `max_outcomes` - The new cap, between [`MIN_OUTCOMES_PER_MARKET`] and
    ///   [`MAX_OUTCOMES_PER_MARKET_CEILING`] inclusive
    ///
    /// # Errors
    ///
    /// * [`Error::Unauthorized`] - `caller` is not the stored primary admin
    /// * [`Error::InvalidInput`] - `max_outcomes` is outside the allowed range
    ///
    /// # Effects
    ///
    /// The cap applies to markets created after the call. Markets that already
    /// exist keep their outcomes: lowering the cap must never invalidate a live
    /// market, otherwise its bets could never be resolved.
    pub fn set_max_outcomes(env: &Env, caller: &Address, max_outcomes: u32) -> Result<(), Error> {
        // Admin authorization is enforced by the `set_max_outcomes_per_market`
        // entrypoint; requiring auth here as well keeps the manager safe if it
        // is ever called from another path.
        caller.require_auth();

        if max_outcomes < MIN_OUTCOMES_PER_MARKET || max_outcomes > MAX_OUTCOMES_PER_MARKET_CEILING {
            return Err(Error::InvalidInput);
        }

        let key = DataKey::MaxOutcomesPerMarket;
        env.storage().persistent().set(&key, &max_outcomes);
        env.storage()
            .persistent()
            .extend_ttl(&key, MARKET_TTL_LEDGERS, MARKET_TTL_LEDGERS);

        EventEmitter::emit_max_outcomes_per_market_set(env, caller, max_outcomes);

        Ok(())
    }

    /// Rejects an outcome list that violates the configured cap.
    ///
    /// # Errors
    ///
    /// * [`Error::InvalidOutcomes`] - fewer than [`MIN_OUTCOMES_PER_MARKET`] outcomes
    /// * [`Error::TooManyOutcomes`] - more than [`OutcomeCapManager::get_max_outcomes`] outcomes
    pub fn validate_outcome_count(env: &Env, outcomes: &Vec<String>) -> Result<(), Error> {
        let count = outcomes.len();

        if count < MIN_OUTCOMES_PER_MARKET {
            return Err(Error::InvalidOutcomes);
        }
        if count > Self::get_max_outcomes(env) {
            return Err(Error::TooManyOutcomes);
        }

        Ok(())
    }
}

pub struct MarketStateManager;

impl MarketStateManager {
    /// Creates a `MarketStateManager` instance bound to the given Soroban environment.
    ///
    /// `MarketStateManager` is a zero-sized utility struct — all methods are
    /// associated functions that receive `env` as an explicit argument.  This
    /// constructor exists for API consistency and for callers that prefer an
    /// OOP-style call chain (`MarketStateManager::from_env(env).get_market(…)`)
    /// over the free-function form.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment.  Accepted but not stored; every method
    ///   receives `env` directly.
    ///
    /// # Returns
    ///
    /// A new `MarketStateManager`.  Construction is infallible and performs no
    /// I/O.
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::Env;
    /// use hermes::markets::MarketStateManager;
    ///
    /// let env = Env::default();
    /// let _mgr = MarketStateManager::from_env(&env);
    /// ```
    pub fn from_env(_env: &Env) -> Self {
        Self
    }

    /// Retrieves a market from persistent storage by its unique identifier.
    ///
    /// This function fetches market data from the blockchain's persistent storage.
    /// It's the primary method for accessing market information and is used
    /// throughout the system for market operations.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    /// * `market_id` - Unique symbol identifier for the market
    ///
    /// # Returns
    ///
    /// * `Ok(Market)` - The market data if found
    /// * `Err(Error)` - Market not found or storage error
    ///
    /// # Errors
    ///
    /// * `Error::MarketNotFound` - No market exists with the specified ID
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Symbol};
    /// use crate::markets::MarketStateManager;
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "market_123");
    ///
    /// match MarketStateManager::get_market(&env, &market_id) {
    ///     Ok(market) => {
    ///         println!("Found market: {}", market.question);
    ///         println!("Market state: {:?}", market.state);
    ///     },
    ///     Err(e) => println!("Market not found: {:?}", e),
    /// }
    /// ```
    /// Retrieves a market by market_id.
    ///
    /// Read path (in order):
    /// 1. Check MarketReadCache (instance storage) - O(1) if hot
    /// 2. On miss: read from persistent storage and populate cache
    /// 3. Return Error::MarketNotFound if not in persistent storage
    ///
    /// # Performance
    /// Cache hits avoid full XDR deserialization of the Market struct.
    /// Cache misses have the same cost as the original implementation plus
    /// one instance storage write to populate the cache.
    pub fn get_market(_env: &Env, market_id: &Symbol) -> Result<Market, Error> {
        let cache = MarketReadCache::new(_env);

        // CACHE: check instance cache first
        if let Some(cached) = cache.get(market_id) {
            // HIT: return without touching persistent storage
            return Ok(cached);
        }

        // MISS: read from persistent storage
        let market: Option<Market> = _env.storage().persistent().get(market_id);

        match market {
            Some(m) => {
                // TTL BUMP: extend persistent storage TTL on hot read to prevent
                // frequently-accessed markets from expiring.
                let effective_ttl = MARKET_TTL_LEDGERS.min(_env.storage().max_ttl());
                _env.storage()
                    .persistent()
                    .extend_ttl(market_id, effective_ttl, effective_ttl);
                // Populate cache for subsequent reads
                cache.set(market_id.clone(), &m);
                Ok(m)
            }
            None => Err(Error::MarketNotFound),
            // NOTE: no unwrap() - explicit match on Option
        }
    }

    /// Updates market data in persistent storage.
    ///
    /// This function saves the current market state to persistent storage,
    /// overwriting any existing data. It's used after making changes to
    /// market state, votes, or other market properties.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment for blockchain operations
    /// * `market_id` - Unique symbol identifier for the market
    /// * `market` - Updated market data to store
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Symbol};
    /// use crate::markets::MarketStateManager;
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "market_123");
    /// let mut market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// // Modify market data
    /// market.total_staked += 1_000_000;
    ///
    /// // Save changes
    /// MarketStateManager::update_market(&env, &market_id, &market);
    /// ```
    pub fn update_market(_env: &Env, market_id: &Symbol, market: &Market) {
        _env.storage().persistent().set(market_id, market);
        // Extend the TTL of this market after updating to keep it alive
        crate::storage::bump_market_ttl(_env, market_id);
        // CACHE INVALIDATION: remove cache entry after persistent write
        MarketReadCache::new(_env).invalidate(market_id);
    }

    /// Updates the market question/description.
    ///
    /// This function allows the admin to update the market question only if
    /// no votes/bets have been placed yet.
    ///
    /// # Parameters
    ///
    /// * `_env` - The Soroban environment
    /// * `market_id` - The market identifier
    /// * `new_description` - The new question/description
    pub fn update_description(
        _env: &Env,
        market_id: &Symbol,
        new_description: String,
    ) -> Result<(), Error> {
        let mut market = Self::get_market(_env, market_id)?;

        // Ensure no votes have been placed
        if !market.votes.is_empty() {
            return Err(Error::InvalidState);
        }

        let old_description = market.question.clone();
        market.question = new_description.clone();
        market.refresh_metadata_commitment(_env);
        Self::update_market(_env, market_id, &market);
        EventEmitter::emit_market_description_updated(
            _env,
            market_id,
            &old_description,
            &new_description,
            &market.admin,
        );
        Ok(())
    }

    /// Updates a market's question text before any stake has been committed.
    ///
    /// Market creators regularly publish a market with a typo. Because the
    /// question is part of the market's public metadata commitment it must be
    /// frozen as soon as real value is at risk: allowing edits after the first
    /// stake would let a creator move the goalposts after observing bets.
    ///
    /// # Rules
    ///
    /// - `creator` must be the market creator (`market.admin`).
    /// - The market must still be `Active` and its `end_time` must not have passed.
    /// - `total_staked` must be exactly zero, and neither `votes` nor `stakes`
    ///   may contain entries.
    /// - The new question must be non-empty and at most [`MAX_QUESTION_LENGTH`]
    ///   bytes long.
    ///
    /// # Effects
    ///
    /// - Rewrites `question` and refreshes `metadata_commitment`, so clients
    ///   holding the previous commitment fail `verify_market_metadata` and
    ///   re-read the market.
    /// - Emits [`crate::events::MarketDescriptionUpdatedEvent`] carrying the old
    ///   and new question text (the question is the market's description).
    ///
    /// # Errors
    ///
    /// - [`Error::MarketNotFound`] — no market exists for `market_id`
    /// - [`Error::Unauthorized`] — `creator` is not the market creator
    /// - [`Error::InvalidQuestion`] — the new question is empty
    /// - [`Error::QuestionTooLong`] — the new question exceeds [`MAX_QUESTION_LENGTH`]
    /// - [`Error::InvalidState`] — market is not `Active`, or a stake/vote exists
    /// - [`Error::MarketClosed`] — `end_time` has already passed
    pub fn update_question(
        env: &Env,
        market_id: &Symbol,
        creator: &Address,
        new_question: String,
    ) -> Result<(), Error> {
        if new_question.is_empty() {
            return Err(Error::InvalidQuestion);
        }
        if new_question.len() > MAX_QUESTION_LENGTH {
            return Err(Error::QuestionTooLong);
        }

        let mut market = Self::get_market(env, market_id)?;

        if market.admin != *creator {
            return Err(Error::Unauthorized);
        }
        if market.state != MarketState::Active {
            return Err(Error::InvalidState);
        }
        if env.ledger().timestamp() >= market.end_time {
            return Err(Error::MarketClosed);
        }
        // Stake gate: once anyone has committed funds the question is frozen,
        // so no participant can have acted on text that later changes.
        if market.total_staked != 0 || !market.votes.is_empty() || !market.stakes.is_empty() {
            return Err(Error::InvalidState);
        }

        let old_question = market.question.clone();
        market.question = new_question.clone();
        market.refresh_metadata_commitment(env);
        Self::update_market(env, market_id, &market);

        EventEmitter::emit_market_description_updated(
            env,
            market_id,
            &old_question,
            &new_question,
            creator,
        );

        Ok(())
    }

    /// Removes a market from persistent storage after proper closure.
    ///
    /// This function safely removes a market from storage, ensuring it's
    /// properly closed first. It handles state transitions and emits
    /// appropriate events before deletion.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment for blockchain operations
    /// * `market_id` - Unique symbol identifier for the market to remove
    ///
    /// # State Transitions
    ///
    /// If the market is not already closed, it will be transitioned to
    /// `MarketState::Closed` before removal.
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Symbol};
    /// use crate::markets::MarketStateManager;
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "expired_market");
    ///
    /// // Remove market (will close it first if needed)
    /// MarketStateManager::remove_market(&env, &market_id);
    ///
    /// // Verify removal
    /// assert!(MarketStateManager::get_market(&env, &market_id).is_err());
    /// ```
    pub fn remove_market(env: &Env, market_id: &Symbol) {
        let mut market = match Self::get_market(env, market_id) {
            Ok(m) => m,
            Err(_) => return,
        };
        if market.state != MarketState::Closed {
            MarketStateLogic::validate_state_transition(market.state, MarketState::Closed).unwrap();
            let old_state = market.state;
            market.state = MarketState::Closed;
            MarketStateLogic::emit_state_change_event(env, market_id, old_state, market.state);
            Self::update_market(env, market_id, &market);
        }
        env.storage().persistent().remove(market_id);
        // CACHE INVALIDATION: remove cache entry after persistent removal
        MarketReadCache::new(env).invalidate(market_id);
    }

    /// Adds a user's vote to a market with the specified stake amount.
    ///
    /// This function records a user's vote for a specific outcome and their
    /// associated stake. It updates the market's vote mappings, stake tracking,
    /// and total staked amount. The function validates market state before
    /// allowing the vote.
    ///
    /// # Parameters
    ///
    /// * `market` - Mutable reference to the market to add the vote to
    /// * `user` - Address of the user placing the vote
    /// * `outcome` - The outcome the user is voting for
    /// * `stake` - Amount staked on this vote (in token base units)
    /// * `_market_id` - Optional market ID for event emission (currently unused)
    ///
    /// # State Requirements
    ///
    /// * Market must be in `Active` state
    /// * Market must not have expired
    /// * User must not have already voted (will overwrite existing vote)
    ///
    /// # Side Effects
    ///
    /// * Updates `market.votes` mapping with user's choice
    /// * Updates `market.stakes` mapping with user's stake
    /// * Increments `market.total_staked` by the stake amount
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Address, String, Symbol};
    /// use crate::markets::MarketStateManager;
    ///
    /// let env = Env::default();
    /// let user = Address::generate(&env);
    /// let market_id = Symbol::new(&env, "active_market");
    /// let mut market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// let outcome = String::from_str(&env, "Yes");
    /// let stake = 5_000_000; // 0.5 XLM
    ///
    /// MarketStateManager::add_vote(
    ///     &mut market,
    ///     user,
    ///     outcome,
    ///     stake,
    ///     Some(&market_id)
    /// );
    ///
    /// // Save updated market
    /// MarketStateManager::update_market(&env, &market_id, &market);
    /// ```
    pub fn add_vote(
        market: &mut Market,
        user: Address,
        outcome: String,
        stake: i128,
        _market_id: Option<&Symbol>,
    ) {
        MarketStateLogic::check_function_access_for_state("vote", market.state).unwrap();
        MarketValidator::validate_participant_cap(market).unwrap();
        market.votes.set(user.clone(), outcome);
        market.stakes.set(user.clone(), stake);
        market.total_staked += stake;
        // No state change for voting
    }

    /// Adds a user's dispute stake to challenge the market's oracle result.
    ///
    /// This function allows users to stake tokens to dispute the oracle's
    /// resolution of a market. When dispute stakes are added, the market
    /// may transition from `Ended` to `Disputed` state, triggering additional
    /// resolution mechanisms.
    ///
    /// # Parameters
    ///
    /// * `market` - Mutable reference to the market being disputed
    /// * `user` - Address of the user adding dispute stake
    /// * `stake` - Amount staked for the dispute (in token base units)
    /// * `market_id` - Optional market ID for event emission
    ///
    /// # State Requirements
    ///
    /// * Market must be in `Ended` state to initiate dispute
    /// * Market must have an oracle result to dispute
    ///
    /// # State Transitions
    ///
    /// * `Ended` → `Disputed` when first dispute stake is added
    ///
    /// # Side Effects
    ///
    /// * Updates `market.dispute_stakes` mapping (accumulates existing stakes)
    /// * May transition market state to `Disputed`
    /// * Emits state change event if transition occurs
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Address, Symbol};
    /// use crate::markets::MarketStateManager;
    /// use crate::types::MarketState;
    ///
    /// let env = Env::default();
    /// let disputer = Address::generate(&env);
    /// let market_id = Symbol::new(&env, "ended_market");
    /// let mut market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// // Ensure market is in Ended state
    /// assert_eq!(market.state, MarketState::Ended);
    ///
    /// let dispute_stake = 10_000_000; // 1.0 XLM
    ///
    /// MarketStateManager::add_dispute_stake(
    ///     &mut market,
    ///     disputer,
    ///     dispute_stake,
    ///     Some(&market_id)
    /// );
    ///
    /// // Market should now be in Disputed state
    /// assert_eq!(market.state, MarketState::Disputed);
    ///
    /// MarketStateManager::update_market(&env, &market_id, &market);
    /// ```
    pub fn add_dispute_stake(
        market: &mut Market,
        user: Address,
        stake: i128,
        market_id: Option<&Symbol>,
    ) {
        MarketStateLogic::check_function_access_for_state("dispute", market.state).unwrap();
        let existing_stake = market.dispute_stakes.get(user.clone()).unwrap_or(0);
        market.dispute_stakes.set(user, existing_stake + stake);
        // State transition: Ended -> Disputed
        if market.state == MarketState::Ended {
            MarketStateLogic::validate_state_transition(market.state, MarketState::Disputed)
                .unwrap();
            let old_state = market.state;
            market.state = MarketState::Disputed;
            let env = &market.votes.env();
            let owned_event_id = market_id
                .cloned()
                .unwrap_or_else(|| Symbol::new(env, "unknown_market_id"));
            MarketStateLogic::emit_state_change_event(
                env,
                &owned_event_id,
                old_state,
                market.state,
            );
        }
    }

    /// Marks a user as having claimed their winnings from a resolved market.
    ///
    /// This function updates the market's claimed status for a specific user,
    /// preventing double-claiming of rewards. It's called after successful
    /// payout distribution to winning participants.
    ///
    /// # Parameters
    ///
    /// * `market` - Mutable reference to the market
    /// * `user` - Address of the user who has claimed their winnings
    /// * `_market_id` - Optional market ID for event emission (currently unused)
    ///
    /// # State Requirements
    ///
    /// * Market must be in `Resolved` state
    /// * User must have been a winning participant
    /// * User must not have already claimed
    ///
    /// # Side Effects
    ///
    /// * Updates `market.claimed` mapping to mark user as claimed with timestamp and payout amount
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Address, Symbol};
    /// use crate::markets::MarketStateManager;
    /// use crate::types::MarketState;
    ///
    /// let env = Env::default();
    /// let winner = Address::generate(&env);
    /// let market_id = Symbol::new(&env, "resolved_market");
    /// let mut market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// // Ensure market is resolved
    /// assert_eq!(market.state, MarketState::Resolved);
    ///
    /// // Check if user hasn't claimed yet
    /// let claim_info = market.claimed.get(winner.clone()).unwrap_or(crate::types::ClaimInfo { claimed: false, timestamp: 0, payout_amount: 0 });
    /// assert!(!claim_info.claimed);
    ///
    /// // Process payout (external logic)
    /// let payout_amount = 15_000_000; // 1.5 XLM
    /// // ...
    ///
    /// // Mark as claimed with payout info
    /// MarketStateManager::mark_claimed(&mut market, winner.clone(), Some(&market_id), payout_amount, &env);
    ///
    /// // Verify claim status
    /// let claim_info = market.claimed.get(winner).unwrap();
    /// assert!(claim_info.is_claimed());
    /// assert_eq!(claim_info.get_payout(), payout_amount);
    /// assert!(claim_info.get_timestamp() > 0);
    ///
    /// MarketStateManager::update_market(&env, &market_id, &market);
    /// ```
    pub fn mark_claimed(
        market: &mut Market,
        user: Address,
        _market_id: Option<&Symbol>,
        payout_amount: i128,
        env: &Env,
    ) {
        MarketStateLogic::check_function_access_for_state("claim", market.state).unwrap();
        let claim_info = crate::types::ClaimInfo::new(env, payout_amount);
        market.claimed.set(user, claim_info);
    }

    /// Sets the oracle result for a market that has reached its end time.
    ///
    /// This function stores the oracle's resolution data for the market.
    /// The oracle result is used in combination with community consensus
    /// to determine the final market outcome using the hybrid resolution algorithm.
    ///
    /// # Parameters
    ///
    /// * `market` - Mutable reference to the market
    /// * `result` - Oracle result string (typically matches one of the market outcomes)
    ///
    /// # Side Effects
    ///
    /// * Sets `market.oracle_result` to the provided result
    /// * Enables the market for resolution processing
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, String, Symbol};
    /// use crate::markets::MarketStateManager;
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "ended_market");
    /// let mut market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// let oracle_result = String::from_str(&env, "Yes");
    /// MarketStateManager::set_oracle_result(&mut market, oracle_result);
    ///
    /// // Oracle result is now available for resolution
    /// assert!(market.oracle_result.is_some());
    ///
    /// MarketStateManager::update_market(&env, &market_id, &market);
    /// ```
    pub fn set_oracle_result(market: &mut Market, result: String) {
        market.oracle_result = Some(result);
    }

    /// Sets the winning outcome for a market and transitions it to resolved state.
    ///
    /// This function finalizes the market resolution by setting the winning outcome
    /// and transitioning the market state from `Ended` or `Disputed` to `Resolved`.
    /// This enables users to claim their winnings.
    ///
    /// # Parameters
    ///
    /// * `market` - Mutable reference to the market
    /// * `outcome` - The winning outcome string
    /// * `market_id` - Optional market ID for event emission
    ///
    /// # State Requirements
    ///
    /// * Market must be in `Ended` or `Disputed` state
    ///
    /// # State Transitions
    ///
    /// * `Ended` → `Resolved`
    /// * `Disputed` → `Resolved`
    ///
    /// # Side Effects
    ///
    /// * Sets `market.winning_outcomes` to the specified outcome(s)
    /// * Transitions market state to `Resolved`
    /// * Emits state change event
    ///
    /// # Backward Compatibility
    ///
    /// For single winner, pass a vector with one outcome.
    /// This function replaces the old `set_winning_outcome` for multi-outcome support.
    pub fn set_winning_outcome(market: &mut Market, outcome: String, market_id: Option<&Symbol>) {
        // Convert single outcome to vector for backward compatibility
        let outcomes = vec![market.votes.env(), outcome];
        Self::set_winning_outcomes(market, outcomes, market_id);
    }
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, String, Symbol};
    /// use crate::markets::MarketStateManager;
    /// use crate::types::MarketState;
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "ended_market");
    /// let mut market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// // Market should be in Ended state
    /// assert_eq!(market.state, MarketState::Ended);
    ///
    /// let winning_outcome = String::from_str(&env, "Yes");
    /// MarketStateManager::set_winning_outcome(
    ///     &mut market,
    ///     winning_outcome,
    ///     Some(&market_id)
    /// );
    ///
    /// // Market should now be resolved
    /// assert_eq!(market.state, MarketState::Resolved);
    /// assert!(market.winning_outcomes.is_some());
    ///
    /// MarketStateManager::update_market(&env, &market_id, &market);
    /// ```
    /// Set winning outcome(s) for a market after resolution.
    ///
    /// Supports both single winner and multi-winner (tie) cases.
    /// For single winner: pass a vector with one outcome.
    /// For ties: pass a vector with multiple outcomes (pool will be split).
    pub fn set_winning_outcomes(
        market: &mut Market,
        outcomes: Vec<String>,
        market_id: Option<&Symbol>,
    ) {
        MarketStateLogic::check_function_access_for_state("resolve", market.state).unwrap();
        let old_state = market.state;
        market.winning_outcomes = Some(outcomes);
        // State transition: Ended/Disputed -> Resolved
        if market.state == MarketState::Ended || market.state == MarketState::Disputed {
            MarketStateLogic::validate_state_transition(market.state, MarketState::Resolved)
                .unwrap();
            market.state = MarketState::Resolved;
            let env = &market.votes.env();
            let owned_event_id = market_id
                .cloned()
                .unwrap_or_else(|| Symbol::new(env, "unknown_market_id"));
            MarketStateLogic::emit_state_change_event(
                env,
                &owned_event_id,
                old_state,
                market.state,
            );
        }
    }

    /// Marks platform fees as collected and transitions market to closed state.
    ///
    /// This function is called after platform fees have been successfully collected
    /// from a resolved market. It transitions the market from `Resolved` to `Closed`
    /// state, indicating the market lifecycle is complete.
    ///
    /// # Parameters
    ///
    /// * `market` - Mutable reference to the market
    /// * `market_id` - Optional market ID for event emission
    ///
    /// # State Requirements
    ///
    /// * Market must be in `Resolved` state
    ///
    /// # State Transitions
    ///
    /// * `Resolved` → `Closed`
    ///
    /// # Side Effects
    ///
    /// * Sets `market.fee_collected` to true
    /// * Transitions market state to `Closed`
    /// * Emits state change event
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Symbol};
    /// use crate::markets::MarketStateManager;
    /// use crate::types::MarketState;
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "resolved_market");
    /// let mut market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// // Market should be resolved
    /// assert_eq!(market.state, MarketState::Resolved);
    ///
    /// // Collect platform fees (external logic)
    /// // ...
    ///
    /// // Mark fees as collected
    /// MarketStateManager::mark_fees_collected(&mut market, Some(&market_id));
    ///
    /// // Market should now be closed
    /// assert_eq!(market.state, MarketState::Closed);
    /// assert!(market.fee_collected);
    ///
    /// MarketStateManager::update_market(&env, &market_id, &market);
    /// ```
    pub fn mark_fees_collected(market: &mut Market, market_id: Option<&Symbol>) {
        MarketStateLogic::check_function_access_for_state("close", market.state).unwrap();
        let old_state = market.state;
        // State transition: Resolved -> Closed
        if market.state == MarketState::Resolved {
            MarketStateLogic::validate_state_transition(market.state, MarketState::Closed).unwrap();
            market.state = MarketState::Closed;
            let env = &market.votes.env();
            let owned_event_id = market_id
                .cloned()
                .unwrap_or_else(|| Symbol::new(env, "unknown_market_id"));
            MarketStateLogic::emit_state_change_event(
                env,
                &owned_event_id,
                old_state,
                market.state,
            );
        }
        market.fee_collected = true;
    }

    /// Extends the market end time to allow for dispute resolution with cumulative cap.
    ///
    /// This function extends the market's end time when disputes are raised,
    /// providing additional time for dispute resolution processes. Extensions
    /// are tracked cumulatively and cannot exceed a maximum total (72 hours).
    ///
    /// # Parameters
    ///
    /// * `market` - Mutable reference to the market
    /// * `_env` - The Soroban environment for blockchain operations
    /// * `extension_hours` - Number of hours to extend the market (minimum extension)
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Extension applied successfully
    /// * `Err(Error::ExtensionCapExceeded)` - Cumulative extension limit reached
    ///
    /// # Logic
    ///
    /// 1. Validates that adding this extension doesn't exceed the 72-hour cumulative cap
    /// 2. Extends end time only if the new time (current time + extension) would be later
    /// 3. Tracks cumulative extensions to enforce the cap on future calls
    ///
    /// # Cumulative Cap
    ///
    /// Maximum total extension across all disputes: **72 hours (3 days)**
    /// This prevents markets from remaining open indefinitely due to repeated disputes.
    ///
    /// # Side Effects
    ///
    /// * Updates `market.end_time` to a later timestamp
    /// * Increments `market.total_extension_days` by the extension amount
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Symbol};
    /// use crate::markets::MarketStateManager;
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "disputed_market");
    /// let mut market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// let original_end_time = market.end_time;
    ///
    /// // Extend market by 24 hours for dispute resolution
    /// match MarketStateManager::extend_for_dispute(&mut market, &env, 24) {
    ///     Ok(()) => {
    ///         println!("Market extended by 24 hours");
    ///         println!("Total extensions so far: {} hours", market.total_extension_days);
    ///     },
    ///     Err(Error::ExtensionCapExceeded) => {
    ///         println!("Cannot extend further - cumulative cap reached");
    ///     },
    ///     Err(e) => println!("Extension failed: {:?}", e),
    /// }
    ///
    /// MarketStateManager::update_market(&env, &market_id, &market);
    /// ```
    pub fn extend_for_dispute(market: &mut Market, _env: &Env, extension_hours: u64) -> Result<(), Error> {
        const MAX_CUMULATIVE_EXTENSION_HOURS: u64 = 72; // 3 days maximum

        // Check if adding this extension exceeds the cumulative cap
        if (market.total_extension_days as u64) + extension_hours > MAX_CUMULATIVE_EXTENSION_HOURS {
            return Err(Error::ExtensionCapExceeded);
        }

        let current_time = _env.ledger().timestamp();
        let extension_seconds = extension_hours * 60 * 60;

        // Extend end time only if it would result in a later time
        if market.end_time < current_time + extension_seconds {
            market.end_time = current_time + extension_seconds;
        }

        // Track cumulative extension
        market.total_extension_days = market.total_extension_days.saturating_add(extension_hours as u32);

        Ok(())
    }
}

pub struct MarketStateLogic;

impl MarketStateLogic {
    /// Validates that a market state transition is allowed by the state machine.
    ///
    /// This function is the single authoritative gate for all market lifecycle
    /// transitions.  It must be called before persisting any state change so that
    /// illegal edges are rejected before touching storage.
    ///
    /// # Parameters
    ///
    /// * `from` - Current market state
    /// * `to`   - Target market state
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Transition is legal and may proceed
    /// * `Err(Error::IllegalMarketStateTransition)` - Transition is not permitted
    ///
    /// # Legal Transition Diagram
    ///
    /// ```text
    ///                   ┌─────────────────────────────────────────────────────┐
    ///                   │              Market State Machine                    │
    ///                   └─────────────────────────────────────────────────────┘
    ///
    ///   ┌──────────┐  end_time passed   ┌──────────┐  oracle/admin   ┌──────────────┐
    ///   │  Active  │ ─────────────────► │  Ended   │ ──────────────► │   Resolved   │
    ///   └──────────┘                    └──────────┘                 └──────────────┘
    ///        │                               │                               │
    ///        │ admin cancel/close            │ dispute filed                 │ fees collected
    ///        ▼                               ▼                               ▼
    ///   ┌──────────┐               ┌──────────────┐               ┌──────────────────┐
    ///   │Cancelled │               │   Disputed   │               │     Closed       │
    ///   └──────────┘               └──────────────┘               └──────────────────┘
    ///        │                          │     │                     ▲
    ///        │ (terminal)               │     │ resolved/cancelled  │
    ///        │                          ▼     └────────────────────►│
    ///        │                    (Resolved)  (Closed/Cancelled)    │
    ///        └──────────────────────────────────────────────────────┘
    ///
    ///   Legal edges (exhaustive):
    ///     Active    → Ended, Cancelled, Closed, Disputed
    ///     Ended     → Resolved, Disputed, Closed, Cancelled
    ///     Disputed  → Resolved, Closed, Cancelled
    ///     Resolved  → Closed
    ///     Closed    → (none — terminal state)
    ///     Cancelled → (none — terminal state)
    ///
    ///   Self-loops (e.g. Active → Active) are ILLEGAL.
    ///   Resolved → Active, Ended, Disputed are ILLEGAL.
    /// ```
    ///
    /// # Adding a New State
    ///
    /// When a new `MarketState` variant is introduced the `match` below will fail to
    /// compile (non-exhaustive match), forcing the author to consciously define the
    /// legal edges for the new state.  This is intentional.
    ///
    /// # Example
    ///
    /// ```rust
    /// use crate::markets::MarketStateLogic;
    /// use crate::types::MarketState;
    ///
    /// // Legal transition
    /// assert!(MarketStateLogic::validate_state_transition(
    ///     MarketState::Active,
    ///     MarketState::Ended
    /// ).is_ok());
    ///
    /// // Illegal transition returns the dedicated error variant
    /// assert_eq!(
    ///     MarketStateLogic::validate_state_transition(
    ///         MarketState::Closed,
    ///         MarketState::Active
    ///     ),
    ///     Err(Error::IllegalMarketStateTransition)
    /// );
    /// ```
    pub fn validate_state_transition(from: MarketState, to: MarketState) -> Result<(), Error> {
        use MarketState::*;
        let allowed = match from {
            Active => matches!(to, Ended | Cancelled | Closed | Disputed),
            Ended => matches!(to, Resolved | Disputed | Closed | Cancelled),
            Disputed => matches!(to, Resolved | Closed | Cancelled),
            Resolved => matches!(to, Closed),
            Closed => false,
            Cancelled => false,
        };
        if allowed {
            Ok(())
        } else {
            Err(Error::IllegalMarketStateTransition)
        }
    }

    /// Validates that a specific function can be executed in the given market state.
    ///
    /// This function enforces access control based on market state, ensuring
    /// that operations are only performed when appropriate. It prevents actions
    /// like voting on closed markets or claiming from unresolved markets.
    ///
    /// # Parameters
    ///
    /// * `function` - Name of the function to validate ("vote", "dispute", "resolve", "claim", "close")
    /// * `state` - Current market state to check against
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Function is allowed in the current state
    /// * `Err(Error)` - Function is not allowed in the current state
    ///
    /// # Errors
    ///
    /// * `Error::MarketClosed` - Function is not allowed in the current market state
    ///
    /// # Function Access Rules
    ///
    /// * **vote**: Only allowed in `Active` state
    /// * **dispute**: Only allowed in `Ended` state
    /// * **resolve**: Allowed in `Ended` or `Disputed` states
    /// * **claim**: Only allowed in `Resolved` state
    /// * **close**: Allowed in `Resolved`, `Cancelled`, or `Closed` states
    /// * **other**: All other functions are allowed by default
    ///
    /// # Example
    ///
    /// ```rust
    /// use crate::markets::MarketStateLogic;
    /// use crate::types::MarketState;
    ///
    /// // Check if voting is allowed
    /// match MarketStateLogic::check_function_access_for_state("vote", MarketState::Active) {
    ///     Ok(()) => println!("Voting is allowed"),
    ///     Err(_) => println!("Voting is not allowed"),
    /// }
    ///
    /// // Check if claiming is allowed
    /// assert!(MarketStateLogic::check_function_access_for_state(
    ///     "claim",
    ///     MarketState::Resolved
    /// ).is_ok());
    /// ```
    pub fn check_function_access_for_state(
        function: &str,
        state: MarketState,
    ) -> Result<(), Error> {
        use MarketState::*;
        let allowed = match function {
            "vote" => matches!(state, Active),
            "dispute" => matches!(state, Ended),
            "resolve" => matches!(state, Ended | Disputed),
            "claim" => matches!(state, Resolved),
            "close" => matches!(state, Resolved | Cancelled | Closed),
            _ => true, // By default allow
        };
        if allowed {
            Ok(())
        } else {
            Err(Error::MarketClosed)
        }
    }

    /// Emits a blockchain event when a market state changes.
    ///
    /// This function publishes state change events to the blockchain event system,
    /// enabling external systems and user interfaces to track market lifecycle
    /// changes in real-time. Events are essential for monitoring and analytics.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment for blockchain operations
    /// * `market_id` - Unique identifier of the market that changed state
    /// * `old_state` - Previous market state
    /// * `new_state` - New market state after transition
    ///
    /// # Event Structure
    ///
    /// The event is published with:
    /// - **Topic**: `("market_state_change", market_id)`
    /// - **Data**: `(old_state, new_state)`
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Symbol};
    /// use crate::markets::MarketStateLogic;
    /// use crate::types::MarketState;
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "market_123");
    ///
    /// // Emit state change event
    /// MarketStateLogic::emit_state_change_event(
    ///     &env,
    ///     &market_id,
    ///     MarketState::Active,
    ///     MarketState::Ended
    /// );
    ///
    /// // External systems can now detect this state change
    /// ```
    pub fn emit_state_change_event(
        env: &Env,
        market_id: &Symbol,
        old_state: MarketState,
        new_state: MarketState,
    ) {
        env.events()
            .publish(("market_state_change", market_id), (old_state, new_state));
    }

    /// Validates that a market's state is consistent with its internal data.
    ///
    /// This function performs comprehensive consistency checks to ensure that
    /// the market's state matches its data properties. It helps detect and
    /// prevent data corruption or invalid state combinations.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment for blockchain operations
    /// * `market` - Market to validate for state consistency
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Market state is consistent with its data
    /// * `Err(Error)` - Market state is inconsistent
    ///
    /// # Errors
    ///
    /// * `Error::InvalidState` - Market state doesn't match its data properties
    ///
    /// # Consistency Rules
    ///
    /// * **Active**: Must not be expired, must not have winning outcome
    /// * **Ended**: Must be expired, must not have winning outcome
    /// * **Disputed**: Must have dispute stakes
    /// * **Resolved**: Must have winning outcome set
    /// * **Closed/Cancelled**: No specific data requirements
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Symbol};
    /// use crate::markets::{MarketStateLogic, MarketStateManager};
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "market_123");
    /// let market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// // Validate state consistency
    /// match MarketStateLogic::validate_market_state_consistency(&env, &market) {
    ///     Ok(()) => println!("Market state is consistent"),
    ///     Err(e) => println!("State inconsistency detected: {:?}", e),
    /// }
    /// ```
    pub fn validate_market_state_consistency(env: &Env, market: &Market) -> Result<(), Error> {
        use MarketState::*;
        let now = env.ledger().timestamp();
        match market.state {
            Active => {
                if market.end_time <= now {
                    return Err(Error::InvalidState);
                }
                if market.winning_outcomes.is_some() {
                    return Err(Error::InvalidState);
                }
            }
            Ended => {
                if market.end_time > now {
                    return Err(Error::InvalidState);
                }
                if market.winning_outcomes.is_some() {
                    return Err(Error::InvalidState);
                }
            }
            Disputed => {
                if market.dispute_stakes.is_empty() {
                    return Err(Error::InvalidState);
                }
            }
            Resolved => {
                if market.winning_outcomes.is_none() {
                    return Err(Error::InvalidState);
                }
            }
            Closed | Cancelled => {}
        }
        Ok(())
    }

    /// Retrieves the current state of a market by its identifier.
    ///
    /// This convenience function fetches a market from storage and returns
    /// its current state. It's useful for quick state checks without loading
    /// the entire market data structure.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment for blockchain operations
    /// * `market_id` - Unique identifier of the market
    ///
    /// # Returns
    ///
    /// * `Ok(MarketState)` - Current state of the market
    /// * `Err(Error)` - Market not found or access error
    ///
    /// # Errors
    ///
    /// * `Error::MarketNotFound` - No market exists with the specified ID
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Symbol};
    /// use crate::markets::MarketStateLogic;
    /// use crate::types::MarketState;
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "market_123");
    ///
    /// match MarketStateLogic::get_market_state(&env, &market_id) {
    ///     Ok(state) => {
    ///         match state {
    ///             MarketState::Active => println!("Market is accepting votes"),
    ///             MarketState::Ended => println!("Market has ended, awaiting resolution"),
    ///             MarketState::Resolved => println!("Market is resolved, users can claim"),
    ///             _ => println!("Market state: {:?}", state),
    ///         }
    ///     },
    ///     Err(e) => println!("Could not get market state: {:?}", e),
    /// }
    /// ```
    pub fn get_market_state(env: &Env, market_id: &Symbol) -> Result<MarketState, Error> {
        let market = MarketStateManager::get_market(env, market_id)?;
        Ok(market.state)
    }

    /// Checks if a market can transition to a specific target state.
    ///
    /// This function determines whether a state transition is possible for
    /// a given market by checking the current state against the target state
    /// using the state transition validation rules.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment for blockchain operations
    /// * `market_id` - Unique identifier of the market
    /// * `target_state` - Desired state to transition to
    ///
    /// # Returns
    ///
    /// * `Ok(bool)` - `true` if transition is allowed, `false` if not
    /// * `Err(Error)` - Market not found or access error
    ///
    /// # Errors
    ///
    /// * `Error::MarketNotFound` - No market exists with the specified ID
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Symbol};
    /// use crate::markets::MarketStateLogic;
    /// use crate::types::MarketState;
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "market_123");
    ///
    /// // Check if market can be resolved
    /// match MarketStateLogic::can_transition_to_state(&env, &market_id, MarketState::Resolved) {
    ///     Ok(true) => println!("Market can be resolved"),
    ///     Ok(false) => println!("Market cannot be resolved yet"),
    ///     Err(e) => println!("Error checking transition: {:?}", e),
    /// }
    ///
    /// // Check if market can be closed
    /// let can_close = MarketStateLogic::can_transition_to_state(
    ///     &env,
    ///     &market_id,
    ///     MarketState::Closed
    /// )?;
    ///
    /// if can_close {
    ///     println!("Market is ready to be closed");
    /// }
    /// ```
    pub fn can_transition_to_state(
        env: &Env,
        market_id: &Symbol,
        target_state: MarketState,
    ) -> Result<bool, Error> {
        let market = MarketStateManager::get_market(env, market_id)?;
        Ok(MarketStateLogic::validate_state_transition(market.state, target_state).is_ok())
    }
}

pub struct MarketPauseManager;

impl MarketPauseManager {
    const MIN_UNPAUSE_COOLOFF_SECONDS: u64 = 3600;

    /// Maximum allowed pause duration in hours (7 days)
    const MAX_PAUSE_DURATION_HOURS: u32 = 168;

    /// Minimum allowed pause duration in hours (1 hour)
    const MIN_PAUSE_DURATION_HOURS: u32 = 1;

    /// Pauses a market temporarily for maintenance or emergency situations.
    ///
    /// This function allows administrators to temporarily suspend market operations
    /// while preserving the market state. The market will automatically resume
    /// after the specified duration expires.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment for blockchain operations
    /// * `admin` - Address of the administrator pausing the market
    /// * `market_id` - Unique identifier of the market to pause
    /// * `duration_hours` - Duration of the pause in hours (1-168 hours)
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Market paused successfully
    /// * `Err(Error)` - Pause operation failed
    ///
    /// # Errors
    ///
    /// * `Error::Unauthorized` - Caller is not an authorized administrator
    /// * `Error::MarketNotFound` - Market doesn't exist
    /// * `Error::InvalidState` - Market is already paused or in invalid state
    /// * `Error::InvalidDuration` - Duration is outside allowed range
    ///
    /// # State Requirements
    ///
    /// * Market must not already be paused
    /// * Market must be in Active, Ended, or Disputed state
    /// * Caller must be contract admin
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Address, Symbol};
    /// use crate::pause::MarketPauseManager;
    ///
    /// let env = Env::default();
    /// let admin = Address::generate(&env);
    /// let market_id = Symbol::new(&env, "market_123");
    ///
    /// // Pause market for 24 hours    /// Pauses a market temporarily for maintenance or emergency situations.
    ///
    /// This function allows administrators to temporarily suspend market operations
    /// while preserving the market state. The market will automatically resume
    /// after the specified duration expires.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment for blockchain operations
    /// * `admin` - Address of the administrator pausing the market
    /// * `market_id` - Unique identifier of the market to pause
    /// * `duration_hours` - Duration of the pause in hours (1-168 hours)
    /// * `reason` - The reason for pausing the market (for audit clarity)
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Market paused successfully
    /// * `Err(Error)` - Pause operation failed
    ///
    /// # Errors
    ///
    /// * `Error::Unauthorized` - Caller is not an authorized administrator
    /// * `Error::MarketNotFound` - Market doesn't exist
    /// * `Error::InvalidState` - Market is already paused or in invalid state
    /// * `Error::InvalidDuration` - Duration is outside allowed range
    ///
    /// # State Requirements
    ///
    /// * Market must not already be paused
    /// * Market must be in Active, Ended, or Disputed state
    /// * Caller must be contract admin
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Address, Symbol};
    /// use crate::pause::MarketPauseManager;
    /// use crate::types::PauseReason;
    ///
    /// let env = Env::default();
    /// let admin = Address::generate(&env);
    /// let market_id = Symbol::new(&env, "market_123");
    ///
    /// // Pause market for 24 hours due to maintenance
    /// MarketPauseManager::pause_market(&env, admin, &market_id, 24, PauseReason::Maintenance)?;
    /// ```
    pub fn pause_market(
        env: &Env,
        admin: Address,
        market_id: &Symbol,
        duration_hours: u32,
        reason: PauseReason,
    ) -> Result<(), Error> {
        Self::verify_admin(env, &admin)?;

        // Validate pause duration
        Self::validate_pause_duration(duration_hours)?;

        // Get market and validate pause conditions
        let market = MarketStateManager::get_market(env, market_id)?;
        Self::validate_pause_conditions(env, market_id, &market)?;

        // Calculate pause end time
        let current_time = env.ledger().timestamp();
        let pause_duration_seconds = (duration_hours as u64) * 3600;
        let pause_end_time = current_time + pause_duration_seconds;

        let pause_info = MarketPauseInfo {
            is_paused: true,
            paused_at: current_time,
            pause_duration_hours: duration_hours,
            paused_by: admin.clone(),
            pause_end_time,
            original_state: market.state,
            reason: reason.clone(),
        };

        env.storage().persistent().set(&market_id, &pause_info);
        Self::emit_pause_event(env, market_id, duration_hours, &admin, &reason);

        Ok(())
    }

    /// Resumes a paused market, restoring its original state.
    ///
    /// This function manually resumes a paused market before its automatic
    /// resume time. It validates that the caller is authorized and restores
    /// the market to its pre-pause state.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment for blockchain operations
    /// * `admin` - Address of the administrator resuming the market
    /// * `market_id` - Unique identifier of the market to resume
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Market resumed successfully
    /// * `Err(Error)` - Resume operation failed
    ///
    /// # Errors
    ///
    /// * `Error::Unauthorized` - Caller is not an authorized administrator
    /// * `Error::MarketNotFound` - Market doesn't exist
    /// * `Error::InvalidState` - Market is not currently paused
    /// * `Error::CooloffActive` - The minimum cool-off period has not elapsed yet
    ///
    /// # Cool-off Period
    ///
    /// The manager enforces a minimum cool-off period before a manually paused market
    /// can be resumed. If `resume_market` is called before this period elapses, it will
    /// return `Error::CooloffActive`.
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Address, Symbol};
    /// use crate::pause::MarketPauseManager;
    ///
    /// let env = Env::default();
    /// let admin = Address::generate(&env);
    /// let market_id = Symbol::new(&env, "market_123");
    ///
    /// // Resume paused market
    /// MarketPauseManager::resume_market(&env, admin, &market_id)?;
    /// ```
    pub fn resume_market(env: &Env, admin: Address, market_id: &Symbol) -> Result<(), Error> {
        Self::verify_admin(env, &admin)?;

        let pause_info: MarketPauseInfo = env
            .storage()
            .persistent()
            .get(&market_id)
            .ok_or(Error::InvalidState)?;

        if !pause_info.is_paused {
            return Err(Error::InvalidState);
        }

        let elapsed = env
            .ledger()
            .timestamp()
            .checked_sub(pause_info.paused_at)
            .ok_or(Error::InvalidState)?;

        if elapsed < Self::MIN_UNPAUSE_COOLOFF_SECONDS {
            return Err(Error::CooloffActive);
        }

        env.storage().persistent().remove(&market_id);
        Self::emit_resume_event(env, market_id, &admin);

        Ok(())
    }

    /// Validates that pause conditions are met for the market.
    ///
    /// This function checks if a market can be paused based on its current
    /// state and pause status.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment for blockchain operations
    /// * `market_id` - Market identifier to validate
    /// * `market` - Market data to validate
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Market can be paused
    /// * `Err(Error)` - Market cannot be paused
    ///
    /// # Errors
    ///
    /// * `Error::InvalidState` - Market is already paused or in invalid state
    ///
    /// # Valid States for Pausing
    ///
    /// * Active - Market is accepting votes
    /// * Ended - Market has ended but not resolved
    /// * Disputed - Market is under dispute
    pub fn validate_pause_conditions(
        env: &Env,
        market_id: &Symbol,
        market: &Market,
    ) -> Result<(), Error> {
        if Self::is_market_paused(env, market_id)? {
            return Err(Error::InvalidState);
        }

        match market.state {
            MarketState::Active | MarketState::Ended | MarketState::Disputed => Ok(()),
            _ => Err(Error::InvalidState),
        }
    }

    /// Checks if a market is currently paused.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment
    /// * `market_id` - Market identifier to check
    ///
    /// # Returns
    ///
    /// * `Ok(bool)` - true if paused, false otherwise
    /// * `Err(Error)` - Check failed
    pub fn is_market_paused(env: &Env, market_id: &Symbol) -> Result<bool, Error> {
        if let Some(pause_info) = env
            .storage()
            .persistent()
            .get::<_, MarketPauseInfo>(&market_id)
        {
            Ok(pause_info.is_paused)
        } else {
            Ok(false)
        }
    }

    /// Checks and automatically resumes a market if pause duration has expired.
    ///
    /// This function should be called before any market operation to ensure
    /// that expired pauses are automatically resolved.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment
    /// * `market_id` - Market identifier to check
    ///
    /// # Returns
    ///
    /// * `Ok(bool)` - true if market was auto-resumed, false otherwise
    pub fn auto_resume_on_expiry(env: &Env, market_id: &Symbol) -> Result<bool, Error> {
        if let Some(pause_info) = env
            .storage()
            .persistent()
            .get::<_, MarketPauseInfo>(&market_id)
        {
            if pause_info.is_paused {
                let current_time = env.ledger().timestamp();

                if current_time >= pause_info.pause_end_time {
                    // Pause has expired, auto-resume
                    env.storage().persistent().remove(&market_id);

                    // Emit auto-resume event
                    env.events()
                        .publish(("market_auto_resumed", market_id), current_time);

                    return Ok(true);
                }
            }
        }

        Ok(false)
    }

    /// Retrieves the current pause status of a market.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment
    /// * `market_id` - Market identifier
    ///
    /// # Returns
    ///
    /// * `Ok(Option<MarketPauseInfo>)` - Pause info if paused, None otherwise
    pub fn get_market_pause_status(
        env: &Env,
        market_id: &Symbol,
    ) -> Result<Option<MarketPauseInfo>, Error> {
        Ok(env.storage().persistent().get(&market_id))
    }

    /// Validates pause duration is within allowed limits.
    ///
    /// # Parameters
    ///
    /// * `duration_hours` - Requested pause duration in hours
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Duration is valid
    /// * `Err(Error)` - Duration is invalid
    fn validate_pause_duration(duration_hours: u32) -> Result<(), Error> {
        if duration_hours < Self::MIN_PAUSE_DURATION_HOURS
            || duration_hours > Self::MAX_PAUSE_DURATION_HOURS
        {
            return Err(Error::InvalidDuration);
        }
        Ok(())
    }

    /// Verifies that the caller is an authorized administrator.
    ///
    /// # Parameters
    ///
    /// * `env` - The Soroban environment
    /// * `admin` - Address to verify
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Admin is authorized
    /// * `Err(Error)` - Admin is not authorized
    fn verify_admin(env: &Env, admin: &Address) -> Result<(), Error> {
        admin.require_auth();

        let stored_admin: Address = env
            .storage()
            .persistent()
            .get(&Symbol::new(env, "Admin"))
            .ok_or(Error::Unauthorized)?;

        if admin != &stored_admin {
            return Err(Error::Unauthorized);
        }

        Ok(())
    }

    /// Auto-pause a market due to oracle validation failure (internal, no admin auth).
    ///
    /// Called by `OracleValidationConfigManager::validate_oracle_data` when the
    /// effective config has `auto_pause_duration_secs` set and oracle data is
    /// rejected.  This path bypasses the normal admin auth check because it
    /// executes as a contract-internal action.
    ///
    /// If the market is already paused this is a safe no-op.
    pub fn auto_pause_market(
        env: &Env,
        market_id: &Symbol,
        duration_secs: u64,
    ) -> Result<(), Error> {
        if Self::is_market_paused(env, market_id)? {
            return Ok(());
        }
        let market = MarketStateManager::get_market(env, market_id)?;
        match market.state {
            MarketState::Active | MarketState::Ended | MarketState::Disputed => {}
            _ => return Err(Error::InvalidState),
        }
        let paused_by: Address = env
            .storage()
            .persistent()
            .get(&Symbol::new(env, "Admin"))
            .unwrap_or(market.admin);
        let current_time = env.ledger().timestamp();
        let pause_end_time = current_time.saturating_add(duration_secs);
        let duration_hours = ((duration_secs + 3599) / 3600) as u32;
        let pause_info = MarketPauseInfo {
            is_paused: true,
            paused_at: current_time,
            pause_duration_hours: duration_hours.max(1),
            paused_by: paused_by.clone(),
            pause_end_time,
            original_state: market.state,
            reason: PauseReason::OracleIssue,
        };
        env.storage()
            .persistent()
            .set(market_id, &pause_info);
        Self::emit_pause_event(env, market_id, duration_hours, &paused_by, &PauseReason::OracleIssue);
        Ok(())
    }

    fn emit_pause_event(env: &Env, market_id: &Symbol, duration: u32, admin: &Address, reason: &PauseReason) {
        env.events().publish(
            ("market_paused", market_id),
            (duration, admin, env.ledger().timestamp(), reason),
        );
    }

    fn emit_resume_event(env: &Env, market_id: &Symbol, admin: &Address) {
        env.events().publish(
            ("market_resumed", market_id),
            (admin, env.ledger().timestamp()),
        );
    }
}