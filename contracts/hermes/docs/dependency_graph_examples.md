# Hermes Module Dependencies — Practical Examples

This document provides runnable commands and code examples to help developers understand and work with the module dependency graph described in [module_dependencies.md](module_dependencies.md).

## Quick Start: Verifying the Dependency Graph

### 1. Build the Contract

```bash
cd /workspaces/hermes/contracts/hermes

# Build the library (all modules)
cargo build --lib

# Expected output:
#    Compiling hermes v0.0.0
#     Finished `dev` profile [unoptimized + debuginfo] target(s) in X.XXs
```

If the build fails, the error message will indicate which module has an import issue.

### 2. Check for Circular Dependencies

```bash
cd /workspaces/hermes/contracts/hermes

# Cargo automatically detects circular dependencies during compilation
cargo build --lib 2>&1 | grep -i "cyclic\|circular"

# If nothing is printed, the dependency graph is acyclic (good).
# If cycles are found, they will appear as "error[E0464]" or "error[E0432]".
```

### 3. Format and Lint Check

```bash
cd /workspaces/hermes/contracts/hermes

# Check code formatting without modifying files
cargo fmt --check

# Check for unused variables and dead code
cargo clippy --lib -- -D warnings
```

---

## Testing by Module Layer

### Foundation Layer Tests

The foundation layer contains types, errors, and storage abstractions. Test them first:

```bash
cd /workspaces/hermes/contracts/hermes

# Test error enum stability (must pass in every release)
cargo test --lib err_stability

# Test storage TTL and rent policies
cargo test --lib storage:: -- --nocapture

# Test type conversions and utilities
cargo test --lib utils:: -- --nocapture

# Test input validation
cargo test --lib validation:: -- --nocapture
```

**Expected output:**
```
running 15 tests

test storage::tests::test_market_ttl_bump ... ok
test storage::tests::test_balance_ttl ... ok
...

test result: ok. 15 passed; 0 failed; 0 ignored
```

### Core Domain Layer Tests

Test the core market, betting, and dispute logic:

```bash
cd /workspaces/hermes/contracts/hermes

# Markets module tests (market creation, state transitions)
cargo test --lib markets:: -- --nocapture

# Bets module tests (placement, cancellation, payout)
cargo test --lib bets:: -- --nocapture

# Disputes module tests (escalation, council voting)
cargo test --lib disputes:: -- --nocapture

# Oracles module tests (primary + fallback, staleness checks)
cargo test --lib oracles:: -- --nocapture

# Voting and delegation
cargo test --lib voting:: -- --nocapture
cargo test --lib voting_delegation:: -- --nocapture

# Recovery module tests
cargo test --lib recovery:: -- --nocapture
```

### Governance & Admin Layer Tests

```bash
cd /workspaces/hermes/contracts/hermes

# Admin role and authorization
cargo test --lib admin:: -- --nocapture

# Governance proposals
cargo test --lib governance:: -- --nocapture

# Fee configuration and collection
cargo test --lib fees:: -- --nocapture

# Global configuration management
cargo test --lib config:: -- --nocapture
```

### Integration Layer Tests

```bash
cd /workspaces/hermes/contracts/hermes

# Event emission and structure
cargo test --lib events:: -- --nocapture

# Event archival and history
cargo test --lib event_archive:: -- --nocapture

# Audit trail logging
cargo test --lib audit_trail:: -- --nocapture

# Health monitoring and invariants
cargo test --lib monitoring:: -- --nocapture

# Statistics aggregation
cargo test --lib statistics:: -- --nocapture
```

### Utility Layer Tests

```bash
cd /workspaces/hermes/contracts/hermes

# Gas budget tracking
cargo test --lib gas:: -- --nocapture

# Reentrancy guards
cargo test --lib reentrancy_guard:: -- --nocapture

# Circuit breaker (emergency pause)
cargo test --lib circuit_breaker:: -- --nocapture

# Rate limiting
cargo test --lib rate_limiter:: -- --nocapture

# Token and balance management
cargo test --lib tokens:: -- --nocapture
cargo test --lib balances:: -- --nocapture

# Timelock governance
cargo test --lib timelock:: -- --nocapture
```

---

## Integration Tests

### 1. Run All Tests (Workspace-Level)

```bash
cd /workspaces/hermes/contracts/hermes

# Run all unit tests in the library
cargo test --lib

# Run all integration tests in tests/
cargo test --test '*'

# Run everything
cargo test
```

**Expected output:**
```
running 150 tests

test admin::tests::test_set_admin_role ... ok
test bets::tests::test_place_bet ... ok
...

test result: ok. 150 passed; 0 failed
```

### 2. Test Error Stability (Critical for Contract Upgrades)

The error stability test verifies that error codes never change:

```bash
cd /workspaces/hermes/contracts/hermes

# This test is mandatory before every release
cargo test --test err_stability -- --nocapture

# Output will show the error code table:
# Error::Unauthorized = 100
# Error::MarketNotFound = 101
# Error::MarketClosed = 102
# ...
```

**Why this matters:** External SDKs decode error codes numerically. If codes change between releases, SDKs can no longer parse errors correctly.

### 3. Run Fuzzing Tests

The contract includes property-based tests using `proptest`:

```bash
cd /workspaces/hermes/contracts/hermes

# Run property-based tests for betting invariants
cargo test --lib betting_invariants -- --nocapture

# Run property-based tests for market state
cargo test --lib property_based_tests -- --nocapture

# Run with more iterations (slower but more thorough)
PROPTEST_CASES=10000 cargo test --lib property_based_tests -- --nocapture
```

### 4. Test Complete Market Lifecycle

```bash
cd /workspaces/hermes/contracts/hermes

# This test covers the full flow: create → place bets → resolve → claim
cargo test --lib tests::test_complete_market_lifecycle -- --nocapture

# Output:
# test tests::test_complete_market_lifecycle ... ok
```

---

## Dependency Graph Inspection

### 1. View the Dependency Tree

```bash
cd /workspaces/hermes/contracts/hermes

# Show the complete dependency tree (requires cargo-tree)
cargo tree --depth 3

# Focus on hermes dependencies only
cargo tree --depth 3 --package hermes

# Show only direct dependencies
cargo tree --depth 1
```

**Example output:**
```
hermes v0.0.0
├── ethnum v1.5.3
├── soroban-sdk v20.0.0
│   ├── soroban-env-host v20.0.0
│   │   ├── sha2 v0.10.6
│   │   └── ...
│   └── ...
└── wee_alloc v0.4.5
```

### 2. Count Modules

```bash
cd /workspaces/hermes/contracts/hermes

# Total number of Rust source files
echo "Total source files:"
find src -name "*.rs" -type f | wc -l

# Total number of test files
echo "Total test files:"
find src -name "*test*.rs" -type f -o -path "*/tests/*" -name "*.rs" | wc -l

# Total lines of code
echo "Lines of code (src only):"
find src -name "*.rs" -type f | xargs wc -l | tail -1
```

**Example output:**
```
Total source files:
68
Total test files:
25
Lines of code (src only):
45823
```

### 3. Find What Imports a Specific Module

```bash
cd /workspaces/hermes/contracts/hermes

# Find all modules that import markets
grep -r "use crate::markets::" src --include="*.rs" | grep -v "^src/markets" | cut -d: -f1 | sort -u

# Find all modules that import events
grep -r "use crate::events::" src --include="*.rs" | grep -v "^src/events" | cut -d: -f1 | sort -u

# Find all modules that import storage
grep -r "use crate::storage::" src --include="*.rs" | grep -v "^src/storage" | cut -d: -f1 | sort -u
```

**Example output (markets dependencies):**
```
src/bets.rs
src/contract.rs
src/disputes/mod.rs
src/recovery/mod.rs
src/resolution.rs
```

### 4. Visualize Module Import Chains

```bash
cd /workspaces/hermes/contracts/hermes

# Show the import chain: contract.rs → markets → bets
echo "contract.rs imports:"
grep "^use crate::" src/contract.rs | head -10

echo ""
echo "markets.rs imports:"
grep "^use crate::" src/markets.rs | head -10

echo ""
echo "bets.rs imports:"
grep "^use crate::" src/bets.rs | head -10
```

---

## Detailed Code Walkthroughs

### Example 1: Tracing Market Creation

**Goal:** Understand all modules involved in `create_market`.

```bash
cd /workspaces/hermes/contracts/hermes

# 1. Find the entrypoint
grep -n "pub fn create_market" src/contract.rs | head -5

# 2. Find what it calls
grep -A 20 "pub fn create_market" src/contract.rs | grep -E "^\s+\w+::" | head -20

# 3. Find each dependency module
grep -n "mod markets\|pub mod markets" src/lib.rs
grep -n "mod events\|pub mod events" src/lib.rs
grep -n "mod storage\|pub mod storage" src/lib.rs

# 4. Run the specific test
cargo test --lib markets::tests::test_create_market -- --nocapture
```

**Output: Call chain discovered**
```
contract::create_market
  → admin::AdminManager::is_role_authorized
  → validation::validate_market_creation
  → oracles::OracleConfig::validate
  → markets::MarketCreator::create_market
  → storage::bump_market_ttl
  → events::EventEmitter::emit_market_created
  → audit_trail::AuditTrailManager::append_record
  → statistics::StatisticsManager::record_market_created
```

### Example 2: Tracing Bet Placement

**Goal:** Understand the bet placement flow and all modules involved.

```bash
cd /workspaces/hermes/contracts/hermes

# 1. Find the entrypoint
grep -n "pub fn place_bets\|pub fn place_bet" src/contract.rs | head -5

# 2. Find the core logic module
grep -n "pub fn place_bet" src/bets.rs | head -5

# 3. Find fee calculation
grep -n "calculate_placement_fee\|calculate.*fee" src/fees.rs | head -10

# 4. Run the bet placement test
cargo test --lib bets::tests::test_place_bet -- --nocapture

# 5. Run with fee checks
cargo test --lib fees::tests::test_bet_placement_fee -- --nocapture
```

**Output: Call chain discovered**
```
contract::place_bets
  → circuit_breaker::CircuitBreaker::require_write_allowed
  → rate_limiter::RateLimiter::check_bet_rate_limit
  → storage::BalanceStorage::get_market
  → validation::validate_bet
  → fees::FeeCalculator::calculate_placement_fee
  → balances::BalanceManager::withdraw
  → bets::BetStorage::place_bet
  → events::EventEmitter::emit_bet_placed
  → statistics::StatisticsManager::record_bet_placed
```

### Example 3: Tracing Dispute Escalation

**Goal:** Understand dispute escalation and council formation.

```bash
cd /workspaces/hermes/contracts/hermes

# 1. Find the escalation entrypoint
grep -n "pub fn escalate_dispute" src/contract.rs | head -5

# 2. Find the dispute module structure
ls -la src/disputes/

# 3. Find council formation
grep -n "form_council\|CouncilManager" src/disputes/council.rs | head -10

# 4. Find voting initialization
grep -n "open_dispute_vote\|VotingManager" src/voting/mod.rs | head -10

# 5. Run the escalation test
cargo test --lib disputes::council::tests::test_form_council -- --nocapture

# 6. Run voting tests
cargo test --lib voting::tests::test_dispute_vote -- --nocapture
```

**Output: Call chain discovered**
```
contract::escalate_dispute
  → admin::AdminManager::is_role_authorized
  → disputes::DisputeManager::get_dispute
  → disputes::lifecycle::DisputeLifecycle::can_escalate
  → disputes::council::CouncilManager::form_council
  → voting::VotingManager::open_dispute_vote
  → storage::bump_market_ttl
  → events::EventEmitter::emit_dispute_escalated
  → audit_trail::AuditTrailManager::append_record
```

---

## Checking for Common Issues

### 1. Circular Dependencies

```bash
cd /workspaces/hermes/contracts/hermes

# Cargo reports cycles automatically
cargo build --lib 2>&1 | grep -A 5 "cyclic\|circular"

# If no output, the graph is acyclic (good).

# Manual check: see if any file imports from something that imports it
# (This would be caught by cargo, but here's how to verify)
for module in src/*.rs; do
    exports=$(grep "^pub " "$module" | awk '{print $NF}' | head -10)
    for export in $exports; do
        grep "use crate::" "$module" | grep -q "$export" && echo "Potential cycle in $module"
    done
done
```

### 2. Unused Imports

```bash
cd /workspaces/hermes/contracts/hermes

# Find unused imports (requires cargo with linting support)
cargo clippy --lib -- -D unused_imports 2>&1 | grep "warning:"

# Find truly dead code
cargo build --lib 2>&1 | grep "#\[warn(dead_code)\]"
```

### 3. Storage Key Collisions

```bash
cd /workspaces/hermes/contracts/hermes

# Find all Symbol string constants used as storage keys
grep -r "Symbol.*new.*Symbol\|&str.*=" src --include="*.rs" | grep -i "key\|storage" | head -20

# Check for potential key collisions
# (All keys should be unique; duplicates would cause data corruption)
grep -r "\".*\"" src/storage.rs | grep -v "//" | wc -l
```

### 4. Event Emission Verification

```bash
cd /workspaces/hermes/contracts/hermes

# Find all state-changing functions
grep -r "\.set\(&\|&env\)" src --include="*.rs" | wc -l

# Find all event emissions
grep -r "EventEmitter::" src --include="*.rs" | wc -l

# If these numbers don't match, some state changes might not emit events
# (They should be close; not every write triggers an event, but major operations do)
```

---

## Performance and Optimization

### 1. Count Calls to Hot Path Functions

```bash
cd /workspaces/hermes/contracts/hermes

# Count storage reads in hot paths (place_bet, resolve, claim)
echo "Storage reads in bets.rs:"
grep "\.get\|\.has" src/bets.rs | wc -l

echo "Storage writes in bets.rs:"
grep "\.set" src/bets.rs | wc -l

# A high number of reads/writes indicates potential for caching optimization
```

### 2. Measure Test Runtime

```bash
cd /workspaces/hermes/contracts/hermes

# Run a single test with timing
time cargo test --lib bets::tests::test_place_bet -- --nocapture --test-threads=1

# Run all core domain tests with timing
time cargo test --lib markets:: bets:: disputes:: -- --nocapture --test-threads=1
```

**Expected output:**
```
test markets::tests::test_create_market ... ok

real    0m2.345s
user    0m2.100s
sys     0m0.200s
```

---

## Debugging Module Issues

### 1. Find Where a Type is Defined

```bash
cd /workspaces/hermes/contracts/hermes

# Find where `Market` is defined
grep -r "struct Market\|pub struct Market" src --include="*.rs"

# Find where `Bet` is defined
grep -r "struct Bet\|pub struct Bet" src --include="*.rs"

# Find where `Error::MarketNotFound` is defined
grep -r "MarketNotFound" src --include="*.rs" | grep "=" | head -5
```

### 2. Find All Uses of a Function

```bash
cd /workspaces/hermes/contracts/hermes

# Find all calls to storage::bump_market_ttl
grep -r "bump_market_ttl" src --include="*.rs" | grep -v "^src/storage\.rs" | head -20

# Find all instantiations of error::Error::InvalidState
grep -r "Error::InvalidState\|InvalidState" src --include="*.rs" | head -20
```

### 3. Trace a Compilation Error

When a build fails:

```bash
cd /workspaces/hermes/contracts/hermes

# Get the full error with context
cargo build --lib 2>&1 | head -100

# Focus on the first error
cargo build --lib 2>&1 | grep "error\[" | head -1

# Look at the specific file and line
# (Error messages include file:line:column)
```

---

## Code Review Checklist for Module Changes

Use this checklist when reviewing changes that touch module dependencies:

```bash
cd /workspaces/hermes/contracts/hermes

# 1. Build succeeds
cargo build --lib

# 2. No new circular dependencies introduced
cargo build --lib 2>&1 | grep -i "cyclic"

# 3. Code is formatted correctly
cargo fmt --check

# 4. All related tests pass
cargo test --lib <module_name>:: -- --nocapture

# 5. No unused imports introduced
cargo clippy --lib -- -D unused_imports

# 6. Error enum remains stable
cargo test --test err_stability

# 7. Storage keys remain unchanged (if applicable)
grep -r "Symbol.*new" src/storage.rs | sort > /tmp/keys_before.txt
# (compare with /tmp/keys_before.txt after changes)

# 8. Event emission follows the convention
# (storage write followed by EventEmitter call)
grep -B 5 "EventEmitter::" src/<module>.rs | grep "\.set"
```

---

## Generating Documentation

### 1. Generate Rustdoc

```bash
cd /workspaces/hermes/contracts/hermes

# Generate documentation for all modules
cargo doc --lib --no-deps

# Open in browser (Linux)
xdg-open target/doc/hermes/index.html

# Or macOS
open target/doc/hermes/index.html
```

### 2. Generate a Dependency Graph Image (Linux)

Requires `graphviz` to be installed:

```bash
cd /workspaces/hermes/contracts/hermes

# Install graphviz if needed
sudo apt-get install graphviz

# Generate a dependency graph
cargo tree --depth 3 --package hermes > deps.txt

# Or use cargo-depgraph (if available)
cargo depgraph --workspace > graph.dot
dot -Tsvg graph.dot -o dependencies.svg
```

---

## References

- **Main dependency documentation:** [module_dependencies.md](module_dependencies.md)
- **Storage key reference:** [storage.md](storage.md)
- **Error codes:** [../src/errors/mod.rs](../src/errors/mod.rs)
- **Soroban SDK:** https://docs.rs/soroban-sdk/latest/soroban_sdk/
- **Rust Edition 2021:** https://doc.rust-lang.org/edition-guide/rust-2021/index.html

