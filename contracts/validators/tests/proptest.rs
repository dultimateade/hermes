#![cfg(test)]

use proptest::prelude::*;
use soroban_sdk::{testutils::Address as _, Address, Env};
use validators::{ValidatorError, ValidatorsContract, ValidatorsContractClient};

fn initialized(
    env: &Env,
    min_stake: i128,
    max_stake: i128,
) -> (Address, ValidatorsContractClient<'_>) {
    env.mock_all_auths();
    let admin = Address::generate(env);
    let contract_id = env.register_contract(None, ValidatorsContract);
    let client = ValidatorsContractClient::new(env, &contract_id);
    client.initialize(&admin, &min_stake, &max_stake);
    (admin, client)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn initialize_accepts_only_nonnegative_ordered_stake_limits(
        min_stake in any::<i128>(),
        max_stake in any::<i128>(),
    ) {
        let env = Env::default();
        env.mock_all_auths();
        let admin = Address::generate(&env);
        let contract_id = env.register_contract(None, ValidatorsContract);
        let client = ValidatorsContractClient::new(&env, &contract_id);

        let result = client.try_initialize(&admin, &min_stake, &max_stake);
        if min_stake < 0 || max_stake < 0 || min_stake > max_stake {
            prop_assert_eq!(result, Ok(Err(ValidatorError::InvalidConfig)));
        } else {
            prop_assert_eq!(result, Ok(Ok(())));
        }
    }

    #[test]
    fn register_and_update_stake_enforce_inclusive_bounds(
        min_stake in 0i128..=1_000_000,
        spread in 0i128..=1_000_000,
        stake_case in 0u8..6,
        arbitrary_stake in any::<i128>(),
    ) {
        let env = Env::default();
        let max_stake = min_stake + spread;
        let stake = match stake_case {
            0 => arbitrary_stake,
            1 => min_stake - 1,
            2 => min_stake,
            3 => min_stake + spread / 2,
            4 => max_stake,
            _ => max_stake + 1,
        };
        let (_, client) = initialized(&env, min_stake, max_stake);
        let register_address = Address::generate(&env);
        let update_address = Address::generate(&env);
        let missing_address = Address::generate(&env);
        client.register_validator(&update_address, &min_stake);

        let expected = if stake < min_stake {
            Err(ValidatorError::StakeTooLow)
        } else if stake > max_stake {
            Err(ValidatorError::StakeTooHigh)
        } else {
            Ok(())
        };
        let register_result = client.try_register_validator(&register_address, &stake);
        let update_result = client.try_update_stake(&update_address, &stake);

        match expected {
            Ok(()) => {
                prop_assert_eq!(register_result, Ok(Ok(())));
                prop_assert_eq!(update_result, Ok(Ok(())));
                prop_assert_eq!(client.get_validator(&update_address).unwrap().stake, stake);
                prop_assert_eq!(
                    client.try_register_validator(&register_address, &stake),
                    Ok(Err(ValidatorError::AlreadyRegistered))
                );
                prop_assert_eq!(
                    client.try_update_stake(&missing_address, &stake),
                    Ok(Err(ValidatorError::ValidatorNotFound))
                );
            }
            Err(error) => {
                prop_assert_eq!(register_result, Ok(Err(error)));
                prop_assert_eq!(update_result, Ok(Err(error)));
                prop_assert_eq!(client.get_validator(&update_address).unwrap().stake, min_stake);
                prop_assert!(!client.is_validator(&register_address));
            }
        }
    }

    #[test]
    fn stake_limit_updates_reject_negative_or_reversed_bounds(
        min_stake in any::<i128>(),
        max_stake in any::<i128>(),
    ) {
        let env = Env::default();
        let (admin, client) = initialized(&env, 0, 1_000_000);

        let result = client.try_update_stake_limits(&admin, &min_stake, &max_stake);
        if min_stake < 0 || max_stake < 0 || min_stake > max_stake {
            prop_assert_eq!(result, Ok(Err(ValidatorError::InvalidConfig)));
            prop_assert_eq!(client.try_register_validator(
                &Address::generate(&env),
                &1,
            ), Ok(Ok(())));
        } else {
            prop_assert_eq!(result, Ok(Ok(())));
            let probe = Address::generate(&env);
            let below_minimum = min_stake.saturating_sub(1);
            prop_assert_eq!(
                client.try_register_validator(&probe, &below_minimum),
                Ok(Err(ValidatorError::StakeTooLow))
            );
            prop_assert_eq!(
                client.try_register_validator(&Address::generate(&env), &min_stake),
                Ok(Ok(()))
            );
            if max_stake < i128::MAX {
                prop_assert_eq!(
                    client.try_register_validator(
                        &Address::generate(&env),
                        &(max_stake + 1),
                    ),
                    Ok(Err(ValidatorError::StakeTooHigh))
                );
            }
        }
    }

    #[test]
    fn ownership_transfer_rejects_self_and_accepts_distinct_owner(
        transfer_to_self in any::<bool>(),
    ) {
        let env = Env::default();
        let (admin, client) = initialized(&env, 0, 1_000_000);
        let new_owner = if transfer_to_self {
            admin.clone()
        } else {
            Address::generate(&env)
        };

        let result = client.try_transfer_ownership(&admin, &new_owner);
        if transfer_to_self {
            prop_assert_eq!(result, Ok(Err(ValidatorError::InvalidNewOwner)));
            prop_assert_eq!(client.admin(), admin);
        } else {
            prop_assert_eq!(result, Ok(Ok(())));
            prop_assert_eq!(client.admin(), new_owner);
        }
    }

    #[test]
    fn deregistration_is_rejected_only_during_an_active_round(
        active_round in any::<bool>(),
    ) {
        let env = Env::default();
        let (admin, client) = initialized(&env, 0, 1_000_000);
        let validator = Address::generate(&env);
        client.register_validator(&validator, &1);
        if active_round {
            client.start_resolution_round(&admin, &validator);
        }

        let result = client.try_deregister_validator(&validator);
        if active_round {
            prop_assert_eq!(result, Ok(Err(ValidatorError::ValidatorInActiveRound)));
            prop_assert!(client.is_validator(&validator));
        } else {
            prop_assert_eq!(result, Ok(Ok(())));
            prop_assert!(!client.is_validator(&validator));
        }
    }
}
