# How to release

Pushing a tag such as `v0.2.0` releases that version. A merge releases nothing.
The workflow [release.yml](.github/workflows/release.yml) compares the tag with
the version in `Cargo.toml`, runs all checks again, publishes to crates.io and
creates the GitHub release. It stores no key: crates.io trusts the workflow
itself, which only works for a crate that already exists.

## The first version

Once, by hand:

1. Be on the newest `main`, with CI green. `git status` must show no changes,
   and the last line must be `version = "0.1.0"`, the version to publish:

   ```sh
   git switch main && git pull
   git status --short
   grep '^version' Cargo.toml
   ```

2. On crates.io, under Account Settings, API Tokens, make a token that may only
   publish new crates (`publish-new`) and that expires soon.
3. Publish. `cargo login` asks for the token:

   ```sh
   cargo publish --dry-run --locked
   cargo login
   cargo publish --locked
   cargo logout
   ```

4. Delete the token on crates.io.
5. On crates.io, in the settings of the crate, add a trusted publisher for
   GitHub: the owner and the name of this repository, and the workflow
   `release.yml`. Leave the environment empty.
6. Push the tag of the commit that you published:

   ```sh
   git tag v0.1.0
   git push origin v0.1.0
   ```

   The workflow sees that the version is there, and only creates the GitHub
   release.

## Every later version

1. In a pull request, raise `version` in `Cargo.toml`, and bring `Cargo.lock` up
   to date with:

   ```sh
   cargo update --workspace
   ```

2. Merge it when CI is green.
3. Push the tag of the merged commit, with a `v` before the version:

   ```sh
   git switch main && git pull
   git tag v0.2.0
   git push origin v0.2.0
   ```

A version with a hyphen, such as `0.2.0-rc.1`, becomes a pre-release on GitHub.

## If a run stops

The run says why. After a failure that has passed, choose "Re-run failed jobs"
on GitHub: what is done already is skipped, and the rest is finished.

- **The tag and the version differ.** Nothing was published. Delete the tag with
  `git push origin --delete v0.2.0` and `git tag --delete v0.2.0`, and push the
  right one.
- **A check fails.** Nothing was published. If the code has to change, delete
  the tag, merge the change, and tag the new commit.
- **The crate is not on crates.io yet.** Do the steps of the first version.
- **The index cannot be reached or gives an unexpected answer.** Run it again
  later. The workflow does not guess.
- **crates.io refuses the workflow.** Compare the trusted publisher in the
  settings of the crate with step 5 of the first version, and run it again.
- **The version is on crates.io, but the GitHub release is missing.** Run it
  again. A published version can never be replaced: if it is broken, yank it
  with `cargo yank` and release a new one.
