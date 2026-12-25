//! Market management system for Hermes contract
//!
//! This module provides a comprehensive market management system split into focused submodules:
//! - `lifecycle` - Market creation, state management, and lifecycle (pause/resume)
//! - `pricing` - Fee calculation and market pricing logic
//! - `liquidity` - Market analytics, statistics, and liquidity data
//! - `validation` - Input validation and market state validation

pub mod lifecycle;
pub mod pricing;
pub mod liquidity;
pub mod validation;

// Re-export the main types from each module
pub use lifecycle::{
    MarketCreator, OutcomeCapManager, MarketStateManager, MarketStateLogic, MarketPauseManager,
    DEFAULT_MAX_OUTCOMES_PER_MARKET, MIN_OUTCOMES_PER_MARKET, MAX_OUTCOMES_PER_MARKET_CEILING,
    MAX_QUESTION_LENGTH,
};

pub use pricing::MarketUtils;
pub use liquidity::MarketAnalytics;
pub use validation::{MarketValidator, MarketReadCache, MarketTestHelpers};
