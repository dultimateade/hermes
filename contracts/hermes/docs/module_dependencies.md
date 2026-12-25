# Hermes Module Dependency Graph

## Overview

This document describes the internal dependency relationships of the `hermes` contract module. It is intended as a reference for developers working on the contract, understanding the architecture, and reviewing changes.

**Note:** This documentation describes internal module structure only. It does not change the contract's public API; all module structure is internal implementation detail.

---

## Dependency Graph at a Glance

The module hierarchy is organized into **layers**:

1. **Foundation Layer** — Primitive types, error definitions, and storage infrastructure
2. **Core Domain Layer** — Markets, bets, disputes, oracles, and voting
3. **Governance & Admin Layer** — Administration, roles, fees, and configuration
4. **Integration Layer** — Contract endpoints, event emission, audit trails, and cross-domain coordination
5. **Utility Layer** — Helpers, monitoring, and testing infrastructure

```
┌─────────────────────────────────────────────────────────────────┐
│                   PUBLIC CONTRACT ENTRYPOINTS                   │
│                     (src/contract.rs)                           │
└──────────────────────────┬──────────────────────────────────────┘
                           │
                           ▼
         ┌─────────────────────────────────────┐
         │   Integration & Coordination Layer   │
         ├─────────────────────────────────────┤
         │ • events::EventEmitter              │
         │ • audit_trail::AuditTrailManager    │
         │ • monitoring::*                     │
         │ • statistics::StatisticsManager     │
         └──────────────────┬──────────────────┘
                            │
            ┌───────────────┼───────────────┐
            ▼               ▼               ▼
    ┌──────────────┐ ┌──────────────┐ ┌──────────────┐
    │  Governance  │ │  Core Domain │ │   Utilities  │
    │  Admin Layer │ │    Layer     │ │    Layer     │
    ├──────────────┤ ├──────────────┤ ├──────────────┤
    │ • admin::*   │ │ • markets::* │ │ • storage::* │
    │ • governance │ │ • bets::*    │ │ • gas::*     │
    │ • fees::*    │ │ • disputes:: │ │ • validation │
    │ • roles::*   │ │   *          │ │ • errors::*  │
    │ • config::*  │ │ • oracles::* │ │ • types::*   │
    │              │ │ • voting::*  │ │ • tokens::*  │
    │              │ │ • recovery:: │ │              │
    │              │ │   *          │ │              │
    └──────────────┘ └──────────────┘ └──────────────┘
            │               │               │
            └───────────────┼───────────────┘
                            │
            ┌───────────────┴───────────────┐
            ▼                               ▼
    ┌──────────────────┐          ┌──────────────────┐
    │ Foundation Layer │          │  External deps   │
    ├──────────────────┤          ├──────────────────┤
    │ • types::*       │          │ • soroban_sdk    │
    │ • errors::*      │          │ • bandprotocol:: │
    │ • storage::*     │          └──────────────────┘
    └──────────────────┘
```

---

## Layer Descriptions

### Foundation Layer

**Responsibilities:**
- Define primitive and domain-specific types
- Establish error codes and error handling
- Manage storage abstractions and TTL policies
- Provide utility functions and constants

**Modules:**

| Module | File | Dependencies | Purpose |
|--------|------|--------------|---------|
| `types` | `src/types.rs` | `soroban_sdk` | Core domain types (Market, Balance, Bet, Dispute, etc.) |
| `errors` | `src/errors/mod.rs` | `soroban_sdk` | Comprehensive error catalog with stability guarantees |
| `errors::*` | `src/errors/*.rs` | `errors::mod`, `soroban_sdk` | Domain-specific error submodules (betting, disputes, oracles, etc.) |
| `storage` | `src/storage.rs` | `types`, `markets`, `soroban_sdk` | Storage key management, TTL policies, and rent checks |
| `utils` | `src/utils.rs` | `types`, `soroban_sdk` | Helper functions (overflow-safe math, conversions) |
| `validation` | `src/validation.rs` | `types`, `errors`, `soroban_sdk` | Input validation routines |

**Imports from foundation layer:** Almost all other modules import from here.

---

### Core Domain Layer

**Responsibilities:**
- Implement prediction market operations
- Manage betting, disputes, and resolution
- Handle oracle integration and fallback logic
- Manage voting and governance participation

**Modules:**

| Module | File | Key Dependencies | Purpose |
|--------|------|------------------|---------|
| `markets` | `src/markets.rs` | `types`, `storage`, `utils`, `oracles`, `events`, `errors` | Market creation, state transitions, and lifecycle management |
| `bets` | `src/bets.rs` | `types`, `storage`, `markets`, `tokens`, `errors`, `events` | Bet placement, cancellation, and payout logic |
| `disputes` | `src/disputes/mod.rs` | `types`, `markets`, `storage`, `bets`, `errors`, `events` | Dispute initiation, escalation, and resolution |
| `disputes::lifecycle` | `src/disputes/lifecycle.rs` | `disputes::mod`, `types`, `storage` | Dispute state machine (new, active, resolved) |
| `disputes::escalation` | `src/disputes/escalation.rs` | `disputes::*`, `types`, `storage` | Multi-level dispute escalation with council voting |
| `disputes::council` | `src/disputes/council.rs` | `disputes::*`, `voting`, `types` | Council formation and voting on disputes |
| `oracles` | `src/oracles.rs` | `types`, `storage`, `graceful_degradation`, `errors`, `monitoring` | Primary oracle queries with fallback strategy |
| `voting` | `src/voting/mod.rs` | `types`, `storage`, `voting_delegation`, `tokens`, `errors` | Council voting on disputes and governance proposals |
| `voting_delegation` | `src/voting_delegation.rs` | `types`, `storage`, `voting`, `errors` | Voting power delegation with capacity caps |
| `recovery` | `src/recovery/mod.rs` | `types`, `storage`, `markets`, `bets`, `errors`, `events` | Market recovery, state rollback, and reversal |
| `recovery::active` | `src/recovery/active.rs` | `recovery::mod`, `types`, `storage` | Management of active recovery records |
| `recovery::archive` | `src/recovery/archive.rs` | `recovery::*`, `types`, `storage` | History and archival of completed recoveries |

**Inter-module dependencies within Core Domain:**
- `bets` → `markets` (verify market state)
- `disputes` → `markets`, `bets` (access dispute context)
- `disputes::escalation` → `voting`, `disputes::council`
- `oracles` → `graceful_degradation` (fallback oracle behavior)
- `voting_delegation` → `voting` (track delegated votes)
- `recovery` → `markets`, `bets` (recover previous states)

---

### Governance & Admin Layer

**Responsibilities:**
- Control administrator roles and permissions
- Manage fees and financial configuration
- Handle contract initialization and upgrades
- Enforce administrative pause and cooldown periods

**Modules:**

| Module | File | Key Dependencies | Purpose |
|--------|------|------------------|---------|
| `admin` | `src/admin/mod.rs` | `types`, `storage`, `errors` | Admin role registry and permission checking |
| `admin::init` | `src/admin/init.rs` | `admin::mod`, `storage` | Contract initialization and admin bootstrap |
| `admin::roles` | `src/admin/roles.rs` | `types`, `admin::mod`, `storage`, `errors` | Role-based access control |
| `admin::governance` | `src/admin/governance.rs` | `admin::*`, `voting`, `types`, `storage` | Proposal-based governance for admin decisions |
| `admin::fees` | `src/admin/fees.rs` | `admin::*, fees::*, storage, types` | Fee configuration and collection |
| `governance` | `src/governance.rs` | `admin`, `voting`, `types`, `storage`, `errors` | Governance proposal system |
| `governance_types` | `src/governance_types.rs` | `types` | Proposal and voting structures |
| `config` | `src/config.rs` | `types`, `storage`, `errors` | Global configuration management (fees, timeouts, limits) |
| `fees` | `src/fees.rs` | `types`, `config`, `storage`, `errors`, `bets` | Fee calculations and collection from operations |
| `fee_types` | `src/fee_types.rs` | `types` | Fee structure definitions |

**Key interdependencies:**
- `admin::governance` ↔ `governance` (proposal coordination)
- `admin::fees` → `fees` (applies configured fees)

---

### Integration & Coordination Layer

**Responsibilities:**
- Expose contract entrypoints
- Coordinate cross-domain operations
- Emit events for state changes
- Maintain audit trails
- Monitor contract health and invariants

**Modules:**

| Module | File | Key Dependencies | Purpose |
|--------|------|------------------|---------|
| `contract` | `src/contract.rs` | All domain layers | Public contract entrypoints (initialize, create_market, place_bet, resolve, etc.) |
| `events` | `src/events.rs` | `types`, `soroban_sdk` | Structured event emission for state changes |
| `event_archive` | `src/event_archive.rs` | `events`, `storage`, `types` | Event log retention and archival |
| `event_topic_catalog` | `src/event_topic_catalog.rs` | `events`, `types` | Registry of event topic names and formats |
| `audit_trail` | `src/audit_trail.rs` | `types`, `storage`, `errors` | Audit record append-only log for compliance |
| `monitoring` | `src/monitoring.rs` | `markets`, `bets`, `types`, `storage` | Health checks and invariant monitoring |
| `statistics` | `src/statistics.rs` | `types`, `storage`, `monitoring`, `events` | Market and betting statistics aggregation |
| `market_analytics` | `src/market_analytics.rs` | `types`, `storage`, `statistics` | Per-market analytics (TVL, participant count, etc.) |
| `reporting` | `src/reporting.rs` | `types`, `storage`, `monitoring` | Generate operational reports and summaries |
| `analytics` | `src/analytics.rs` | `monitoring`, `statistics`, `market_analytics` | High-level analytics coordination |
| `audit` | `src/audit.rs` | `audit_trail`, `types`, `storage` | Storage and verification of audit data |

**Hub dependencies:**
- `contract` calls all core domain modules
- `events` is called by most state-changing operations
- `audit_trail` is called by all privileged operations

---

### Utility Layer

**Responsibilities:**
- Provide cross-cutting concerns
- Implement safety guards and limits
- Manage token balances and transfers
- Support testing and fuzzing

**Modules:**

| Module | File | Key Dependencies | Purpose |
|--------|------|------------------|---------|
| `gas` | `src/gas.rs` | `soroban_sdk` | Gas budget tracking and preflight checks |
| `reentrancy_guard` | `src/reentrancy_guard.rs` | `storage`, `soroban_sdk` | Prevent reentrancy attacks |
| `circuit_breaker` | `src/circuit_breaker.rs` | `types`, `storage`, `errors` | Emergency pause mechanism |
| `rate_limiter` | `src/rate_limiter.rs` | `types`, `storage`, `errors` | Per-user and per-action rate limiting |
| `tokens` | `src/tokens.rs` | `types`, `storage`, `soroban_sdk` | Token registry and balance management |
| `balances` | `src/balances.rs` | `types`, `storage`, `tokens`, `errors` | User balance ledger |
| `batch_operations` | `src/batch_operations.rs` | `types`, `storage`, `bets`, `errors` | Atomic multi-operation batching |
| `timelock` | `src/timelock.rs` | `types`, `storage`, `errors` | Governance timelock delays |
| `upgrade_manager` | `src/upgrade_manager.rs` | `types`, `storage`, `versioning` | Contract upgrade orchestration |
| `versioning` | `src/versioning.rs` | `types`, `storage` | Version tracking and migration logic |
| `metadata_limits` | `src/metadata_limits.rs` | `types`, `errors` | Enforce size and count limits on metadata |
| `lists` | `src/lists.rs` | `types`, `storage` | Iterable list storage with bounded capacity |
| `capabilities` | `src/capabilities.rs` | `types`, `storage` | Feature-gating and capability tracking |

**Used by multiple layers** (not layer-specific):
- `gas`: Used during initialization and all contract calls
- `reentrancy_guard`: Used by all state-changing functions
- `circuit_breaker`: Used by all contract entrypoints
- `rate_limiter`: Applied to high-volume operations (bets, voting, disputes)

---

## Detailed Dependency Matrix

The following table summarizes which modules **depend on** which other modules (read as "row depends on column"):

| Module | types | errors | storage | markets | bets | disputes | oracles | voting | recovery | admin | fees | config | events | utils | validation |
|--------|:-----:|:------:|:-------:|:-------:|:----:|:--------:|:-------:|:------:|:--------:|:-----:|:----:|:------:|:------:|:-----:|:----------:|
| types | ✓ | | | | | | | | | | | | | | |
| errors | ✓ | ✓ | | | | | | | | | | | | | |
| storage | ✓ | ✓ | ✓ | ✓ | | | | | | | | | | | |
| markets | ✓ | ✓ | ✓ | ✓ | | ✓ | | | | | | | ✓ | ✓ | ✓ |
| bets | ✓ | ✓ | ✓ | ✓ | ✓ | | | | | | | | ✓ | ✓ | ✓ |
| disputes | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | | ✓ | | | | | ✓ | | ✓ |
| oracles | ✓ | ✓ | ✓ | | | | ✓ | | | | | | | ✓ | ✓ |
| voting | ✓ | ✓ | ✓ | | | | | ✓ | | | | | ✓ | | |
| recovery | ✓ | ✓ | ✓ | ✓ | ✓ | | | | ✓ | | | | ✓ | | |
| admin | ✓ | ✓ | ✓ | | | | | | | ✓ | | | | | |
| fees | ✓ | ✓ | ✓ | | ✓ | | | | | ✓ | ✓ | ✓ | | | |
| config | ✓ | ✓ | ✓ | | | | | | | | | ✓ | | | |
| events | ✓ | | | | | | | | | | | | ✓ | | |
| utils | ✓ | | | | | | | | | | | | | ✓ | |
| validation | ✓ | ✓ | | | | | | | | | | | | | ✓ |

---

## Important Dependency Patterns

### 1. Acyclic Graph Property (DAG)

The module dependency graph is **acyclic** — no module imports from one that depends on it. This ensures that the type system and module initialization are well-defined. Key structural barriers prevent cycles:

- **Core domain modules** (markets, bets, disputes) do not import from integration modules (events, audit_trail).
- **Integration modules** import from core domain but not the reverse.
- **Storage module** is stateless and only reads/writes keys; it does not orchestrate domain logic.

**Verification:**

```bash
# Count total imports from each module
cd /workspaces/hermes/contracts/hermes
cargo build --lib 2>&1 | grep -E "error\[|warning:" | head -20

# If no "circular" or "cyclic" errors appear, the graph is acyclic.
```

### 2. Storage as a Cross-Cutting Concern

The `storage` module is imported by **every** stateful module but is not dependent on them. This is the **single point of truth** for all persistent data.

**Key invariant:** Any state change to storage is committed atomically and must be explicit.

```rust
// Example: storage write from markets::create_market
storage::bump_market_ttl(&env, &market_id);
env.storage()
    .persistent()
    .set(&DataKey::Market(market_id.clone()), &market);
```

### 3. Event Emission is Decoupled

The `events` module is imported by state-changing functions but **does not** import from them. Event emission is therefore **always explicit** and cannot trigger recursive state changes.

**Guarantee:** `events::EventEmitter` methods have no side effects other than appending to the event log.

```rust
// Example: event after market creation
events::EventEmitter::emit_market_created(
    &env,
    &market_id,
    &admin,
    &market,
);
```

### 4. Admin & Governance Isolation

The `admin` module depends on `types` and `storage` only; it does not depend on domain-specific modules like `markets` or `bets`. This keeps admin logic independent of market operations.

**Benefit:** Admin functions (pause, fees, roles) can be changed without affecting market core logic.

---

## Cross-Cutting Concerns

### Error Handling

All modules use the `errors::Error` enum for error propagation. The enum is defined once in `src/errors/mod.rs` and is re-exported as `crate::Error` in `lib.rs`. Stability guarantees are enforced:

- **Existing variants are never removed** (breaking change)
- **New variants must be added only if reachable from an entrypoint**
- **Discriminants are fixed** (never renumbered)

**Verification:**

```bash
# Check for unreachable error variants
cd /workspaces/hermes/contracts/hermes
cargo build --lib 2>&1 | grep "#\[warn(dead_code)\]"

# Check that tests cover error cases
cargo test --lib errors -- --nocapture
```

### Storage TTL and Rent

All persistent storage is managed through `storage::bump_market_ttl()` and related functions. Each storage tier has a defined TTL:

- **Market records:** 365 days (MARKET_TTL_LEDGERS)
- **Balances:** 31 days (BALANCE_TTL_LEDGERS)
- **Events:** 90 days (EVENT_TTL_LEDGERS)
- **Archive:** 365 days (ARCHIVE_TTL_LEDGERS)

Violations of these policies are caught during storage access:

```bash
# Simulate storage expiry
cd /workspaces/hermes/contracts/hermes
cargo test storage_ttl -- --nocapture
```

### Authorization & Roles

All privileged operations check roles via `admin::AdminManager::is_role_authorized()`:

```rust
// Example: admin-only fee configuration
admin::AdminManager::is_role_authorized(&env, &caller, AdminRole::FeesManager)?;
```

The role registry is stored in persistent storage and is queried on every privileged call.

---

## Running Diagnostic Commands

### 1. Build and Format Check

```bash
cd /workspaces/hermes/contracts/hermes
cargo fmt --check
cargo build --lib
```

**Expected output:**
```
   Compiling hermes v0.0.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in X.XXs
```

### 2. Run Module-Level Tests

```bash
# Test a specific core module
cd /workspaces/hermes/contracts/hermes
cargo test --lib markets:: -- --nocapture

# Test error stability
cargo test --lib err_stability -- --nocapture

# Test audit trail
cargo test --lib audit_trail:: -- --nocapture
```

### 3. Run Integration Tests

```bash
# Run the error stability suite (checks contract error codes)
cd /workspaces/hermes/contracts/hermes
cargo test --test err_stability -- --nocapture

# Run the delegation auth tests
cargo test --test delegation_auth_tests -- --nocapture

# Run all tests
cargo test --lib
```

### 4. Check Dependency Graph Visually

```bash
# Generate a dependency tree (requires cargo-tree, usually available)
cd /workspaces/hermes/contracts/hermes
cargo tree --depth 3 2>/dev/null | grep -E "hermes|soroban"

# Count total modules
find src -name "*.rs" -type f | wc -l

# List import chains manually
grep -h "^use crate::" src/*.rs | sort -u | head -20
```

### 5. Check for Circular Dependencies (Verification)

```bash
# No special tool needed; cargo build will report cycles
cd /workspaces/hermes/contracts/hermes
cargo build --lib 2>&1 | grep -i "cyclic\|circular"

# If no output, the graph is acyclic (good).
```

### 6. Audit Storage Access Patterns

```bash
# Find all storage reads and writes
cd /workspaces/hermes/contracts/hermes
grep -r "\.persistent\(\)\.get\|\.persistent\(\)\.set" src/ --include="*.rs" | wc -l

# Find all TTL bumps
grep -r "bump_market_ttl\|extend_ttl" src/ --include="*.rs" | wc -l
```

---

## Walkthrough: The Market Creation Flow

This section traces a dependency chain for a typical operation: **creating a market**.

### Entry Point

**Function:** `Hermes::create_market` in `src/contract.rs`

**Call chain:**

1. **Authorization** → `admin::AdminManager::is_role_authorized(&env, &admin, AdminRole::MarketCreator)`
2. **Input validation** → `validation::validate_market_creation(&env, &question, &outcomes)`
3. **Oracle setup** → `oracles::OracleConfig::validate(&env, &oracle_config)`
4. **Market creation** → `markets::MarketCreator::create_market(&env, &question, &outcomes, ...)`
5. **Storage commit** → `storage::bump_market_ttl(&env, &market_id)`
6. **Event emission** → `events::EventEmitter::emit_market_created(&env, &market_id, &admin, &market)`
7. **Audit trail** → `audit_trail::AuditTrailManager::append_record(&env, &admin, AuditAction::CreateMarket, ...)`
8. **Statistics** → `statistics::StatisticsManager::record_market_created(&env, &market_id, ...)`

### Modules Involved

| Module | Role | Dependency Chain |
|--------|------|------------------|
| `contract` | Entrypoint | — |
| `admin` | Authorization | types → errors → storage |
| `validation` | Input checks | types → errors |
| `oracles` | Oracle config | types → errors → graceful_degradation |
| `markets` | Core logic | types → errors → storage → events → utils |
| `storage` | Persistence | types → errors |
| `events` | Notifications | types |
| `audit_trail` | Compliance | types → storage → errors |
| `statistics` | Analytics | types → storage → monitoring |

### Dependency Graph Visualization

```
contract::create_market
├── admin::AdminManager
│   ├── types
│   ├── errors
│   └── storage
├── validation
│   ├── types
│   └── errors
├── oracles::OracleConfig
│   ├── types
│   ├── errors
│   └── graceful_degradation
├── markets::MarketCreator
│   ├── types
│   ├── errors
│   ├── storage
│   ├── events
│   └── utils
├── events::EventEmitter
│   └── types
├── audit_trail::AuditTrailManager
│   ├── types
│   ├── storage
│   └── errors
└── statistics::StatisticsManager
    ├── types
    ├── storage
    └── monitoring
```

### Testing This Flow

```bash
cd /workspaces/hermes/contracts/hermes

# Test market creation in isolation
cargo test --lib markets::tests::test_create_market -- --nocapture

# Test with admin authorization
cargo test --lib admin::tests::test_market_creator_role -- --nocapture

# Test that events are emitted
cargo test --lib events::tests::test_market_created_event -- --nocapture

# Full integration test (create → resolve → claim)
cargo test --test err_stability test_market_lifecycle -- --nocapture
```

---

## Walkthrough: The Bet Placement Flow

**Function:** `Hermes::place_bets` in `src/contract.rs`

### Call Chain

1. **Circuit breaker** → `circuit_breaker::CircuitBreaker::require_write_allowed(&env, "place_bets")`
2. **Rate limiting** → `rate_limiter::RateLimiter::check_bet_rate_limit(&env, &user)`
3. **Market lookup** → `storage::BalanceStorage::get_market(&env, &market_id)`
4. **Validation** → `validation::validate_bet(&env, &market, &outcome, &amount)`
5. **Fee calculation** → `fees::FeeCalculator::calculate_placement_fee(&env, &amount)`
6. **Balance transfer** → `balances::BalanceManager::withdraw(&env, &user, &asset, &total_amount)`
7. **Bet storage** → `bets::BetStorage::place_bet(&env, &user, &market_id, &outcome, &amount)`
8. **Event emission** → `events::EventEmitter::emit_bet_placed(&env, &user, &market_id, ...)`
9. **Statistics update** → `statistics::StatisticsManager::record_bet_placed(&env, &market_id, &amount)`

### Modules Involved

| Module | Role |
|--------|------|
| `contract` | Entrypoint |
| `circuit_breaker` | Safety gate |
| `rate_limiter` | Quota enforcement |
| `storage` | Data access |
| `validation` | Input checks |
| `fees` | Financial calculation |
| `balances` | Ledger update |
| `bets` | Core logic |
| `events` | Notifications |
| `statistics` | Analytics |

### Testing This Flow

```bash
cd /workspaces/hermes/contracts/hermes

# Test bet placement with circuit breaker
cargo test --lib circuit_breaker::tests::test_place_bets_allowed -- --nocapture

# Test rate limiting during bet placement
cargo test --lib rate_limiter::tests::test_bet_rate_limit -- --nocapture

# Test fee deduction
cargo test --lib fees::tests::test_bet_placement_fee -- --nocapture

# Property-based test for bet invariants
cargo test --lib betting_invariants -- --nocapture
```

---

## Walkthrough: The Dispute Escalation Flow

**Function:** `Hermes::escalate_dispute` in `src/contract.rs`

### Call Chain

1. **Authorization** → `admin::AdminManager::is_role_authorized(&env, &caller, AdminRole::Moderator)`
2. **Dispute lookup** → `disputes::DisputeManager::get_dispute(&env, &dispute_id)`
3. **Lifecycle check** → `disputes::lifecycle::DisputeLifecycle::can_escalate(&dispute)`
4. **Council formation** → `disputes::council::CouncilManager::form_council(&env, &dispute_id)`
5. **Voting initialization** → `voting::VotingManager::open_dispute_vote(&env, &dispute_id, &council)`
6. **Storage commit** → `storage::bump_market_ttl(&env, &dispute_id)`
7. **Event emission** → `events::EventEmitter::emit_dispute_escalated(&env, &dispute_id, &council)`
8. **Audit trail** → `audit_trail::AuditTrailManager::append_record(&env, &caller, AuditAction::EscalateDispute, ...)`

### Modules Involved

| Module | Role |
|--------|------|
| `contract` | Entrypoint |
| `admin` | Authorization |
| `disputes::mod` | Dispute orchestration |
| `disputes::lifecycle` | State machine |
| `disputes::council` | Council logic |
| `voting` | Vote collection |
| `storage` | Persistence |
| `events` | Notifications |
| `audit_trail` | Compliance |

### Testing This Flow

```bash
cd /workspaces/hermes/contracts/hermes

# Test dispute escalation with council formation
cargo test --lib disputes::council::tests::test_form_council -- --nocapture

# Test voting on escalated disputes
cargo test --lib voting::tests::test_dispute_vote -- --nocapture

# Property-based test for escalation invariants
cargo test --lib property_based_tests -- --nocapture
```

---

## Module Relationship Examples (Code Patterns)

### Pattern 1: Reading from Storage

```rust
// Module: bets::place_bet
use crate::storage::BalanceStorage;
use crate::types::Balance;
use crate::errors::Error;

fn place_bet(env: &Env, user: &Address, amount: i128) -> Result<(), Error> {
    let balance = BalanceStorage::get_balance(env, user, &asset);
    if balance.amount < amount {
        return Err(Error::InsufficientBalance);
    }
    // Continue with bet logic
    Ok(())
}
```

### Pattern 2: Emitting Events After State Changes

```rust
// Module: markets::create_market
use crate::events::EventEmitter;
use crate::types::Market;

fn create_market(env: &Env, question: String, ...) -> Result<Symbol, Error> {
    let market = Market { /* ... */ };
    // Store market
    env.storage().persistent().set(&key, &market);
    // Then emit event
    EventEmitter::emit_market_created(env, &market_id, &admin, &market);
    Ok(market_id)
}
```

### Pattern 3: Authorization Before Privileged Operations

```rust
// Module: admin::fees::set_platform_fee
use crate::admin::AdminManager;
use crate::admin::AdminRole;

fn set_platform_fee(env: &Env, caller: &Address, fee: i128) -> Result<(), Error> {
    // Check role before any state change
    AdminManager::is_role_authorized(env, caller, AdminRole::FeesManager)?;

    // Then perform the operation
    env.storage().persistent().set(&PLATFORM_FEE_KEY, &fee);
    Ok(())
}
```

### Pattern 4: Validation Before Storage Commit

```rust
// Module: bets::cancel_bet
use crate::validation;
use crate::types::Bet;

fn cancel_bet(env: &Env, user: &Address, bet_id: &Symbol) -> Result<(), Error> {
    let bet = get_bet(env, bet_id)?;

    // Validate before commit
    validation::validate_bet_cancellation(env, &bet)?;

    // Then update storage
    mark_bet_cancelled(env, bet_id);
    Ok(())
}
```

---

## Module Documentation Index

For detailed documentation on each module, see the following files:

| Module | Documentation | Key Types |
|--------|----------------|-----------|
| `types` | Inline rustdoc | `Market`, `Bet`, `Balance`, `Dispute` |
| `errors` | `src/errors/mod.rs` docstring | `Error` enum |
| `storage` | `docs/storage.md` + inline | Storage tiers, TTL policies |
| `markets` | Inline rustdoc | `MarketState`, `MarketStateLogic` |
| `bets` | Inline rustdoc | `Bet`, `BetOutcome`, `BetStorage` |
| `disputes` | `src/disputes/mod.rs` docstring | `Dispute`, `DisputeState`, `DisputeEscalation` |
| `oracles` | Inline rustdoc | `OracleConfig`, `OracleResult` |
| `voting` | Inline rustdoc | `Vote`, `VotingSession`, `VotingPower` |
| `admin` | Inline rustdoc | `AdminRole`, `AdminManager` |
| `fees` | Inline rustdoc | `FeeCalculator`, `FeeConfig` |
| `events` | Inline rustdoc | Event topics and emission functions |
| `audit_trail` | Inline rustdoc | `AuditRecord`, `AuditAction` |

---

## Maintenance and Evolution

### Adding a New Module

When adding a new module, follow these steps:

1. **Decide the layer** — Will it be in the core domain, governance, integration, or utility layer?
2. **Declare in `lib.rs`** — Add `mod new_module;` or `pub mod new_module;` at the appropriate place (grouped by layer).
3. **Document dependencies** — Update this file to show what your module imports and what imports it.
4. **Avoid cycles** — Ensure your module does not import from any module that imports from you.
5. **Test thoroughly** — Add tests to `tests/` or inline `#[cfg(test)]` modules; run `cargo test --lib new_module::tests`.

### Removing a Module

1. **Check reverse dependencies** — Find all modules that `use crate::removed_module::*`.
2. **Migrate callers** — Update each caller to use an alternative (or delete if unreachable).
3. **Update documentation** — Remove from this file and from `lib.rs`.
4. **Run full test suite** — `cargo test --lib` to ensure no dangling imports.

### Refactoring a Module

1. **Don't change the public API** — Preserve all `pub` items used by other modules.
2. **Document breaking changes** — If public API changes are necessary, file a versioned migration plan.
3. **Run tests frequently** — `cargo test --lib module::tests` after each incremental refactor.

---

## Known Limitations and Future Work

1. **No automatic cycle detection** — The DAG property is maintained manually. Consider integrating `cargo-deny` or `cargo-udeps` for stricter dependency audits.
2. **Event emission is not enforced** — Event emission is a convention, not a language guarantee. Consider a macro to couple storage writes with event emissions.
3. **Storage TTL policy is per-module** — Different modules use different TTL constants. Future work: centralize TTL policy in a configuration table.

---

## Related Documentation

- [Storage Layout](storage.md) — Detailed storage key reference
- [Error Codes](../src/errors/mod.rs) — Comprehensive error catalog
- Contract entry points — [src/contract.rs](../src/contract.rs)

