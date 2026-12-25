# Hermes Contract Documentation Index

## Module Dependency Graph Documentation

This directory contains comprehensive technical documentation of the internal module dependency structure for the `hermes` prediction market contract. The documentation is organized into 6 primary documents totaling ~2,800 lines.

### Quick Navigation

- **New to the codebase?** → Start with [DEPENDENCY_GRAPH_README.md](DEPENDENCY_GRAPH_README.md)
- **Need a quick answer?** → Check [dependency_quick_reference.md](dependency_quick_reference.md)
- **Want full details?** → Read [module_dependencies.md](module_dependencies.md)
- **Ready to run tests?** → Follow [dependency_graph_examples.md](dependency_graph_examples.md)
- **Validating the docs?** → Use [validation_checklist.md](validation_checklist.md)
- **Working with storage?** → See [storage.md](storage.md)

---

## Document Guide

### 1. **DEPENDENCY_GRAPH_README.md** (15 KB)
   - **Purpose:** Entry point for all dependency documentation
   - **Audience:** Everyone
   - **Key Sections:**
     - Overview of all documentation
     - At-a-glance layer diagram
     - 4 key principles (DAG, Storage, Events, Authorization)
     - Quick verification commands
     - Module summary table
     - Common tasks with links
   - **When to read:** First, to understand what documentation exists

### 2. **module_dependencies.md** (32 KB)
   - **Purpose:** Comprehensive reference for all module dependencies
   - **Audience:** Architects, maintainers, code reviewers
   - **Key Sections:**
     - Full dependency graph visualization
     - Detailed layer descriptions (5 layers, 50+ modules)
     - Dependency matrix (shows what imports what)
     - Important dependency patterns
     - Cross-cutting concerns (errors, storage, auth, events)
     - 3 complete walkthroughs (market creation, bet placement, dispute escalation)
     - Code patterns and conventions
     - Maintenance and evolution guidelines
   - **When to read:** For deep understanding, before major refactoring, to verify architecture

### 3. **dependency_quick_reference.md** (14 KB)
   - **Purpose:** One-page quick lookup tables
   - **Audience:** Developers, architects, technical writers
   - **Key Sections:**
     - Layer organization (single page)
     - Module quick lookup (what's in each module?)
     - Import cheat sheet ("I want to do X...")
     - Dependency rules (allowed vs. prohibited patterns)
     - Storage keys reference
     - Error codes reference
     - Testing patterns
     - Troubleshooting FAQ
     - File organization
   - **When to read:** While coding, to quickly find what you need

### 4. **dependency_graph_examples.md** (17 KB)
   - **Purpose:** Runnable commands and examples
   - **Audience:** Developers, QA engineers, CI/CD maintainers
   - **Key Sections:**
     - Quick-start verification commands
     - Testing by layer (Foundation, Core, Governance, Integration, Utility)
     - Integration tests (complete flows)
     - Fuzzing and property-based testing
     - Detailed code walkthroughs (3 examples with grep commands)
     - Checking for common issues
     - Performance measurement
     - Debugging module issues
     - Code review checklist
     - Documentation generation
   - **When to read:** To run tests, verify builds, debug issues, generate docs

### 5. **validation_checklist.md** (13 KB)
   - **Purpose:** Validate that documentation matches reality
   - **Audience:** Maintainers, CI/CD engineers
   - **Key Sections:**
     - Automated validation commands (8 categories)
     - Manual validation steps
     - Validation test script (bash)
     - CI/CD integration example (GitHub Actions)
     - Expected validation results
     - Troubleshooting validation failures
     - Validation cadence (how often to run)
     - Documentation validation procedures
   - **When to read:** To verify docs are current, integrate into CI/CD, before release

### 6. **storage.md** (18 KB)
   - **Purpose:** Reference for storage keys, TTL, and rent
   - **Audience:** Developers working on storage, state machines, recovery
   - **Key Sections:**
     - Recovery module storage keys
     - Admin keys and per-market timelocks
     - Recovery records and history
     - Unclaimed winnings claim periods
     - TTL constants and policies
     - `DataKey` enum reference
     - API impact (documentation only, no breaking changes)
   - **When to read:** When working with storage, adding storage keys, understanding TTL/rent

---

## Module Layer Overview

```
┌─────────────────────────────────────────────────────────────────────┐
│          CONTRACT ENTRYPOINTS (src/contract.rs)                    │
│  initialize, create_market, place_bet, resolve_market, claim, ...  │
└─────────────────────────────────────────────────────────────────────┘
                              ↓
                ┌─────────────────────────────────┐
                │ Integration & Coordination Layer │
                │ • events::EventEmitter          │
                │ • audit_trail::AuditTrail       │
                │ • monitoring::*                 │
                │ • statistics::*                 │
                └─────────────────────────────────┘
                              ↓
        ┌─────────────────────┬──────────────────┬────────────────┐
        ↓                     ↓                  ↓                ↓
    ┌───────────┐         ┌──────────┐    ┌────────────┐    ┌──────────┐
    │ Governance│         │ Core Domain        │ Utility  │
    │ & Admin   │         │ Markets, Bets,     │ Layer    │
    │ • admin:: │         │ Disputes, Oracles, │ • circuit│
    │ • fees::  │         │ Voting, Recovery   │  _breaker│
    │ • config::│         │                    │ • rate_  │
    └───────────┘         └────────────────────┘  │ limiter│
        ↓                     ↓                    │ • gas::│
        └─────────────────────┴────────────────────┴────────┘
                              ↓
                    ┌─────────────────────┐
                    │  Foundation Layer   │
                    │ • types::*          │
                    │ • errors::*         │
                    │ • storage::*        │
                    │ • utils::*          │
                    │ • validation::*     │
                    └─────────────────────┘
```

---

## Document Relationships

```
START HERE: DEPENDENCY_GRAPH_README.md
            ↓
            ├─→ [Quick Answer?] → dependency_quick_reference.md
            │
            ├─→ [Deep Dive?] → module_dependencies.md
            │
            ├─→ [Ready to Test?] → dependency_graph_examples.md
            │
            ├─→ [Validating?] → validation_checklist.md
            │
            └─→ [Storage Work?] → storage.md
```

---

## Reading Guide by Role

| Role | Documents | Purpose | Time |
|------|-----------|---------|------|
| **New Developer** | DEPENDENCY_GRAPH_README.md → dependency_quick_reference.md | Understand architecture | 30 min |
| **Code Reviewer** | module_dependencies.md → dependency_quick_reference.md | Verify changes comply | 45 min |
| **QA Engineer** | dependency_graph_examples.md → validation_checklist.md | Run tests, verify builds | 20 min |
| **System Architect** | module_dependencies.md (all sections) | Plan evolution | 90 min |
| **Storage Engineer** | storage.md → module_dependencies.md (storage section) | Understand persistence | 45 min |
| **CI/CD Maintainer** | validation_checklist.md → dependency_graph_examples.md | Automate checks | 30 min |

---

## Key Concepts Explained

### Acyclic Dependency Graph (DAG)
The module import graph has no cycles — no module imports from one that depends on it. This ensures deterministic compilation and runtime behavior.

### Storage as Cross-Cutting Concern
The `storage` module is imported by 15+ modules but imports from none of them. All state is committed through explicit storage calls.

### Event Emission Decoupling
Events are emitted after state changes, not as part of state logic. This prevents recursive state modifications.

### Authorization Before Operations
All privileged operations check roles via `admin::AdminManager` before making any state change.

### Layer Hierarchy
Modules are organized into 5 layers, with dependencies flowing downward:
1. Foundation (types, errors, storage, utils)
2. Core Domain (markets, bets, disputes, oracles, voting)
3. Governance (admin, fees, governance, config)
4. Integration (events, audit_trail, monitoring, statistics)
5. Utility (circuit_breaker, rate_limiter, gas, tokens)

---

## Common Questions

**Q: How do I find which modules implement a feature?**
A: See [dependency_quick_reference.md](dependency_quick_reference.md) → "Module Quick Lookup" table

**Q: What's the dependency flow for market creation?**
A: See [module_dependencies.md](module_dependencies.md) → "Walkthrough: Market Creation Flow"

**Q: How do I add a new module?**
A: See [module_dependencies.md](module_dependencies.md) → "Maintenance and Evolution"

**Q: What tests should I run?**
A: See [dependency_graph_examples.md](dependency_graph_examples.md) → "Testing by Module Layer"

**Q: Which error code is for X?**
A: See [dependency_quick_reference.md](dependency_quick_reference.md) → "Error Codes Reference" or run `cargo test --test err_stability`

**Q: How do I verify my change doesn't break dependencies?**
A: See [validation_checklist.md](validation_checklist.md) → "Automated Validation Commands"

---

## Verification Commands

Run these to verify the documentation is current:

```bash
cd /workspaces/hermes/contracts/hermes

# 1. Quick build check (< 1 min)
cargo build --lib

# 2. No cycles (< 1 min)
cargo build --lib 2>&1 | grep -i cyclic

# 3. Error stability (< 1 min)
cargo test --test err_stability

# 4. Full test suite (5-10 min)
cargo test --lib
```

Expected: All commands succeed with no errors.

---

## Document Statistics

| Document | Lines | Sections | Tables | Examples | Commands |
|----------|-------|----------|--------|----------|----------|
| DEPENDENCY_GRAPH_README.md | 350 | 10 | 3 | 2 | 5 |
| module_dependencies.md | 850 | 15 | 8 | 3 | 6 |
| dependency_quick_reference.md | 500 | 12 | 10 | 7 | 3 |
| dependency_graph_examples.md | 650 | 10 | 5 | 10 | 50+ |
| validation_checklist.md | 400 | 8 | 4 | 1 | 20+ |
| storage.md | 400 | 6 | 2 | — | — |
| INDEX.md | 200 | 8 | 5 | — | 4 |
| **TOTAL** | **~3,150** | **~70** | **~40** | **~24** | **~90** |

---

## Related Files

- **Source code:** `src/lib.rs` (module declarations)
- **Contract API:** `src/contract.rs` (public entrypoints)
- **Error catalog:** `src/errors/mod.rs` (all error codes)
- **Storage API:** `src/storage.rs` (storage abstractions)
- **Type definitions:** `src/types.rs` (domain types)
- **Tests:** `tests/err_stability.rs` (error stability)

---

## Maintenance

This documentation should be updated:
- [ ] When a new module is added
- [ ] When a module's public API changes
- [ ] When dependencies between modules change
- [ ] Before each release (audit completeness)
- [ ] Quarterly (verify accuracy against code)

---

## Support

For questions about the documentation:

1. **Quick lookup** → [dependency_quick_reference.md](dependency_quick_reference.md) → "Troubleshooting"
2. **Detailed explanation** → [module_dependencies.md](module_dependencies.md) → Find relevant section
3. **Need to run tests** → [dependency_graph_examples.md](dependency_graph_examples.md)
4. **Verify everything** → [validation_checklist.md](validation_checklist.md)

---

## Document Navigation Tree

```
INDEX.md (you are here)
├── DEPENDENCY_GRAPH_README.md
│   ├── Quick Start
│   ├── Key Principles
│   └── Module Summary
├── module_dependencies.md
│   ├── Full Dependency Graph
│   ├── Layer Descriptions
│   ├── Dependency Matrix
│   └── Walkthroughs (3)
├── dependency_quick_reference.md
│   ├── Layer Organization
│   ├── Module Lookup Tables
│   ├── Import Cheat Sheet
│   └── Troubleshooting
├── dependency_graph_examples.md
│   ├── Verification Commands
│   ├── Testing by Layer
│   ├── Code Walkthroughs
│   └── Debugging
├── validation_checklist.md
│   ├── Automated Validation
│   ├── Manual Steps
│   ├── CI/CD Integration
│   └── Troubleshooting
└── storage.md
    ├── Storage Tiers
    ├── TTL Policies
    ├── Key Reference
    └── Rent Calculation
```

---

## Version

| Date | Status | Changes |
|------|--------|---------|
| 2024-12-17 | Current | Initial comprehensive documentation of module dependency graph |

**Last Updated:** 2024-12-17
**Total Lines:** ~3,150 lines across 7 documents
**Coverage:** 68 modules in the contract library

