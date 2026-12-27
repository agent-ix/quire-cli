# ix-module-release

Non-published release tool that ships a released CLI as an `ix` module. Quire,
Quoin and other Agent IX tools use it. `ix-authoring` of `ix-cli` writes the
package, its digest and the index, so `ix` and the releases share one format.

- `package` writes one package for each platform and `ix-index.json`, from the
  files in `module/`. `--beside <name>` adds a program that the binary starts from
  its own directory.
- `propose` records the release in the source list of an `agent-plugins` checkout,
  with the asset names and digests of its packages. It reads the packages beside the
  `--index` file and copies none: `ix` gets them from the GitHub release.

It has its own workspace and lock, because `ix-authoring` links an HTTP client that
must never enter the dependency graph of `quire`
([NFR-004](../../spec/non-functional/NFR-004-no-network.md)). See
[FR-054](../../spec/functional/FR-054-ix-module.md).

```bash
make module-test
```
