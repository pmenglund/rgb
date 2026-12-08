.PHONY: verify
verify: verify-vm
	cargo fmt --all --check
	cargo test --workspace --locked --offline
	cargo clippy --workspace --all-targets --locked --offline -- -D warnings
	sh -n tools/verify-reference.sh
	sh -n tools/verify-oracle.sh
	jq -e . compatibility/trace-v1.schema.json reference/oracle/builds.json compatibility/fixtures/*.json >/dev/null
	sh -n tools/test-reference-checks.sh
	sh tools/test-reference-checks.sh
	sh tools/verify-reference.sh

.PHONY: verify-target
verify-target:
	sh tools/verify-target.sh

.PHONY: verify-oracle
verify-oracle:
	sh tools/verify-oracle.sh

.PHONY: verify-vm
verify-vm:
	cargo build -p rgb-host --bin rgb-trace --locked --offline
	python3 tools/test-vm-traces.py "$${CARGO_TARGET_DIR:-target}/debug/rgb-trace"

.PHONY: verify-generated
verify-generated:
	sh tools/verify-generated.sh

.PHONY: verify-benchmark
verify-benchmark:
	sh tools/verify-benchmark.sh

.PHONY: verify-input
verify-input:
	sh tools/verify-input.sh

.PHONY: verify-target-vm
verify-target-vm:
	sh tools/verify-target-vm.sh

.PHONY: demo
demo:
	sh tools/build-demo.sh

.PHONY: verify-demo
verify-demo:
	sh tools/verify-demo.sh

.PHONY: verify-viability
verify-viability:
	sh tools/verify-viability.sh

.PHONY: verify-pilot
verify-pilot:
	sh tools/verify-pilot.sh

.PHONY: verify-profile
verify-profile:
	sh tools/verify-vm-profile.sh
