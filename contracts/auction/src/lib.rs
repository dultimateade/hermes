#![no_std]

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, symbol_short, token, Address, Env,
};

/// Bitmap of supported auction capabilities.
/// bit 0: basic auction lifecycle; bit 1: reserve prices;
/// bit 2: capped anti-sniping extensions; bit 3: seller cancellation.
pub const CAPABILITIES: u64 = 0b1111;

const MAX_AUCTION_COUNT: u32 = 10_000;
const AUCTION_TTL_LEDGERS: u32 = 6_307_200;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum AuctionError {
    NotInitialized = 1,
    AlreadyInitialized = 2,
    Unauthorized = 3,
    InvalidConfig = 4,
    InvalidAuction = 5,
    AuctionNotFound = 6,
    AuctionNotActive = 7,
    AuctionNotEnded = 8,
    AuctionLimitReached = 9,
    BidTooLow = 10,
    SellerCannotBid = 11,
    Overflow = 12,
    InvalidState = 13,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Config,
    AuctionCount,
    Auction(u32),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuctionConfig {
    pub admin: Address,
    pub payment_token: Address,
    pub min_duration_seconds: u64,
    pub max_duration_seconds: u64,
    pub extension_window_seconds: u64,
    pub max_extension_seconds: u64,
    pub max_auctions: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuctionStatus {
    Active,
    Cancelled,
    Finalized,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuctionData {
    pub id: u32,
    pub seller: Address,
    pub item_token: Address,
    pub item_amount: i128,
    pub reserve_price: i128,
    pub highest_bidder: Option<Address>,
    pub highest_bid: i128,
    pub start_time: u64,
    pub end_time: u64,
    pub max_end_time: u64,
    pub status: AuctionStatus,
}

#[contract]
pub struct Auction;

impl Auction {
    fn config(env: &Env) -> Result<AuctionConfig, AuctionError> {
        env.storage()
            .instance()
            .get(&DataKey::Config)
            .ok_or(AuctionError::NotInitialized)
    }

    fn auction(env: &Env, auction_id: u32) -> Result<AuctionData, AuctionError> {
        env.storage()
            .persistent()
            .get(&DataKey::Auction(auction_id))
            .ok_or(AuctionError::AuctionNotFound)
    }

    fn extend_instance_ttl(env: &Env) {
        let ttl = AUCTION_TTL_LEDGERS.min(env.storage().max_ttl());
        env.storage().instance().extend_ttl(ttl, ttl);
    }

    fn extend_auction_ttl(env: &Env, auction_id: u32) {
        let ttl = AUCTION_TTL_LEDGERS.min(env.storage().max_ttl());
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::Auction(auction_id), ttl, ttl);
    }

    fn require_initialized(env: &Env) -> Result<AuctionConfig, AuctionError> {
        Self::extend_instance_ttl(env);
        Self::config(env)
    }
}

#[contractimpl]
impl Auction {
    /// Initializes auction policy exactly once.
    pub fn initialize(
        env: Env,
        admin: Address,
        payment_token: Address,
        min_duration_seconds: u64,
        max_duration_seconds: u64,
        extension_window_seconds: u64,
        max_extension_seconds: u64,
        max_auctions: u32,
    ) -> Result<(), AuctionError> {
        admin.require_auth();
        if env.storage().instance().has(&DataKey::Config) {
            return Err(AuctionError::AlreadyInitialized);
        }
        if min_duration_seconds == 0
            || max_duration_seconds < min_duration_seconds
            || extension_window_seconds > max_duration_seconds
            || max_extension_seconds > max_duration_seconds
            || (extension_window_seconds == 0 && max_extension_seconds != 0)
            || max_auctions == 0
            || max_auctions > MAX_AUCTION_COUNT
        {
            return Err(AuctionError::InvalidConfig);
        }

        env.storage().instance().set(
            &DataKey::Config,
            &AuctionConfig {
                admin,
                payment_token: payment_token.clone(),
                min_duration_seconds,
                max_duration_seconds,
                extension_window_seconds,
                max_extension_seconds,
                max_auctions,
            },
        );
        env.storage().instance().set(&DataKey::AuctionCount, &0u32);
        Self::extend_instance_ttl(&env);
        env.events().publish((symbol_short!("Init"),), payment_token);
        Ok(())
    }

    /// Returns the supported feature bitmap.
    pub fn capabilities(_env: Env) -> u64 {
        CAPABILITIES
    }

    /// Creates an auction and escrows the item from its authenticated seller.
    pub fn create_auction(
        env: Env,
        seller: Address,
        item_token: Address,
        item_amount: i128,
        reserve_price: i128,
        start_time: u64,
        end_time: u64,
    ) -> Result<u32, AuctionError> {
        let config = Self::require_initialized(&env)?;
        seller.require_auth();

        let now = env.ledger().timestamp();
        let duration = end_time
            .checked_sub(start_time)
            .ok_or(AuctionError::InvalidAuction)?;
        let latest_start = now
            .checked_add(config.max_duration_seconds)
            .ok_or(AuctionError::Overflow)?;
        if item_amount <= 0
            || reserve_price <= 0
            || start_time < now
            || duration < config.min_duration_seconds
            || duration > config.max_duration_seconds
            || start_time > latest_start
        {
            return Err(AuctionError::InvalidAuction);
        }
        let max_end_time = end_time
            .checked_add(config.max_extension_seconds)
            .ok_or(AuctionError::Overflow)?;
        let auction_count: u32 = env
            .storage()
            .instance()
            .get(&DataKey::AuctionCount)
            .unwrap_or(0);
        if auction_count >= config.max_auctions {
            return Err(AuctionError::AuctionLimitReached);
        }
        let auction_id = auction_count
            .checked_add(1)
            .ok_or(AuctionError::AuctionLimitReached)?;

        token::Client::new(&env, &item_token).transfer(
            &seller,
            &env.current_contract_address(),
            &item_amount,
        );

        let data = AuctionData {
            id: auction_id,
            seller: seller.clone(),
            item_token: item_token.clone(),
            item_amount,
            reserve_price,
            highest_bidder: None,
            highest_bid: 0,
            start_time,
            end_time,
            max_end_time,
            status: AuctionStatus::Active,
        };
        env.storage()
            .persistent()
            .set(&DataKey::Auction(auction_id), &data);
        env.storage().instance().set(&DataKey::AuctionCount, &auction_id);
        Self::extend_auction_ttl(&env, auction_id);
        env.events().publish(
            (symbol_short!("Created"), auction_id),
            (seller, item_token, item_amount, reserve_price, end_time),
        );
        Ok(auction_id)
    }

    /// Places a higher bid, returning the prior leader's escrow immediately.
    pub fn place_bid(
        env: Env,
        bidder: Address,
        auction_id: u32,
        amount: i128,
    ) -> Result<(), AuctionError> {
        let config = Self::require_initialized(&env)?;
        bidder.require_auth();
        let mut data = Self::auction(&env, auction_id)?;
        let now = env.ledger().timestamp();
        if data.status != AuctionStatus::Active || now >= data.end_time || now < data.start_time {
            return Err(AuctionError::AuctionNotActive);
        }
        if bidder == data.seller {
            return Err(AuctionError::SellerCannotBid);
        }
        if amount <= 0
            || amount < data.reserve_price
            || amount <= data.highest_bid
        {
            return Err(AuctionError::BidTooLow);
        }
        let previous_bidder = data.highest_bidder.clone();
        let previous_bid = data.highest_bid;

        if config.extension_window_seconds > 0
            && data.end_time.saturating_sub(now) <= config.extension_window_seconds
            && data.end_time < data.max_end_time
        {
            let remaining_extension = data
                .max_end_time
                .checked_sub(data.end_time)
                .ok_or(AuctionError::InvalidState)?;
            let candidate_end = data
                .end_time
                .checked_add(config.extension_window_seconds.min(remaining_extension))
                .ok_or(AuctionError::Overflow)?;
            data.end_time = candidate_end.min(data.max_end_time);
        }
        data.highest_bidder = Some(bidder.clone());
        data.highest_bid = amount;
        env.storage()
            .persistent()
            .set(&DataKey::Auction(auction_id), &data);
        Self::extend_auction_ttl(&env, auction_id);

        let payment = token::Client::new(&env, &config.payment_token);
        payment.transfer(&bidder, &env.current_contract_address(), &amount);
        if let Some(previous_bidder) = previous_bidder {
            if previous_bid <= 0 {
                return Err(AuctionError::InvalidState);
            }
            payment.transfer(
                &env.current_contract_address(),
                &previous_bidder,
                &previous_bid,
            );
        }
        env.events().publish(
            (symbol_short!("Bid"), auction_id),
            (bidder, amount, data.end_time),
        );
        Ok(())
    }

    /// Cancels an auction before it ends, provided no bids have been placed.
    pub fn cancel_auction(
        env: Env,
        seller: Address,
        auction_id: u32,
    ) -> Result<(), AuctionError> {
        Self::require_initialized(&env)?;
        seller.require_auth();
        let mut data = Self::auction(&env, auction_id)?;
        if data.seller != seller {
            return Err(AuctionError::Unauthorized);
        }
        if data.status != AuctionStatus::Active
            || data.highest_bidder.is_some()
            || env.ledger().timestamp() >= data.end_time
        {
            return Err(AuctionError::AuctionNotActive);
        }

        data.status = AuctionStatus::Cancelled;
        env.storage()
            .persistent()
            .set(&DataKey::Auction(auction_id), &data);
        Self::extend_auction_ttl(&env, auction_id);
        token::Client::new(&env, &data.item_token).transfer(
            &env.current_contract_address(),
            &seller,
            &data.item_amount,
        );
        env.events()
            .publish((symbol_short!("Cancelled"), auction_id), seller);
        Ok(())
    }

    /// Finalizes an ended auction; any caller may trigger settlement.
    pub fn finalize_auction(
        env: Env,
        auction_id: u32,
    ) -> Result<Option<Address>, AuctionError> {
        let config = Self::require_initialized(&env)?;
        let mut data = Self::auction(&env, auction_id)?;
        if data.status != AuctionStatus::Active {
            return Err(AuctionError::AuctionNotActive);
        }
        if env.ledger().timestamp() < data.end_time {
            return Err(AuctionError::AuctionNotEnded);
        }

        data.status = AuctionStatus::Finalized;
        env.storage()
            .persistent()
            .set(&DataKey::Auction(auction_id), &data);
        Self::extend_auction_ttl(&env, auction_id);

        let contract = env.current_contract_address();
        let winner = data.highest_bidder.clone();
        if let Some(ref winner_address) = winner {
            token::Client::new(&env, &config.payment_token).transfer(
                &contract,
                &data.seller,
                &data.highest_bid,
            );
            token::Client::new(&env, &data.item_token).transfer(
                &contract,
                winner_address,
                &data.item_amount,
            );
        } else {
            token::Client::new(&env, &data.item_token).transfer(
                &contract,
                &data.seller,
                &data.item_amount,
            );
        }
        env.events()
            .publish((symbol_short!("Finalized"), auction_id), winner.clone());
        Ok(winner)
    }

    /// Returns the current state of an auction.
    pub fn get_auction(env: Env, auction_id: u32) -> Result<AuctionData, AuctionError> {
        Self::require_initialized(&env)?;
        let data = Self::auction(&env, auction_id)?;
        Self::extend_auction_ttl(&env, auction_id);
        Ok(data)
    }
}

#[cfg(test)]
mod test;
