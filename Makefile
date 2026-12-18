FUZZ_CONTRACTS := disputes fees markets monitor oracles predictify-hybrid resolution
FUZZ_TARGETS_disputes := main
FUZZ_TARGETS_fees := main collect_fees
FUZZ_TARGETS_markets := place_bet claim_winnings
FUZZ_TARGETS_monitor := cap_sequence
FUZZ_TARGETS_oracles := main
FUZZ_TARGETS_predictify-hybrid := market_lifecycle betting_payout dispute_escalation resolve
FUZZ_TARGETS_resolution := main

.PHONY: test deploy-testnet verify-contract-sync fuzz-all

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

fuzz-all: $(addprefix fuzz-,$(FUZZ_CONTRACTS))

define fuzz_contract
.PHONY: fuzz-$(1)
fuzz-$(1):
	@set -e; \
	for target in $(FUZZ_TARGETS_$(1)); do \
		cargo +nightly fuzz run --fuzz-dir "contracts/$(1)/fuzz" "$$$$target" -- -max_total_time=60; \
	done
endef

$(foreach contract,$(FUZZ_CONTRACTS),$(eval $(call fuzz_contract,$(contract))))