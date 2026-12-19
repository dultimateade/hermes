#![cfg(test)]

use proptest::prelude::*;
use soroban_sdk::{testutils::Address as _, Address, Env};
use validators::{ValidatorError, ValidatorsContract, ValidatorsContractClient};

fn setup(env: &Env) -> (Address, Address, ValidatorsContractClient<'_>) {
    env.mock_all_auths();
    let admin = Address::generate(env);
    let validator = Address::generate(env);
    let contract_id = env.register_contract(None, ValidatorsContract);
    let client = ValidatorsContractClient::new(env, &contract_id);
    (admin, validator, client)
}

proptest! {
    #[test]
    fn initialize_accepts_only_ordered_nonnegative_limits(
        min_stake in any::<i128>(),
        max_stake in any::<i128>(),
    ) {
        let env = Env::default();
        let (admin, _validator, client) = setup(&env);
        let result = client.try_initialize(&admin, &min_stake, &max_stake);

        if min_stake >= 0 && max_stake >= min_stake {
            prop_assert_eq!(result, Ok(Ok(())));
        } else {
            prop_assert_eq!(result, Ok(Err(ValidatorError::InvalidConfig)));
        }
    }

    #[test]
    fn stake_limit_updates_accept_only_ordered_nonnegative_limits(
        min_stake in any::<i128>(),
        max_stake in any::<i128>(),
    ) {
        let env = Env::default();
        let (admin, _validator, client) = setup(&env);
        client.initialize(&admin, &0, &i128::MAX);
        let result = client.try_update_stake_limits(&admin, &min_stake, &max_stake);

        if min_stake >= 0 && max_stake >= min_stake {
            prop_assert_eq!(result, Ok(Ok(())));
        } else {
            prop_assert_eq!(result, Ok(Err(ValidatorError::InvalidConfig)));
        }
    }

    #[test]
    fn registration_enforces_stake_bounds(
        min_stake in 0i128..=1_000_000,
        max_delta in 0i128..=1_000_000,
        stake in any::<i128>(),
    ) {
        let env = Env::default();
        let (admin, validator, client) = setup(&env);
        let max_stake = min_stake + max_delta;
        client.initialize(&admin, &min_stake, &max_stake);
        let result = client.try_register_validator(&validator, &stake);

        if stake < min_stake {
            prop_assert_eq!(result, Ok(Err(ValidatorError::StakeTooLow)));
        } else if stake > max_stake {
            prop_assert_eq!(result, Ok(Err(ValidatorError::StakeTooHigh)));
        } else {
            prop_assert_eq!(result, Ok(Ok(())));
            prop_assert!(client.is_validator(&validator));
        }
    }

    #[test]
    fn stake_updates_enforce_stake_bounds(
        min_stake in 0i128..=1_000_000,
        max_delta in 0i128..=1_000_000,
        new_stake in any::<i128>(),
    ) {
        let env = Env::default();
        let (admin, validator, client) = setup(&env);
        let max_stake = min_stake + max_delta;
        client.initialize(&admin, &min_stake, &max_stake);
        client.register_validator(&validator, &min_stake);
        let result = client.try_update_stake(&validator, &new_stake);

        if new_stake < min_stake {
            prop_assert_eq!(result, Ok(Err(ValidatorError::StakeTooLow)));
        } else if new_stake > max_stake {
            prop_assert_eq!(result, Ok(Err(ValidatorError::StakeTooHigh)));
        } else {
            prop_assert_eq!(result, Ok(Ok(())));
            prop_assert_eq!(client.get_validator(&validator).unwrap().stake, new_stake);
        }
    }
}
