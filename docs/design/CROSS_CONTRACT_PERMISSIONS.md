# Cross-Contract Permission Model

This document maps production cross-contract calls in the workspace, the trust
assumptions they make, and the checks performed before invocation. Test-only
client calls are excluded. Soroban rolls back the invoking transaction if a
non-optional contract call traps; a successful call still relies on the
destination implementing the expected interface correctly.

## Call map

| Caller | Destination and operation | Trust assumed | Checks before invocation |
|--------|---------------------------|---------------|--------------------------|
| `markets` | Configured token contract: `transfer` for deposits, refunds, and payouts | `TokenAddress` is a compatible, trusted Stellar Asset Contract (SAC). Its address is selected by an initialized admin; the contract does not verify its code or token identity. | Deposits require user auth, a positive amount, and checked balance arithmetic. Refunds require an authenticated claimant, a cancelled market, an existing bet, and no prior refund. Payouts require an authenticated claimant and a valid unclaimed bet; the claimed marker is written before the external transfer to prevent re-entrant double claims. |
| `predictify-hybrid` | Stored `TokenID`: `decimals`, `transfer`, and `balance` through `MarketUtils` and the betting/resolution paths. The private token helper module also defines `transfer`, `approve`, `transfer_from`, `balance`, and `allowance` calls. | `TokenID` and `Asset.contract` are trusted configuration; the token clients do not verify contract code or identity. `get_token_client` checks only that `TokenID` exists. | Entrypoints apply their own auth, market, and amount checks. `re_verify_token` requires primary-admin authorization and compares on-chain decimals with the declared value. In the private helper API, `transfer`/`approve` require source auth and `transfer_from` requires spender auth; read calls have no caller-auth check. The helpers do not themselves enforce the asset allowlist. |
| `predictify-hybrid` | Stored token contract: `transfer` for dispute stakes and refunds | The address in `TokenStorage` is trusted configuration; these call sites do not check a code hash or token identity. | Voting requires user auth and a positive stake. Refund calls occur after admin/market-resolution validation and a computed oracle overturn. |
| `predictify-hybrid` | Configured oracle adapter: `get_pdata`, with `get_price` fallback | The adapter is expected to implement the Reflector-style interface and return meaningful price data. | `OracleClient::get_price_data` checks the oracle allowlist before either call. The factory rejects unsupported providers. This helper does not itself enforce price freshness or positivity; higher-level callers must apply any required policy. |
| `oracles` | Registered oracle adapter: `capabilities` during registration | The admin-selected address is expected to implement the oracle capability interface. | `add_oracle` requires admin auth and accepts the address only if the call succeeds and its bitmap includes `GET_PRICE`. A failed or malformed capability call returns `OracleUnavailable`. |
| `oracles` | Registered oracle adapter: `get_price`, `get_pdata`, and `is_live` | Each registered adapter is trusted to supply price/live data conforming to the expected interface. | Price and health methods verify registry membership first. `get_price_data` enforces configured maximum staleness for full data and does not accept a raw-price-only fallback as fresh data. Health checks require liveness; `check_oracle_health` also rejects non-positive prices. |
| `resolution` | Configured markets contract: `version`, `get_market_for_resolution`, `resolve_ties`, and `resolve_market_with_outcomes` | The admin-configured address is expected to be the intended Markets contract. The version check detects unexpected interface/version changes, not malicious behavior by a same-version contract. | Integration addresses are set by the authenticated admin. Tie resolution checks admin auth, initialization, valid non-empty unique outcomes, and the live version against the recorded version. Oracle resolution verifies market existence/state, creator identity, end time, cooldown, and winner bounds before committing through Markets. |
| `resolution` | Configured oracle registry/result contract: `list_oracles` and `get_result` | The admin-configured address is trusted to report registered oracle addresses and results. | `resolve_market_with_oracles` checks the supplied oracle is in `list_oracles`. The standard resolution path uses the configured oracle directly. Returned winners are checked for non-empty, unique, in-range values before the market update. |

## Configuration and trust boundaries

- Admin authorization protects the integration and token-address configuration
  described above. A compromised admin can still point a caller at a malicious
  contract.
- Registry membership and provider capability checks constrain oracle adapter
  selection, but do not prove the adapter's implementation is honest.
- A contract version check is an interface-integrity guard, not a code-hash
  attestation.
- Token addresses are treated as trusted configuration. Where an asset registry
  is available, callers should use its validation before invoking the token
  helpers; the helper methods are not a substitute for that validation.
- Cross-contract failures that are not explicitly handled propagate as a
  transaction failure. `oracles.add_oracle` is the notable optional probe: it
  converts capability-call failure into `OracleUnavailable`.

## Maintenance

When adding a production `invoke_contract` call or generated client call, update
the call map with the destination, the trusted configuration source, and the
validation/authentication performed before the invocation.
