# Hermes

Hermes is a Soroban smart-contract platform for creating and operating
prediction markets on Stellar. It includes a modular contract suite and a
single-contract `hermes` implementation.

## Prediction market model

Creators publish a market with a question, end time, resolution source, and
outcomes. Users place bets on outcomes. After the market closes, the resolution
contract obtains an outcome from a registered oracle and records the result
through the markets contract. Markets then expose the resolved state for
downstream payout and analytics flows.

```text
Market creators and bettors
          |
          v
      Markets <-------------------- Resolution
          ^                           |     ^
          |                           |     |
          +--- market state updates --+     |
                                      |     |
                              Oracle registry
                                      ^
                                      |
                              Oracle providers

Admin account authorizes setup and administration of the contracts.
```

## Contracts and dependencies

The core modular resolution flow has this deployment and setup order:

1. **Admin** — establish the administration contract and choose the admin
   account used to authorize contract initialization and setup.
2. **Oracles** — initialize the registry and register each external oracle
   provider.
3. **Markets** — initialize the market contract with the admin account. Market
   creation records its resolution source; it does not take an oracle contract
   address at initialization.
4. **Resolution** — initialize with the admin account, then configure its
   integrations with the markets contract address and oracle-registry address.

Resolution depends on both Markets and Oracles. Markets does not require the
oracle address during initialization; the integration addresses are configured
on Resolution. See the [full deployment instructions](docs/deployment.md) for
parameters and CLI examples.

Other contracts provide supporting functionality: **allowlist**, **fees**,
**validators**, **monitor**, **reporting**, **disputes**, **analytics**, and
**auction**. The `betting` crate is a library/event surface rather than a
standalone deployable contract. `hermes` packages market, betting,
resolution, and related functionality into a single contract.

## Build

Install the pinned Rust toolchain from `rust-toolchain.toml` and the WASM target,
then build the workspace for WebAssembly:

```bash
rustup target add wasm32-unknown-unknown
cargo build --target wasm32-unknown-unknown
```

To build a single deployable contract:

```bash
cargo build -p markets --target wasm32-unknown-unknown
```

## Test

Run all workspace tests:

```bash
cargo test --workspace
```

Run one contract's tests:

```bash
cargo test -p markets
```

The continuous integration workflow also runs Clippy across workspace targets:

```bash
cargo clippy --workspace --all-targets -- -D warnings
```

## Contract documentation

Contract-specific documentation and error references:

| Contract | Documentation |
| --- | --- |
| `admin` | [Contract guide](contracts/admin/README.md), [error reference](docs/errors/admin.md) |
| `allowlist` | [Contract guide](contracts/allowlist/README.md), [error reference](docs/errors/allowlist.md) |
| `analytics` | [Error reference](docs/errors/analytics.md) |
| `auction` | [Contract guide](contracts/auction/README.md), [error reference](docs/errors/auction.md) |
| `betting` | [Error reference](docs/errors/betting.md) |
| `disputes` | [Error reference](docs/errors/disputes.md) |
| `fees` | [Error reference](docs/errors/fees.md) |
| `markets` | [Error reference](docs/errors/markets.md) |
| `migrate` | [Error reference](docs/errors/migrate.md) |
| `monitor` | [Error reference](docs/errors/monitor.md) |
| `oracles` | [Error reference](docs/errors/oracles.md) |
| `hermes` | [Error reference](docs/errors/hermes.md) |
| `reporting` | [Error reference](docs/errors/reporting.md) |
| `resolution` | [Error reference](docs/errors/resolution.md) |
| `validators` | [Error reference](docs/errors/validators.md) |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for the contract checklist, development
workflow, and pull request requirements.
