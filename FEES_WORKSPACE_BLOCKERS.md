# Fees Fuzz Target

The standalone fees contract and cargo-fuzz package are present:

- Contract crate: `contracts/fees`
- Fuzz package: `contracts/fees/fuzz`
- Fuzz target: `contracts/fees/fuzz/targets/fees.rs`

Run the target from the workspace with a nightly cargo-fuzz installation:

```sh
cargo +nightly fuzz run --fuzz-dir contracts/fees/fuzz fees
```