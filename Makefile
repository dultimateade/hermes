FUZZ_CONTRACTS := disputes fees markets monitor oracles predictify-hybrid resolution
FUZZ_TIMEOUT ?= 60s

.PHONY: test deploy-testnet verify-contract-sync fuzz-all $(addprefix fuzz-,$(FUZZ_CONTRACTS))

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

fuzz-disputes:
	@timeout "$(FUZZ_TIMEOUT)" cargo +nightly fuzz run --fuzz-dir contracts/disputes/fuzz main; status=$$?; [ "$$status" -eq 0 ] || [ "$$status" -eq 124 ]

fuzz-fees:
	@timeout "$(FUZZ_TIMEOUT)" cargo +nightly fuzz run --fuzz-dir contracts/fees/fuzz main; status=$$?; [ "$$status" -eq 0 ] || [ "$$status" -eq 124 ]
	@timeout "$(FUZZ_TIMEOUT)" cargo +nightly fuzz run --fuzz-dir contracts/fees/fuzz collect_fees; status=$$?; [ "$$status" -eq 0 ] || [ "$$status" -eq 124 ]

fuzz-markets:
	@timeout "$(FUZZ_TIMEOUT)" cargo +nightly fuzz run --fuzz-dir contracts/markets/fuzz place_bet; status=$$?; [ "$$status" -eq 0 ] || [ "$$status" -eq 124 ]
	@timeout "$(FUZZ_TIMEOUT)" cargo +nightly fuzz run --fuzz-dir contracts/markets/fuzz claim_winnings; status=$$?; [ "$$status" -eq 0 ] || [ "$$status" -eq 124 ]

fuzz-monitor:
	@timeout "$(FUZZ_TIMEOUT)" cargo +nightly fuzz run --fuzz-dir contracts/monitor/fuzz cap_sequence; status=$$?; [ "$$status" -eq 0 ] || [ "$$status" -eq 124 ]

fuzz-oracles:
	@timeout "$(FUZZ_TIMEOUT)" cargo +nightly fuzz run --fuzz-dir contracts/oracles/fuzz main; status=$$?; [ "$$status" -eq 0 ] || [ "$$status" -eq 124 ]

fuzz-predictify-hybrid:
	@timeout "$(FUZZ_TIMEOUT)" cargo +nightly fuzz run --fuzz-dir contracts/predictify-hybrid/fuzz market_lifecycle; status=$$?; [ "$$status" -eq 0 ] || [ "$$status" -eq 124 ]
	@timeout "$(FUZZ_TIMEOUT)" cargo +nightly fuzz run --fuzz-dir contracts/predictify-hybrid/fuzz betting_payout; status=$$?; [ "$$status" -eq 0 ] || [ "$$status" -eq 124 ]
	@timeout "$(FUZZ_TIMEOUT)" cargo +nightly fuzz run --fuzz-dir contracts/predictify-hybrid/fuzz dispute_escalation; status=$$?; [ "$$status" -eq 0 ] || [ "$$status" -eq 124 ]

fuzz-resolution:
	@timeout "$(FUZZ_TIMEOUT)" cargo +nightly fuzz run --fuzz-dir contracts/resolution/fuzz main; status=$$?; [ "$$status" -eq 0 ] || [ "$$status" -eq 124 ]