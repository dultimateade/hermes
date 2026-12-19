#![cfg(test)]

use super::*;
use soroban_sdk::{token::StellarAssetClient, testutils::Address as _, Env};

struct TestSetup {
    env: Env,
    contract_id: Address,
    seller: Address,
    bidder_one: Address,
    bidder_two: Address,
    item_token: Address,
    payment_token: Address,
}

fn setup() -> TestSetup {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(100);

    let admin = Address::generate(&env);
    let seller = Address::generate(&env);
    let bidder_one = Address::generate(&env);
    let bidder_two = Address::generate(&env);
    let item_token = env
        .register_stellar_asset_contract_v2(admin.clone())
        .address();
    let payment_token = env
        .register_stellar_asset_contract_v2(admin.clone())
        .address();
    let items = StellarAssetClient::new(&env, &item_token);
    items.mint(&seller, &10);
    let payments = StellarAssetClient::new(&env, &payment_token);
    payments.mint(&bidder_one, &1_000);
    payments.mint(&bidder_two, &1_000);

    let contract_id = env.register(Auction, ());
    let client = AuctionClient::new(&env, &contract_id);
    client.initialize(&admin, &payment_token, &10, &3_600, &60, &300, &10);

    TestSetup {
        env,
        contract_id,
        seller,
        bidder_one,
        bidder_two,
        item_token,
        payment_token,
    }
}

fn client(setup: &TestSetup) -> AuctionClient<'_> {
    AuctionClient::new(&setup.env, &setup.contract_id)
}

fn create_auction(setup: &TestSetup) -> u32 {
    client(setup).create_auction(
        &setup.seller,
        &setup.item_token,
        &1,
        &100,
        &100,
        &200,
    )
}

#[test]
fn initialize_rejects_invalid_duration_configuration() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let payment_token = Address::generate(&env);
    let contract_id = env.register(Auction, ());
    let client = AuctionClient::new(&env, &contract_id);

    assert_eq!(
        client.try_initialize(&admin, &payment_token, &20, &10, &0, &0, &10),
        Ok(Err(AuctionError::InvalidConfig))
    );
}

#[test]
fn outbid_refunds_previous_leader_and_finalizes_to_highest_bidder() {
    let setup = setup();
    let auction_id = create_auction(&setup);
    setup.env.ledger().set_timestamp(150);
    client(&setup).place_bid(&setup.bidder_one, &auction_id, &120);
    client(&setup).place_bid(&setup.bidder_two, &auction_id, &180);

    let payments = soroban_sdk::token::Client::new(&setup.env, &setup.payment_token);
    assert_eq!(payments.balance(&setup.bidder_one), 1_000);
    assert_eq!(payments.balance(&setup.bidder_two), 820);

    let current = client(&setup).get_auction(&auction_id);
    assert_eq!(current.highest_bidder, Some(setup.bidder_two.clone()));
    assert_eq!(current.highest_bid, 180);
    assert_eq!(current.end_time, 260);

    setup.env.ledger().set_timestamp(260);
    assert_eq!(
        client(&setup).finalize_auction(&auction_id),
        Some(setup.bidder_two.clone())
    );
    assert_eq!(payments.balance(&setup.seller), 180);
    let items = soroban_sdk::token::Client::new(&setup.env, &setup.item_token);
    assert_eq!(items.balance(&setup.bidder_two), 1);
    assert_eq!(
        client(&setup).get_auction(&auction_id).status,
        AuctionStatus::Finalized
    );
}

#[test]
fn only_seller_can_cancel_an_unbid_auction_and_item_is_returned() {
    let setup = setup();
    let auction_id = create_auction(&setup);
    let other = Address::generate(&setup.env);
    assert_eq!(
        client(&setup).try_cancel_auction(&other, &auction_id),
        Ok(Err(AuctionError::Unauthorized))
    );

    client(&setup).cancel_auction(&setup.seller, &auction_id);
    let items = soroban_sdk::token::Client::new(&setup.env, &setup.item_token);
    assert_eq!(items.balance(&setup.seller), 10);
    assert_eq!(
        client(&setup).get_auction(&auction_id).status,
        AuctionStatus::Cancelled
    );
}

#[test]
fn create_auction_rejects_zero_item_amount_without_escrowing() {
    let setup = setup();
    assert_eq!(
        client(&setup).try_create_auction(
            &setup.seller,
            &setup.item_token,
            &0,
            &100,
            &100,
            &200,
        ),
        Ok(Err(AuctionError::InvalidAuction))
    );
    let items = soroban_sdk::token::Client::new(&setup.env, &setup.item_token);
    assert_eq!(items.balance(&setup.seller), 10);
}
