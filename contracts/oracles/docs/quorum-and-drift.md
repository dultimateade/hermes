# Oracle Quorum and Price Drift

The `oracles` contract is a registry and query proxy: its `get_price` and
`get_price_data` entrypoints query one registered oracle at a time. It does not
calculate quorum or compare prices. Those rules are applied by
`hermes`'s `OracleResolutionManager::resolve_with_median`.

## Source quorum

The median resolver queries Pyth, Reflector, and Band for the market's feed.
A quote is initially eligible only if the fetch succeeds and its price is
positive. `MedianOracleConfig::min_sources` is a minimum **count**, not a
percentage of all configured sources. The resolver requires at least that
many eligible quotes both before and after outlier filtering; otherwise it
returns `Error::OracleNoConsensus`. A failed fetch or non-positive price does
not count toward quorum. Since exactly three providers are queried, choose a
value from `1` through `3` for a usable configuration. The current
`set_median_config` implementation stores the supplied value without
validating this range.

## Drift filter

The resolver sorts the initially eligible prices and calculates their simple
median `m`: the middle price for an odd count, or the integer average of the
two middle prices for an even count. For each eligible quote with price `p`,
its drift in basis points is calculated using integer division:

```text
drift_bps = floor(|p - m| × 10,000 / m)
```

One basis point is 0.01%. The quote is excluded only when
`drift_bps > max_deviation_bps`; a quote exactly on the configured limit
remains eligible. The resolver then checks the minimum source count again.
If fewer than `min_sources` remain, resolution fails with
`Error::OracleNoConsensus`.

For example, with initial prices `100`, `101`, and `105`, the simple median
is `101`. The `105` quote has a drift of
`floor((105 - 101) × 10,000 / 101) = 396` bps. A limit of `396` keeps it;
a limit of `395` excludes it. The comparison uses the unweighted median of
the initial eligible quotes, not the eventual weighted median.

## Final weighted median

After filtering, each remaining quote's weight is derived from its absolute
confidence interval `c` (in the same base units as its price `p`):

```text
weight_bps = floor(p × 10,000 / (p + c))   when c > 0
weight_bps = 10,000                        when c is present and c <= 0
weight_bps = 5,000                         when confidence is absent
```

The resolver sorts the remaining quotes by price and returns the first price
whose cumulative weight is at least `ceil(total_weight / 2)`. Thus, smaller
reported confidence intervals generally give a quote more influence, while a
missing interval receives a fixed half-weight.

## Reproduce the drift example

This Python command calculates the example and verifies the inclusive boundary:

```sh
python3 -c 'prices=[100,101,105]; m=sorted(prices)[1]; drift=(abs(105-m)*10_000)//m; assert drift == 396 and drift <= 396 and drift > 395; print(f"median={m}, drift={drift} bps")'
```

To run the relevant contract tests from the workspace root:

```sh
cargo test -p hermes --lib resolve_with_median_bumps_market_ttl
```

The test command exercises the median resolver entrypoint's existing test;
the Python command above reproduces the documented drift arithmetic directly.
