# Assurance export release fixtures

The two historical payloads were emitted by earlier tagged quire-cli releases
(0.32.0 and 0.33.0) against their locked quire-rs engines, using the same
fictional assurance fixture corpus and module. Both carry the earlier
`assurance-v1` shape, with source premise, schema digests and locator digests.

The historical output was regenerated with each tagged CLI binary and compared
byte-for-byte with that release's checked-in `tests/fixtures/assurance/v1.json`.
Both releases produce identical bytes for this fixture. The 0.52.0 and 0.52.1
tags share the [same checked-in payload](quire-cli-0.52.x-quire-rs-0.62.2.json).

The compatibility test checks record identities in the released fixtures.
It verifies that the engine accepts the 0.52.x payload and refuses the 0.32.0
and 0.33.0 shapes before returning a typed export. The process test compares
the current CLI output with [the current golden](../v1.json).
