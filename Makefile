CARGO ?= cargo
CARGO_MANIFESTS := $(sort $(wildcard contracts/*/Cargo.toml contracts/*/fuzz/Cargo.toml))

.PHONY: test fuzz-all fuzz-disputes fuzz-fees fuzz-markets fuzz-monitor fuzz-oracles fuzz-hermes fuzz-resolution fuzz-validators
test:
	cargo test --workspace

deploy-testnet:
	@test -n "$(CONTRACT)" || (echo "CONTRACT is required, e.g. make deploy-testnet CONTRACT=markets SOURCE_ACCOUNT=deployer" >&2; exit 2)
	@test -n "$(SOURCE_ACCOUNT)" || (echo "SOURCE_ACCOUNT is required, e.g. make deploy-testnet CONTRACT=markets SOURCE_ACCOUNT=deployer" >&2; exit 2)
	CONTRACT="$(CONTRACT)" SOURCE_ACCOUNT="$(SOURCE_ACCOUNT)" NETWORK="$(or $(NETWORK),testnet)" ./scripts/deploy_testnet.sh

verify-contract-sync:
	@test -n "$(CONTRACT)" || (echo "CONTRACT is required, e.g. make verify-contract-sync CONTRACT=markets STAGING_CONTRACT_ID=C... PRODUCTION_CONTRACT_ID=C..." >&2; exit 2)
	@test -n "$(STAGING_CONTRACT_ID)" || (echo "STAGING_CONTRACT_ID is required" >&2; exit 2)
	@test -n "$(PRODUCTION_CONTRACT_ID)" || (echo "PRODUCTION_CONTRACT_ID is required" >&2; exit 2)
	CONTRACT="$(CONTRACT)" STAGING_CONTRACT_ID="$(STAGING_CONTRACT_ID)" PRODUCTION_CONTRACT_ID="$(PRODUCTION_CONTRACT_ID)" STAGING_NETWORK="$(or $(STAGING_NETWORK),testnet)" PRODUCTION_NETWORK="$(or $(PRODUCTION_NETWORK),mainnet)" ./scripts/verify_contract_sync.sh

fuzz-all:
	$(MAKE) --no-print-directory fuzz-disputes && \
	$(MAKE) --no-print-directory fuzz-fees && \
	$(MAKE) --no-print-directory fuzz-markets && \
	$(MAKE) --no-print-directory fuzz-monitor && \
	$(MAKE) --no-print-directory fuzz-oracles && \
	$(MAKE) --no-print-directory fuzz-hermes && \
	$(MAKE) --no-print-directory fuzz-resolution && \
	$(MAKE) --no-print-directory fuzz-validators

fuzz-disputes:
	cargo +nightly fuzz run --fuzz-dir contracts/disputes/fuzz main -- -max_total_time=60

fuzz-fees:
	cargo +nightly fuzz run --fuzz-dir contracts/fees/fuzz main -- -max_total_time=60
	cargo +nightly fuzz run --fuzz-dir contracts/fees/fuzz collect_fees -- -max_total_time=60

fuzz-markets:
	cargo +nightly fuzz run --fuzz-dir contracts/markets/fuzz place_bet -- -max_total_time=60
	cargo +nightly fuzz run --fuzz-dir contracts/markets/fuzz claim_winnings -- -max_total_time=60

fuzz-monitor:
	cargo +nightly fuzz run --fuzz-dir contracts/monitor/fuzz cap_sequence -- -max_total_time=60

fuzz-oracles:
	cargo +nightly fuzz run --fuzz-dir contracts/oracles/fuzz main -- -max_total_time=60

fuzz-hermes:
	cargo +nightly fuzz run --fuzz-dir contracts/hermes/fuzz market_lifecycle -- -max_total_time=60
	cargo +nightly fuzz run --fuzz-dir contracts/hermes/fuzz betting_payout -- -max_total_time=60
	cargo +nightly fuzz run --fuzz-dir contracts/hermes/fuzz dispute_escalation -- -max_total_time=60

fuzz-resolution:
	cargo +nightly fuzz run --fuzz-dir contracts/resolution/fuzz main -- -max_total_time=60

fuzz-validators:
	cargo +nightly fuzz run --fuzz-dir contracts/validators/fuzz registration_rotation -- -max_total_time=60
