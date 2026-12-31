# Releasing Fax

A release is a Git tag `v<version>` and a GitHub Release with four files:

- `Fax-<version>.dmg`: the disk image for the first install.
- `Fax.tar.gz`: the app for the update in the app.
- `Fax.tar.gz.sig`: the signature of `Fax.tar.gz` with the release key.
- `SHA256SUMS`: the SHA-256 of `Fax.tar.gz` and of the disk image.

`scripts/release` makes the release on your Mac. The workflow "Release" (`.github/workflows/release.yml`) does the same steps on GitHub. It is the fallback, because GitHub often has no free macOS runner. It starts only by hand. The app finds the release with its update check, verifies the signature with the public key in the app, and installs it after the user clicks Install. See `docs/updates.md`.

A release has no Google client. Each user creates a client and types it on the setup screen of the app (see "Google setup" in `docs/setup.md`). The script and the workflow use no Google client, and they stop when the app contains a Google client ID or client secret.

A release has a Developer ID signature, and Apple notarizes it. The script and the workflow stop when a credential is missing or when Apple does not accept the app. 0.10.1 and older versions have an ad-hoc signature.

## The first release with Blood

Fax 0.12.0 and older are a Rust app for macOS 13 and later. The Blood app needs macOS 15. The update of a Rust version does not look at the macOS version: on macOS 13 or 14 it installs an app that does not start. There is no further Rust version to prevent this. So make the first Blood version a preview. In the notes of the preview and of the first full release, say that Fax needs macOS 15 and that users on macOS 13 and 14 must not install the update and must stay on 0.12.0.

## Set up the release key once

The release key is an Ed25519 key pair. The private key signs each release. The public key goes into each build. An app installs only an archive that the private key signed for that version.

1. On your Mac, in the repository, make the key pair in a folder outside the repository:

   ```sh
   scripts/update-key new ~/fax-release-key.txt
   ```

   The command writes the private key to the new file `~/fax-release-key.txt` (mode 0600) and prints only the public key: 64 hex characters.
2. Copy the private key into a password manager, for example as a secure note. This is your backup. Without it you cannot sign an update that existing apps accept.
3. In GitHub, open the repository, **Settings › Environments › New environment**, and make the environment `release`.
   - **Deployment branches and tags**: choose "Selected branches and tags" and add a rule of type **Tag** with the pattern `v*`. Then only a tag `v…` can run a job in this environment.
   - **Required reviewers**: add yourself and turn on "Prevent self-review" if a second person releases. Then each release waits until a reviewer approves it, and only then does the job get the key.
   - The repository is public, so these settings work on each GitHub plan. In a private repository, GitHub Free has no required reviewers, no deployment branch and tag rules and no environment secrets ([Deployments and environments](https://docs.github.com/en/actions/reference/workflows-and-actions/deployments-and-environments)).
4. In the environment `release`, under **Environment secrets**, add `FAX_UPDATE_PRIVATE_KEY` with the content of `~/fax-release-key.txt`. Do not make it a repository secret: "Any user with write access to your repository has read access to all secrets configured in your repository" ([Secure use reference](https://docs.github.com/en/actions/reference/security/secure-use)). An environment secret goes only to jobs of that environment, after its rules and reviewers.
5. In **Settings › Secrets and variables › Actions › Variables**, add the repository variable `FAX_UPDATE_PUBLIC_KEY` with the 64 hex characters. It is public, so a variable is correct.
6. Delete `~/fax-release-key.txt` with `rm -P ~/fax-release-key.txt`. The key is now only in the password manager and in the environment secret. "Set up your Mac once" puts it into your keychain too.

Never put the private key in the repository, in an issue, in a chat, in a log or in a build. The script and the workflow pass it only to the step that signs the archive, and the tool never prints it.

## Set up the Apple signature once

You need an active membership in the Apple Developer Program.

1. Make the certificate. In Keychain Access, choose **Certificate Assistant › Request a Certificate From a Certificate Authority**, and save the request to disk. On the [certificates page](https://developer.apple.com/account/resources/certificates/list), add a certificate of the type **Developer ID Application**, and upload the request. Download the certificate and open it.
2. In Keychain Access, under **My Certificates**, export the certificate with its private key as a `.p12` file with a strong password.
3. Make the notary key. In [App Store Connect](https://appstoreconnect.apple.com/access/integrations/api), under **Users and Access › Integrations**, generate a **team key** with the role **Developer**. Download the `.p8` file. Apple gives it only once. Note the Key ID and the Issuer ID.
4. Put the two files and the password into the password manager.
5. Set the three secrets in the environment `release`, not in the repository. `gh` asks for the password, so that it does not go into the shell history:

   ```sh
   base64 -i certificate.p12 | gh secret set FAX_SIGN_CERTIFICATE --env release
   gh secret set FAX_SIGN_CERTIFICATE_PASSWORD --env release
   gh secret set FAX_NOTARY_KEY --env release < AuthKey_XXXXXXXXXX.p8
   ```

6. Set the two variables. They are not secret:

   ```sh
   gh variable set FAX_NOTARY_KEY_ID --body <Key ID>
   gh variable set FAX_NOTARY_ISSUER_ID --body <Issuer ID>
   ```

7. Do "Set up your Mac once". Then delete the `.p12` and `.p8` files from the disk.

When the certificate expires, make a new one for the same Apple team and replace the first two secrets. Never release with the certificate of another team: the apps in use refuse such an update.

## Set up your Mac once

`scripts/release` needs Xcode, `gh` with a login, and three items in your login keychain.

1. The **Developer ID Application** certificate with its private key. `security find-identity -v -p codesigning` shows it. If it is not there, open the `.p12` file from the password manager.
2. The notary key. Save the `.p8` file from the password manager to the disk. Then make the profile `fax-notary`, and delete the file:

   ```sh
   xcrun notarytool store-credentials fax-notary --key AuthKey_XXXXXXXXXX.p8 \
       --key-id "$(gh variable get FAX_NOTARY_KEY_ID)" --issuer "$(gh variable get FAX_NOTARY_ISSUER_ID)"
   ```

3. The release key. The command asks for the key two times. Paste it from the password manager. The key does not go into the shell history:

   ```sh
   security add-generic-password -a fax -s fax-update-key -T "" -w
   ```

   With `-T ""`, macOS asks you each time that a program reads the key. In that dialog, click **Allow**. Do not click **Always Allow**: then each program that you run could read the key with `security` and sign an update.

## Make a release

1. Set the new version in `src/update.blood` (`pub const VERSION: str = "0.2.0"`), and merge the change into `main` with a pull request.
2. Tag the merge commit on `main` and push the tag:

   ```sh
   git switch main && git pull
   git tag v0.2.0
   git push origin v0.2.0
   ```

3. Run the script in a terminal:

   ```sh
   scripts/release 0.2.0
   ```

4. The script clones the tag from GitHub, so local changes are not in the release. It builds with the SDK of the Xcode on your Mac. It:
   - stops when the tag is not `v` and the version in `src/update.blood`, when the version is not `MAJOR.MINOR.PATCH` or `MAJOR.MINOR.PATCH-preview.N`, when the tag is not on `main`, when a credential is missing, or when GitHub has this release or a run of the workflow for it;
   - builds `Fax.app` with `scripts/build-app` and the public key, and without a Google client;
   - stops when the app contains a Google client ID (`.apps.googleusercontent.com`) or client secret (`GOCSPX-`);
   - adds the share extension, signs it and `Fax.app` with the Developer ID, sends it to Apple, waits for the answer and puts the ticket into the app (`scripts/sign-app`). This usually takes a few minutes. The step stops after 45 minutes, or when Apple does not accept the app, and prints the log of Apple;
   - makes `Fax.tar.gz` and signs it with the release key;
   - reads the archive back with the code of the app: the signature, the extract, the version and the bundle id in `Info.plist`, and then the code signature and the ticket of Apple in the result. An archive that the app would refuse stops the release here, not on the Mac of a user. A link or a special file in the bundle stops it with "The archive has a link or a special file";
   - makes the disk image `Fax-<version>.dmg` (volume "Fax", with `Fax.app` and a link to `/Applications`) with `hdiutil`, and checks it with `hdiutil verify`;
   - makes `SHA256SUMS`;
   - asks you for the version. Before your answer, you can open the app and look at it. Another answer stops the script, and nothing is published;
   - creates the GitHub Release with notes that GitHub makes from the pull requests, and the four files.
5. Open the release page and check the notes and the four files.

To make the release on GitHub instead, replace step 3 with `gh workflow run release.yml --ref v0.2.0`, and approve the job of the environment `release` in the Actions tab. The workflow does the same steps, but it does not ask before it publishes. It builds with the SDK of its runner.

## Make a preview

A preview is a release for the users on the update channel Preview. Its version is the next full version with `-preview.N`, and N starts at 1: `0.10.0-preview.1`, `0.10.0-preview.2`, then `0.10.0`. Do the steps of "Make a release" with this version in `src/update.blood` and in the tag. The script marks the release as a pre-release, so the latest release on GitHub and the channel Stable do not change.

- The script stops at another pre-release part, such as `-rc.1`, because the app cannot read it.
- The first full version with the channels is 0.10.0. An older version never offers a preview: install the first preview from its release page by hand.
- To withdraw a full release, mark it as a pre-release on GitHub. Then no channel offers it. To withdraw a preview, delete its GitHub Release and keep the tag.
- The notes of a full release start at the last full release, so they also have the changes of its previews.

## Rules

- Never move or delete a tag of a published release. Make a new version.
- The version only goes up. The app installs a release only when its version is higher than the running version. The signature covers the version, so an old archive cannot come back under a new number.
- Never give the workflows a Google secret. Each person can download a release, and each signed-in GitHub user can download the artifacts of a run. A build with a Google client is for a private build on your Mac only. See "Builds with a Google client" in `docs/setup.md`.

## Rotate the key

Each app has one public key, the key of its build. A new key works only in apps that have it. So a rotation needs one release that the old key signs and that carries the new public key:

1. Make a new key pair as in "Set up the release key once", step 1. Keep the old private key until step 4.
2. Set the variable `FAX_UPDATE_PUBLIC_KEY` to the new public key. Keep the old private key in `FAX_UPDATE_PRIVATE_KEY` and in your keychain.
3. Release a version. The old key signs it, so the apps in use install it, and it contains the new public key.
4. Put the new private key into `FAX_UPDATE_PRIVATE_KEY` and into your keychain (`security delete-generic-password -s fax-update-key`, then the command in "Set up your Mac once"), and delete the old private key from the password manager.
5. Release the next version. The new key signs it.

The update check offers only the newest release of the channel. A user who did not install the release of step 3 before step 5 sees the release of step 5, and the install fails with "The signature of the update is not valid". That user downloads the new version from the release page and installs it by hand once.

## A lost or stolen key

This design has no revocation. An app trusts the key of its build until the user installs a build with another key.

- **Lost key** (no backup): you cannot sign an update that the apps in use accept. Make a new key pair, set the secret, the keychain item and the variable, and release. Each user must download that release from the release page and install it by hand. Say so in the release notes.
- **Stolen key**: a person with the key can sign an archive. To get it onto a Mac, they must also publish it as a release of `dlhck/fax`, because the app downloads only from `https://github.com/dlhck/fax/releases/download/`, or break TLS. Do this at once: delete the secret `FAX_UPDATE_PRIVATE_KEY` and the keychain item `fax-update-key`, check the releases and the people with write access to the repository, make a new key pair, set the secret, the keychain item and the variable, and release. Each user must download that release and install it by hand, because an update that the stolen key signs looks valid to the old apps. Tell the users in the release notes.

## The first real test with two versions

The tests cover the parts: the signature, the archive reader, the swap and the restore, in temporary folders. They cannot do a real update from end to end. Do this once. The repository must be public, because a private repository gives the app no release:

1. Do "Set up the release key once".
2. Release `v0.2.0` (the first version with the install).
3. Download `Fax-0.2.0.dmg` from the release page in Safari. Check it against `SHA256SUMS` with `shasum -a 256`. Open it, and drag `Fax.app` to the `Applications` link. Open Fax. Expected: macOS asks once if you want to open an app from the internet. Click **Open**. Expected: the setup screen, because a release has no Google client. Type your client ID and client secret, and sign in.
4. In Fax, press `⌘,`. Expected: "Version 0.2.0".
5. Release `v0.2.1`.
6. In Fax, press `⌘⇧U`. Expected: the notice "Fax 0.2.1 is available" with Release notes and Install.
7. Press `c` and type a word. Click **Install**. Expected: "Installing Fax 0.2.1…", then "Fax 0.2.1 is installed" with Restart.
8. Click **Restart**. Expected: the status line says "Send or close the message first, then restart". Close the message, and discard it.
9. Click **Restart**. Expected: Fax quits and opens again in a few seconds. `⌘,` shows "Version 0.2.1". macOS shows no Gatekeeper prompt.
10. In Terminal: `xattr -l /Applications/Fax.app` shows no `com.apple.quarantine`, and `codesign --verify --strict --deep /Applications/Fax.app` passes. `ls -a /Applications | grep fax-update` shows nothing.
11. **Keychain check.** Expected: after the restart, macOS does not ask for access to the keychain items of Fax, and Fax works without a new sign-in. An update from 0.10.1 or an older version is different: macOS asks once for each item. Click **Always Allow**. If you see something else, correct "Keychain" in `docs/updates.md`.
12. **Read-only place.** Copy `Fax.app` to `~/Downloads` with Finder, run `xattr -w com.apple.quarantine "0081;00000000;Safari;" ~/Downloads/Fax.app`, and open it from there. If macOS runs it from a translocated copy, the notice of a newer release says "Fax runs from a read-only place. Move it to Applications" and offers only Release notes.
13. **Bad signature.** Optional, before the repository has users: make a full release `v0.2.2` by hand, without the workflow, with a changed `Fax.tar.gz` and the `.sig` of `v0.2.1`. Install must fail with "The signature of the update is not valid", and `/Applications/Fax.app` must stay 0.2.1. Then delete that release and its tag, and do not use 0.2.2 again.
