# Capturist CI/CD Flow

> Companion reference for `.github/workflows/` and `.github/actions/`. Three self-contained workflows (`ci.yml`, `release-please.yml`, `release.yml`); only Snap `stable` promotion and Flathub repo updates are manual.

### 1. Open / Update a PR (before merge)

```mermaid
flowchart LR
    PR_IN["PR to main"] --> PR_CI["ci.yml\nFast checks only\n(fmt, lint, build, test, PR title, appstream)"]
    PR_CI --> PR_OUT(["Green checks on PR\nNO packaging, NO publish"])
```

### 2. Merge a normal PR into `main`

```mermaid
flowchart LR
    M_IN["Merged to main\n(normal commit)"] --> M_CI["ci.yml\nFast checks"]
    M_CI -->|"CI succeeds (workflow_run)"| M_EDGE["release.yml (edge)\nbuild-tauri -> build-snap\nVersion: X.Y.Z+git.sha"]
    M_EDGE --> M_OUT(["Publish Snap to 'edge'"])

    M_IN --> M_RP["release-please.yml\nOpens / updates Draft Release PR"]
```

### 3. Smoke-test & Merge the `release-please` PR (real release)

```mermaid
flowchart LR
    RP_READY["Mark Draft Release PR\n'Ready for review'"] --> RP_PRE["release.yml (preview)\n.deb + .rpm + .snap + .flatpak\n+ flathub-bundle"]
    RP_PRE -.->|"smoke test artifacts,\nthen merge"| R_RP["release-please.yml\nCreates tag vX.Y.Z +\nDraft GitHub Release"]
    R_RP -->|"tag push fires release.yml"| R_REL["release.yml (release)\n.deb + .rpm + .snap + .flatpak\n+ flathub-bundle\nVersion: X.Y.Z"]
    R_REL --> R_OUT(["Upload 4 files & publish GH Release\n+ Publish Snap to 'candidate'\n+ Upload flathub-bundle artifact"])
    R_OUT -.->|"manual after smoke test"| R_STABLE(["Promote Snap -> 'stable'\nUpdate Flathub repo"])
```

### 4. Manual packaging test (on-demand, any branch)

```mermaid
flowchart LR
    MAN_IN["Actions -> Release\n-> Run workflow"] --> MAN_PKG["release.yml (preview)\n.deb + .rpm + .snap + .flatpak\n+ flathub-bundle\nVersion: X.Y.Z+git.sha"]
    MAN_PKG --> MAN_OUT(["Download artifacts\nNO publish"])
```

## Workflow roles

| Workflow             | Trigger                                                                               | Purpose                                                                                                                                                                                                                                                 |
| -------------------- | ------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ci.yml`             | PR and `main` push                                                                    | 4 flat quality gates (`frontend` format/lint/build/test, `backend` fmt/clippy/test, semantic PR title check, `lint-metadata`). Skipped on `release-please` commits to `main`.                                                                           |
| `release-please.yml` | `main` push                                                                           | Derives the next version from Conventional Commits, opens/maintains a **Draft** release PR (`package.json`, `Cargo.toml`, `Cargo.lock`, `metainfo.xml`, `me.ariyadey.capturist.yml`), and on merge creates `v*` tag + **Draft** GH Release.             |
| `release.yml`        | `workflow_run` (after `CI` on `main`), ready `release-please` PR, `v*` tag, or manual | Single self-contained packaging & publishing workflow: `edge` (Snap only on `main` push), `preview` (all 4 formats + `flathub-bundle`, no publish), and `release` (uploads 4 files & publishes Draft GH Release + Snap `candidate` + `flathub-bundle`). |

## Shared composite actions

| Action                     | Role                                                                              |
| -------------------------- | --------------------------------------------------------------------------------- |
| `generate-flatpak-sources` | Regenerates offline `flatpak/cargo-sources.json` and `flatpak/node-sources.json`. |

## Snap Store channels

| Channel     | Content                                              | When                                                                           |
| ----------- | ---------------------------------------------------- | ------------------------------------------------------------------------------ |
| `edge`      | Every merged `main` commit, unique version per build | Automatic after `CI` passes on a normal merge to `main` (never on PRs)         |
| `candidate` | Release candidate built from a `v*` tag              | On `v*` tag push                                                               |
| `stable`    | The tested release                                   | Manually promoted (`snapcraft promote capturist --from candidate --to stable`) |

## Release process (one sentence)

Merge Conventional-Commits PRs to `main` (each passing merge publishes Snap `edge` and updates the Draft Release PR), click **Ready for review** on the Release PR to build & smoke-test all 4 formats + `flathub-bundle`, merge the Release PR (creates `v*` tag + Draft GitHub Release → `release.yml` attaches all 4 assets and publishes the release atomically + Snap `candidate` + `flathub-bundle`), then promote `candidate → stable` and copy `flathub-bundle` into the Flathub repo.

## Secrets used

- `SNAPCRAFT_STORE_CREDENTIALS` — Snap Store publishing (`edge`/`candidate`).
- `RELEASE_PLEASE_TOKEN` — a fine-grained PAT (`Contents: write`, `Pull requests: write`); required so the PR and tag `release-please` creates can trigger `ci.yml` and `release.yml`.
