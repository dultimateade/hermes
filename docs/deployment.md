# Testnet Deployment

Deploy a contract from the repository root with the Stellar CLI and a configured
CLI identity:

```bash
stellar keys generate deployer
make deploy-testnet CONTRACT=markets SOURCE_ACCOUNT=deployer
```

The command builds the selected Cargo package for `wasm32v1-none`, verifies
that the expected WASM artifact exists, and deploys it to Stellar testnet. Use
`NETWORK` to select another configured network:

```bash
make deploy-testnet CONTRACT=fees SOURCE_ACCOUNT=deployer NETWORK=testnet
```

`CONTRACT` is the package name from the contract's `Cargo.toml`. Package names
containing dashes are supported. The deployer identity must be funded on the
selected network.

## Full deployment sequence

Deploying a contract with `make deploy-testnet` only uploads its WASM. The
modular prediction-market flow needs the contracts initialized and their
cross-contract addresses configured before resolution can run. Use the same
funded Stellar account as `SOURCE_ACCOUNT` and as the `admin` argument.

### Initialization parameters and dependencies

| Contract | Initialization / setup | Required addresses or parameters |
|---|---|---|
| `admin` | `initialize(admin: Address)` | Admin account |
| `oracles` | `initialize(admin: Address, max_staleness_seconds: u64)`, then `add_oracle(admin: Address, oracle: Address)` | Admin account, maximum accepted price age, and each oracle provider address |
| `markets` | `initialize(admin: Address)` | Admin account; no oracle address is accepted during initialization |
| `resolution` | `initialize(admin: Address)`, then `set_integrations(admin: Address, markets: Address, oracle: Address)` | Admin account, Markets contract address, and Oracles registry contract address |

Initialization requires authorization from the supplied admin account and
should be called once per contract. The `admin` parameter is a Stellar
**account** address, not the address of the Admin contract.

### Required order

1. **Admin** — deploy and initialize it first to establish the administration
   contract. Use its admin account as the signer and `admin` value in the
   following steps.
2. **Oracles** — deploy and initialize with the admin account and the maximum
   accepted price age in seconds. Register each external oracle provider with
   `add_oracle` before resolution is used.
3. **Markets** — deploy and initialize with the admin account. The current
   `Markets.initialize` signature accepts only `admin`; the oracle registry
   address is not passed to Markets. Market creation stores the resolution
   source as market metadata.
4. **Resolution** — deploy and initialize with the admin account. Then call
   `set_integrations` with the deployed Markets and Oracles registry addresses.
   Resolution uses Markets to read/update market state and the Oracles registry
   to retrieve registered oracle addresses and results.

The order ensures each referenced contract exists before Resolution is wired.
The address passed as `oracle` to `set_integrations` is the Oracles registry,
not an individual oracle provider.

### Example commands

Set the signing account address:

```bash
ADMIN_ADDRESS=$(stellar keys address deployer)
```

Deploy and initialize Admin:

```bash
make deploy-testnet CONTRACT=admin SOURCE_ACCOUNT=deployer
stellar contract invoke --id <ADMIN_CONTRACT_ID> --source-account deployer --network testnet \
  -- initialize --admin "$ADMIN_ADDRESS"
```

Deploy and initialize Oracles, then register an oracle provider that implements
the required price-feed capability:

```bash
make deploy-testnet CONTRACT=oracles SOURCE_ACCOUNT=deployer
stellar contract invoke --id <ORACLES_CONTRACT_ID> --source-account deployer --network testnet \
  -- initialize --admin "$ADMIN_ADDRESS" --max_staleness_seconds 3600
stellar contract invoke --id <ORACLES_CONTRACT_ID> --source-account deployer --network testnet \
  -- add_oracle --admin "$ADMIN_ADDRESS" --oracle <ORACLE_PROVIDER_CONTRACT_ID>
```

Deploy and initialize Markets, then Resolution and configure its integrations:

```bash
make deploy-testnet CONTRACT=markets SOURCE_ACCOUNT=deployer
stellar contract invoke --id <MARKETS_CONTRACT_ID> --source-account deployer --network testnet \
  -- initialize --admin "$ADMIN_ADDRESS"

make deploy-testnet CONTRACT=resolution SOURCE_ACCOUNT=deployer
stellar contract invoke --id <RESOLUTION_CONTRACT_ID> --source-account deployer --network testnet \
  -- initialize --admin "$ADMIN_ADDRESS"
stellar contract invoke --id <RESOLUTION_CONTRACT_ID> --source-account deployer --network testnet \
  -- set_integrations --admin "$ADMIN_ADDRESS" --markets <MARKETS_CONTRACT_ID> --oracle <ORACLES_CONTRACT_ID>
```

Other admin-managed contracts can be deployed and initialized independently.
`betting` is a library/event-surface crate, not a deployable contract.
`hermes` is a separate single-contract deployment option and is not
part of the modular sequence.

> The flags in the `invoke` examples mirror the on-chain parameter names. If
> your Stellar CLI version rejects underscores, use the kebab-case equivalent
> or confirm the exact spelling with `stellar contract invoke --help`.

## Verify staging and production

After deploying the same commit to both environments, compare the deployed
WASM binaries with:

```bash
make verify-contract-sync \
	CONTRACT=markets \
	STAGING_CONTRACT_ID=C... \
	PRODUCTION_CONTRACT_ID=C... \
	STAGING_NETWORK=testnet \
	PRODUCTION_NETWORK=mainnet
```

The command builds the selected package once, fetches both deployed WASMs with
the Stellar CLI, and fails if either SHA-256 hash differs from the local build.
It requires configured CLI network and identity settings for both networks.
