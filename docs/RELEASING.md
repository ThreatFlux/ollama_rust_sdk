# Releasing

## Automated Release (default)

Releases are driven by [Conventional Commits](https://www.conventionalcommits.org/). When CI and security checks pass on `main`, the `auto-release.yml` workflow:

1. Analyzes commits since the last tag.
2. Determines the version bump (patch / minor / major) from commit prefixes.
   Below 1.0.0 a breaking change raises the minor version; only a manual `major` bump proposes 1.0.0.
3. Opens or updates the `chore(release): vX.Y.Z` proposal as the `threatflux-automation` GitHub
   App. It moves the `[Unreleased]` entries of `docs/CHANGELOG.md` into a dated section for the
   version and gets a comment with `ollama-cli --version` before and after the bump.
   After code-owner approval, squash merge it with the commit subject
   `chore: release vX.Y.Z` so Docker builds the release from its tag once.
4. After CI and Security pass on the merged `main` commit, the App tags that commit. The tag
   triggers `release.yml`, which builds, packages, publishes, and creates the GitHub
   Release, and `docker.yml`, which publishes the container image. Each runs once per tag: the
   reusable workflow (`ThreatFlux/github_actions` `reusable-auto-release.yml`) does not dispatch
   them again when the App pushed the tag. It only dispatches them if the release falls back to
   `GITHUB_TOKEN`, whose tag push starts no workflows. The release commit's push to `main` runs
   CI as usual, but `docker.yml` skips its branch build: the tag run builds that commit.

Routine releases require owner review and merge of the proposal.
The automatic tag applies only to the merged release proposal commit, also if `main` has
advanced by the time CI and Security pass there. If one of them fails on that commit, the
`auto-release.yml` run names the version and fails, or only warns if both also started for a
newer commit. Rerun the failed check if the failure was temporary. Otherwise open a replacement
PR from current `main`. Put the version and lockfile bump in one commit whose only parent is
that `main` commit. Title the PR `chore(release): vX.Y.Z` with the version in `Cargo.toml`.
Account for the new changes when choosing the version. If it differs from the untagged one,
update `docs/CHANGELOG.md` in that commit too: the heading of the section, its link at the end
of the file (from the last tag to the new version), and the `[Unreleased]` link, which then
compares from the new version. Obtain fresh owner approval, and squash merge before `main`
advances.
For manual tagging, follow the [Manual Release](#manual-release) steps.

## Manual Release

Use this when the automated flow is insufficient (e.g., pre-release versions, hotfixes).

### Pre-flight

1. Ensure `main` is green:
   ```bash
   make ci-local
   ```
2. Update `docs/CHANGELOG.md` - move items from `[Unreleased]` to a new version header.
3. Bump the version in `Cargo.toml` and refresh its package entry in `Cargo.lock`.
4. Commit on a release branch and open a pull request to `main`. Obtain code-owner approval and
   merge through the standard review process.
   ```bash
   cargo update -p ollama_rust_sdk
   git add Cargo.toml Cargo.lock docs/CHANGELOG.md
   git commit -m "chore: release v1.2.3"
   ```
5. Verify CI and Security on the merged `main` commit. If automatic release does not cover the
   intended version, create the tag on that verified commit and push only the tag.
   ```bash
   git tag v1.2.3 <verified-main-sha>
   git push origin refs/tags/v1.2.3
   ```

### What Happens Next

The `v*` tag triggers `release.yml`:

| Step | Artifact |
|------|----------|
| Cross-compile | Linux x86_64/musl, macOS aarch64/x86_64, Windows x86_64 |
| Package | `.tar.gz` (Unix) and `.zip` (Windows) with SHA256 checksums |
| SBOM | `ollama-cli-vX.Y.Z.cdx.json` (CycloneDX 1.5, all features, all targets) with a SHA256 checksum |
| Publish | crates.io through trusted publishing (skipped when the version is already published) |
| GitHub Release | Checksums, SBOM and packaged assets attached |

The release notes are the `## [X.Y.Z]` section of `docs/CHANGELOG.md` followed by GitHub's
generated list of merged pull requests. The release proposal adds that section; for a manual
release, move the `[Unreleased]` entries under the new version yourself.
auto-release creates the Release first with notes that list the breaking, feat and fix
commits, or the other commits under `Maintenance` when there are none of those. `release.yml`
replaces that generated body, also when it is only a `## Release vX.Y.Z` heading, and leaves
any other notes alone.

### Required Permissions

| Credential | Holder | Purpose |
|------------|--------|---------|
| `threatflux-automation` GitHub App (org variable `TF_AUTOMATION_APP_ID`, org secret `TF_AUTOMATION_APP_PRIVATE_KEY`) | `auto-release.yml` and `dependencies.yml` | Opens release proposals and manually dispatched Cargo lockfile PRs. Pushes reviewed release tags to trigger `release.yml` and `docker.yml`. |
| `GITHUB_TOKEN` | Automatic | Release tag (manual dispatch), GitHub Release and assets |
| GitHub OIDC (`id-token: write`) | `publish` job in the `crates-io` environment | Short-lived crates.io token |

crates.io publishing uses [trusted publishing](https://crates.io/docs/trusted-publishing): the
crate's trusted publisher is `ThreatFlux/ollama_rust_sdk`, workflow `release.yml`, environment
`crates-io`. `rust-lang/crates-io-auth-action` exchanges the job's OIDC identity for a short-lived
token and revokes it when the job ends, so no crates.io API token is stored in GitHub. Renaming
`release.yml` or the environment requires updating the trusted publisher on crates.io first. A
failed publish fails the release run.

### Dry Run

Both release workflows can be rehearsed from `main` without tagging, releasing or publishing:

```bash
# Report the version auto-release would cut; no commit, tag, release or dispatch.
# The preview uses read-only credentials and does not mint a GitHub App token.
gh workflow run auto-release.yml -f version_bump=auto -f dry_run=true

# Build and package every target and run `cargo publish --dry-run --locked`
# without creating the tag or GitHub Release, uploading assets, or publishing.
gh workflow run release.yml -f version=1.2.3 -f dry_run=true
```

A release dry run doesn't use the `crates-io` environment or request a crates.io token.
It doesn't need an existing tag. If `version` is ahead of `Cargo.toml`,
as it is before auto-release commits the bump, it warns and builds the manifest version.
Container images are built by `docker.yml`, which a dry run doesn't dispatch.

### Rollback

If a release is defective:

1. Delete the GitHub Release (draft state or full delete).
2. Delete the Git tag: `git push --delete origin v1.2.3`
3. Yank from crates.io if published: `cargo yank --version 1.2.3`
4. Fix, then re-release with the next patch version.
