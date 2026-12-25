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

pub struct MarketAnalytics;

impl MarketAnalytics {
    /// Calculates comprehensive statistics for a market.
    ///
    /// This function analyzes market participation data to generate detailed
    /// statistics including vote counts, stake amounts, and outcome distribution.
    /// The statistics are useful for market monitoring and user interfaces.
    ///
    /// # Parameters
    ///
    /// * `market` - Reference to the market to analyze
    ///
    /// # Returns
    ///
    /// * `MarketStats` - Comprehensive statistics structure containing:
    ///   - Total number of votes cast
    ///   - Total amount staked across all participants
    ///   - Total dispute stakes (if any)
    ///   - Distribution of votes across different outcomes
    /// let market_id = Symbol::new(&env, "active_market");
    /// let market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    ///
    /// let stats = MarketAnalytics::get_market_stats(&market);
    ///
    /// println!("Total votes: {}", stats.total_votes);
    /// println!("Total staked: {} stroops", stats.total_staked);
    /// println!("Dispute stakes: {} stroops", stats.total_dispute_stakes);
    ///
    /// // Analyze outcome distribution
    /// for (outcome, count) in stats.outcome_distribution.iter() {
    ///     println!("Outcome '{}': {} votes", outcome, count);
    /// }
    /// ```
    pub fn get_market_stats(market: &Market) -> MarketStats {
        let total_votes = market.votes.len() as u32;
        let total_staked = market.total_staked;
        let total_dispute_stakes = market.total_dispute_stakes();

        // Calculate outcome distribution
        let mut outcome_stats = Map::new(&market.votes.env());
        for (_, outcome) in market.votes.iter() {
            let count = outcome_stats.get(outcome.clone()).unwrap_or(0);
            outcome_stats.set(outcome.clone(), count + 1);
        }

        MarketStats {
            total_votes,
            total_staked,
            total_dispute_stakes,
            outcome_distribution: outcome_stats,
        }
    }

    /// Calculates detailed statistics for the winning outcome of a resolved market.
    ///
    /// This function analyzes the winning side of a market to determine payout
    /// distributions and winner statistics. It's essential for calculating
    /// individual payouts and understanding market resolution outcomes.
    ///
    /// # Parameters
    ///
    /// * `market` - Reference to the resolved market
    /// * `winning_outcome` - The outcome that won the market
    ///
    /// # Returns
    ///
    /// * `WinningStats` - Statistics for the winning outcome including:
    ///   - The winning outcome string
    ///   - Total stake amount on the winning outcome
    ///   - Number of users who voted for the winning outcome
    ///   - Total pool size for payout calculations
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, String, Symbol};
    /// use crate::markets::{MarketAnalytics, MarketStateManager};
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "resolved_market");
    /// let market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// let winning_outcome = String::from_str(&env, "Yes");
    /// let winning_stats = MarketAnalytics::calculate_winning_stats(&market, &winning_outcome);
    ///
    /// println!("Winning outcome: {}", winning_stats.winning_outcome);
    /// println!("Winners: {} users", winning_stats.winning_voters);
    /// println!("Winning total: {} stroops", winning_stats.winning_total);
    /// println!("Total pool: {} stroops", winning_stats.total_pool);
    ///
    /// // Calculate payout ratio
    /// let payout_ratio = winning_stats.total_pool as f64 / winning_stats.winning_total as f64;
    /// println!("Payout multiplier: {:.2}x", payout_ratio);
    /// ```
    pub fn calculate_winning_stats(market: &Market, winning_outcome: &String) -> WinningStats {
        let mut winning_total = 0;
        let mut winning_voters = 0;

        for (user, outcome) in market.votes.iter() {
            if &outcome == winning_outcome {
                winning_total += market.stakes.get(user.clone()).unwrap_or(0);
                winning_voters += 1;
            }
        }

        WinningStats {
            winning_outcome: winning_outcome.clone(),
            winning_total,
            winning_voters,
            total_pool: market.total_staked,
        }
    }

    /// Retrieves comprehensive participation statistics for a specific user in a market.
    ///
    /// This function analyzes a user's involvement in a market, including their
    /// voting status, stake amounts, dispute participation, and claim status.
    /// It's useful for user interfaces and determining user eligibility for various actions.
    ///
    /// # Parameters
    ///
    /// * `market` - Reference to the market to analyze
    /// * `user` - Address of the user to get statistics for
    ///
    /// # Returns
    ///
    /// * `UserStats` - User-specific statistics including:
    ///   - Whether the user has voted
    ///   - Amount staked by the user
    ///   - Amount staked in disputes by the user
    ///   - Whether the user has claimed their winnings
    ///   - The outcome the user voted for (if any)
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Address, Symbol};
    /// use crate::markets::{MarketAnalytics, MarketStateManager};
    ///
    /// let env = Env::default();
    /// let user = Address::generate(&env);
    /// let market_id = Symbol::new(&env, "active_market");
    /// let market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// let user_stats = MarketAnalytics::get_user_stats(&market, &user);
    ///
    /// if user_stats.has_voted {
    ///     println!("User voted for: {:?}", user_stats.voted_outcome);
    ///     println!("Stake amount: {} stroops", user_stats.stake);
    /// } else {
    ///     println!("User has not voted yet");
    /// }
    ///
    /// if user_stats.dispute_stake > 0 {
    ///     println!("User disputed with: {} stroops", user_stats.dispute_stake);
    /// }
    ///
    /// if user_stats.has_claimed {
    ///     println!("User has already claimed winnings");
    /// }
    /// ```
    pub fn get_user_stats(market: &Market, user: &Address) -> UserStats {
        let has_voted = market.votes.contains_key(user.clone());
        let stake = market.stakes.get(user.clone()).unwrap_or(0);
        let dispute_stake = market.dispute_stakes.get(user.clone()).unwrap_or(0);
        let has_claimed = market
            .claimed
            .get(user.clone())
            .map(|info| info.is_claimed())
            .unwrap_or(false);
        let voted_outcome = market.votes.get(user.clone());

        UserStats {
            has_voted,
            stake,
            dispute_stake,
            has_claimed,
            voted_outcome,
        }
    }

    /// Calculates the community consensus for a market based on voting patterns.
    ///
    /// This function analyzes all votes in a market to determine which outcome
    /// has the strongest community support. It calculates both absolute vote counts
    /// and percentage consensus, which is crucial for the hybrid resolution algorithm.
    ///
    /// # Parameters
    ///
    /// * `market` - Reference to the market to analyze
    ///
    /// # Returns
    ///
    /// * `CommunityConsensus` - Consensus analysis including:
    ///   - The outcome with the most votes
    ///   - Number of votes for the leading outcome
    ///   - Total number of votes cast
    ///   - Percentage of votes for the leading outcome
    ///
    /// # Algorithm
    ///
    /// The function counts votes for each outcome and identifies the outcome
    /// with the highest vote count. The consensus percentage is calculated as
    /// (leading_votes / total_votes) * 100.
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Symbol};
    /// use crate::markets::{MarketAnalytics, MarketStateManager};
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "active_market");
    /// let market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// let consensus = MarketAnalytics::calculate_community_consensus(&market);
    ///
    /// println!("Community consensus: {}", consensus.outcome);
    /// println!("Leading votes: {} out of {}", consensus.votes, consensus.total_votes);
    /// println!("Consensus strength: {}%", consensus.percentage);
    ///
    /// // Check if consensus is strong enough for hybrid resolution
    /// if consensus.percentage > 50 && consensus.total_votes >= 5 {
    ///     println!("Strong community consensus detected");
    /// }
    /// ```
    pub fn calculate_community_consensus(market: &Market) -> CommunityConsensus {
        // Stake-weighted quorum: weight each vote by the voter's stake so that
        // economic exposure drives consensus rather than a raw head-count.
        // A single whale with a large stake correctly outweighs many
        // low-stake addresses (Issue #031).
        let env = market.votes.env();
        let mut stake_totals: Map<String, i128> = Map::new(&env);

        for (user, outcome) in market.votes.iter() {
            let stake = market.stakes.get(user).unwrap_or(0);
            let current = stake_totals.get(outcome.clone()).unwrap_or(0);
            stake_totals.set(outcome.clone(), current + stake);
        }

        let mut consensus_outcome = String::from_str(&env, "");
        let mut max_stake: i128 = 0;
        let mut total_stake: i128 = 0;
        let total_votes = market.votes.len() as u32;

        for (outcome, stake) in stake_totals.iter() {
            total_stake += stake;
            if stake > max_stake {
                max_stake = stake;
                consensus_outcome = outcome.clone();
            }
        }

        // `percentage` represents the fraction of total staked weight behind
        // the leading outcome (0–100).
        let consensus_percentage: i128 = if total_stake > 0 {
            (max_stake * 100) / total_stake
        } else {
            0
        };

        // `votes` is kept as the *count* of addresses that voted for the
        // leading outcome for backward-compatible display; the decisive metric
        // is now `percentage` which is stake-weighted.
        let leading_vote_count = if total_stake > 0 {
            let mut count: u32 = 0;
            for (user, outcome) in market.votes.iter() {
                if outcome == consensus_outcome {
                    let _ = user; // used only for iteration
                    count += 1;
                }
            }
            count
        } else {
            0
        };

        CommunityConsensus {
            outcome: consensus_outcome,
            votes: leading_vote_count,
            total_votes,
            percentage: consensus_percentage,
        }
    }

    /// Calculates basic analytics for a market (placeholder implementation).
    ///
    /// This function provides a placeholder for basic market analytics calculation.
    /// In a production implementation, this would calculate comprehensive market
    /// metrics such as volatility, participation trends, and prediction accuracy.
    ///
    /// # Parameters
    ///
    /// * `_market` - Reference to the market to analyze (currently unused)
    ///
    /// # Returns
    ///
    /// * `MarketAnalytics` - Empty analytics struct (placeholder)
    ///
    /// # Note
    ///
    /// This is a placeholder implementation. In a production system, this function
    /// would calculate metrics such as:
    /// - Market volatility over time
    /// - Participation rate trends
    /// - Prediction accuracy scores
    /// - Stake distribution patterns
    /// - Time-series analysis of voting behavior
    ///
    /// # Example
    ///
    /// ```rust
    /// use soroban_sdk::{Env, Symbol};
    /// use crate::markets::{MarketAnalytics, MarketStateManager};
    ///
    /// let env = Env::default();
    /// let market_id = Symbol::new(&env, "market_123");
    /// let market = MarketStateManager::get_market(&env, &market_id)?;
    ///
    /// // Currently returns placeholder analytics
    /// let analytics = MarketAnalytics::calculate_basic_analytics(&market);
    ///
    /// // In future versions, this would provide detailed insights
    /// // println!("Market volatility: {}", analytics.volatility);
    /// // println!("Participation trend: {:?}", analytics.trend);
    /// ```
    pub fn calculate_basic_analytics(_market: &Market) -> MarketAnalytics {
        // This is a placeholder implementation
        // In a real implementation, you would calculate comprehensive analytics
        MarketAnalytics
    }
}

pub struct MarketStats {
    pub total_votes: u32,
    pub total_staked: i128,
    pub total_dispute_stakes: i128,
    pub outcome_distribution: Map<String, u32>,
}

/// Statistics for the winning outcome of a resolved market.
///
/// This structure contains detailed information about the winning side
/// of a prediction market, including stake distribution and participant
/// counts. It's essential for calculating individual payouts and
/// understanding market resolution outcomes.
///
/// # Fields
///
/// * `winning_outcome` - The outcome that won the market
/// * `winning_total` - Total amount staked on the winning outcome (in token base units)
/// * `winning_voters` - Number of participants who voted for the winning outcome
/// * `total_pool` - Total amount staked across all outcomes (in token base units)
///
/// # Payout Calculations
///
/// This structure provides the data needed for payout calculations:
/// - Individual payout = (user_stake / winning_total) × total_pool × (1 - fee_rate)
/// - Payout multiplier = total_pool / winning_total
///
/// # Example Usage
///
/// ```rust
/// use crate::markets::MarketAnalytics;
/// use soroban_sdk::{Env, String, Symbol};
///
/// let env = Env::default();
/// let market_id = Symbol::new(&env, "resolved_market");
/// let market = MarketStateManager::get_market(&env, &market_id)?;
/// let winning_outcome = String::from_str(&env, "Yes");
///
/// let winning_stats = MarketAnalytics::calculate_winning_stats(&market, &winning_outcome);
/// let payout_multiplier = winning_stats.total_pool as f64 / winning_stats.winning_total as f64;
///
/// println!("Winners: {} participants", winning_stats.winning_voters);
/// println!("Payout multiplier: {:.2}x", payout_multiplier);
/// ```
#[derive(Clone, Debug)]
pub struct WinningStats {
    pub winning_outcome: String,
    pub winning_total: i128,
    pub winning_voters: u32,
    pub total_pool: i128,
}

/// Individual user participation statistics for a specific market.
///
/// This structure tracks a user's complete involvement in a market,
/// including voting status, stake amounts, dispute participation,
/// and claim status. It's used for user interfaces and determining
/// user eligibility for various market operations.
///
/// # Fields
///
/// * `has_voted` - Whether the user has cast a vote in this market
/// * `stake` - Amount the user staked on their chosen outcome (in token base units)
/// * `dispute_stake` - Amount the user staked in disputes (in token base units)
/// * `has_claimed` - Whether the user has claimed their winnings (if applicable)
/// * `voted_outcome` - The outcome the user voted for (None if hasn't voted)
///
/// # Use Cases
///
/// - **UI Display**: Show user's current position and eligibility
/// - **Access Control**: Determine if user can perform specific actions
/// - **Payout Calculation**: Calculate individual winnings
/// - **Analytics**: Track user engagement patterns
///
/// # Example Usage
///
/// ```rust
/// use crate::markets::MarketAnalytics;
/// use soroban_sdk::{Env, Address, Symbol};
///
/// let env = Env::default();
/// let user = Address::generate(&env);
/// let market_id = Symbol::new(&env, "market_123");
/// let market = MarketStateManager::get_market(&env, &market_id)?;
///
/// let user_stats = MarketAnalytics::get_user_stats(&market, &user);
///
/// if user_stats.has_voted {
///     println!("User voted for: {:?}", user_stats.voted_outcome);
///     println!("Stake: {} stroops", user_stats.stake);
/// }
///
/// if !user_stats.has_claimed && market.winning_outcomes.is_some() {
///     println!("User may be eligible to claim winnings");
/// }
/// ```
#[derive(Clone, Debug)]
pub struct UserStats {
    pub has_voted: bool,
    pub stake: i128,
    pub dispute_stake: i128,
    pub has_claimed: bool,
    pub voted_outcome: Option<String>,
}

/// Community consensus analysis for hybrid market resolution.
///
/// This structure represents the collective opinion of market participants,
/// showing which outcome has the strongest community support. It's a crucial
/// component of Hermes's hybrid resolution algorithm that combines
/// oracle data with community wisdom.
///
/// # Fields
///
/// * `outcome` - The outcome with the highest community support
/// * `votes` - Number of votes for the leading outcome
/// * `total_votes` - Total number of votes cast in the market
/// * `percentage` - Percentage of votes for the leading outcome (0-100)
///
/// # Consensus Strength
///
/// The consensus is considered "strong" when:
/// - `percentage` > 50% (majority support)
/// - `total_votes` >= 5 (minimum participation threshold)
///
/// Strong consensus influences the hybrid resolution algorithm by providing
/// a 30% weight against the oracle's 70% weight when they disagree.
///
/// # Example Usage
///
/// ```rust
/// use crate::markets::{MarketAnalytics, MarketUtils};
/// use soroban_sdk::{Env, String, Symbol};
///
/// let env = Env::default();
/// let market_id = Symbol::new(&env, "market_123");
/// let market = MarketStateManager::get_market(&env, &market_id)?;
///
/// let consensus = MarketAnalytics::calculate_community_consensus(&market);
/// let oracle_result = String::from_str(&env, "No");
///
/// // Check consensus strength
/// if consensus.percentage > 50 && consensus.total_votes >= 5 {
///     println!("Strong community consensus: {} ({}%)", consensus.outcome, consensus.percentage);
///
///     // Apply hybrid resolution
///     let final_result = MarketUtils::determine_final_result(&env, &oracle_result, &consensus);
///     println!("Final result: {}", final_result);
/// } else {
///     println!("Weak consensus, defaulting to oracle result");
/// }
/// ```
#[derive(Clone, Debug)]
#[contracttype]
pub struct CommunityConsensus {
    pub outcome: String,
    pub votes: u32,
    pub total_votes: u32,
    pub percentage: u32,
}

// ===== MARKET TESTING UTILITIES =====

/// Market testing utilities for development, testing, and debugging.
///
/// This struct provides helper functions specifically designed for testing
/// market functionality. These functions create test data, simulate market
/// operations, and provide utilities for unit tests and integration testing.
///
/// **Note**: These functions are intended for testing environments only.