#![no_std]

//! Escrowed ascending auctions for application-defined items.
//!
//! The seller creates an auction with an item identifier, reserve price,
//! payment token, and deadline. Bidders escrow increasing bids; each new
//! highest bid refunds the previous leader. Anyone may finalize after the
//! deadline, transferring the winning bid to the seller and emitting the
//! winner and item identifier for the integrating application to fulfill.
//! The contract settles payment only; fulfillment of the item is external.
//!
//! Bids and current auction state are public on-chain. A bid is irrevocable
//! while it is the highest bid, except that it is refunded when outbid.

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, symbol_short, token, Address, Env,
    BytesN,
};

const BID_EXTENSION_WINDOW: u64 = 300;
const BID_EXTENSION_SECONDS: u64 = 300;
const MAX_BID_EXTENSIONS: u32 = 3;
const MAX_ACTIVE_AUCTIONS: u32 = 100;
const MAX_AUCTION_DURATION_SECONDS: u64 = 28 * 24 * 60 * 60;
const AUCTION_TTL_THRESHOLD: u32 = 500_000;
const AUCTION_TTL_LEDGERS: u32 = 518_400;

/// Bitmap of supported auction capabilities.
pub const CAPABILITIES: u64 = 0b1111;

/// Stable error codes returned by auction entrypoints.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum AuctionError {
    InvalidAuction = 1,
    AuctionNotFound = 2,
    AuctionClosed = 3,
    BidTooLow = 4,
    SellerCannotBid = 5,
    InvalidBid = 6,
    AuctionNotEnded = 7,
    Unauthorized = 8,
    Overflow = 9,
    TooManyActiveAuctions = 10,
}

/// Lifecycle state of an auction.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuctionStatus {
    Open,
    Finalized,
    Cancelled,
}

/// Stored public state for one auction.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuctionData {
    pub seller: Address,
    pub item_id: BytesN<32>,
    pub payment_token: Address,
    pub reserve_price: i128,
    pub highest_bid: i128,
    pub highest_bidder: Option<Address>,
    pub end_time: u64,
    pub bid_extensions: u32,
    pub status: AuctionStatus,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    AuctionCounter,
    ActiveAuctionCount,
    Auction(u32),
}

/// Escrow-based ascending auction contract.
#[contract]
pub struct Auction;

#[contractimpl]
impl Auction {
    /// Create an auction with a positive reserve and a deadline within 28 days.
    pub fn create_auction(
        env: Env,
        seller: Address,
        item_id: BytesN<32>,
        payment_token: Address,
        reserve_price: i128,
        end_time: u64,
    ) -> Result<u32, AuctionError> {
        seller.require_auth();
        Self::extend_contract_ttl(&env);
        let now = env.ledger().timestamp();
        let latest_end_time = now
            .checked_add(MAX_AUCTION_DURATION_SECONDS)
            .ok_or(AuctionError::InvalidAuction)?;
        if reserve_price <= 0 || end_time <= now || end_time > latest_end_time {
            return Err(AuctionError::InvalidAuction);
        }
        let active_count: u32 = env
            .storage()
            .instance()
            .get(&DataKey::ActiveAuctionCount)
            .unwrap_or(0);
        if active_count >= MAX_ACTIVE_AUCTIONS {
            return Err(AuctionError::TooManyActiveAuctions);
        }

        let id: u32 = env
            .storage()
            .instance()
            .get(&DataKey::AuctionCounter)
            .unwrap_or(0u32)
            .checked_add(1)
            .ok_or(AuctionError::Overflow)?;
        let auction = AuctionData {
            seller: seller.clone(),
            item_id: item_id.clone(),
            payment_token,
            reserve_price,
            highest_bid: 0,
            highest_bidder: None,
            end_time,
            bid_extensions: 0,
            status: AuctionStatus::Open,
        };

        let next_active_count = active_count
            .checked_add(1)
            .ok_or(AuctionError::Overflow)?;
        env.storage()
            .instance()
            .set(&DataKey::AuctionCounter, &id);
        env.storage()
            .instance()
            .set(&DataKey::ActiveAuctionCount, &next_active_count);
        env.storage()
            .persistent()
            .set(&DataKey::Auction(id), &auction);
        Self::extend_auction_ttl(&env, &DataKey::Auction(id));
        env.events().publish(
            (symbol_short!("created"), id),
            (seller, item_id, reserve_price, end_time),
        );
        Ok(id)
    }

    /// Escrow a bid. It must exceed both the reserve and the current highest
    /// bid. Near-deadline bids extend the auction by five minutes, at most
    /// three times.
    pub fn place_bid(
        env: Env,
        bidder: Address,
        auction_id: u32,
        amount: i128,
    ) -> Result<(), AuctionError> {
        bidder.require_auth();
        Self::extend_contract_ttl(&env);
        let mut auction = Self::load_auction(&env, auction_id)?;
        if auction.status != AuctionStatus::Open || env.ledger().timestamp() >= auction.end_time {
            return Err(AuctionError::AuctionClosed);
        }
        if bidder == auction.seller {
            return Err(AuctionError::SellerCannotBid);
        }
        if amount <= 0 {
            return Err(AuctionError::InvalidBid);
        }
        if amount < auction.reserve_price || amount <= auction.highest_bid {
            return Err(AuctionError::BidTooLow);
        }

        let now = env.ledger().timestamp();
        let remaining = auction.end_time - now;
        if remaining <= BID_EXTENSION_WINDOW && auction.bid_extensions < MAX_BID_EXTENSIONS {
            auction.end_time = auction
                .end_time
                .checked_add(BID_EXTENSION_SECONDS)
                .ok_or(AuctionError::Overflow)?;
            auction.bid_extensions += 1;
        }

        let token = token::Client::new(&env, &auction.payment_token);
        let contract_address = env.current_contract_address();
        token.transfer(&bidder, &contract_address, &amount);
        if let Some(previous_bidder) = auction.highest_bidder.clone() {
            token.transfer(&contract_address, &previous_bidder, &auction.highest_bid);
        }

        auction.highest_bid = amount;
        auction.highest_bidder = Some(bidder.clone());
        env.storage()
            .persistent()
            .set(&DataKey::Auction(auction_id), &auction);
        Self::extend_auction_ttl(&env, &DataKey::Auction(auction_id));
        env.events().publish(
            (symbol_short!("bid"), auction_id),
            (bidder, amount, auction.end_time),
        );
        Ok(())
    }

    /// Finalize an ended auction and transfer the winning escrow to its seller.
    /// Returns the winning bidder, or `None` when no bid met the reserve.
    pub fn finalize(
        env: Env,
        auction_id: u32,
    ) -> Result<Option<Address>, AuctionError> {
        Self::extend_contract_ttl(&env);
        let mut auction = Self::load_auction(&env, auction_id)?;
        if auction.status != AuctionStatus::Open {
            return Err(AuctionError::AuctionClosed);
        }
        if env.ledger().timestamp() < auction.end_time {
            return Err(AuctionError::AuctionNotEnded);
        }

        if auction.highest_bidder.is_some() {
            let token = token::Client::new(&env, &auction.payment_token);
            token.transfer(
                &env.current_contract_address(),
                &auction.seller,
                &auction.highest_bid,
            );
        }
        Self::decrement_active_auction_count(&env)?;
        auction.status = AuctionStatus::Finalized;
        let winner = auction.highest_bidder.clone();
        env.storage()
            .persistent()
            .set(&DataKey::Auction(auction_id), &auction);
        Self::extend_auction_ttl(&env, &DataKey::Auction(auction_id));
        env.events().publish(
            (symbol_short!("finalize"), auction_id),
            (winner.clone(), auction.highest_bid, auction.item_id),
        );
        Ok(winner)
    }

    /// Cancel an auction that has received no bids. Only its seller may cancel.
    pub fn cancel(env: Env, seller: Address, auction_id: u32) -> Result<(), AuctionError> {
        seller.require_auth();
        Self::extend_contract_ttl(&env);
        let mut auction = Self::load_auction(&env, auction_id)?;
        if auction.status != AuctionStatus::Open {
            return Err(AuctionError::AuctionClosed);
        }
        if seller != auction.seller {
            return Err(AuctionError::Unauthorized);
        }
        if auction.highest_bidder.is_some() {
            return Err(AuctionError::AuctionClosed);
        }

        Self::decrement_active_auction_count(&env)?;
        auction.status = AuctionStatus::Cancelled;
        env.storage()
            .persistent()
            .set(&DataKey::Auction(auction_id), &auction);
        Self::extend_auction_ttl(&env, &DataKey::Auction(auction_id));
        env.events()
            .publish((symbol_short!("cancel"), auction_id), seller);
        Ok(())
    }

    /// Read an auction's current state.
    pub fn get_auction(env: Env, auction_id: u32) -> Option<AuctionData> {
        Self::extend_contract_ttl(&env);
        let key = DataKey::Auction(auction_id);
        let auction = env.storage().persistent().get(&key);
        if auction.is_some() {
            Self::extend_auction_ttl(&env, &key);
        }
        auction
    }

    /// Returns the supported capability bitmap.
    ///
    /// bit 0: create, bid, finalize; bit 1: reserve prices; bit 2: deadline
    /// extensions; bit 3: cancellation before the first bid.
    pub fn capabilities(_env: Env) -> u64 {
        CAPABILITIES
    }

    fn load_auction(env: &Env, auction_id: u32) -> Result<AuctionData, AuctionError> {
        env.storage()
            .persistent()
            .get(&DataKey::Auction(auction_id))
            .ok_or(AuctionError::AuctionNotFound)
    }

    fn decrement_active_auction_count(env: &Env) -> Result<(), AuctionError> {
        let active_count: u32 = env
            .storage()
            .instance()
            .get(&DataKey::ActiveAuctionCount)
            .unwrap_or(0);
        let remaining = active_count
            .checked_sub(1)
            .ok_or(AuctionError::Overflow)?;
        env.storage()
            .instance()
            .set(&DataKey::ActiveAuctionCount, &remaining);
        Ok(())
    }

    fn extend_auction_ttl(env: &Env, key: &DataKey) {
        env.storage()
            .persistent()
            .extend_ttl(key, AUCTION_TTL_THRESHOLD, AUCTION_TTL_LEDGERS);
    }

    fn extend_contract_ttl(env: &Env) {
        env.storage()
            .instance()
            .extend_ttl(AUCTION_TTL_THRESHOLD, AUCTION_TTL_LEDGERS);
    }
}

#[cfg(test)]
mod test;
