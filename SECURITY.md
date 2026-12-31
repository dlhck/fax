# Security policy

## Report a problem

Do not report a security problem in a public issue.

Use [Report a vulnerability](https://github.com/dlhck/fax/security/advisories/new) on the Security tab of the repository (GitHub private vulnerability reporting). Include:

- The version or the commit of Fax.
- The steps to reproduce the problem.
- What an attacker can do with it.

We reply in 5 working days. Please give us 90 days to release a fix before you publish the problem.

## Scope

- The app in this repository: the handling of mail content, the editor, the OAuth flow, the storage of the tokens and the keys, the setup file, and the files that Fax writes.
- The build script and the workflows in this repository.
- The update: the check, the download, the signature check, the archive reader and the replacement of the app (`src/update.blood`, `src/update_sign.blood`, `src/update_archive.blood`).

Not in scope: Gmail, the Google OAuth service and the TypeSafe API. Report problems with these services to Google or to TypeSafe.

## What Fax stores

- The Google refresh token, the Google client secret and the Jev key: in the macOS keychain.
- The Google client ID: in `~/Library/Application Support/fax/config.json`, mode 0600. A client of a private build is in the `Info.plist` of the app. A release has no Google client, and `scripts/release` and the workflow stop when the app contains one. Google does not treat the client secret of a desktop app as confidential.
- A setup file (`.faxsetup`), only when the user exports one: the client and the Jev key as plain text, mode 0600, at the place that the user chooses. Fax treats a setup file that it imports as hostile input.

## Updates and the release key

The Ed25519 and SHA-256 code comes from the standard library of Blood, which calls it early and unaudited. The Apple signature is a second, independent check.

Fax installs an update only when an Ed25519 signature of the release key covers the version and the SHA-256 of the archive. The public key is in the build. The private key is in the keychain of the maintainer, where macOS asks before a program reads it, and it is the secret `FAX_UPDATE_PRIVATE_KEY` of the GitHub environment `release`, which only jobs for tags `v*` can use. It is not a repository secret, because each person with write access to the repository can read the repository secrets in a workflow run that they start. A person who can approve the job of the environment `release`, or who has the private key, can sign an update that each Fax installs after a click. `RELEASING.md` says what to do when the key is lost or stolen. There is no revocation.

Each release after 0.10.1 has a Developer ID signature with the hardened runtime, and Apple notarized it. When such a version installs an update, the update must also have a Developer ID signature of the same Apple team. 0.10.1 and older versions have an ad-hoc signature. For them, the release signature is the only check of who made an update, and `codesign --verify --strict --deep` checks only that the new bundle is intact. Fax writes the update itself, so it has no quarantine attribute, and Fax never removes that attribute from a file.

The certificate and the notary key are also in the keychain of the maintainer and are secrets of the environment `release`. The step of the workflow that uses them compiles nothing, keeps the certificate in a temporary keychain and deletes it at its end.
