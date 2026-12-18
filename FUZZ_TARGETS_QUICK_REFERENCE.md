# Fuzz Targets Quick Reference

## Run from the repository root

Run every registered fuzz target for up to 60 seconds:

```bash
make fuzz-all
```

Run all registered targets for one contract:

```bash
make fuzz-disputes
make fuzz-fees
make fuzz-markets
make fuzz-monitor
make fuzz-oracles
make fuzz-predictify-hybrid
make fuzz-resolution
```

Each invocation uses `cargo +nightly fuzz` and is limited to 60 seconds by
default. Set `FUZZ_TIMEOUT` to override the duration, for example
`make fuzz-all FUZZ_TIMEOUT=10s`. A target that reaches its time limit is
considered a successful bounded run; other non-zero exits still fail the make
target.

## Registered targets

| Contract | Targets |
|----------|---------|
| disputes | `main` |
| fees | `main`, `collect_fees` |
| markets | `place_bet`, `claim_winnings` |
| monitor | `cap_sequence` |
| oracles | `main` |
| predictify-hybrid | `market_lifecycle`, `betting_payout`, `dispute_escalation` |
| resolution | `main` |

These are the executable targets registered in each `contracts/<contract>/fuzz/Cargo.toml`.
`contracts/predictify-hybrid/fuzz/targets/resolve.rs` documents a proptest
implementation but does not contain a cargo-fuzz target and is not included.

## Prerequisites

- Rust nightly toolchain
- `cargo-fuzz` (`cargo install cargo-fuzz`)
- GNU `timeout`

Additional target-specific descriptions for markets and fees are in
[`FUZZ_TARGETS_IMPLEMENTATION.md`](./FUZZ_TARGETS_IMPLEMENTATION.md).
