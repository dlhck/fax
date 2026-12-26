# Rules for agents

## Look at the UI before you report

Headless tests do not show pixels. If you change the UI, you must look at it.

1. Render the scenes that your change affects, in dark and in light.
2. Open each image and look at it. Look for overlap, clipped text, wrong colors or contrast, bad alignment, wrong spacing and popups in the wrong place. The colors and sizes must be those of the theme in `src/theme.rs`. A scene shows the default theme, Graphite: neutral greys and one blue. The `theme-…` scenes show the other themes.
3. Fix what is wrong. Then render again.
4. If your change adds a UI state, add a scene for it, or change a scene.
5. In your report, name each image that you looked at.

## Command

```sh
scripts/screenshot <scene>... [--light | --both] [--out <dir>]
scripts/screenshot all --both
```

The script builds the app, starts it once for each image and writes `<dir>/<scene>-<dark|light>.png`. The default directory is `screenshots/`. Git ignores it. Do not commit images. The exit status is 1 if an image is missing.

A capture runs in the background. Its window is outside all displays, it does not take the focus, and it has no Dock icon. So you can render while the developer works. The command must run outside the agent sandbox, because the sandbox blocks the window server.

To see a scene without a capture, start the app yourself and close it when you are done:

```sh
cargo run -- --demo <scene> [--light]
```

## Scenes

A scene is a named UI state of the app with fixture data. The app reads no configuration, no keychain and no network in a scene. `cargo run -- --scenes` prints the name and the description of each scene.

The fixture data is in `src/demo.rs`. All names and addresses in it are invented and use `example.com`. Never put real mail in it.

## Add a scene

Add the scene to the file of its feature below `src/ui/scenes/`, with a description that says what the scene shows or checks. A new feature gets a new file, a `mod` line and a line in `FEATURES` in `src/ui/scenes.rs`. Keep these two lists sorted. A step that only one feature uses is a type in the file of that feature that implements `Act`. Do not add it to `Step`. Then two pull requests touch the same lines only when they add neighbor features.

The test `plays_each_scene` plays each scene headless. Run `cargo test` after you add a scene.

## Add a feature to the app

- Put the code, the state and the tests of a feature in its file below `src/ui/`. The state is one field of `Fax`. Shared test helpers are in `src/ui/test_support.rs`. `src/ui/tests.rs` is only for sync, list, store and session.
- A new dialog needs three lines in `src/ui.rs`: in `Fax::dialog_open` (a still image takes the place of the web views, and `⌘K` does not open), in `escape` (the order is the priority) and in `render` (the last child is on top). Dialogs can show together, for example the setup file dialog over a label dialog, so there is no single overlay field.
- A control is a `div` with an id and `.control(p)` from `src/control.rs`. It gives the role, the pressed state, the focus ring and `Tab`. Use `.checkbox(…)` for a checkbox. An icon button gets its name from `with_tip`.
- Do not style a button or a field by hand. `src/control.rs` has them: `button` with a `Look`, `input`, `segments` and `segment` for a choice of one, `toggle` for a chip, and `check_box`. The key of a button is in its tooltip (`.key(…)`), not in the button. Use `px(…)` for sizes: a helper such as `h_7()` counts in a rem of 13 px.
- The native web view draws above all GPUI content. When a dialog or a popup must be over it, show a still image of the page (`src/still.rs`, `Editor::cover`). Do not blank the page and do not move the layout.
- An action that the user cannot undo asks first: add a `Question` in `src/ui/confirm.rs`.
- A new setting is a row on the settings page (`src/ui/settings.rs`), not a dialog. Write a render function in the file of the feature that returns `settings::row(icon, title).help(…).control(…).render(p)`, and add one line to a `section` in `render_settings`. Add or change a scene that opens the page with `⌘,`. The `End` step of `src/ui/scenes/settings.rs` scrolls the page to its end.

## Check the editor

The composer body and the reply box are one editor: a web view with `contenteditable`, the script `src/editor.js` and the style `src/editor.css`. The check scenes (`check-…`) test this script in the real web view. Run them after each change to the editor:

```sh
scripts/check-editor [<scene>...]
```

The script prints `ok` or `FAIL` for each scene, and exits with status 1 if a check fails. It must run outside the agent sandbox. `scripts/screenshot` also exits with status 1 when a check of a scene fails.

A capture copies and pastes through a private pasteboard (`src/capture_pasteboard.rs`), never through the general pasteboard of the developer. A check that reads the pasteboard also makes sure that the general pasteboard did not change. A capture has no menu bar, so the `Native` step does what the Edit menu (`src/menu.rs`) does with `⌘A`, `⌘C`, `⌘X` and `⌘V`: it sends `selectAll:`, `copy:`, `cut:` or `paste:` along the responder chain from the first responder of the window. The `check-edit-keys` scenes use this. `check-paste` calls the paste function of the script directly.

## Limits of the capture

- The image is the window as macOS shows it, with the mail web view and the traffic lights. An image has 2560 × 1600 pixels on a Retina display. The window has 1280 × 800 points.
- The traffic lights are grey, because a capture never makes its app active. This is not a defect of the app.
- The sidebar is translucent, but the window of a capture has no desktop behind it. An image shows the tint without the blur, and the corners of the window are transparent. To see the blur, a person must start the app.
- A capture can show a hover state when the real pointer is over the position of the hidden window. Use the `Hover` step for the hover state of a row.
- The dates in the list are relative to today. The text of an older date changes each day. Compare images from the same day only.
- A capture must never take the focus of the system. If it does, it gets the keys that the developer types. `src/focus_guard.rs` has the four barriers. If a capture prints `fax: capture took the focus at step <n>` (0 is before the first step), stop and find the cause. `scripts/screenshot` and `scripts/check-editor` stop at once and do not start the next scene.
- Code that opens a file or a URL, or starts another app, must do nothing in a capture (`focus_guard::in_capture`). Another app takes the focus, and the check of the focus cannot see that.
- The headless tests have no web view. There, the editor is a GPUI text area, so `cargo test` does not test `editor.js`. Only the check scenes test it.
- The capture uses `CGWindowListCreateImage`. macOS marks it as deprecated. If a future macOS removes it, the command fails with "macOS gave no image".
- The code comments explain how a capture draws and paints: `draw` and `capture` in `src/ui/scenes.rs`, `keep_painting` and `focus` in `src/editor.rs`.

## Website

- The website is static HTML, CSS and JavaScript in `site/`, without a build step. To see it, run `python3 -m http.server -d site`. Look at it at 1440 px and at 390 px before you report.
- Use relative paths for all files of the site. It must work below `/fax/` and at the root of a custom domain.
- The site loads nothing from other hosts. The fonts are in `site/fonts/`.
- The images show the default theme. If you change the look of the app, render them again, also those in `assets/readme/`.
- `.github/workflows/pages.yml` publishes `site/` on a push to `main`. `docs/website.md` tells how to set the custom domain.

## Builds and CI

- `scripts/build-app` builds and signs `dist/Fax.app`. `docs/setup.md` lists its variables. Do not run the bundle in an agent session: it opens a visible window. Check it with `codesign --verify`, `plutil -lint` and a listing.
- `scripts/sign-app` adds the share extension (`share-extension/`, Swift) to the app and signs both. An ad-hoc build has none. `src/share.rs` reads what it shares.
- A build can carry a Google client from `FAX_GOOGLE_CLIENT_ID` and `FAX_GOOGLE_CLIENT_SECRET` at compile time (`option_env!` in `src/config.rs`). Never print these values, and never put a Jev key into a build.
- `.github/workflows/ci.yml` runs `cargo test`, `cargo clippy --all-targets -- -D warnings`, a release build and a build of the share extension as steps of one job, on each pull request and each push to `main`. Do not split the job: macOS runners are scarce, and a job that gets no runner fails the run. `.github/workflows/retry.yml` starts such a run again. The job has a cache of the cargo registry and the compiled dependencies (`Swatinem/rust-cache`). Only a push to `main` saves it. Pin each action by its commit SHA.
