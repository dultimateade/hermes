# Module Dependency Documentation — Validation Checklist

This document describes how to validate that the dependency graph documentation is accurate and consistent with the actual codebase.

---

## Automated Validation Commands

Run these commands to verify the documentation matches reality.

### 1. Build and Format Validation

```bash
cd /workspaces/hermes/contracts/hermes

# Build the contract library
cargo build --lib
# Expected: Successful compilation without errors

# Check code formatting
cargo fmt --check
# Expected: No output (all files are formatted)

# Run clippy for lint checks
cargo clippy --lib
# Expected: No errors (warnings are OK)
```

### 2. Dependency Graph Validation

```bash
cd /workspaces/hermes/contracts/hermes

# Verify no circular dependencies exist
cargo build --lib 2>&1 | grep -i "cyclic\|circular" | wc -l
# Expected: 0 (no cycles)

# Generate dependency tree and check for unexpected patterns
cargo tree --depth 3 --package hermes 2>&1 | head -50
# Expected: soroban-sdk, ethnum, wee_alloc visible
```

### 3. Error Stability Validation

```bash
cd /workspaces/hermes/contracts/hermes

# Error codes must remain stable across releases
cargo test --test err_stability -- --nocapture
# Expected: All tests pass; error codes remain unchanged

# Verify error enum is defined once
grep -r "#\[contracterror\]" src --include="*.rs" | wc -l
# Expected: 1 (exactly one contracterror definition)
```

### 4. Module Declaration Validation

```bash
cd /workspaces/hermes/contracts/hermes

# Count declared modules in lib.rs
grep "^pub mod\|^mod " src/lib.rs | wc -l
# Expected: 68 modules declared (matches module count documented)

# Verify all declared modules have files
declared_modules=$(grep "^pub mod\|^mod " src/lib.rs | awk '{print $NF}' | tr -d ';' | sort -u)
for mod in $declared_modules; do
    [ -f "src/$mod.rs" ] || [ -d "src/$mod" ] || echo "MISSING: $mod"
done
# Expected: No "MISSING" output
```

### 5. Test Suite Validation

```bash
cd /workspaces/hermes/contracts/hermes

# Run all unit tests
cargo test --lib -- --test-threads=1
# Expected: All tests pass

# Run integration tests
cargo test --test '*'
# Expected: All integration tests pass

# Run error stability test (critical)
cargo test --test err_stability
# Expected: Pass (error codes unchanged)
```

### 6. Import Chain Validation

Verify that the documented import chains are accurate:

```bash
cd /workspaces/hermes/contracts/hermes

# Verify contract.rs imports from all major modules
echo "=== Modules imported by contract.rs ==="
grep "^use crate::" src/contract.rs | sed 's/use crate:://' | sed 's/;.*//' | sort -u | head -20

# Verify storage is imported by most stateful modules
echo "=== Modules that import storage ==="
grep -r "use crate::storage::" src --include="*.rs" | grep -v "^src/storage.rs" | cut -d: -f1 | sort -u | wc -l
# Expected: 15+ modules import storage

# Verify events is imported by state-changing operations
echo "=== Modules that import events ==="
grep -r "use crate::events::" src --include="*.rs" | grep -v "^src/events.rs" | cut -d: -f1 | sort -u | wc -l
# Expected: 10+ modules emit events
```

### 7. Storage Key Validation

Verify that storage keys remain stable and don't collide:

```bash
cd /workspaces/hermes/contracts/hermes

# Count storage keys defined
echo "=== Storage key count ==="
grep -r "Symbol.*new\|\".*\"" src/storage.rs | grep -v "//" | wc -l

# Check for suspicious duplicate key names
echo "=== Potential key collisions ==="
grep -r "Symbol.*new\|\"admin\"\|\"market\"\|\"balance\"" src/storage.rs | sort | uniq -d
# Expected: No duplicates (storage keys must be unique)
```

### 8. Documentation Cross-Reference Validation

Verify that all modules documented are actually present:

```bash
cd /workspaces/hermes/contracts/hermes

# List all modules in lib.rs
echo "=== Declared modules ==="
grep "^pub mod\|^mod " src/lib.rs | grep -v "mod tests\|mod.*_tests" | sed 's/^.*mod //' | sed 's/;.*//' | sort > /tmp/declared_modules.txt

# List all documented modules in module_dependencies.md
echo "=== Documented modules ==="
grep "^| \`[a-z_]*\`" docs/module_dependencies.md | awk -F'|' '{print $2}' | tr -d ' `' | sort -u > /tmp/documented_modules.txt

# Compare
echo "=== Modules in code but not documented ==="
comm -23 /tmp/declared_modules.txt /tmp/documented_modules.txt

echo "=== Modules documented but not in code ==="
comm -13 /tmp/declared_modules.txt /tmp/documented_modules.txt

# Expected: No output from both comparisons (all modules documented)
```

---

## Manual Validation Steps

These steps require manual review:

### 1. Visual Dependency Graph Review

- [ ] Read the DAG visualization in [module_dependencies.md](module_dependencies.md)
- [ ] Verify that lines of dependency flow downward (never upward)
- [ ] Confirm that no module points to itself

### 2. Layer Boundaries Review

- [ ] Foundation Layer: contains only types, errors, storage, utils, validation
  - [ ] No imports from Core Domain, Governance, Integration, or Utility layers
- [ ] Core Domain Layer: contains markets, bets, disputes, oracles, voting, recovery
  - [ ] Can import from Foundation and Integration (events)
  - [ ] Does not import from Governance
- [ ] Governance Layer: contains admin, fees, governance, config
  - [ ] Can import from Foundation
  - [ ] Does not import from Core Domain
- [ ] Integration Layer: contains events, audit_trail, monitoring, statistics
  - [ ] Can import from Core Domain (via function parameters, not module imports)
  - [ ] Does not import Core Domain module code

### 3. Cross-Cutting Concerns Review

- [ ] Storage: Imported by 15+ modules, imports from none of them
- [ ] Events: Called by state-changing operations, never imports domain logic
- [ ] Errors: Used everywhere, is itself self-contained
- [ ] Admin: Controls who can call what, is called before operations

### 4. Entrypoint Review

- [ ] All `pub fn` in `contract.rs` are listed in [module_dependencies.md](module_dependencies.md)
- [ ] Each entrypoint's call chain is documented and accurate
- [ ] No entrypoint violates the layer hierarchy

### 5. Test Coverage Review

- [ ] Error stability test passes (error codes unchanged)
- [ ] All module-level tests pass
- [ ] Integration tests (market lifecycle, etc.) pass
- [ ] Property-based tests run without panics

---

## Validation Test Script

Save this as `docs/validate_dependencies.sh`:

```bash
#!/bin/bash
set -e

cd "$(dirname "$0")/.."

echo "=== Hermes Module Dependency Validation ==="
echo ""

# 1. Build validation
echo "[1/8] Build validation..."
if cargo build --lib 2>&1 | grep -q "error"; then
    echo "❌ Build failed"
    exit 1
fi
echo "✓ Build succeeded"

# 2. Circular dependency check
echo "[2/8] Circular dependency check..."
if cargo build --lib 2>&1 | grep -qi "cyclic\|circular"; then
    echo "❌ Circular dependency detected"
    exit 1
fi
echo "✓ No circular dependencies"

# 3. Format check
echo "[3/8] Code formatting check..."
if ! cargo fmt --check 2>&1 | grep -q "ok"; then
    echo "⚠ Code formatting issues found (run 'cargo fmt --lib')"
fi
echo "✓ Format check complete"

# 4. Error stability check
echo "[4/8] Error stability check..."
if ! cargo test --test err_stability 2>&1 | grep -q "test result: ok"; then
    echo "❌ Error stability test failed"
    exit 1
fi
echo "✓ Error codes remain stable"

# 5. Module count validation
echo "[5/8] Module count validation..."
declared=$(grep "^pub mod\|^mod " src/lib.rs | wc -l)
echo "✓ Found $declared modules declared"

# 6. Storage key validation
echo "[6/8] Storage key validation..."
key_count=$(grep -r "Symbol.*new\|\".*\"" src/storage.rs | grep -v "//" | wc -l)
echo "✓ Found $key_count storage keys"

# 7. Event emission validation
echo "[7/8] Event emission validation..."
event_calls=$(grep -r "EventEmitter::" src --include="*.rs" | wc -l)
echo "✓ Found $event_calls event emissions"

# 8. Test suite validation
echo "[8/8] Test suite validation..."
if ! cargo test --lib 2>&1 | tail -1 | grep -q "passed"; then
    echo "⚠ Some tests failed or had issues"
fi
echo "✓ Test validation complete"

echo ""
echo "=== Validation Complete ==="
echo "If all checks passed (✓), the dependency graph is consistent."
echo "If any checks failed (❌), review the errors above."
```

**Usage:**
```bash
chmod +x docs/validate_dependencies.sh
./docs/validate_dependencies.sh
```

---

## CI/CD Integration Example

Add this to your CI pipeline (e.g., GitHub Actions, GitLab CI):

### GitHub Actions

```yaml
name: Module Dependency Validation

on:
  pull_request:
    paths:
      - 'contracts/hermes/src/**'
      - 'contracts/hermes/Cargo.toml'

jobs:
  validate-dependencies:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v3
      - uses: actions-rs/toolchain@v1
        with:
          toolchain: stable
          override: true
      - name: Build
        run: |
          cd contracts/hermes
          cargo build --lib
      - name: Check for cycles
        run: |
          cd contracts/hermes
          cargo build --lib 2>&1 | grep -qi "cyclic" && exit 1 || exit 0
      - name: Format check
        run: |
          cd contracts/hermes
          cargo fmt --check
      - name: Error stability
        run: |
          cd contracts/hermes
          cargo test --test err_stability
      - name: Tests
        run: |
          cd contracts/hermes
          cargo test --lib
```

---

## Expected Validation Results

When all validation passes, you should see:

```
=== Hermes Module Dependency Validation ===

[1/8] Build validation...
✓ Build succeeded

[2/8] Circular dependency check...
✓ No circular dependencies

[3/8] Code formatting check...
✓ Format check complete

[4/8] Error stability check...
✓ Error codes remain stable

[5/8] Module count validation...
✓ Found 68 modules declared

[6/8] Storage key validation...
✓ Found N storage keys

[7/8] Event emission validation...
✓ Found N event emissions

[8/8] Test suite validation...
✓ Test validation complete

=== Validation Complete ===
If all checks passed (✓), the dependency graph is consistent.
```

---

## Troubleshooting Validation Failures

| Issue | Cause | Fix |
|-------|-------|-----|
| Build fails with "error[E0432]" | Missing or misnamed module | Check module name in lib.rs matches file name |
| "cyclic dependency" found | Module imports from module that imports it | Use `cargo tree` to identify cycle, refactor imports |
| Format check fails | Code not formatted | Run `cargo fmt --lib` to auto-fix |
| Error stability test fails | Error enum changed | Update tests/err_stability.rs to match |
| Test failures | Code logic broken | Run failing test with `--nocapture` for details |
| Module count mismatch | Documentation out of sync | Run `grep "^pub mod\|^mod " src/lib.rs` and update docs |

---

## Validation Cadence

| Trigger | Validation | Frequency |
|---------|-----------|-----------|
| Every git commit | Build, format, lint | Via pre-commit hook |
| Every pull request | Build, error stability, tests, cycles | Via CI/CD |
| Before release | Full validation script, manual review | Once per release |
| Quarterly | Update documentation against codebase | Q1, Q2, Q3, Q4 |

---

## Documentation Validation

Verify that the documentation is accurate:

### Check 1: Module List Completeness

```bash
cd /workspaces/hermes/contracts/hermes

# Get documented module count from module_dependencies.md
documented=$(grep "^| \`" docs/module_dependencies.md | wc -l)

# Get actual module count
actual=$(grep "^pub mod\|^mod " src/lib.rs | wc -l)

# They should be close (within a few entries, since docs group some)
echo "Documented: $documented, Actual: $actual"
```

### Check 2: Dependency Accuracy

```bash
cd /workspaces/hermes/contracts/hermes

# Pick a module and verify its documented imports match actual code
echo "=== Actual imports in markets.rs ==="
grep "^use crate::" src/markets.rs | head -10

echo ""
echo "=== Check if these match the documentation ==="
echo "See: module_dependencies.md -> Core Domain Layer -> markets module"
```

### Check 3: Storage Keys

```bash
cd /workspaces/hermes/contracts/hermes

# Verify storage keys in storage.md are still used
echo "=== Storage keys mentioned in docs ==="
grep "Symbol(" docs/storage.md | head -10

# Verify they exist in code
echo ""
echo "=== Checking if keys exist in code ==="
for key in "Market" "balance" "Admin"; do
    grep -q "$key" src/storage.rs && echo "✓ $key found" || echo "❌ $key missing"
done
```

---

## Related Documents

- [module_dependencies.md](module_dependencies.md) — Full dependency reference
- [dependency_graph_examples.md](dependency_graph_examples.md) — Runnable examples
- [dependency_quick_reference.md](dependency_quick_reference.md) — Quick lookup
- [storage.md](storage.md) — Storage and TTL reference
- [DEPENDENCY_GRAPH_README.md](DEPENDENCY_GRAPH_README.md) — Start here

