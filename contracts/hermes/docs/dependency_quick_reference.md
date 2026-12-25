# Hermes Module Dependencies — Quick Reference

This is a condensed reference for the dependency graph. For detailed information, see [module_dependencies.md](module_dependencies.md).

## Layer Organization

```
Contract Entrypoints (contract.rs)
           ↓
Integration & Coordination Layer (events, audit_trail, monitoring, statistics)
           ↓
  ┌────────┴────────┬──────────────────┐
  ↓                 ↓                   ↓
Core Domain   Governance & Admin    Utilities
  Layer             Layer             Layer
```

## Module Quick Lookup

### Foundation Layer (must-know)

| Module | Imports | Exports | Purpose |
|--------|---------|---------|---------|
| `types` | — | All domain types | Core data structures |
| `errors` | types | Error enum | Error codes (stable) |
| `storage` | types, markets | Storage API | Persistence & TTL |
| `utils` | types | Helper functions | Math, conversions |
| `validation` | types, errors | Validators | Input checks |

### Core Domain Layer

| Module | Imports | Exports | Purpose |
|--------|---------|---------|---------|
| `markets` | types, storage, oracles, utils, errors | Market operations | Create, state transitions |
| `bets` | types, storage, markets, tokens, errors | Bet operations | Place, cancel, payout |
| `disputes` | types, markets, bets, storage, voting, errors | Dispute operations | Escalate, resolve |
| `oracles` | types, storage, graceful_degradation, errors | Oracle queries | Primary + fallback |
| `voting` | types, storage, tokens, errors | Vote collection | Council voting |
| `voting_delegation` | types, storage, voting, errors | Delegation logic | Voting power delegation |
| `recovery` | types, storage, markets, bets, errors | Recovery logic | Market rollback |

### Governance & Admin Layer

| Module | Imports | Exports | Purpose |
|--------|---------|---------|---------|
| `admin` | types, storage, errors | Authorization | Role checks |
| `fees` | types, storage, errors, config | Fee logic | Fee calculations |
| `governance` | admin, voting, types, storage, errors | Proposals | Governance voting |
| `config` | types, storage, errors | Configuration | Global settings |

### Integration Layer

| Module | Imports | Exports | Purpose |
|--------|---------|---------|---------|
| `events` | types | Event emission | Structured logs |
| `audit_trail` | types, storage, errors | Audit logging | Compliance records |
| `monitoring` | types, storage | Health checks | Invariant monitoring |
| `statistics` | types, storage, monitoring | Analytics | Aggregated stats |

### Utility Layer

| Module | Imports | Exports | Purpose |
|--------|---------|---------|---------|
| `circuit_breaker` | types, storage, errors | Pause mechanism | Emergency stop |
| `rate_limiter` | types, storage, errors | Quota enforcement | Per-user limits |
| `gas` | — | Budget tracking | Gas preflight checks |
| `tokens` | types, storage | Token registry | Token management |
| `balances` | types, storage, tokens, errors | Balance ledger | User balances |

---

## Import Cheat Sheet

### I want to...

#### Create a market
```rust
use crate::markets::MarketCreator;
use crate::storage;
use crate::events::EventEmitter;
use crate::validation;

// 1. Validate inputs
validation::validate_market_creation(&env, &question, &outcomes)?;

// 2. Create the market
let market_id = MarketCreator::create_market(&env, ...)?;

// 3. Store it
storage::bump_market_ttl(&env, &market_id);

// 4. Emit event
EventEmitter::emit_market_created(&env, &market_id, &admin, &market);
```

#### Place a bet
```rust
use crate::bets::BetStorage;
use crate::circuit_breaker::CircuitBreaker;
use crate::rate_limiter::RateLimiter;
use crate::fees::FeeCalculator;
use crate::balances::BalanceManager;

// 1. Check circuit breaker
CircuitBreaker::require_write_allowed(&env, "place_bet")?;

// 2. Check rate limit
RateLimiter::check_bet_rate_limit(&env, &user)?;

// 3. Calculate fee
let fee = FeeCalculator::calculate_placement_fee(&env, &amount)?;

// 4. Withdraw balance
BalanceManager::withdraw(&env, &user, &asset, amount + fee)?;

// 5. Place bet
BetStorage::place_bet(&env, &user, &market_id, &outcome, &amount)?;
```

#### Escalate a dispute
```rust
use crate::disputes::DisputeManager;
use crate::disputes::council::CouncilManager;
use crate::voting::VotingManager;
use crate::admin::AdminManager;

// 1. Check authorization
AdminManager::is_role_authorized(&env, &caller, AdminRole::Moderator)?;

// 2. Get dispute
let dispute = DisputeManager::get_dispute(&env, &dispute_id)?;

// 3. Form council
let council = CouncilManager::form_council(&env, &dispute_id)?;

// 4. Open voting
VotingManager::open_dispute_vote(&env, &dispute_id, &council)?;
```

#### Check a user's balance
```rust
use crate::storage::BalanceStorage;
use crate::types::ReflectorAsset;

let balance = BalanceStorage::get_balance(&env, &user, &asset);
```

#### Query market state
```rust
use crate::storage;
use crate::types::Market;

let market: Market = env.storage()
    .persistent()
    .get(&DataKey::Market(market_id.clone()))
    .ok_or(Error::MarketNotFound)?;
```

#### Emit an event
```rust
use crate::events::EventEmitter;

// Choose the appropriate event type
EventEmitter::emit_market_created(&env, &market_id, &admin, &market);
EventEmitter::emit_bet_placed(&env, &user, &market_id, &outcome, &amount);
EventEmitter::emit_dispute_created(&env, &dispute_id, &initiator, &reason);
```

#### Record an audit trail entry
```rust
use crate::audit_trail::{AuditTrailManager, AuditAction};

AuditTrailManager::append_record(&env, &admin, AuditAction::CreateMarket, &market_id)?;
```

#### Set a fee
```rust
use crate::admin::AdminManager;
use crate::fees::FeeConfig;

// 1. Check authorization
AdminManager::is_role_authorized(&env, &caller, AdminRole::FeesManager)?;

// 2. Update fee config
let mut config = FeeConfig::get(&env)?;
config.platform_fee_percentage = new_fee;
config.store(&env)?;
```

---

## Dependency Rules (What You CAN and CANNOT Do)

### ✅ Allowed Patterns

| Pattern | Example | Why |
|---------|---------|-----|
| Core domain → Foundation | `bets::place_bet` → `storage::get_market` | Foundation is always available |
| Integration → Core domain | `events::emit_bet_placed` is called by `bets::place_bet` | Integration is on top |
| Core domain → Errors | `markets::create_market` → `Error::MarketClosed` | Errors are foundational |
| Core domain → Events | `bets::place_bet` → `EventEmitter::emit_bet_placed` | Events are integration, OK to call |
| Utility → Foundation | `rate_limiter::check_limit` → `storage::get_rate_limit` | Utilities depend on foundation |

### ❌ Prohibited Patterns

| Pattern | Why | What To Do |
|---------|-----|-----------|
| `events::` → `markets::` | Integration cannot depend on core domain | Extract shared logic to types or utils |
| `bets::` → `bets::` (circular) | Causes module loading issues | Split into separate functions |
| `storage::` → `bets::` | Storage should be stateless | Move logic to the calling module |
| Unused imports | Clutters code, confuses dependencies | Use `cargo clippy` to find them |
| New error codes without tests | Breaks error stability guarantees | Add to `tests/err_stability.rs` first |

---

## Storage Keys Reference

All persistent storage keys are defined in `storage.rs`. Common keys:

| Key | Type | Tier | TTL | Used By |
|-----|------|------|-----|---------|
| `Symbol("market_id")` | `Market` | Persistent | 365 days | markets, bets, disputes |
| `Symbol("balance")` | `Map<Address, Balance>` | Persistent | 31 days | balances, bets, fees |
| `Symbol("Admin")` | `Address` | Persistent | 365 days | admin |
| `Symbol("vote_session")` | `VotingSession` | Persistent | 365 days | voting, disputes |
| `Symbol("dispute_id")` | `Dispute` | Persistent | 365 days | disputes |

---

## Error Codes Reference

Common errors and when they're returned:

| Error | Code | Returned By | Meaning |
|-------|------|-------------|---------|
| `Unauthorized` | 100 | admin checks | Caller lacks required role |
| `MarketNotFound` | 101 | storage queries | Market ID not in registry |
| `MarketClosed` | 102 | bets, resolution | Market no longer accepts operations |
| `MarketResolved` | 103 | bets | Market outcome is final |
| `InvalidOutcome` | 108 | bets | Outcome not in market's outcomes |
| `InsufficientBalance` | 112 | balances | User balance < requested amount |
| `OracleUnavailable` | 200 | oracles | Oracle service down |
| `InvalidFeeConfig` | 300 | fees | Fee outside valid range |
| `RateLimitExceeded` | 400 | rate_limiter | Per-user quota exhausted |

---

## Testing Patterns

### Test a core domain module in isolation

```bash
cargo test --lib markets::tests -- --nocapture
cargo test --lib bets::tests -- --nocapture
cargo test --lib disputes::tests -- --nocapture
```

### Test an integration point (e.g., events)

```bash
cargo test --lib events::tests -- --nocapture
```

### Test error conditions

```bash
cargo test --lib errors::tests -- --nocapture
```

### Test the entire flow (create → place → resolve → claim)

```bash
cargo test --test err_stability test_market_lifecycle -- --nocapture
```

### Test with fuzzing (property-based)

```bash
cargo test --lib property_based_tests -- --nocapture
PROPTEST_CASES=10000 cargo test --lib betting_invariants -- --nocapture
```

---

## Troubleshooting

### "module `X` does not export `Y`"
- Check that `Y` is defined as `pub` in module `X`
- Verify the module is re-exported in `lib.rs` if needed
- Use `cargo doc --lib --no-deps` and browse the generated docs

### "circular import detected"
- Look for mutual `use crate::A` and `use crate::B` between modules A and B
- Extract shared code to a third module or move imports to function scope
- Run `cargo build --lib` to get the exact modules involved

### Build fails with "error[E0432]: unresolved import"
- Check that the module is declared in `lib.rs`
- Verify the import path is correct (e.g., `crate::` not `self::` for root modules)
- Rebuild with `cargo clean && cargo build --lib`

### Test fails with "assertion failed"
- Run the failing test with `--nocapture` to see println! output
- Check test preconditions (storage must be initialized, etc.)
- Run `cargo test --lib <module>::tests::test_<name> -- --nocapture` for a single test

### "storage key not found"
- Ensure the storage key was written before reading
- Check TTL hasn't expired (use `bump_market_ttl` to refresh)
- Verify you're using the correct key type and tier (Persistent vs. Temporary)

---

## File Organization

```
contracts/hermes/
├── src/
│   ├── lib.rs              ← Module declarations
│   ├── contract.rs         ← Public entrypoints
│   ├── types.rs            ← Domain types
│   ├── errors/
│   │   ├── mod.rs          ← Error enum
│   │   ├── markets.rs      ← Market-specific errors
│   │   ├── betting.rs      ← Betting-specific errors
│   │   └── ...
│   ├── storage.rs          ← Storage API & TTL
│   ├── markets.rs          ← Market creation & state
│   ├── bets.rs             ← Bet logic
│   ├── disputes/
│   │   ├── mod.rs          ← Dispute orchestration
│   │   ├── lifecycle.rs    ← State machine
│   │   ├── escalation.rs   ← Escalation logic
│   │   └── council.rs      ← Council management
│   ├── oracles.rs          ← Oracle integration
│   ├── voting/
│   │   ├── mod.rs          ← Voting logic
│   │   └── legacy.rs       ← Legacy voting
│   ├── voting_delegation.rs ← Delegation
│   ├── admin/
│   │   ├── mod.rs          ← Role checks
│   │   ├── init.rs         ← Initialization
│   │   ├── roles.rs        ← Role management
│   │   ├── governance.rs   ← Admin governance
│   │   └── fees.rs         ← Fee configuration
│   ├── governance.rs       ← Proposal system
│   ├── fees.rs             ← Fee calculations
│   ├── config.rs           ← Configuration
│   ├── events.rs           ← Event emission
│   ├── audit_trail.rs      ← Audit logging
│   ├── monitoring.rs       ← Health checks
│   ├── statistics.rs       ← Aggregated stats
│   ├── circuit_breaker.rs  ← Emergency stop
│   ├── rate_limiter.rs     ← Quota enforcement
│   ├── gas.rs              ← Gas tracking
│   ├── tokens.rs           ← Token registry
│   ├── balances.rs         ← User balances
│   ├── recovery/
│   │   ├── mod.rs          ← Recovery orchestration
│   │   ├── active.rs       ← Active records
│   │   └── archive.rs      ← History
│   ├── timelock.rs         ← Governance timelock
│   ├── upgrade_manager.rs  ← Upgrade logic
│   └── utils.rs            ← Helper functions
├── tests/
│   ├── err_stability.rs    ← Error code validation
│   ├── delegation_auth_tests.rs
│   └── ...
└── docs/
    ├── module_dependencies.md        ← (This file)
    ├── dependency_graph_examples.md  ← Runnable examples
    ├── dependency_quick_reference.md ← (Quick reference)
    └── storage.md                    ← Storage reference
```

---

## Related Documentation

- **Full dependency graph:** [module_dependencies.md](module_dependencies.md)
- **Runnable examples:** [dependency_graph_examples.md](dependency_graph_examples.md)
- **Storage reference:** [storage.md](storage.md)
- **Error codes:** [../src/errors/mod.rs](../src/errors/mod.rs)

