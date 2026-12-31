# Rules for agents

## Look at the UI before you report

Headless tests do not show pixels. If you change the UI, you must look at it.

1. Render the scenes that your change affects, in dark and in light.
2. Open each image and look at it. Look for overlap, clipped text, wrong colors or contrast, bad alignment, wrong spacing and popups in the wrong place. The colors and sizes must be those of the theme in `src/theme.blood`. A scene shows the default theme, Graphite: neutral greys and one blue. The `theme-…` scenes show the other themes.
3. Fix what is wrong. Then render again.
4. If your change adds a UI state, add a scene for it, or change a scene.
5. In your report, name each image that you looked at.

## Command

```sh
scripts/screenshot <scene>... [--light | --both] [--out <dir>]
scripts/screenshot all --both
scripts/screenshot --list
```

The script builds the app, starts it once for each image and writes `<dir>/<scene>-<dark|light>.png`. The default directory is `screenshots/`. Git ignores it. Do not commit images. The exit status is 1 if an image is missing.

A capture runs in the background. Its window is outside all displays, it does not take the focus, and it has no Dock icon. So you can render while the developer works. The command must run outside the agent sandbox, because the sandbox blocks the window server.

To see a scene without a capture, start the app yourself and close it when you are done:

```sh
FAX_SCENE=<scene> FAX_LOOK=<dark|light> blood run
```

## Scenes

A scene is a named UI state of the app with fixture data. The app reads no configuration, no keychain and no network in a scene. `scripts/screenshot --list` prints the names.

The fixture data is in the files `src/demo*.blood`. All names and addresses in it are invented and use `example.com`. Never put real mail in it.

## Add a scene

Add the name to `NAMES` in `src/scenes.blood`, sorted, and its steps to `steps` in the same file. A scene is a list of messages. The scenes of the composer, the reply box, the signatures and the templates are in `src/scenes_write.blood`.

`src/scenes_tests.blood` plays each scene headless. Run `scripts/test` after you add a scene.

## Blood

- The version of the toolchain is in `scripts/install-blood`. Read the guide of the toolchain (`blood guide`) before you write code. `blood map --sig 'std.Vec.*'` prints signatures.
- Run `blood check --all-errors` after each edit. It needs less than one second. `scripts/test` runs all tests. `blood` must run outside the agent sandbox.
- The build cache is outside the repository. Do not put it into the checkout.
- Blood blends translucent colors in linear light. Mix the colors first with `fax.draw.over`, `fax.draw.shade` and `fax.draw.dim`.
- The derived JSON of an enum with a value differs from the files of Fax 0.12.0 and older. `src/rust_format_tests.blood` has the cases. Keep these files readable.
- A `*_mac.m` file has the code for AppKit and WebKit. Add a new one to `package.blood`.

## Add a feature to the app

- Put the state (`Part`), the messages (`Msg`), `update` and `draw` of a feature in its file `src/<name>_ui.blood`, and its tests in `src/<name>_ui_tests.blood`. The state is one field of `fax.app.State`. `fax.app.Fake` has fake services for the tests, and `fax.app.play` plays messages.
- A new dialog has a place in the order of `Escape`, of the keys and of the drawing in `src/app.blood` and `src/draw.blood`. Its `covers` is true while it is open, so that a still image takes the place of the web views.
- Do not style a button or a field by hand. `src/control.blood` has them. The key of a button is in its tooltip, not in the button.
- The native web view draws above all other content. When a dialog or a popup must be over it, show a still image of the page. Do not blank the page and do not move the layout.
- Background work is a variant in `fax.jobs.Work` and `Event`, handled in `fax.jobs.perform` and `fax.session.take`.
- An action that the user cannot undo asks first: add a `Question` in `src/confirm.blood`.
- A new setting is a row on the settings page (`src/settings.blood`), not a dialog. Add or change a scene that opens the page.
- Demo mode reads and writes no file, no keychain and no network.

## Check the editor

The composer body and the reply box are one editor: a web view with `contenteditable`, the script `src/editor.js` and the style `src/editor.css`. The check scenes (`check-…`) test this script in the real web view. Run them after each change to the editor:

```sh
scripts/check-editor [<scene>...]
```

The script prints `ok` or `FAIL` for each scene, and exits with status 1 if a check fails. It must run outside the agent sandbox. `scripts/screenshot` also exits with status 1 when a check of a scene fails.

A capture never uses the general pasteboard of the developer. It has no menu bar, so the checks send `selectAll:`, `copy:`, `cut:` and `paste:` along the responder chain.

## Limits of the capture

- The image is the window as macOS shows it, with the mail web view and the traffic lights. An image has 2560 × 1600 pixels on a Retina display. The window has 1280 × 800 points.
- The traffic lights are grey, because a capture never makes its app active. This is not a defect of the app.
- The sidebar is translucent, but the window of a capture has no desktop behind it. An image shows the tint without the blur, and the corners of the window are transparent. To see the blur, a person must start the app.
- A capture can show a hover state when the real pointer is over the position of the hidden window.
- The dates in the list are relative to today. The text of an older date changes each day. Compare images from the same day only.
- A capture must never take the focus of the system. If it does, it gets the keys that the developer types. If a capture prints `took the focus`, stop and find the cause. The scripts start no more scenes.
- Code that opens a file or a URL, or starts another app, must do nothing in a capture (`fax_in_capture`).
- A capture from inside `Fax.app` gives no image. The scripts use the binary without a bundle.
- The headless tests have no web view. So `scripts/test` does not test `editor.js`. Only the check scenes test it.
- The capture uses `CGWindowListCreateImage`. macOS marks it as deprecated. If a future macOS removes it, the command fails with "macOS gave no image".

## Website

- The website is static HTML, CSS and JavaScript in `site/`, without a build step. To see it, run `python3 -m http.server -d site`. Look at it at 1440 px and at 390 px before you report.
- Use relative paths for all files of the site. It must work below `/fax/` and at the root of a custom domain.
- The site loads nothing from other hosts. The fonts are in `site/fonts/`.
- The images show the default theme. If you change the look of the app, render them again, also those in `assets/readme/`.
- `.github/workflows/pages.yml` publishes `site/` on a push to `main`. `docs/website.md` tells how to set the custom domain.

## Builds and CI

- `scripts/build-app` builds and signs `dist/Fax.app`. `docs/setup.md` lists its variables. Do not run the bundle in an agent session: it opens a visible window. Check it with `codesign --verify`, `plutil -lint` and a listing.
- `scripts/release` makes and publishes a release on the Mac of the maintainer. Only a person runs it. `.github/workflows/release.yml` has the same steps as a fallback: change both.
- `scripts/sign-app` adds the share extension (`share-extension/`, Swift) to the app and signs both. An ad-hoc build has none. `src/share.blood` reads what it shares.
- A build can carry a Google client from `FAX_GOOGLE_CLIENT_ID` and `FAX_GOOGLE_CLIENT_SECRET` (`scripts/build-app` puts it into the `Info.plist`). Never print these values, and never put a Jev key into a build.
- `.github/workflows/ci.yml` runs `blood check` and `scripts/test` on Linux, on each pull request and each push to `main`. A test that calls a C function of a `*_mac.m` file needs `@target(os: "macos")`. Without it, the link fails on Linux.
- `.github/workflows/macos.yml` runs the tests with `@target(os: "macos")`, a build of `Fax.app` with the share extension and a test of `scripts/update-key` as steps of one job. It runs on each push to `main`, and on a pull request that changes macOS code or the build. Do not split the job: macOS runners are scarce, and a job that gets no runner fails the run. `.github/workflows/retry.yml` starts such a run again. Pin each action by its commit SHA, and Blood by its version and the SHA-256 of each archive.
