# Hermes Contract — Module Dependency Graph Documentation

## Overview

This directory contains comprehensive documentation of the internal module dependency structure for the `hermes` contract. The documentation is intended for developers who need to understand how modules interact, review changes, or add new functionality.

**Start here:** Choose the documentation that fits your use case.

---

## Documentation Files

### 1. **[module_dependencies.md](module_dependencies.md)** — Comprehensive Reference
   - **Audience:** Architects, maintainers, code reviewers
   - **Length:** ~800 lines
   - **Contains:**
     - Full dependency graph with visualization
     - Layer-by-layer description (Foundation, Core Domain, Governance, Integration, Utility)
     - Detailed dependency matrix
     - Three complete walkthroughs (market creation, bet placement, dispute escalation)
     - Code patterns and conventions
     - Maintenance guidelines
   - **When to use:** You need to understand the complete architecture, verify that a proposed change doesn't violate the DAG property, or document a module's dependencies for review.

### 2. **[dependency_graph_examples.md](dependency_graph_examples.md)** — Runnable Examples
   - **Audience:** Developers, QA engineers, CI/CD maintainers
   - **Length:** ~400 lines
   - **Contains:**
     - Quick-start verification commands
     - Testing commands organized by layer
     - Integration test examples
     - Fuzzing and property-based testing
     - Code walkthroughs with grep-based discovery
     - Debugging and troubleshooting procedures
     - Performance measurement commands
   - **When to use:** You want to run specific tests, verify the build, generate documentation, or debug a dependency issue.

### 3. **[dependency_quick_reference.md](dependency_quick_reference.md)** — Quick Lookup
   - **Audience:** Developers, architects, technical writers
   - **Length:** ~200 lines
   - **Contains:**
     - Single-page layer organization
     - Module lookup tables
     - Import cheat sheet ("I want to do X...")
     - Dependency rules (what's allowed and what's not)
     - Storage keys reference
     - Error codes reference
     - Troubleshooting FAQ
   - **When to use:** You need a quick answer to a specific question or want a one-page reference while coding.

### 4. **[storage.md](storage.md)** — Storage and Persistence
   - **Audience:** Developers working on storage, state machines, or recovery
   - **Length:** ~200 lines
   - **Contains:**
     - Storage tier descriptions
     - Per-storage-tier key reference
     - TTL constants and policies
     - Rent calculation formulas
   - **When to use:** You're working with persistent storage, adding new storage keys, or understanding TTL/rent mechanics.

---

## At a Glance: Module Layers

```
┌────────────────────────────────────────────────────────────┐
│          CONTRACT ENTRYPOINTS (src/contract.rs)            │
└─────────────────────────┬──────────────────────────────────┘
                          │
        ┌─────────────────┴──────────────────┐
        ▼                                    ▼
┌───────────────────────────────┐  ┌────────────────────────┐
│ Integration & Coordination    │  │  Utility Layer         │
│ • events::EventEmitter        │  │  • circuit_breaker     │
│ • audit_trail::AuditTrail     │  │  • rate_limiter        │
│ • monitoring::*               │  │  • gas::*              │
│ • statistics::*               │  │  • tokens::*           │
└──────────────┬────────────────┘  └────────────────────────┘
               │
        ┌──────┴──────┬────────────┬──────────────┐
        ▼             ▼            ▼              ▼
    ┌─────────┐  ┌─────────┐  ┌──────────┐  ┌──────────┐
    │ Markets │  │  Bets   │  │ Disputes │  │ Oracles  │
    │ ────────│  │ ────────│  │ ─────────│  │ ─────────│
    │ Create, │  │ Place,  │  │ Escalate,│  │ Primary +│
    │ State   │  │ Cancel, │  │ Vote,    │  │ Fallback │
    │         │  │ Payout  │  │ Resolve  │  │          │
    └─────────┘  └─────────┘  └──────────┘  └──────────┘
        │             │            │              │
        └─────────────┴────────────┴──────────────┘
                      │
        ┌─────────────┴────────────┬──────────────┐
        ▼                          ▼              ▼
    ┌──────────┐          ┌─────────────┐  ┌──────────┐
    │ Admin &  │          │ Foundation  │  │ External │
    │Governance│          │ • types     │  │ • soroban│
    │ • roles  │          │ • errors    │  │   _sdk   │
    │ • fees   │          │ • storage   │  │          │
    └──────────┘          └─────────────┘  └──────────┘
```

---

## Key Principles

### 1. Acyclic Dependency Graph (DAG)

The module dependency graph is acyclic — no module imports from one that depends on it. This ensures:
- Deterministic module initialization
- Predictable compilation
- No circular runtime dependencies

**Verification:**
```bash
cd /workspaces/hermes/contracts/hermes
cargo build --lib 2>&1 | grep -i "cyclic\|circular"
# If nothing prints, the graph is acyclic (good).
```

### 2. Storage as a Cross-Cutting Concern

The `storage` module is imported by almost every stateful module but does not depend on them. All state is committed through explicit storage calls.

**Pattern:**
```rust
// Always: 1. Write to storage, 2. Emit event, 3. Record audit
storage::set_data(&env, &key, &value);
EventEmitter::emit_event(&env, ...);
AuditTrail::record(&env, ...);
```

### 3. Event Emission is Decoupled

Events are emitted after state changes but are not part of the state transition logic. This prevents recursive state modifications.

**Pattern:**
```rust
// Core logic modifies state
env.storage().persistent().set(&key, &value);

// Then emit notification (no side effects)
EventEmitter::emit_state_changed(&env, ...);
```

### 4. Authorization Before Operations

All privileged operations check roles before making any state change.

**Pattern:**
```rust
// Check first, act second
AdminManager::is_role_authorized(&env, &caller, AdminRole::FeesManager)?;

// Then proceed
env.storage().persistent().set(&FEE_KEY, &new_fee);
```

---

## Quick Verification

Run these commands to verify the module structure:

```bash
cd /workspaces/hermes/contracts/hermes

# 1. Build succeeds
cargo build --lib

# 2. No cycles
cargo build --lib 2>&1 | grep -i cyclic

# 3. Code is formatted
cargo fmt --check

# 4. Error codes are stable
cargo test --test err_stability

# 5. All tests pass
cargo test --lib
```

---

## Module Dependency Summary Table

| Layer | Modules | Key Responsibility |
|-------|---------|-------------------|
| **Contract** | `contract.rs` | Public entrypoints |
| **Integration** | `events`, `audit_trail`, `monitoring`, `statistics` | Notifications & compliance |
| **Core Domain** | `markets`, `bets`, `disputes`, `oracles`, `voting`, `recovery` | Business logic |
| **Governance** | `admin`, `fees`, `governance`, `config` | Administration |
| **Utility** | `circuit_breaker`, `rate_limiter`, `gas`, `tokens`, `balances` | Safety & infrastructure |
| **Foundation** | `types`, `errors`, `storage`, `utils`, `validation` | Types & persistence |

---

## Common Tasks

### I want to understand how markets are created.
→ See [module_dependencies.md](module_dependencies.md) → "Walkthrough: Market Creation Flow"

### I want to run tests for a specific module.
→ See [dependency_graph_examples.md](dependency_graph_examples.md) → "Testing by Module Layer"

### I want to add a new module. What are the rules?
→ See [module_dependencies.md](module_dependencies.md) → "Maintenance and Evolution"

### I want a quick reference for imports.
→ See [dependency_quick_reference.md](dependency_quick_reference.md) → "Import Cheat Sheet"

### I need to verify a dependency change doesn't break anything.
→ See [dependency_graph_examples.md](dependency_graph_examples.md) → "Checking for Common Issues"

### I want to understand storage TTL and rent.
→ See [storage.md](storage.md)

---

## Document Relationships

```
┌─────────────────────────────────────────────────────────────────┐
│          DEPENDENCY_GRAPH_README.md (you are here)              │
└─────────────────────────────────────────────────────────────────┘
            │
            ├──────────────────────┬────────────────────┬──────────────────┐
            ▼                      ▼                    ▼                  ▼
    ┌──────────────────────┐ ┌──────────────────┐ ┌──────────────────┐ ┌───────────┐
    │ module_dependencies  │ │ dependency_graph │ │ dependency_quick │ │ storage   │
    │ .md                  │ │ _examples.md     │ │ _reference.md    │ │ .md       │
    ├──────────────────────┤ ├──────────────────┤ ├──────────────────┤ ├───────────┤
    │ Comprehensive        │ │ Runnable         │ │ Quick lookup     │ │ Storage   │
    │ reference            │ │ examples         │ │ tables           │ │ keys &    │
    │ 800+ lines           │ │ 400+ lines       │ │ 200 lines        │ │ TTL       │
    │ Full DAG, patterns   │ │ Test commands,   │ │ Cheat sheets,    │ │ Rent      │
    │ Walkthroughs         │ │ grep discovery   │ │ troubleshooting  │ │ policies  │
    └──────────────────────┘ └──────────────────┘ └──────────────────┘ └───────────┘
```

---

## Who Should Read What?

| Role | Start With | Then Read | Purpose |
|------|-----------|-----------|---------|
| **New Developer** | quick_reference.md | module_dependencies.md | Understand architecture |
| **Code Reviewer** | module_dependencies.md | dependency_graph_examples.md | Verify changes |
| **QA Engineer** | dependency_graph_examples.md | (optional: quick_reference.md) | Run tests, verify builds |
| **System Architect** | module_dependencies.md | (all others) | Maintenance, evolution |
| **Storage Engineer** | storage.md | module_dependencies.md | Persistence, TTL/rent |
| **CI/CD Maintainer** | dependency_graph_examples.md | module_dependencies.md | Automated checks |

---

## Example: Finding Where a Type is Defined

**Question:** Where is the `Dispute` type defined? What fields does it have? What modules use it?

**Answer:**
1. It's defined in `src/types.rs` (look in [quick_reference.md](dependency_quick_reference.md) → File Organization)
2. Fields are documented in the `#[contracttype]` struct definition
3. Modules that use it: `disputes::*`, `voting::*`, `audit_trail::*`

**How to verify:**
```bash
cd /workspaces/hermes/contracts/hermes
grep -n "pub struct Dispute\|#\[contracttype\].*Dispute" src/types.rs | head -5
grep -r "use crate::types::Dispute\|types::Dispute" src --include="*.rs" | cut -d: -f1 | sort -u
```

---

## Example: Tracing an Error

**Question:** When is `Error::RateLimitExceeded` returned? What calls it?

**Answer:**
1. It's defined in `src/errors/mod.rs` with code 400
2. It's returned by `rate_limiter::RateLimiter::check_*_limit`
3. It's checked by contract entrypoints before state-changing operations

**How to verify:**
```bash
cd /workspaces/hermes/contracts/hermes
grep -n "RateLimitExceeded" src/errors/mod.rs | head -3
grep -r "RateLimitExceeded" src --include="*.rs" | grep -v "^src/errors" | head -10
```

---

## Maintenance Checklist

Before committing changes that touch module imports:

- [ ] `cargo build --lib` succeeds
- [ ] `cargo fmt --check` passes
- [ ] No new circular imports
- [ ] `cargo test --lib` passes
- [ ] `cargo test --test err_stability` passes (if error enum changed)
- [ ] This documentation is updated (if module structure changed)

---

## Additional Resources

- **Soroban SDK Docs:** https://docs.rs/soroban-sdk/latest/soroban_sdk/
- **Rust Edition 2021:** https://doc.rust-lang.org/edition-guide/rust-2021/index.html
- **Contract API:** See `src/contract.rs` for public entrypoint signatures
- **Error Catalog:** See `src/errors/mod.rs` for complete error reference

---

## Document History

| Date | Author | Changes |
|------|--------|---------|
| 2024-12-17 | Documentation Task | Initial comprehensive documentation of module dependency graph |

---

## Questions?

If you have questions about the module dependency structure:

1. Check [dependency_quick_reference.md](dependency_quick_reference.md) for quick answers
2. Search [module_dependencies.md](module_dependencies.md) for detailed explanations
3. Try the commands in [dependency_graph_examples.md](dependency_graph_examples.md) to discover dependencies
4. Read the rustdoc: `cargo doc --lib --no-deps && open target/doc/hermes/index.html`

