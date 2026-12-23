#![no_main]

use libfuzzer_sys::fuzz_target;
use soroban_sdk::{testutils::Address as _, Address, Env};
use validators::{ValidatorError, ValidatorsContract, ValidatorsContractClient};

const MIN_STAKE: i128 = 100;
const MAX_STAKE: i128 = 10_000;

fn read_i128(bytes: &[u8]) -> i128 {
    i128::from_be_bytes(bytes.try_into().expect("expected 16-byte input"))
}

fuzz_target!(|data: &[u8]| {
    if data.len() < 49 {
        return;
    }

    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let contract_id = env.register_contract(None, ValidatorsContract);
    let client = ValidatorsContractClient::new(&env, &contract_id);

    let first = read_i128(&data[..16]);
    let second = read_i128(&data[16..32]);
    let stake = read_i128(&data[32..48]);

    if data[48] & 1 == 0 {
        let result = client.try_initialize(&admin, &first, &second);
        let valid = first >= 0 && second >= 0 && first <= second;
        assert_eq!(
            result,
            if valid {
                Ok(Ok(()))
            } else {
                Ok(Err(ValidatorError::InvalidConfig))
            }
        );
    } else {
        client.initialize(&admin, &MIN_STAKE, &MAX_STAKE);

        let limits_result = client.try_update_stake_limits(&admin, &first, &second);
        let limits_valid = first >= 0 && second >= 0 && first <= second;
        assert_eq!(
            limits_result,
            if limits_valid {
                Ok(Ok(()))
            } else {
                Ok(Err(ValidatorError::InvalidConfig))
            }
        );

        let validator = Address::generate(&env);
        let (min_stake, max_stake) = if limits_valid {
            (first, second)
        } else {
            (MIN_STAKE, MAX_STAKE)
        };
        let stake_validator = Address::generate(&env);
        client.register_validator(&stake_validator, &min_stake);

        let register_result = client.try_register_validator(&validator, &stake);
        let expected = if stake < min_stake {
            Err(ValidatorError::StakeTooLow)
        } else if stake > max_stake {
            Err(ValidatorError::StakeTooHigh)
        } else {
            Ok(())
        };
        assert_eq!(
            register_result,
            match expected {
                Ok(()) => Ok(Ok(())),
                Err(error) => Ok(Err(error)),
            }
        );
        assert_eq!(
            client.try_update_stake(&stake_validator, &stake),
            match expected {
                Ok(()) => Ok(Ok(())),
                Err(error) => Ok(Err(error)),
            }
        );
    }
});
