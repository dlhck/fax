# Contributing to Fax

## Build and test

You need macOS 15 or later on a Mac with Apple silicon, the Blood toolchain (see [Requirements](docs/setup.md#requirements)) and the Xcode Command Line Tools.

```sh
blood pkg fetch             # once: the packages of package.lock
blood check --all-errors    # the types
scripts/test                # all tests
blood build --release       # the app, without a bundle
```

The workflow "CI" (`.github/workflows/ci.yml`) does the check and the tests on Linux, on each pull request and each push to `main`. The workflow "macOS" (`.github/workflows/macos.yml`) runs the tests of macOS code, builds `Fax.app` with the share extension and tests the release key tool. It runs on each push to `main`, and on a pull request only when it changes macOS code (`src/*_mac.*`, `share-extension/`), a script or the package files. To run it for another branch, use `gh workflow run macos.yml --ref <branch>`. A test that calls a C function of a `*_mac.m` file needs `@target(os: "macos")`, because Linux cannot link it. These workflows are not the workflow "Release", which starts only by hand, for a tag `v*`. If GitHub has no free macOS runner, the workflow "Retry" (`.github/workflows/retry.yml`) starts the run again, up to 5 attempts. `scripts/install-blood` pins the version of Blood and the SHA-256 of its archives for macOS and Linux. To use another version, change all of them, and run all checks. A test never reads or writes your configuration, your keychain or your cache files.

`FAX_DEMO=1 blood run` starts the app with invented fixture data and no network. `FAX_SCENE=<scene> blood run` starts it with a scene. `scripts/screenshot --list` prints the scenes.

## Look at the UI

Headless tests do not show pixels. When you change the UI:

1. Render the scenes that your change affects, in dark and in light:

   ```sh
   scripts/screenshot <scene>... --both
   ```

2. Open each image and look for overlap, clipped text, wrong colors or contrast, bad alignment and wrong spacing.
3. Fix the defects and render again.
4. When your change adds a UI state, add a scene for it in `src/scenes.blood`.
5. In the pull request, name the images that you looked at. Do not commit images. Git ignores `screenshots/`.

`AGENTS.md` lists the scenes, their steps and the limits of a capture. A capture opens no visible window and does not take the focus. CI does not run the captures.

## Editor checks

The composer body and the reply box are one web view with `src/editor.js` and `src/editor.css`. `scripts/test` does not test this script. After each change to the editor or to what a message sends, run:

```sh
scripts/check-editor
```

It runs each scene whose name starts with `check-` in the real web view and exits with status 1 when a check fails.

## Fixtures

The fixture data is in the files `src/demo*.blood`. Use invented names and addresses on `example.com`, `example.org` or `example.net`. Never put real mail, a real name, a real address or a real signature in code, tests or fixtures. Tests use invented keys and client IDs.

## Releases

`RELEASING.md` has the steps for a release, the release key and the first test of an update.

## Commits

- Use [Conventional Commits](https://www.conventionalcommits.org/): `feat:`, `fix:`, `test:`, `docs:`, `build:`, `ci:`, `chore:`.
- One logical change in each commit. Each commit builds and passes the tests.
- Write code comments and commit messages in short, plain sentences.

## Security

Mail is hostile input. HTML from mail and from the pasteboard never runs script, and the mail web view has JavaScript off. Report a security problem as `SECURITY.md` says, not in a public issue.

## License

By contributing, you agree that your contribution is under the Apache License 2.0 (`LICENSE`).
