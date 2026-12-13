# CI/CD Flow

Companion reference for [`.github/workflows/ci-cd.yml`](ci-cd.yml). Every build, release, and publish step runs in this workflow behind CI.

> `release-please` runs as the first step inside `prepare` (not as a separate job) so no downstream job inherits a skipped ancestor in `needs:` (`actions/runner#2205`).

## Flows

### 1. Pull Request (`ci` mode)

Runs on every normal PR and **Draft** Release PR. `prepare` and all packaging jobs stay skipped.

```mermaid
flowchart LR
  PR["PR opened / updated"] --> CI["CI jobs<br/>(pr-title, frontend, backend, lint-metadata)"]
```

### 2. Normal merge to `main` (`edge` mode)

Runs on everyday merges to `main`. `release-please` opens or updates the **Draft** Release PR, and a dev build (`X.Y.Z+git.<sha>`) ships to Snap `edge`. `build-flatpak` and RPM upload stay skipped.

```mermaid
flowchart LR
  CI["CI<br/>(frontend, backend, lint-metadata)"] --> PREP["prepare<br/>(release-please updates Draft PR)"]
  PREP --> TAURI["build-tauri<br/>(.deb)"]
  TAURI --> SNAP["build-snap<br/>(.snap)"]
  SNAP --> EDGE["publish-edge<br/>(Snap: edge)"]
```

### 3. Preview build (`preview` mode)

Runs when a Draft Release PR (`release-please--*`) is marked **Ready for review**, or on manual **Actions → CI/CD → Run workflow**. Builds all formats as downloadable artifacts without publishing.

```mermaid
flowchart LR
  CI["CI<br/>(frontend, backend, lint-metadata)"] --> PREP["prepare<br/>(mode: preview)"]
  PREP --> TAURI["build-tauri<br/>(.deb, .rpm)"]
  TAURI --> SNAP["build-snap<br/>(.snap)"]
  PREP --> FLAT["build-flatpak<br/>(.flatpak, flathub-bundle)"]
  SNAP --> ART["Workflow artifacts<br/>(no publish)"]
  FLAT --> ART
```

### 4. Release (`release` mode)

Runs when the Release PR is merged to `main`. `release-please` creates tag `vX.Y.Z` and a Draft GitHub Release, then the same run builds all four formats, publishes the GitHub Release atomically, and pushes to Snap `candidate`.

```mermaid
flowchart LR
  CI["CI<br/>(frontend, backend, lint-metadata)"] --> PREP["prepare<br/>(release-please: vX.Y.Z + Draft Release)"]
  PREP --> TAURI["build-tauri<br/>(.deb, .rpm)"]
  TAURI --> SNAP["build-snap<br/>(.snap)"]
  PREP --> FLAT["build-flatpak<br/>(.flatpak, flathub-bundle)"]
  SNAP --> PUB["publish-release"]
  FLAT --> PUB
  PUB --> GH["GitHub Release<br/>(4 assets, published)"]
  PUB --> CAND["Snap Store<br/>(candidate)"]
```

**Manual follow-ups after a release:**

- Promote Snap after verifying `candidate`: `snapcraft promote capturist --from candidate --to stable`
- Copy the `flathub-bundle` artifact files into the Flathub repository.

## Jobs

| Job               | Runs on                               | Purpose                                                                                            |
| ----------------- | ------------------------------------- | -------------------------------------------------------------------------------------------------- |
| `pr-title`        | PRs only                              | Checks Conventional Commit PR title (enforced by branch ruleset)                                   |
| `frontend`        | Every run                             | `npm run format:check`, `lint`, `build`, `test`                                                    |
| `backend`         | Every run                             | `cargo fmt --check`, `clippy --locked -D warnings`, `cargo test --locked`                          |
| `lint-metadata`   | Every run                             | AppStream validation, version parity across manifests, Tauri JS/Rust minor parity                  |
| `prepare`         | `main` push, ready Release PR, manual | Runs `release-please` on `push`; outputs `mode`, `sha`, `version`, `release-tag`                   |
| `build-tauri`     | After `prepare`                       | Builds `.deb` and `.rpm` on `ubuntu-22.04` (uploads `.rpm` only when `mode != edge`)               |
| `build-snap`      | After `build-tauri`                   | Repacks `.deb` into `.snap`                                                                        |
| `build-flatpak`   | `preview` & `release`                 | Generates offline Cargo/Node sources, lints manifest, builds `.flatpak` and `flathub-bundle`       |
| `publish-edge`    | `edge` only                           | Publishes `.snap` to Snap Store `edge`                                                             |
| `publish-release` | `release` only                        | Uploads `.deb`, `.rpm`, `.snap`, `.flatpak`, publishes the GitHub Release, pushes Snap `candidate` |

## Snap Store channels

| Channel     | Content                                  | Updated                                                             |
| ----------- | ---------------------------------------- | ------------------------------------------------------------------- |
| `edge`      | Latest `main` commit (`X.Y.Z+git.<sha>`) | Automatic on normal `main` merges                                   |
| `candidate` | Release build (`X.Y.Z`)                  | Automatic on Release PR merges                                      |
| `stable`    | Verified release                         | Manual (`snapcraft promote capturist --from candidate --to stable`) |

## Secrets

- `SNAPCRAFT_STORE_CREDENTIALS` — Snap Store uploads (`edge` and `candidate`).
- `RELEASE_PLEASE_TOKEN` — fine-grained PAT (`Contents: write`, `Pull requests: write`) so pushes by `release-please` to a ready Release PR still trigger CI and preview builds.
