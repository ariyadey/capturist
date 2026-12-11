# CI/CD Flow

> Companion reference for `.github/workflows/ci-cd.yml`. A single self-contained workflow gates `release-please`, every package build, and every publish behind CI; only Snap `stable` promotion and Flathub repo updates are manual.

```mermaid
flowchart LR
  subgraph S1["1. Pull Request"]
    direction LR
    PR_IN["PR to main<br/>(normal or draft release)"] --> PR_CI["CI jobs<br/>(pr-title, frontend, backend, lint-metadata)"]
  end

  subgraph S2["2. Merge to main (normal commit)"]
    direction LR
    M_IN["Merged to main<br/>(normal commit)"] --> M_CI["CI jobs"]
    M_CI --> M_PREP["prepare<br/>release-please updates Draft Release PR<br/>(no tag -> edge mode)"]
    M_PREP --> M_EDGE["build-tauri -> build-snap<br/>Version: X.Y.Z+git.sha"]
    M_EDGE --> M_SNAP["Snap Store: edge"]
  end

  subgraph S3["3. Ready Release PR & Release"]
    direction LR
    RP_READY["Mark Draft Release PR<br/>'Ready for review'"] --> RP_CI["CI jobs"]
    RP_CI --> RP_PRE["prepare -> preview mode<br/>.deb + .rpm + .snap + .flatpak<br/>+ flathub-bundle"]
    RP_PRE -.->|"smoke test artifacts,<br/>then merge"| R_IN["Merged to main<br/>(release commit)"]
    R_IN --> R_CI["CI jobs on main"]
    R_CI --> R_PREP["prepare<br/>release-please creates tag vX.Y.Z +<br/>Draft GitHub Release (release mode)"]
    R_PREP --> R_REL["build-tauri -> build-snap<br/>& build-flatpak<br/>Version: X.Y.Z"]
    R_REL --> R_GH["GitHub Release<br/>uploads 4 files & publishes"]
    R_REL --> R_SNAP["Snap Store: candidate"]
    R_SNAP -.->|"manual<br/>snapcraft promote"| R_STABLE["Snap Store: stable"]
    R_REL -.->|"manual: copy flathub-bundle<br/>into Flathub repo"| R_FH["Flathub"]
  end

  subgraph S4["4. Manual Dispatch"]
    direction LR
    MAN_IN["Actions -> CI/CD<br/>-> Run workflow"] --> MAN_CI["CI jobs"]
    MAN_CI --> MAN_PKG["prepare -> preview mode<br/>.deb + .rpm + .snap + .flatpak<br/>+ flathub-bundle<br/>Version: X.Y.Z+git.sha"]
  end
```

## Workflow stages (`ci-cd.yml`)

| Stage         | When it runs                                                         | Responsibility                                                                                                                                                                          |
| ------------- | -------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **CI jobs**   | Every PR, `main` push, or manual dispatch                            | 4 quality gates: `pr-title` (PRs only), `frontend` (format/lint/build/test), `backend` (fmt/clippy/test), and `lint-metadata` (AppStream + version parity/consistency).                 |
| `prepare`     | After CI passes on `main` push, ready `release-please` PR, or manual | On `push` to `main`, runs `release-please` (updates Draft Release PR or creates `v*` tag + Draft GH Release); computes build metadata (`mode`, `sha`, `version`, `release-tag`).        |
| **Packaging** | After `prepare` succeeds                                             | 3 modes: `edge` (Snap only on normal `main` push), `preview` (all 4 formats + `flathub-bundle`, no publish), and `release` (uploads 4 files & publishes GH Release + Snap `candidate`). |

## Snap Store channels

| Channel     | Content                                              | When                                                                           |
| ----------- | ---------------------------------------------------- | ------------------------------------------------------------------------------ |
| `edge`      | Every merged `main` commit, unique version per build | Automatic after CI passes on a normal merge to `main` (never on PRs)           |
| `candidate` | Release candidate built from a `release-please` tag  | Automatic after CI + `release-please` pass on a release merge to `main`        |
| `stable`    | The tested release                                   | Manually promoted (`snapcraft promote capturist --from candidate --to stable`) |

## Release process (one sentence)

Merge Conventional-Commits PRs to `main` (each passing merge runs `release-please` to update the Draft Release PR and publishes Snap `edge`), click **Ready for review** on the Release PR to run CI and build all 4 formats + `flathub-bundle` for smoke-testing, merge the Release PR (CI → `prepare` runs `release-please` to create `v*` tag + Draft GitHub Release → builds all 4 formats, attaches them & publishes the release atomically + Snap `candidate` + `flathub-bundle`), then promote `candidate → stable` and copy `flathub-bundle` into the Flathub repo.

## Secrets used

- `SNAPCRAFT_STORE_CREDENTIALS` — Snap Store publishing (`edge`/`candidate`).
- `RELEASE_PLEASE_TOKEN` — a fine-grained PAT (`Contents: write`, `Pull requests: write`); keeps updates that `release-please` pushes to a ready Release PR able to trigger CI and preview builds.
