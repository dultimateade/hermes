# Fuzz Targets Quick Reference

## Run the fuzz suite

Run every registered fuzz target for 60 seconds each, sequentially:

```bash
make fuzz-all
```

Run all fuzz targets for one contract:

```bash
make fuzz-disputes
make fuzz-fees
make fuzz-markets
make fuzz-monitor
make fuzz-oracles
make fuzz-hermes
make fuzz-resolution
make fuzz-validators
```

These targets require `cargo-fuzz` and the nightly Rust toolchain. Each run
uses `-max_total_time=60`.

## Registered targets

| Contract | Target | Source |
|----------|--------|--------|
| disputes | `main` | `contracts/disputes/fuzz/targets/main.rs` |
| fees | `main` | `contracts/fees/fuzz/targets/main.rs` |
| fees | `collect_fees` | `contracts/fees/fuzz/targets/collect_fees.rs` |
| markets | `place_bet` | `contracts/markets/fuzz/targets/place_bet.rs` |
| markets | `claim_winnings` | `contracts/markets/fuzz/targets/claim_winnings.rs` |
| monitor | `cap_sequence` | `contracts/monitor/fuzz/targets/cap_sequence.rs` |
| oracles | `main` | `contracts/oracles/fuzz/targets/main.rs` |
| hermes | `market_lifecycle` | `contracts/hermes/fuzz/targets/market_lifecycle.rs` |
| hermes | `betting_payout` | `contracts/hermes/fuzz/targets/betting_payout.rs` |
| hermes | `dispute_escalation` | `contracts/hermes/fuzz/targets/dispute_escalation.rs` |
| resolution | `main` | `contracts/resolution/fuzz/targets/main.rs` |
| validators | `registration_rotation` | `contracts/validators/fuzz/targets/registration_rotation.rs` |

`contracts/hermes/fuzz/targets/resolve.rs` is a placeholder without
a `fuzz_target!` entry point and is therefore not registered as a runnable
target.
