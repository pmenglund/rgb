.PHONY: verify
verify:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --locked --offline -- -D warnings
	sh -n tools/verify-reference.sh
	sh -n tools/test-reference-checks.sh
	sh tools/test-reference-checks.sh
	sh tools/verify-reference.sh

.PHONY: verify-target
verify-target:
	sh tools/verify-target.sh
