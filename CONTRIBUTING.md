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

- **CI** (`.github/workflows/ci.yml`) — runs on every PR and normal push to `main`
  (skipped on post-merge `release-please` release commits): four flat quality gates
  (`frontend` format/lint/build/test, `backend` fmt/clippy/test, semantic PR title check,
  and `lint-metadata` AppStream/version validation). PRs never package or publish.
- **Release** (`.github/workflows/release.yml`) — self-contained packaging and publishing
  workflow with three modes:
  - **Edge (`workflow_run` after `CI` succeeds on a normal `main` push)**: builds `.deb`
    on `ubuntu-22.04`, wraps it into `.snap` (`<version>+git.<sha>`), and publishes to the
    Snap Store **`edge`** channel (skips Flatpak for speed).
  - **Preview (ready `release-please` PR or manual `workflow_dispatch`)**: builds `.deb`,
    `.rpm`, `.snap`, `.flatpak`, and `flathub-bundle` as downloadable artifacts without
    publishing. Mark the Draft Release PR **Ready for review** to smoke-test all packages
    before merging, or run manually on any branch via **Actions → Release → Run workflow**.
  - **Release (`v*` tag push)**: builds all four formats plus `flathub-bundle` with the
    tag version, attaches `.deb`/`.rpm`/`.snap`/`.flatpak` to the Draft GitHub Release
    created by `release-please` and publishes it atomically, and publishes `.snap` to the
    Snap Store **`candidate`** channel.
- **release-please** (`.github/workflows/release-please.yml`) — watches `main`,
  derives the next version from Conventional Commits, and opens/maintains a **Draft**
  release pull request (`draft-pull-request: true`) that bumps `package.json`,
  `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, the single
  AppStream metainfo `<release>` entry (`x-release-please-version-date` /
  `x-release-please-version`), and `me.ariyadey.capturist.yml`
  (`x-release-please-version`), and (when merged) creates the `v*` tag
  (`force-tag-creation: true`) and a **Draft** GitHub Release (`draft: true`) with
  auto-generated release notes (`skip-changelog: true` keeps no `CHANGELOG.md` file in
  the repo).
- **AppStream metainfo** — `me.ariyadey.capturist.metainfo.xml` holds a single `<release>`
  entry with a `<url type="details">` link to the GitHub Release (release history lives on
  GitHub Releases). It is updated solely by `release-please` and never mutated at build time.

### Snap Store channels

| Channel     | Content                                              | When                                       |
| ----------- | ---------------------------------------------------- | ------------------------------------------ |
| `edge`      | Every merged `main` commit, unique version per build | Automatic after `CI` passes on `main` push |
| `candidate` | The release candidate built from a `v*` tag          | On tag push                                |
| `stable`    | The tested release                                   | Manually promoted                          |

After smoke-testing the `candidate` snap, promote it to `stable`:

```bash
snapcraft promote capturist --from candidate --to stable
```

### Release Process (cloud)

Releases are driven entirely by **release-please**; no local tooling is required.

1. **Merge code to `main`** with Conventional Commit PR titles. After `CI` passes on
   `main`, `release.yml` publishes a Snap to **`edge`**, while `release-please` opens or
   updates a **Draft release pull request** with bumped versions and release notes.
2. **Smoke-test before merging**: when ready to release, click **Ready for review** on
   the Draft Release PR. `release.yml` builds `.deb`, `.rpm`, `.snap`, `.flatpak`, and
   `flathub-bundle` as workflow artifacts so you can test every format before tagging.
   _(You can also test any branch on demand via Actions → Release → Run workflow.)_
3. **Merge** the release PR once smoke-testing passes.
4. On merge, `release-please` creates the tag `vX.Y.Z` and a **Draft** GitHub Release
   with the changelog notes. The tag push triggers `release.yml`, which builds all four
   formats plus `flathub-bundle`, uploads the four packages and publishes the GitHub
   Release atomically, and publishes the snap to **`candidate`**.
5. **Promote to stable** after verifying `candidate`:

   ```bash
   snapcraft promote capturist --from candidate --to stable
   ```

> **Setup note**: the `release-please.yml` workflow uses the
> `RELEASE_PLEASE_TOKEN` secret — a fine-grained PAT with **Contents: write** and
> **Pull requests: write** on this repo. The default `GITHUB_TOKEN` cannot re-trigger
> workflows, so without a PAT the PR and tag `release-please` creates would never fire
> `ci.yml` or `release.yml`.

### Flatpak & Flathub

1. The Release workflow builds a `capturist_<version>_amd64.flatpak` bundle and attaches it to the GitHub Release, and uploads a `flathub-bundle` workflow artifact containing `me.ariyadey.capturist.yml` (with both `tag` and `commit` pinned), `flatpak/cargo-sources.json`, and `flatpak/node-sources.json`.
2. For the **first release**, submit the manifest and offline sources from `flathub-bundle` to [Flathub](https://github.com/flathub/flathub).
3. For subsequent releases, download `flathub-bundle` from the `v*` Release workflow run and copy those 3 files into the Flathub repository.

## Engineering invariants

These behaviors are load-bearing; changing them needs care and tests:

- **Linux deep links:** a `capturist://` URL reaches an already-running app only through single-instance DBus `argv` forwarding. OAuth redirects are handled in `on_another_instance_trial` (`argv` parse → `authenticate()`), not `on_open_url`.
- **Snap DBus name:** the declared plug/slot name must match the pinned `tauri-plugin-single-instance` runtime name (`me.ariyadey.capturist.SingleInstance` for v2.4.3).
- **OAuth:** Todoist is a PKCE public client (no secret); access tokens expire in 1 hour; refresh tokens rotate. Never replay a refresh token, and keep concurrent refreshes deduplicated.
- **Angular bundle:** `undici`, `fs`, and `path` stay in `angular.json` `externalDependencies` so esbuild does not bundle Node-only Todoist SDK imports.
- **Flatpak:** `release.yml` pins the manifest `capturist` git source to the build commit (`commit:` + `disable-shallow-clone: true` for preview/manual builds; `tag:` + `commit:` for `v*` releases) and regenerates offline `node-sources.json`/`cargo-sources.json` from the checked-out lockfiles.
