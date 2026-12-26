# =============================================================================
# quire-cli Makefile
# =============================================================================

CARGO ?= cargo
QUOIN ?= quoin

.PHONY: help
help:
	@echo "Available targets:"
	@echo "  make fmt              - Format with rustfmt"
	@echo "  make fmt-check        - Verify formatting (part of make ci)"
	@echo "  make lint             - Clippy with -D warnings"
	@echo "  make test             - cargo test"
	@echo "  make test-export-real - Export tests that need real pandoc, typst, bwrap, mmdr, strace, unzip, pdftotext, pdfimages"
	@echo "  make release-report KNOWN_DEFECTS=<file> - write releases/<version>/release-report.md"
	@echo "  make docs             - strict workspace rustdoc"
	@echo "  make spec             - Validate changed assurance specs and traceability"
	@echo "  make build            - Release build"
	@echo "  make clean            - cargo clean"
	@echo "  make deny             - cargo deny check (advisories, bans, licenses, sources)"
	@echo "  make audit-unsafe     - Enforce // SAFETY: comments on unsafe blocks"
	@echo "  make dist-test        - Test the release tooling (verify-binary)"
	@echo "  make bench            - Latency budget (spec.md §9.1): p95 of a quire invocation ≤ 50 ms (needs hyperfine)"
	@echo "  make ci               - All local gates, including specification traceability"

# =============================================================================
# Format / Lint / Test
# =============================================================================

.PHONY: fmt
fmt:
	$(CARGO) fmt --all

.PHONY: fmt-check
fmt-check:
	$(CARGO) fmt --all -- --check

.PHONY: lint
lint:
	$(CARGO) clippy --workspace --locked --all-targets --all-features -- -D warnings

.PHONY: test
test:
	$(CARGO) test --workspace --locked --all-targets --all-features \
		-- --skip real_exports_give_equal_text_and_structure_across_directories_and_zones \
		--skip real_pdf_scales_a_wide_diagram_to_the_text_area_and_keeps_a_narrow_one \
		--skip real_mmdr_completes_without_opening_network_sockets_for_each_guaranteed_type

# Real-converter export tests (FR-031-AC-1, FR-032-AC-7, FR-034, FR-035, FR-036).
# The host-independence oracle uses bubblewrap UTS namespaces.
# Runs focused active live-tool tests and ignored live-tool tests,
# recording SUITE-004 outcomes including unavailable-tool errors.
.PHONY: test-export-real
test-export-real:
	QUOIN="$(QUOIN)" $(CARGO) run --locked -p quire-qualify -- real-tools

# The report the release owner prepares at a release candidate (FR-022-AC-6).
.PHONY: release-report
release-report:
	$(CARGO) run --locked -p quire-qualify -- release-report --known-defects "$(KNOWN_DEFECTS)"

# Rehearse `quire selftest` of this source in a container with no network, then
# with a seeded fault that it must report (FR-047-AC-16). Needs Docker.
.PHONY: verify-selftest-container
verify-selftest-container:
	$(CARGO) run --locked -j 4 -p quire-qualify -- selftest-container

.PHONY: docs
docs:
	RUSTDOCFLAGS="-D warnings" $(CARGO) doc --workspace --locked --no-deps --all-features

.PHONY: build
build:
	$(CARGO) build --locked --release

.PHONY: clean
clean:
	$(CARGO) clean

# =============================================================================
# Supply chain & safety
# =============================================================================

.PHONY: deny
deny:
	$(CARGO) deny --locked check

.PHONY: cargo-audit
cargo-audit:
	$(CARGO) audit

.PHONY: dist-test
dist-test:
	$(CARGO) test --locked -p quire-dist

# The `ix` module release tool has its own workspace and lock (NFR-004).
.PHONY: module-test
module-test:
	$(CARGO) fmt --manifest-path tools/ix-module-release/Cargo.toml --check
	$(CARGO) clippy --locked --manifest-path tools/ix-module-release/Cargo.toml --all-targets -- -D warnings
	$(CARGO) test --locked --manifest-path tools/ix-module-release/Cargo.toml

.PHONY: audit-unsafe
audit-unsafe:
	$(CARGO) run --locked -p quire-qualify -- unsafe-comments

# =============================================================================
# Specification and traceability
# =============================================================================

ASSURANCE_SPEC_DOCS := \
	spec/validation/IU-001-intended-use.md \
	spec/validation/FRR-001-high-process-risk.md \
	spec/validation/FRR-002-not-high-process-risk.md \
	spec/functional/FR-020-assurance-export-subcommand.md \
	spec/stakeholder/StR-004-thin-boundary-over-quire-rs.md \
	spec/usecase/US-006-export-assurance-facts.md \
	reviews/SR-009-assurance-export-spec-review.md \
	reviews/SR-010-assurance-export-code-review.md \
	reviews/SR-011-assurance-export-gap-analysis.md \
	reviews/SR-012-assurance-export-independent-code-review.md \
	reviews/SR-013-assurance-export-independent-gap-analysis.md \
	reviews/SR-014-assurance-export-review-remediation.md \
	reviews/SR-015-assurance-export-remediation-gap-analysis.md

.PHONY: spec
spec:
	$(CARGO) run --locked -- validate --scope . $(ASSURANCE_SPEC_DOCS) --summary
	$(CARGO) run --locked -- validate --scope . --okf --severity trace:feature-without-risk-rating=error
	$(CARGO) run --locked -- coverage --scope . --json > /tmp/quire-cli-assurance-coverage.json
	$(CARGO) run --locked -p quire-qualify -- assurance-traceability /tmp/quire-cli-assurance-coverage.json

# =============================================================================
# Composite
# =============================================================================

.PHONY: audit-thin-boundary
audit-thin-boundary:
	$(CARGO) run --locked -p quire-qualify -- thin-boundary

.PHONY: deny-bans
deny-bans:
	$(CARGO) deny --locked check bans

# =============================================================================
# Latency budget (spec.md §9.1)
# =============================================================================
# p95 wall-clock of a representative `quire` invocation (validate a conformant
# ISO doc against the bundled module) must stay within the 50 ms budget. Uses
# hyperfine to measure the real release binary end-to-end (process spawn + module
# load + parse + validate), then gates on the computed p95.

BENCH_P95_MS ?= 50

.PHONY: bench
bench:
	$(CARGO) build --locked --release
	hyperfine --shell=none --warmup 5 --runs 50 --export-json /tmp/quire-cli-bench.json \
		'$(CURDIR)/target/release/quire validate $(CURDIR)/tests/fixtures/validate-mod/docs/valid-fr.md --module $(CURDIR)/tests/fixtures/validate-mod'
	$(CARGO) run --locked -p quire-qualify -- bench-p95 /tmp/quire-cli-bench.json $(BENCH_P95_MS)

# =============================================================================
# Composite
# =============================================================================

.PHONY: ci
ci: fmt-check lint test docs dist-test module-test deny cargo-audit audit-unsafe audit-thin-boundary spec
