# Cross-Contract Permission Model

This document records the production cross-contract calls in the workspace,
the trust each call places in its target, and the checks performed by the
calling contract. It covers explicit Soroban invocations and calls through the
Soroban token client; calls between Rust modules inside one contract are not
cross-contract calls.

## Trust boundaries

- An address configured by an administrator selects the code that will run at
  that contract address. Storing an address does not verify its implementation.
- `require_auth` enforces Soroban authorization for the supplied address. It
  does not establish that a separately configured contract is trustworthy.
- A cross-contract invocation that traps rolls back the transaction. An
  invocation returning an optional value still needs the caller to validate
  that value before using it.

## Call inventory

| Caller and operation | Target and trust assumed | Checks before or after the call |
|---|---|---|
| `oracles::add_oracle`, `oracles::remove_oracle` | The administrator-selected oracle contract and registry. | The supplied `admin` address must authorize the call. The current implementation does not compare it with the admin saved by `initialize`, so any address able to authorize itself can add or remove entries. `add_oracle` also requires the target's `capabilities()` call to succeed and include `GET_PRICE`; otherwise registration is rejected as unavailable. |
| `oracles::get_price`, `get_price_data`, `is_oracle_healthy`, `check_oracle_health` | A registered oracle contract implements the expected price, liveness, and price-data entrypoints. | The requested address must be in the stored oracle list. Health checks treat a non-live oracle or missing price data as unhealthy. Full price data is checked against the configured maximum age; raw-price-only fallback is not accepted as fresh data by `get_price_data`. `get_price` itself returns the raw optional price without a freshness check. |
| `resolution::resolve_market_with_oracles` | The configured registry returns the authoritative list of accepted oracle addresses. | The resolver must authorize the call and the selected oracle must appear in `list_oracles()`. |
| `resolution::resolve_market` | The oracle address stored by the administrator in `set_integrations`. | The resolver must authorize the call and match the market creator. Unlike `resolve_market_with_oracles`, this path does not check the oracle against the registry. Resolution also checks market existence/state, end time, and cooldown before using the oracle result. |
| `resolution::resolve_with_oracle` | The configured Markets contract provides truthful market metadata; the selected oracle provides the correct result. | The market is checked for existence, unresolved/uncancelled state, creator authorization, end time, and resolver cooldown. The oracle result must exist and contain non-empty, unique, in-range winning outcomes before a state update is attempted. |
| `resolution::resolve_with_oracle` | The configured Markets contract accepts `resolve_market_with_outcomes` and applies the result correctly. | The result has passed the checks above. A trap in the Markets call aborts the transaction, including the Resolution contract's subsequent state changes. |
| `resolution::resolve_market_with_ties` | The configured Markets contract implements the expected version and `resolve_ties` entrypoints. | The caller must be the stored administrator and authorize the call; outcomes must be non-empty and unique. The live Markets version must match the version recorded during configuration. |
| `predictify-hybrid::OracleClient::get_price_data` | The configured oracle address implements `get_pdata` and, optionally, `get_price`. | The address is checked against the oracle allowlist before invocation. An empty allowlist permits any address. A missing `get_pdata` value falls back to `get_price`; the resolution flow validates returned data for positive price and a one-hour age limit using `OracleValidationConfigManager`. |
| `markets` and `predictify-hybrid` token flows | A configured asset address implements the Soroban token interface and enforces token-level balances, allowances, and authorization. | Markets' token address is administrator-configured. Deposits require user authorization and a positive amount; payouts/refunds validate market and claim/refund state before transfer, marking the claim/refund before the external call. Predictify-hybrid token mutation helpers require owner or spender authorization; their callers are responsible for asset/configuration validation. `transfer_from` additionally relies on the token contract's allowance check. |

Token interface calls are made from `contracts/markets/src/lib.rs` and from
Predictify-Hybrid's market, voting, dispute, and shared token modules. The shared
wrappers in `contracts/predictify-hybrid/src/tokens.rs` also expose
`transfer`, `approve`, `transfer_from`, `balance`, and `allowance`.

## Permission gaps to keep in view

- The Oracles registry stores an admin during initialization, but
  `add_oracle` and `remove_oracle` only require authorization from the supplied
  address; they do not compare that address with the stored admin.
- `submit_market_result` requires authorization from its supplied oracle
  address but does not check that the address is registered.
- Resolution's administrator-configured integration addresses are stored
  without code or interface validation. The tie-resolution path checks the
  Markets version, while the normal `resolve_market` path does not check the
  configured oracle against the registry.

## Operational implications

1. Treat administrator-controlled integration and token addresses as trust
   decisions. Verify deployed code and configuration before changing them.
2. Prefer the registry-checked resolution entrypoint when the selected oracle
   must be constrained to the registry. The directly configured resolution
   entrypoint intentionally accepts its stored oracle without that extra check.
3. Keep oracle allowlists populated where oracle addresses must be restricted;
   the current empty-list behavior is permissive.
4. Preserve checks-effects-interactions ordering around token transfers so a
   token hook cannot repeat a claim or refund.

This inventory describes checks in the current call paths; it is not a claim
that a trusted target's implementation or off-chain administration is secure.
