//! Migration script for error types across the Hermes contract ecosystem.
//!
//! This module provides a sketch for migrating error data between contract
//! versions. It is intended to be extended as the error surface of each
//! contract evolves.
//!
//! # Overview
//!
//! During a version migration, it may be necessary to re-map or re-encode
//! stored error-related state (discriminants, error counts, etc.). This module
//! defines the scaffolding for such a migration—a single entrypoint that
//! a data-upgrade script can invoke to reshape error data while preserving
//! backward compatibility.
//!
//! # Usage
//!
//! Call `migrate_error_state(...)` during a contract upgrade, passing the
//! previous and target version numbers. The function checks that the stored
//! version matches `expected_version`, applies the error-data reshape, and
//! bumps the stored version to `target_version`.

use soroban_sdk::{Address, Env};

use crate::{ContractError, DataKey, MigrationRecord};

/// Validates a migration manifest (MigrationRecord) for schema correctness.
///
/// # Schema Rules
///
/// - `from_version` must be greater than 0 (versions start at 1)
/// - `to_version` must be greater than 0
/// - `to_version` must be strictly greater than `from_version`
/// - `timestamp` must be greater than 0 (non-zero Unix timestamp requirement)
/// - `data_checksum` has fixed 32-byte size (enforced by type)
///
/// # Errors
///
/// Returns [`ContractError::InvalidMigrationManifest`] if any validation rule
/// is violated.
pub fn validate_migration_manifest(
    record: &MigrationRecord,
) -> Result<(), ContractError> {
    // Validate from_version: must be positive
    if record.from_version == 0 {
        return Err(ContractError::InvalidMigrationManifest);
    }

    // Validate to_version: must be positive
    if record.to_version == 0 {
        return Err(ContractError::InvalidMigrationManifest);
    }

    // Validate version progression: to_version > from_version
    if record.to_version <= record.from_version {
        return Err(ContractError::InvalidMigrationManifest);
    }

    // Validate timestamp: must be non-zero
    if record.timestamp == 0 {
        return Err(ContractError::InvalidMigrationManifest);
    }

    Ok(())
}

/// Migrate error-related state from one version to the next.
///
/// # Arguments
///
/// * `env`        - Contract environment.
/// * `admin`      - Authenticated administrator.
/// * `expected`   - The version we expect to find stored. Must equal the
///                  current contract version.
/// * `target`     - The version to upgrade to. Must be strictly greater than
///                  `expected`.
///
/// # Errors
///
/// * [`ContractError::NotInitialized`] if the contract has not been
///   initialized.
/// * [`ContractError::Unauthorized`] if `admin` does not match the stored
///   administrator.
/// * [`ContractError::VersionMismatch`] if `expected` != stored version.
/// * [`ContractError::InvalidTargetVersion`] if `target` <= stored version.
///
/// # Notes
///
/// The current implementation is a no-op for the data-reshape itself —
/// it validates version pre-conditions and delegates the actual migration
/// work to a future `reshape_errors` hook.
pub fn migrate_error_state(
    env: &Env,
    admin: &Address,
    expected: u32,
    target: u32,
) -> Result<(), ContractError> {
    migrate_error_state_with(env, admin, expected, target, reshape_errors)
}

fn migrate_error_state_with(
    env: &Env,
    admin: &Address,
    expected: u32,
    target: u32,
    apply_steps: impl FnOnce(&Env, u32, u32) -> Result<(), ContractError>,
) -> Result<(), ContractError> {
    // --- Guard: contract must be initialised ---
    if !env.storage().instance().has(&DataKey::Admin) {
        return Err(ContractError::NotInitialized);
    }

    // --- Guard: caller must match stored admin ---
    let stored_admin: Address = env
        .storage()
        .instance()
        .get(&DataKey::Admin)
        .ok_or(ContractError::NotInitialized)?;
    if admin != &stored_admin {
        return Err(ContractError::Unauthorized);
    }

    // --- Guard: version compare-and-set ---
    let current: u32 = env
        .storage()
        .instance()
        .get(&DataKey::Version)
        .ok_or(ContractError::NotInitialized)?;
    if expected != current {
        return Err(ContractError::VersionMismatch);
    }
    if target <= current {
        return Err(ContractError::InvalidTargetVersion);
    }

    // --- Data reshape (to be extended per-version) ---
    apply_steps(env, current, target)?;

    // The version is the commit marker: only advance it after every step succeeds.
    env.storage().instance().set(&DataKey::Version, &target);

    Ok(())
}

/// Apply error-data transforms between two versions.
///
/// Each version pair that introduces an error-structure change should add a
/// match arm here. The default arm is a no-op.
fn reshape_errors(_env: &Env, from: u32, to: u32) -> Result<(), ContractError> {
    let _ = (from, to);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;
    use soroban_sdk::BytesN;

    // =========================================================================
    // Migration Manifest Schema Validation Tests
    // =========================================================================

    #[test]
    fn valid_migration_manifest_passes_validation() {
        let record = MigrationRecord {
            from_version: 1,
            to_version: 2,
            timestamp: 1_000_000,
            migrated_by: Address::generate(&Env::default()),
            data_checksum: BytesN::from_array(&Env::default(), &[42u8; 32]),
        };

        assert_eq!(validate_migration_manifest(&record), Ok(()));
    }

    #[test]
    fn rejects_zero_from_version() {
        let env = Env::default();
        let record = MigrationRecord {
            from_version: 0,
            to_version: 1,
            timestamp: 1_000_000,
            migrated_by: Address::generate(&env),
            data_checksum: BytesN::from_array(&env, &[42u8; 32]),
        };

        assert_eq!(
            validate_migration_manifest(&record),
            Err(ContractError::InvalidMigrationManifest)
        );
    }

    #[test]
    fn rejects_zero_to_version() {
        let env = Env::default();
        let record = MigrationRecord {
            from_version: 1,
            to_version: 0,
            timestamp: 1_000_000,
            migrated_by: Address::generate(&env),
            data_checksum: BytesN::from_array(&env, &[42u8; 32]),
        };

        assert_eq!(
            validate_migration_manifest(&record),
            Err(ContractError::InvalidMigrationManifest)
        );
    }

    #[test]
    fn rejects_to_version_equal_to_from_version() {
        let env = Env::default();
        let record = MigrationRecord {
            from_version: 5,
            to_version: 5,
            timestamp: 1_000_000,
            migrated_by: Address::generate(&env),
            data_checksum: BytesN::from_array(&env, &[42u8; 32]),
        };

        assert_eq!(
            validate_migration_manifest(&record),
            Err(ContractError::InvalidMigrationManifest)
        );
    }

    #[test]
    fn rejects_to_version_less_than_from_version() {
        let env = Env::default();
        let record = MigrationRecord {
            from_version: 10,
            to_version: 5,
            timestamp: 1_000_000,
            migrated_by: Address::generate(&env),
            data_checksum: BytesN::from_array(&env, &[42u8; 32]),
        };

        assert_eq!(
            validate_migration_manifest(&record),
            Err(ContractError::InvalidMigrationManifest)
        );
    }

    #[test]
    fn rejects_zero_timestamp() {
        let env = Env::default();
        let record = MigrationRecord {
            from_version: 1,
            to_version: 2,
            timestamp: 0,
            migrated_by: Address::generate(&env),
            data_checksum: BytesN::from_array(&env, &[42u8; 32]),
        };

        assert_eq!(
            validate_migration_manifest(&record),
            Err(ContractError::InvalidMigrationManifest)
        );
    }

    #[test]
    fn accepts_boundary_version_values() {
        let env = Env::default();

        // Boundary: from_version = 1, to_version = 2 (minimum progression)
        let record = MigrationRecord {
            from_version: 1,
            to_version: 2,
            timestamp: 1,
            migrated_by: Address::generate(&env),
            data_checksum: BytesN::from_array(&env, &[0u8; 32]),
        };
        assert_eq!(validate_migration_manifest(&record), Ok(()));

        // Boundary: large version numbers
        let record = MigrationRecord {
            from_version: u32::MAX - 1,
            to_version: u32::MAX,
            timestamp: u64::MAX,
            migrated_by: Address::generate(&env),
            data_checksum: BytesN::from_array(&env, &[255u8; 32]),
        };
        assert_eq!(validate_migration_manifest(&record), Ok(()));
    }

    // =========================================================================
    // Migration State Transitions
    // =========================================================================

    #[test]
    fn failed_migration_step_does_not_advance_version() {
        let env = Env::default();
        let contract_id = env.register(crate::MigrateContract, ());
        let admin = Address::generate(&env);

        let result = env.as_contract(&contract_id, || {
            env.storage().instance().set(&DataKey::Admin, &admin);
            env.storage().instance().set(&DataKey::Version, &1_u32);

            migrate_error_state_with(&env, &admin, 1, 2, |_, _, _| {
                Err(ContractError::MigrationFailed)
            })
        });

        assert_eq!(result, Err(ContractError::MigrationFailed));
        env.as_contract(&contract_id, || {
            let version: u32 = env.storage().instance().get(&DataKey::Version).unwrap();
            assert_eq!(version, 1);
        });
    }
}
