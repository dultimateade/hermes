# Fuzz Targets Quick Reference

## Run fuzz targets

Requires the nightly Rust toolchain and `cargo-fuzz`.

```bash
# Run every implemented target for 60 seconds each (about 12 minutes total).
make fuzz-all

# Run all targets belonging to one contract.
make fuzz-markets

# Run one target directly.
cargo +nightly fuzz run --fuzz-dir contracts/markets/fuzz place_bet -- -max_total_time=60
```

Each Make target runs its contract's targets sequentially with a 60-second
libFuzzer time limit. Per-contract targets are `fuzz-disputes`, `fuzz-fees`,
`fuzz-markets`, `fuzz-monitor`, `fuzz-oracles`, `fuzz-predictify-hybrid`, and
`fuzz-resolution`.

## Implemented targets

| Contract | Targets |
|----------|---------|
| disputes | `main` |
| fees | `main`, `collect_fees` |
| markets | `place_bet`, `claim_winnings` |
| monitor | `cap_sequence` |
| oracles | `main` |
| predictify-hybrid | `market_lifecycle`, `betting_payout`, `dispute_escalation`, `resolve` |
| resolution | `main` |
