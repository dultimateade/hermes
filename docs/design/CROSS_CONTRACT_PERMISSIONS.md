# Cross-Contract Permission Model

## Scope

This document inventories the cross-contract invocations in the contract
sources and records the trust assumption and checks performed before each
invocation. It covers direct `Env::invoke_contract` and
`Env::try_invoke_contract` sites under `contracts/*/src`, along with the
unresolved markets-version helper reference; internal calls within a contract
are not cross-contract calls.

## Oracle registry

The registry stores oracle addresses in its `OracleList`. Adding and removing
entries requires the configured admin's authorization. Adding an oracle also
calls its `capabilities()` entrypoint and only registers it when the response
advertises `GET_PRICE`. Thus registered oracle contracts are trusted to return
their advertised behavior; the registry does not audit or pin their code.

| Caller entrypoint / helper | Remote entrypoint | Trust and checks before invocation |
|---|---|---|
| `add_oracle` | `capabilities()` | The registry admin must authorize the change. The call is fallible; the oracle is stored only if the response is valid and includes `GET_PRICE`. |
| `oracle_is_live` (used by `is_oracle_healthy` and `check_oracle_health`) | `is_live()` | The calling entrypoint first confirms the address is in `OracleList`. A missing/false response is treated as not live. The registry assumes the registered provider truthfully reports liveness. |
| `get_price` | `get_price(feed_id)` | The address must be in `OracleList`; a missing response becomes `OracleUnavailable`. The returned price is otherwise supplied by the trusted oracle. |
| `get_price_data` | `get_pdata(feed_id)` | The address must be in `OracleList`. Returned data is checked against the configured maximum age. If full data is absent, `get_price(feed_id)` is queried to distinguish stale/unavailable data; raw price is not accepted as fresh data here. |
| `is_oracle_healthy` | `get_pdata(feed_id)` | The address must be registered and report live. Data older than the configured maximum age is unhealthy; future publication times are not rejected by the current saturating-age calculation. |

`check_oracle_health` uses `get_price_data`, so its external calls and checks are
the same as the `get_price_data` row after the registered-address and liveness
checks.

## Resolution

The standard resolution path trusts the markets and oracle addresses configured
by its admin through `set_integrations`. That setter stores addresses but does
not itself verify their code or behavior. The tie-resolution path reads a
separate markets address and expected version from instance storage.

| Caller entrypoint | Remote entrypoint | Trust and checks before invocation |
|---|---|---|
| `resolve_market_with_oracles` | Oracle registry `list_oracles()` | The resolver must authorize the call. The supplied oracle must be present in the configured registry's returned list before resolution continues. |
| `resolve_market_with_ties` | Markets `version()` (via the `call_markets_version` reference) | The admin must authorize the call; outcomes must be non-empty and unique. The returned live version is compared with `ExpectedMarketsVersion` before `resolve_ties` is invoked. The helper reference has no implementation in the current workspace, so the exact failure handling and call mechanics are not documented here. |
| `resolve_market_with_ties` | Markets `resolve_ties(market_id, outcomes)` | Invoked only after the admin check, outcome checks, and markets-version comparison. The markets contract remains trusted to enforce its own state and authorization rules. |
| `resolve_with_oracle` | Markets `get_market_for_resolution(market_id)` | Uses the stored markets address. The response must exist; resolution checks resolved/cancelled state, creator identity, end time, and cooldown before committing. |
| `resolve_with_oracle` | Oracle `get_result(market_id)` | Uses a configured oracle address, or an oracle previously checked against the registry by `resolve_market_with_oracles`. The returned winner list must exist and pass range, uniqueness, and count validation. `resolve_market` relies on the configured oracle being trusted. |
| `resolve_with_oracle` | Markets `resolve_market_with_outcomes(resolver, market_id, winners)` | Invoked after market, resolver, time, cooldown, and oracle-result validation. Failure traps the transaction, rolling back the invocation. |

## Predictify hybrid oracle integration

`OracleRegistry` maintains an admin-managed allowlist. Its current behavior
allows any address when the list is empty; once populated, only listed
addresses pass the gate. The approved provider is trusted to supply price data.

| Caller method | Remote entrypoint | Trust and checks before invocation |
|---|---|---|
| `OracleClient::get_price_data` | `get_pdata(feed_id)` | `require_oracle_allowed` is checked first. If full price data is unavailable, the method falls back to `get_price`. It does not independently enforce a freshness threshold on the full response. |
| `OracleClient::get_price_data` | `get_price(feed_id)` | Uses the same allowlist check. A returned raw price is wrapped with the current ledger timestamp; if no price is returned, the method returns `OracleUnavailable`. |

## Trust boundaries and limitations

- Admin authorization protects registry membership and configured integration
  addresses; it does not prove that an external contract is safe.
- Oracle response validation is specific to each caller. In particular,
  Predictify hybrid's `OracleClient` does not apply the registry's stale-price
  checks.
- Soroban transaction atomicity rolls back earlier state changes when a later
  invoked contract traps, but it does not remove the need to validate external
  return values and authorization assumptions.
- The resolution source references `call_markets_version` but contains no
  definition for it in this workspace revision, and no setter for
  `ExpectedMarketsVersion` is present. Confirm that integration before relying
  on the version-check path.
