# Contributing to Capturist

Thank you for your interest in contributing to Capturist!

## VCS Strategy

We follow a **Trunk-Based Development** model (GitHub Flow).

### Branching

- **`main`**: The default branch. Always stable and deployable.
- **Feature Branches**: Create a new branch for every feature or fix.
  - Naming convention: Use descriptive names (e.g., `add-login-feature`, `fix-auth-bug`).

### Commits

Use [Conventional Commits](https://www.conventionalcommits.org/):

```
<type>[optional scope]: <description>

[optional body]
```

- Types: `feat`, `fix`, `refactor`, `docs`, `chore`, `test`, `build`, `ci`, `perf`.
  Prefix breaking changes with `!` (e.g., `feat!: drop X`).
- Examples: `fix(quick-add): handle blur event`, `feat(snap): unique edge versions`, `chore: bump deps`.
- Pull request titles are validated against Conventional Commits in CI (`action-semantic-pull-request`).
- Write a short summary (under 50 characters) in the imperative mood; add details in the body only when they explain the _why_.

### Pull Requests

- Open a PR for every change; `main` is protected.
- Keep PRs small and focused on one logical change. Squash-merge with a Conventional
  Commit title so the changelog stays readable.
- Run the gates below before pushing.

### Linting, Formatting & Tests

```bash
# Frontend
npm run lint
npm run format:check
npm test
npm run build

# Backend (Rust)
cd src-tauri
cargo fmt --check
cargo clippy -- -D warnings
cargo test
```

## CI/CD Pipelines

> 📊 Full flow diagram: [.github/workflows/README.md](.github/workflows/README.md)

- **Unified CI/CD** (`.github/workflows/ci-cd.yml`) — a single pipeline where every
  packaging and publishing step depends on passing CI:
  - **CI gates** (`pr-title`, `frontend` format/lint/build/test, `backend` fmt/clippy/test,
    and `lint-metadata` AppStream/version validation) — run on every PR, every push to
    `main`, and manual `workflow_dispatch`. Packaging stays skipped on normal and draft
    PRs until a Release PR is marked **Ready for review**.
  - **prepare (including `release-please`)** — runs after `frontend`, `backend`, and
    `lint-metadata` pass on `push` to `main`, ready `release-please` PRs, or manual
    `workflow_dispatch`. On `push` to `main`, it first runs `release-please` to derive
    the next version from Conventional Commits, open/maintain a **Draft** release pull
    request (`draft-pull-request: true`) bumping `package.json`, `package-lock.json`,
    `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, the single AppStream metainfo
    `<release>` entry (`x-release-please-version-date` / `x-release-please-version`), and
    `me.ariyadey.capturist.yml` (`x-release-please-version`), or (when merged) create
    the `v*` tag (`force-tag-creation: true`) and a **Draft** GitHub Release
    (`draft: true`, `skip-changelog: true`). It then computes the packaging mode and
    version for downstream jobs.
  - **Packaging & publishing** — runs directly after `prepare` in three modes:
    - **Edge (normal `main` push, no tag created)**: builds `.deb` on
      `ubuntu-22.04`, wraps it into `.snap` (`<version>+git.<sha>`), and publishes to the
      Snap Store **`edge`** channel (skips Flatpak for speed).
    - **Preview (ready `release-please` PR or manual `workflow_dispatch`)**: builds
      `.deb`, `.rpm`, `.snap`, `.flatpak`, and `flathub-bundle` as downloadable artifacts
      without publishing. Mark the Draft Release PR **Ready for review** to run CI and
      smoke-test all packages before merging, or run manually on any branch via
      **Actions → CI/CD → Run workflow**.
    - **Release (release merge to `main`, `v*` tag created)**: builds all
      four formats plus `flathub-bundle` with the new tag version, attaches
      `.deb`/`.rpm`/`.snap`/`.flatpak` to the Draft GitHub Release created by
      `release-please` and publishes it atomically, and publishes `.snap` to the Snap
      Store **`candidate`** channel.
- **AppStream metainfo** — `me.ariyadey.capturist.metainfo.xml` holds a single `<release>`
  entry with a `<url type="details">` link to the GitHub Release (release history lives on
  GitHub Releases). It is updated solely by `release-please` and never mutated at build time.

### Snap Store channels

| Channel     | Content                                              | When                                                                |
| ----------- | ---------------------------------------------------- | ------------------------------------------------------------------- |
| `edge`      | Every merged `main` commit, unique version per build | Automatic after CI passes on a normal `main` push                   |
| `candidate` | The release candidate built from a release merge     | Automatic after CI + `release-please` pass on a release `main` push |
| `stable`    | The tested release                                   | Manually promoted                                                   |

After smoke-testing the `candidate` snap, promote it to `stable`:

```bash
snapcraft promote capturist --from candidate --to stable
```

### Release Process (cloud)

Releases are driven entirely by **release-please**; no local tooling is required.

1. **Merge code to `main`** with Conventional Commit PR titles. After CI passes on
   `main`, `prepare` runs `release-please` (opening or updating a **Draft release pull
   request** with bumped versions and release notes) and `ci-cd.yml` publishes a Snap
   to **`edge`**.
2. **Smoke-test before merging**: when ready to release, click **Ready for review** on
   the Draft Release PR. `ci-cd.yml` runs CI and then builds `.deb`, `.rpm`, `.snap`,
   `.flatpak`, and `flathub-bundle` as workflow artifacts so you can test every format
   before merging. _(You can also test any branch on demand via Actions → CI/CD → Run
   workflow.)_
3. **Merge** the release PR once CI and smoke-testing pass.
4. On `main`, `ci-cd.yml` runs CI, then `prepare` runs `release-please` (creating the
   tag `vX.Y.Z` and a **Draft** GitHub Release with the changelog notes), and the same
   workflow run builds all four formats plus `flathub-bundle`, uploads the four packages
   and publishes the GitHub Release atomically, and publishes the snap to **`candidate`**.
5. **Promote to stable** after verifying `candidate`:

   ```bash
   snapcraft promote capturist --from candidate --to stable
   ```

> **Setup note**: the `release-please` step in `prepare` uses the `RELEASE_PLEASE_TOKEN`
> secret — a fine-grained PAT with **Contents: write** and **Pull requests: write** on
> this repo — so that commits `release-please` pushes to an already-ready Release PR
> still trigger CI and preview builds (the default `GITHUB_TOKEN` cannot re-trigger
> workflows).

### Flatpak & Flathub

1. The CI/CD workflow builds a `capturist_<version>_amd64.flatpak` bundle and attaches it to the GitHub Release, and uploads a `flathub-bundle` workflow artifact containing `me.ariyadey.capturist.yml` (with both `tag` and `commit` pinned), `flatpak/cargo-sources.json`, and `flatpak/node-sources.json`.
2. For the **first release**, submit the manifest and offline sources from `flathub-bundle` to [Flathub](https://github.com/flathub/flathub).
3. For subsequent releases, download `flathub-bundle` from the release CI/CD workflow run and copy those 3 files into the Flathub repository.

## Engineering invariants

These behaviors are load-bearing; changing them needs care and tests:

- **Linux deep links:** a `capturist://` URL reaches an already-running app only through single-instance DBus `argv` forwarding. OAuth redirects are handled in `on_another_instance_trial` (`argv` parse → `authenticate()`), not `on_open_url`.
- **Snap DBus name:** the declared plug/slot name must match the pinned `tauri-plugin-single-instance` runtime name (`me.ariyadey.capturist.SingleInstance` for v2.4.3).
- **OAuth:** Todoist is a PKCE public client (no secret); access tokens expire in 1 hour; refresh tokens rotate. Never replay a refresh token, and keep concurrent refreshes deduplicated.
- **Angular bundle:** `undici`, `fs`, and `path` stay in `angular.json` `externalDependencies` so esbuild does not bundle Node-only Todoist SDK imports.
- **Flatpak:** `ci-cd.yml` pins the manifest `capturist` git source to the build commit (`commit:` + `disable-shallow-clone: true` for preview/manual builds; `tag:` + `commit:` for `v*` releases) and regenerates offline `node-sources.json`/`cargo-sources.json` from the checked-out lockfiles.
