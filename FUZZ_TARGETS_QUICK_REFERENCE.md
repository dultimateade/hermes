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
make fuzz-predictify-hybrid
make fuzz-resolution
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
| predictify-hybrid | `market_lifecycle` | `contracts/predictify-hybrid/fuzz/targets/market_lifecycle.rs` |
| predictify-hybrid | `betting_payout` | `contracts/predictify-hybrid/fuzz/targets/betting_payout.rs` |
| predictify-hybrid | `dispute_escalation` | `contracts/predictify-hybrid/fuzz/targets/dispute_escalation.rs` |
| resolution | `main` | `contracts/resolution/fuzz/targets/main.rs` |

`contracts/predictify-hybrid/fuzz/targets/resolve.rs` is a placeholder without
a `fuzz_target!` entry point and is therefore not registered as a runnable
target.
