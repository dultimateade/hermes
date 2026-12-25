# Admin Contract

Admin contract with per-entrypoint gas regression testing for the Hermes platform.

## Overview

This contract provides core admin functionality with comprehensive gas snapshot testing to ensure CPU and memory usage remains within acceptable bounds. Each entrypoint is tested individually with a 5% regression limit enforced by CI.

## Entrypoints

Every entrypoint below is a `#[contractimpl]` method on `AdminContract` in
`src/lib.rs`. The **required role** column is the authorization the contract
itself enforces — there is no other gate in front of these methods, so this
table is the audit surface for admin access.

| Entrypoint | Required role / authorization | Mutates storage | Returns |
| --- | --- | --- | --- |
| `initialize(env, admin)` | The `admin` address must authorize the call (`admin.require_auth()`). Succeeds at most once. | Yes — `DataKey::Admin` (instance) | `Result<(), ContractError>` |
| `admin(env)` | None — read-only view. | No | `Result<Address, ContractError>` |
| `set_admin_cooldown(env, admin, seconds)` | `admin.require_auth()` **and** `admin` must equal the stored admin. `seconds` must be at least 60. | Yes — `DataKey::AdminCooldownSeconds` (persistent) | `Result<(), ContractError>` |
| `disable_admin_cooldown(env, admin)` | `admin.require_auth()` **and** `admin` must equal the stored admin. | Yes — `DataKey::AdminCooldownSeconds` (persistent, set to 0) | `Result<(), ContractError>` |
| `get_admin_cooldown(env)` | None — read-only view. | No | `u64` (`0` when unset or explicitly disabled) |
| `check_admin_cooldown(env, admin, function_name)` | `admin.require_auth()` **and** `admin` must equal the stored admin. | Yes — `DataKey::AdminLastAction(function_name)` on success only | `Result<(), ContractError>` |
| `propose_ownership(env, current_admin, new_admin)` | `current_admin.require_auth()` **and** `current_admin` must equal the stored admin. | Yes — `DataKey::PendingOwnership` (persistent) | `Result<(), ContractError>` |
| `transfer_ownership(env, current_admin, new_admin)` | Same authorization and validation as `propose_ownership`. Compatibility alias; it stages the transfer and does not immediately change the admin. | Yes — `DataKey::PendingOwnership` (persistent) | `Result<(), ContractError>` |
| `accept_ownership(env, new_admin)` | `new_admin.require_auth()` **and** it must match the pending address. | Yes — updates `DataKey::Admin` and removes the pending proposal | `Result<(), ContractError>` |
| `pending_ownership(env)` | None — read-only view. | No | `Option<PendingOwnership>` |
| `cancel_ownership_transfer(env, current_admin)` | `current_admin.require_auth()` **and** `current_admin` must equal the stored admin. | Yes — removes `DataKey::PendingOwnership` | `Result<(), ContractError>` |
| `initiate_emergency_recovery(env, recovery_code_hash)` | None required; this is a preparatory step. | Yes — stores `DataKey::EmergencyRecoveryCode` | `Result<(), ContractError>` |
| `complete_emergency_recovery(env, recovery_code_hash, new_admin)` | `new_admin.require_auth()` **and** recovery code hash must match stored hash. Atomically recovers admin and clears pending ownership. | Yes — updates `DataKey::Admin`, clears `PendingOwnership` and recovery code | `Result<(), ContractError>` |

### Authorization notes

- **`initialize`** is the only way to set the admin, and it is deliberately not
  idempotent: a second call returns `AlreadyInitialized` (`1`).
- **`set_admin_cooldown`**, **`disable_admin_cooldown`**, and
  **`check_admin_cooldown`** return `AdminNotSet` (`2`) before initialization,
  and `Unauthorized` (`3`) unless the caller is the stored admin. Authorization
  is checked before any storage write. Use `disable_admin_cooldown` to explicitly
  disable enforcement; `set_admin_cooldown` rejects zero.
- **`check_admin_cooldown`** is the throttle other contracts call. While the
  cooldown is active it returns `AdminActionTimelocked` (`4`) and does **not**
  update the last-action timestamp, so a blocked call does not extend the window.
- **Views** (`admin`, `get_admin_cooldown`) require no authorization and expose
  only non-secret configuration.
- **Ownership transfer** is two-step. `propose_ownership` stores the new admin
  and a 86,400-second acceptance timelock. The role does not change until
  `accept_ownership` is called by the proposed address after the timelock.
  `transfer_ownership` is retained as a compatibility alias for
  `propose_ownership`; it does not immediately change ownership. The current
  admin may replace or cancel a pending proposal.
- The **proposed admin** has no admin capabilities until the timelock expires
  and that address successfully calls `accept_ownership`.

### Signatures

```rust
pub fn initialize(env: Env, admin: Address) -> Result<(), ContractError>
pub fn admin(env: Env) -> Result<Address, ContractError>
pub fn set_admin_cooldown(env: Env, admin: Address, seconds: u64) -> Result<(), ContractError>
pub fn disable_admin_cooldown(env: Env, admin: Address) -> Result<(), ContractError>
pub fn get_admin_cooldown(env: Env) -> u64
pub fn check_admin_cooldown(env: Env, admin: Address, function_name: Symbol) -> Result<(), ContractError>
pub fn propose_ownership(env: Env, current_admin: Address, new_admin: Address) -> Result<(), ContractError>
pub fn transfer_ownership(env: Env, current_admin: Address, new_admin: Address) -> Result<(), ContractError>
pub fn accept_ownership(env: Env, new_admin: Address) -> Result<(), ContractError>
pub fn pending_ownership(env: Env) -> Option<PendingOwnership>
pub fn cancel_ownership_transfer(env: Env, current_admin: Address) -> Result<(), ContractError>
pub fn initiate_emergency_recovery(env: Env, recovery_code_hash: soroban_sdk::BytesN<32>) -> Result<(), ContractError>
pub fn complete_emergency_recovery(env: Env, recovery_code_hash: soroban_sdk::BytesN<32>, new_admin: Address) -> Result<(), ContractError>
```

## Events

The contract emits deterministic events for all administrative state changes. Each event includes:
- **stable topic**: A short symbol identifying the event type (e.g., `init`, `prop`, `acpt`)
- **nonce**: A monotonically incrementing counter per event topic, stored in persistent storage
- **timestamp**: The exact ledger timestamp at which the state change occurred

### Event Types

| Event | Topic | Description |
|-------|-------|-------------|
| `AdminInitializedEvent` | `init` | Emitted when the contract is initialized |
| `CooldownSetEvent` | `cool` | Emitted when admin cooldown is set |
| `CooldownDisabledEvent` | `coold` | Emitted when admin cooldown is disabled |
| `OwnershipTransferProposedEvent` | `prop` | Emitted when ownership transfer is proposed |
| `OwnershipTransferAcceptedEvent` | `acpt` | Emitted when ownership transfer is accepted |
| `OwnershipTransferCancelledEvent` | `canc` | Emitted when ownership transfer is cancelled |
| `EmergencyRoleRecoveryInitiatedEvent` | `emer` | Emitted when emergency recovery is initiated |
| `EmergencyRoleRecoveredEvent` | `recov` | Emitted when emergency recovery is completed |

Events are published to the host ledger and are queryable by external systems.

## Emergency Role Recovery

The admin contract provides an emergency role recovery procedure to protect against admin key compromise:

1. **Initiate Recovery**: Call `initiate_emergency_recovery(recovery_code_hash)` with the hash of your recovery code. This stores the hash without requiring authorization.
2. **Store Recovery Code**: Keep the original recovery code (preimage) in a secure location.
3. **Complete Recovery**: If compromised, call `complete_emergency_recovery(recovery_code_hash, new_admin)` with the original recovery code hash and the new admin address. The new admin must authorize this call.

The recovery procedure is atomic and prevents partial state changes:
- Authorization is validated before any storage operations
- If validation fails, no state is modified
- On success, the pending ownership transfer (if any) is automatically cleared to prevent timelock bypass
- The recovery code is cleared after use

## Cooldown Boundaries and Timelock Validation

Cooldown periods and ownership transfer timelocks are validated at exact ledger timestamps:
- The `check_admin_cooldown` function uses `env.ledger().timestamp()` for precise boundary checking
- The `accept_ownership` function validates that `now >= pending.accept_after` using the exact ledger timestamp
- This ensures deterministic behavior across all test scenarios (success, boundary, rollback, and failure paths)

## Gas Snapshots

- `initialize`: CPU 55,643, Memory 20,337
- `admin`: CPU 31,614, Memory 12,495
- `set_admin_cooldown`: CPU 45,000, Memory 18,000
- `get_admin_cooldown`: CPU 28,000, Memory 10,000
- `check_admin_cooldown`: CPU 52,000, Memory 19,000

CI enforces a maximum 5% regression on both CPU and memory metrics.

## Testing

Run gas snapshot tests:
```bash
cargo test -p admin --test gas_snap
```

## Error Codes

- `AlreadyInitialized = 1`: Contract already initialized
- `AdminNotSet = 2`: No admin configured
- `Unauthorized = 3`: Caller is not the admin
- `AdminActionTimelocked = 4`: Cooldown period has not elapsed
- `InvalidCooldown = 5`: Cooldown must be at least 60 seconds
- `InvalidNewOwner = 6`: Proposed owner is the current admin
- `OwnershipTransferNotProposed = 7`: No pending ownership transfer exists
- `OwnershipTransferTimelocked = 8`: The proposal's acceptance timelock has not elapsed
