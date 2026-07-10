# Jim

> Transform any architecture into a modern DX experience.

Jim is a developer-experience CLI: productivity, codegen, and orchestration.

Convention over configuration. Configuration always wins.

## Quick start

```bash
cargo install --path crates/jim
cd your-project
jim setup
jim view
jim start
jim make:model User
```

## Commands

| Command | Purpose |
|---------|---------|
| `jim setup` | Scaffold `.jim/`, Jimfile, stubs |
| `jim view` | List all effective commands |
| `jim start` / `dev` | Compose docker → migrations → backend → frontend |
| `jim test` / `fmt` / `lint` / `build` | Autodiscovery (or Jimfile tasks) |
| `jim make:<gen> Name` | Generate from stubs |
| `jim plugin install <name>` | Install a plugin binary |

## Jimfile

```yaml
generators:
  model:
    stub: .jim/stubs/model.stub
    output: "src/models/{{ Name | snake }}.rs"

  # One command → several files (includes + extra files)
  resource:
    includes:
      - model
      - controller
      - repository
      - test
    files:
      - stub: .jim/stubs/resource.stub
        output: "internal/resources/{{ Name | snake }}.go"

tasks:
  start:
    - docker compose up -d
    - air

discovery:
  tests:
    go:
      command: gotestsum ./...
  migrations:
    command: your-migrator up
```

```bash
jim make:resource User
# → model + controller + repository + test + resource stub
```

## Workspace

```text
crates/
  jim/            # CLI binary
  jim-core/       # registry & orchestration
  jim-config/     # Jimfile
  jim-discover/   # autodiscovery
  jim-tasks/      # task runner
  jim-generate/   # generators
  jim-template/   # Tera + helpers
  jim-plugin/     # plugin host
  jim-cache/      # discovery cache
  jim-ui/         # terminal styling
```

## CI / CD

GitHub Actions:

| Workflow | Trigger | What it does |
|----------|---------|--------------|
| **CI** | push / PR to `main` or `master` | `fmt`, `clippy`, `test`, smoke build on Linux/macOS/Windows |
| **Release** | tag `v*.*.*` (or manual dispatch) | re-run checks, build binaries for 5 targets, publish GitHub Release + checksums |

### Cut a release

1. Bump `[workspace.package].version` in `Cargo.toml` (must match the tag).
2. Commit, then tag and push:

```bash
git tag v0.1.0
git push origin v0.1.0
```

Assets published:

- `jim-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz`
- `jim-vX.Y.Z-aarch64-unknown-linux-gnu.tar.gz`
- `jim-vX.Y.Z-x86_64-apple-darwin.tar.gz`
- `jim-vX.Y.Z-aarch64-apple-darwin.tar.gz`
- `jim-vX.Y.Z-x86_64-pc-windows-msvc.zip`
- matching `.sha256` files
