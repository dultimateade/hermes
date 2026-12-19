#![no_main]

use libfuzzer_sys::fuzz_target;
use soroban_sdk::{testutils::Address as _, Address, Env};
use validators::{ValidatorError, ValidatorsContract, ValidatorsContractClient};

fuzz_target!(|data: &[u8]| {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let contract_id = env.register_contract(None, ValidatorsContract);
    let client = ValidatorsContractClient::new(&env, &contract_id);
    client.initialize(&admin, &0, &i128::MAX);

    for action in data.chunks_exact(33) {
        let validator = Address::generate(&env);
        let stake = i128::from_be_bytes(action[1..17].try_into().unwrap());
        let updated_stake = i128::from_be_bytes(action[17..33].try_into().unwrap());

        let result = client.try_register_validator(&validator, &stake);
        if let Err(Ok(error)) = result {
            assert!(
                matches!(
                    error,
                    ValidatorError::StakeTooLow
                        | ValidatorError::StakeTooHigh
                        | ValidatorError::Overflow
                ),
                "unexpected registration error: {error:?}"
            );
        }

        let result = client.try_update_stake(&validator, &updated_stake);
        if let Err(Ok(error)) = result {
            assert!(
                matches!(
                    error,
                    ValidatorError::ValidatorNotFound
                        | ValidatorError::StakeTooLow
                        | ValidatorError::StakeTooHigh
                ),
                "unexpected stake update error: {error:?}"
            );
        }
    }
});
