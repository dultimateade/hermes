#![no_main]

//! Structure-aware transition fuzzer for the standalone fees contract.
//!
//! Corpus bytes are grouped into 16-byte actions.  The target exercises
//! initialization, fee commits/updates/application/cancellation, collection,
//! authorization, pausing, and ledger advancement while checking the fee and
//! balance invariants after every action.

use fees::{FeeConfig, FeesContract, FeesContractClient, MAX_FEE_AMOUNT};
use libfuzzer_sys::fuzz_target;
use soroban_sdk::{
    testutils::{Address as _, Ledger, LedgerInfo},
    Address, BytesN, Env,
};

const ACTION_SIZE: usize = 16;

fuzz_target!(|data: &[u8]| {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let other = Address::generate(&env);
    let caller = Address::generate(&env);
    let contract_id = env.register(FeesContract, ());
    let client = FeesContractClient::new(&env, &contract_id);

    let _ = client.try_initialize(&admin);

    for action in data.chunks(ACTION_SIZE) {
        if action.len() != ACTION_SIZE {
            break;
        }

        let payload = &action[1..];
        let actor = if payload.last().copied().unwrap_or(0) & 1 == 0 {
            admin.clone()
        } else {
            other.clone()
        };

        match action[0] % 11 {
            0 => advance_ledger(&env, payload),
            1 => {
                let mut hash = [0u8; 32];
                let copy_len = payload.len().min(hash.len());
                hash[..copy_len].copy_from_slice(&payload[..copy_len]);
                let _ = client.try_commit_fee_config(&actor, &BytesN::from_array(&env, &hash));
            }
            2 => {
                let config = config_from_payload(payload);
                let _ = client.try_update_fee_config(&actor, &config);
            }
            3 => {
                let _ = client.try_apply_fee_update(&actor);
            }
            4 => {
                let _ = client.try_cancel_fee_update(&actor);
            }
            5 => {
                let percentage = i128::from(i64::from_le_bytes(payload[..8].try_into().unwrap()));
                let _ = client.try_set_platform_fee(&actor, &percentage);
            }
            6 => {
                let target = if payload[0] & 1 == 0 {
                    caller.clone()
                } else {
                    other.clone()
                };
                let _ = client.try_authorize_caller(&actor, &target);
            }
            7 => {
                let amount = i128::from(i64::from_le_bytes(payload[..8].try_into().unwrap()));
                let source = if payload[8] & 1 == 0 {
                    caller.clone()
                } else {
                    other.clone()
                };
                let _ = client.try_record_fee(&source, &amount);
            }
            8 => {
                let _ = client.try_collect_fees(&actor);
            }
            9 => {
                let _ = client.try_pause_fees(&actor);
            }
            10 => {
                let _ = client.try_unpause_fees(&actor);
            }
            _ => unreachable!(),
        }

        assert_invariants(&client);
    }
});

fn advance_ledger(env: &Env, payload: &[u8]) {
    let delta = u64::from_le_bytes(payload[..8].try_into().unwrap()) % (30 * 24 * 60 * 60);
    env.ledger().set(LedgerInfo {
        timestamp: env.ledger().timestamp().saturating_add(delta),
        protocol_version: env.ledger().protocol_version(),
        sequence_number: env.ledger().sequence().saturating_add(1),
        network_id: env.ledger().network_id(),
        base_reserve: env.ledger().base_reserve(),
        min_temp_entry_ttl: env.ledger().min_temp_entry_ttl(),
        min_persistent_entry_ttl: env.ledger().min_persistent_entry_ttl(),
        max_entry_ttl: env.ledger().max_entry_ttl(),
    });
}

fn config_from_payload(payload: &[u8]) -> FeeConfig {
    let percentage = i128::from(i64::from_le_bytes(payload[..8].try_into().unwrap()));
    let creation_fee = i128::from(payload[8] as i8);
    let min_fee_amount = i128::from(payload[9] as i8);
    let max_fee_amount = i128::from(payload[10] as i8);
    let fees_enabled = payload[11] & 1 == 0;
    let collection_threshold =
        i128::from(i32::from_le_bytes([payload[12], payload[13], payload[14], 0]));

    FeeConfig {
        platform_fee_percentage: percentage,
        creation_fee,
        min_fee_amount,
        max_fee_amount,
        collection_threshold,
        fees_enabled,
    }
}

fn assert_invariants(client: &FeesContractClient<'_>) {
    let config = match client.try_get_fee_config() {
        Ok(config) => config,
        Err(_) => return,
    };
    assert!(
        (0..=10_000).contains(&config.platform_fee_percentage),
        "platform fee percentage left configured range"
    );
    assert!(config.creation_fee >= 0);
    assert!(config.min_fee_amount >= 0);
    assert!(config.max_fee_amount >= 0);
    assert!(config.collection_threshold >= 0);
    assert!(config.min_fee_amount <= config.max_fee_amount);
    assert!(config.max_fee_amount <= MAX_FEE_AMOUNT);
    if config.fees_enabled {
        assert!(config.min_fee_amount > 0);
    }

    let collected = match client.try_get_collected_fees() {
        Ok(value) => value,
        Err(_) => return,
    };
    assert!(collected >= 0, "collected fee balance became negative");
}
