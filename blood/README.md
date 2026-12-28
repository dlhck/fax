# Fax in Blood

This folder is a port of Fax to [Blood](https://blood-lang.org/). Its purpose is a comparison with the Rust app in `../src`. The Rust app does not use this folder.

Install the Blood toolchain first. Run all commands in this folder.

```sh
blood check --all-errors                    # check the types
blood build && ./fax                        # start the app
FAX_DEMO=1 ./fax                            # start the app with demo mail
blood test *_tests.blood html_text.blood text.blood
scripts/check-editor                        # play the check scenes in the real web views
scripts/build-app                           # build dist/Fax Blood.app
```

To capture a scene, set `FAX_SCENE` to the name of the scene, `FAX_LOOK` to `dark` or `light`, and `FAX_CHECK` to the path of the PNG file. `scenes.blood` and `scenes_write.blood` contain the names.

The app is Fax: it uses the data folder, the mail cache and the keychain items of the Rust app, in the same formats. `rust_format_tests.blood` has the cases in which the JSON of Blood and of Rust differ. Only one of the two apps can run at a time, because they have one outbox. The app does not start while the other one runs, and it quits when the other one starts.

The port has no share extension and does not install updates.
