#![cfg(test)]

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger, LedgerInfo},
    token, Address, BytesN, Env,
};

struct TestSetup {
    env: Env,
    seller: Address,
    first_bidder: Address,
    second_bidder: Address,
    token_id: Address,
    contract_id: Address,
}

fn setup() -> TestSetup {
    let env = Env::default();
    env.mock_all_auths();
    let seller = Address::generate(&env);
    let first_bidder = Address::generate(&env);
    let second_bidder = Address::generate(&env);
    let token_admin = Address::generate(&env);
    let token_id = env
        .register_stellar_asset_contract_v2(token_admin.clone())
        .address();
    let asset = token::StellarAssetClient::new(&env, &token_id);
    asset.mint(&first_bidder, &1_000);
    asset.mint(&second_bidder, &1_000);

    let contract_id = env.register(Auction, ());
    TestSetup {
        env,
        seller,
        first_bidder,
        second_bidder,
        token_id,
        contract_id,
    }
}

fn create_auction(setup: &TestSetup, reserve: i128, end_time: u64) -> u32 {
    let item_id = BytesN::from_array(&setup.env, &[7; 32]);
    AuctionClient::new(&setup.env, &setup.contract_id).create_auction(
        &setup.seller,
        &item_id,
        &setup.token_id,
        &reserve,
        &end_time,
    )
}

fn set_time(env: &Env, timestamp: u64) {
    let ledger = env.ledger();
    ledger.set(LedgerInfo {
        timestamp,
        protocol_version: ledger.protocol_version(),
        sequence_number: ledger.sequence().saturating_add(1),
        network_id: ledger.network_id(),
        base_reserve: ledger.base_reserve(),
        min_temp_entry_ttl: ledger.min_temp_entry_ttl(),
        min_persistent_entry_ttl: ledger.min_persistent_entry_ttl(),
        max_entry_ttl: ledger.max_entry_ttl(),
    });
}

#[test]
fn capabilities_returns_supported_feature_bitmap() {
    let setup = setup();
    let client = AuctionClient::new(&setup.env, &setup.contract_id);
    assert_eq!(client.capabilities(), CAPABILITIES);
    assert_eq!(CAPABILITIES, 0b1111);
}

#[test]
fn bids_are_escrowed_outbid_and_paid_to_seller_on_finalize() {
    let setup = setup();
    let auction_id = create_auction(&setup, 50, 600);
    let client = AuctionClient::new(&setup.env, &setup.contract_id);

    client.place_bid(&setup.first_bidder, &auction_id, &100);
    client.place_bid(&setup.second_bidder, &auction_id, &150);

    let asset = token::Client::new(&setup.env, &setup.token_id);
    assert_eq!(asset.balance(&setup.first_bidder), 1_000);
    assert_eq!(asset.balance(&setup.second_bidder), 850);
    assert_eq!(
        client.try_finalize(&auction_id),
        Ok(Err(AuctionError::AuctionNotEnded))
    );

    set_time(&setup.env, 600);
    assert_eq!(
        client.finalize(&auction_id),
        Some(setup.second_bidder.clone())
    );
    assert_eq!(asset.balance(&setup.seller), 150);
    assert_eq!(
        client.get_auction(&auction_id).unwrap().status,
        AuctionStatus::Finalized
    );
}

#[test]
fn near_deadline_bid_extends_time_and_reserve_is_enforced() {
    let setup = setup();
    let auction_id = create_auction(&setup, 100, 600);
    let client = AuctionClient::new(&setup.env, &setup.contract_id);

    assert_eq!(
        client.try_place_bid(&setup.first_bidder, &auction_id, &99),
        Ok(Err(AuctionError::BidTooLow))
    );
    set_time(&setup.env, 350);
    client.place_bid(&setup.first_bidder, &auction_id, &100);
    let auction = client.get_auction(&auction_id).unwrap();
    assert_eq!(auction.end_time, 900);
    assert_eq!(auction.bid_extensions, 1);
}

#[test]
fn seller_can_cancel_only_an_unbid_auction() {
    let setup = setup();
    let auction_id = create_auction(&setup, 10, 600);
    let client = AuctionClient::new(&setup.env, &setup.contract_id);
    client.cancel(&setup.seller, &auction_id);
    assert_eq!(
        client.get_auction(&auction_id).unwrap().status,
        AuctionStatus::Cancelled
    );
    assert_eq!(
        client.try_finalize(&auction_id),
        Ok(Err(AuctionError::AuctionClosed))
    );
}
