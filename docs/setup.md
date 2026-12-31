# Setup

## Requirements

- macOS 15 or later on a Mac with Apple silicon.
- The Blood toolchain in the version of `scripts/install-blood`. Install Blood as [blood-lang.org](https://blood-lang.org/) says, then run `blood toolchain install 0.0.25` and `blood toolchain default 0.0.25`.
- Xcode Command Line Tools (`xcode-select --install`).
- A Gmail or Google Workspace account, and a Google Cloud project for the OAuth client. See [Google setup](#google-setup).
- Optional: a TypeSafe API key for Jev. See [Jev](#jev).

## Build from source

```sh
git clone https://github.com/dlhck/fax.git
cd fax
blood pkg fetch
blood run --release
```

A build from source has no Google client. At the first start, Fax shows a setup screen. Do the steps of [Google setup](#google-setup) and import the JSON file of Google. You can also click **Paste the client ID and the secret instead**, paste both and click **Save**. Or import a setup file of your organization (see [Setup file](#setup-file)). Fax saves the client secret in the macOS keychain and the client ID in `~/Library/Application Support/fax/config.json` with mode 0600. Then click **Continue with Google** and sign in in your browser.

To see Fax before you make a client, click **Try with demo mail** on the setup screen. This shows the app with invented mail. It needs no account, sends no mail and saves no setting. **Connect Gmail** in the sidebar goes back to the setup screen.

`scripts/build-app` builds `Fax.app` in `dist/`. See [Builds with a Google client](#builds-with-a-google-client).

## Google setup

Fax uses the OAuth flow for installed apps: a loopback redirect with PKCE. Each organization or person uses an OAuth client of their own. Fax ships with none.

### For one person

This is for one Google account, personal or Workspace. The client is in "Personal mode": only the account that made it can sign in. It has no consent screen to configure, no "unverified app" screen and no sign-in each week.

1. Open the [Personal mode page](https://console.cloud.google.com/auth/overview/personal) of Google Cloud. Use the Google account that you want to use in Fax. Select or create a project, choose **Desktop app**, and click **Continue**. Then click **Download JSON**. Google shows the client secret only at this time.
2. Drop the JSON file on the setup screen of Fax, or click **Choose file…** (`⌘O`). Click **Import**.
3. Fax now shows links to the Gmail API and the Google Calendar API in the project of your client. Open both and click **Enable** on each page. Fax uses the Calendar API only for the answers to invites.
4. Click **Continue with Google** and sign in with the account that made the client. When Google shows boxes for the permissions, select all of them.

An AI agent on your Mac, such as Claude Code, Codex or Antigravity, can guide you through these steps. The setup screen shows the prompt. Click **Copy agent prompt** and paste the prompt into the agent. The agent opens the pages of Google, can turn on the APIs with `gcloud` if you use it, and gives the file to Fax. You still sign in yourself, and Fax asks before it imports the file. The prompt tells the agent not to read the client secret. The text is in [`agents.blood`](../src/agents.blood).

If the Gmail API is off, the list says so and has a link that turns it on. Fax tries again when you come back to its window. Google can need a few minutes until the change applies.

After the import, Fax does not need the JSON file. It contains the client secret, so delete it.

For a Workspace account, the administrator of the organization can block the access to Gmail. Then the administrator must permit the client, or make a client for the organization.

### For an organization

1. In the [Google Cloud console](https://console.cloud.google.com/), create a project that belongs to the Google Workspace organization.
2. Enable the [Gmail API](https://console.cloud.google.com/apis/enableflow;apiid=gmail.googleapis.com) and the [Google Calendar API](https://console.cloud.google.com/apis/enableflow;apiid=calendar-json.googleapis.com) for the project.
3. Configure the OAuth consent screen (Google Auth Platform, "Audience") as **Internal**. Only the users of the organization can sign in.
4. Create an OAuth client ID of type **Desktop app**, and download its JSON file.
5. Import the JSON file into Fax. Then export a [setup file](#setup-file) for the members of the organization.

### For some other accounts

A Personal client permits one account, and an Internal client permits one organization. For other cases, such as [several accounts](#several-accounts) of your own, use an **External** client with the publishing status "Testing":

1. Do the steps for an organization, but choose **External** in step 3, and add each address that signs in as a test user.
2. Add the scopes to the consent screen (Google Auth Platform, "Data Access"): `https://www.googleapis.com/auth/gmail.modify`, `https://www.googleapis.com/auth/gmail.settings.basic`, `https://www.googleapis.com/auth/userinfo.profile` for the photo of the account, `https://mail.google.com/` for the IMAP signal of new mail, and `https://www.googleapis.com/auth/calendar.events` for the answers to calendar invites.

Each user must sign in again every 7 days.

### What Google says

- **The client secret of a desktop app is not a secret.** "Desktop apps are public clients and cannot keep secrets confidential. Always use PKCE" ([OAuth 2.0 for iOS & Desktop Apps](https://developers.google.com/identity/protocols/oauth2/native-app)). "In this context, the client secret is obviously not treated as a secret" ([Using OAuth 2.0](https://developers.google.com/identity/protocols/oauth2)). The same page marks `client_secret` as "Optional" in the token requests. Fax always sends it.
- **Both scopes are restricted.** The [Gmail API scopes](https://developers.google.com/workspace/gmail/api/auth/scopes) page lists `gmail.modify` ("Read, compose, and send emails from your Gmail account") and `gmail.settings.basic` ("See, edit, create, or change your email settings and filters in Gmail") in the table of restricted scopes. Restricted scopes "provide wide access to Google user data and require restricted scope OAuth App Verification". Fax needs `gmail.modify` to read, label, archive, trash and send mail. It does not permit a permanent delete, so Fax never deletes mail. `gmail.settings.basic` is for Gmail filters.
- **`https://mail.google.com/` is restricted too.** The scopes page describes it as "Read, compose, send, and permanently delete all your email from Gmail". "The scope for IMAP, POP, and SMTP access is https://mail.google.com/" ([OAuth 2.0 mechanism](https://developers.google.com/workspace/gmail/imap/xoauth2-protocol)). Fax uses it only to sign in to IMAP for the signal of new mail (see [Sync and Gmail quota](sync-and-quota.md)). The Gmail API requests still use `gmail.modify`, so Fax never deletes mail permanently. A sign-in from before this scope keeps the check each minute. Sign out and sign in again to turn the signal on. When the consent screen does not have this scope, or the user does not grant it, the sign-in works without the signal.
- **`calendar.events`** is described as "View and edit events on all your calendars" ([Calendar API scopes](https://developers.google.com/workspace/calendar/api/auth)). Fax uses it to find the event of an open invite and to set your answer (see [Calendar invites](mail.md#calendar-invites)). It never deletes an event. A sign-in from before this scope shows invites without the answer buttons. Sign out and sign in again to turn them on. When the project does not have the Calendar API, the card says "The Google Calendar API is off for this Google client". To turn it on, click **Turn on the Google Calendar API** on the card, and click **Enable** on the page of Google. Then open the invite again. Google can need a few minutes until the change applies.
- **`userinfo.profile` is not sensitive.** It gives the name and the photo of the account. Fax uses only the photo, in the sidebar. A sign-in from before this scope has no photo: the sidebar shows the initial. Sign out and sign in again to get the photo.
- **Personal.** "Projects configured with a user type of Personal limit authorization requests exclusively to the single Google Account that created the application." They "do not display the unverified app screen" and "do not require OAuth app verification". The limit of 100 users and the end of the sign-in after 7 days do not apply ([Manage App Audience](https://support.google.com/cloud/answer/15549945)). You choose this type when you configure a new project. A project cannot change to it or from it later ([Get started](https://support.google.com/cloud/answer/15544987)).
- **Internal.** "For apps used only internally by your Google Workspace organization, scopes aren't listed on the consent screen and use of restricted or sensitive scopes doesn't require further review by Google" ([Configure the OAuth consent screen](https://developers.google.com/workspace/guides/configure-oauth-consent)).
- **External in testing.** At most 100 test users. "Authorizations by a test user will expire seven days from the time of consent", and so does the refresh token ([Manage App Audience](https://support.google.com/cloud/answer/15549945), [token expiration](https://developers.google.com/identity/protocols/oauth2#expiration)). You must sign in again each week.
- **External in production.** A restricted scope needs OAuth app verification, again each year ([Unverified apps](https://support.google.com/cloud/answer/9110914)). An app that can reach the data through a server of its own also needs a security assessment (CASA) each year ([Restricted scope verification](https://developers.google.com/identity/protocols/oauth2/production-readiness/restricted-scope-verification)). Until then, Google shows the "unverified app" screen, and at most 100 new users can sign in ([Unverified apps](https://support.google.com/cloud/answer/7454865)).

## Configuration

Fax reads the Google client from the first source that has a client ID:

1. The environment variables `FAX_GOOGLE_CLIENT_ID` and `FAX_GOOGLE_CLIENT_SECRET`.
2. `~/Library/Application Support/fax/config.json`:

   ```json
   {
     "google_client_id": "…apps.googleusercontent.com",
     "typesafe_api_key": "…"
   }
   ```

   The client secret of this client is in the macOS keychain (service `fax`, account `google-client-secret`). The setup screen and an import save the secret there. An older version of Fax wrote `google_client_secret` into `config.json`. At the first start, Fax moves it into the keychain: it writes the keychain item, then removes the secret from the file. When a step fails, Fax uses the secret of the file and tries again at the next start.

3. The client of the build, if the build has one.

The client ID and the secret come from the same source. A source with an ID and no secret is an error. Fax keeps the refresh token in the macOS keychain. **Sign out** in the settings removes it.

### Several accounts

Click your name at the top of the sidebar to open the list of accounts. **Add account** opens the sign-in for one more Gmail account. `⌘1` to `⌘9` show an account at once (see [Keys](keys.md)).

- **All accounts run.** Each account syncs, sends its scheduled mail and notifies, also while another account shows. A red dot next to your name says that another account needs you: Google ended its session, or a late scheduled message waits for your answer.
- **The Google client.** A new account uses the client of the app. This is correct for an Internal client and accounts of one organization, or for an [External client](#for-some-other-accounts) with each address as a test user. A Personal client permits only the account that made it. For another account, click **Use another Google client…** on its sign-in screen, make a client with that account, and give its JSON file to Fax. Only that account uses this client.
- **All inboxes.** With more than one account, **All inboxes** at the top of the sidebar (`⌘0`) shows the inbox of each account in one list, by date. A row has the name of its account. When you open a thread, its account shows in the sidebar, and an answer comes from this account. The other views show the mail of this account only. `⌘1` to `⌘9` and **Inbox** show one account again.
- **What each account has.** The refresh token, the local mail, the contacts, the Jev answers, the smart filters, the held and scheduled messages and the Fax signatures. The templates, the Jev key and all other settings apply to all accounts.
- **One address, one account.** Fax refuses an address that is already in the list.
- **Remove an account.** With more than one account, **Sign out** in the settings removes the account that shows and deletes its data on this Mac, also its Fax signatures. The other accounts stay.
- **Change the client.** An import adds a client for the account that shows, and signs out only this account. When no other account uses the client of the app, the import replaces that client. A new secret of the same client replaces the old secret for all accounts that use it. When you remove the client of the app, Fax signs out all accounts that use it and keeps in the list the one that shows and the accounts with their own client. When you remove the client of one account, only this account signs out, and it uses the client of the app again.
- **Files.** `~/Library/Application Support/fax/accounts.json` (mode 0600) has the number and the address of each account. The first account has its files in `~/Library/Application Support/fax` and `~/Library/Caches/fax`. Account 2 has them in `accounts/2` below these folders, and its token has the keychain name `google-refresh-token-2`. The client ID of an account with its own client is in `client.json` (mode 0600) in the first of these folders, and its secret has the keychain name `google-account-client-secret`, with the number of the account after it from account 2 on.

In the section **Account** of the settings page (`⌘,`), **Sign out** removes the refresh token, and **Remove** removes the client of the account, or the client of `config.json`, and its secret in the keychain, and signs out. Without another client, the setup screen shows. Sign out and Remove delete the data of the account: the Jev answers, the contacts, the smart filters, `held.json`, `scheduled.json` and the [local mail](privacy.md#local-mail). They keep the Jev key, `check_for_updates`, `preview_updates`, `undo_send_seconds`, `show_images` and `theme`. A client of the environment variables or of the build cannot be removed there.

### Theme

The row **Theme** in **General** of the settings page (`⌘,`) sets the colors of the app. Fax writes the choice as `"theme"` to `config.json`:

- `"graphite"`: neutral greys and one blue. This is the default, also for a file without the field or with an unknown value.
- `"orchid"`: pink and plum.
- `"paper"`: warm paper, black ink and the blue of the app icon.

Each theme has light and dark colors. Fax follows the appearance of macOS. A change applies at once, also to the open mail and the editor.

### Setup file

An organization gives the same Google client and Jev key to its members with a setup file: a JSON file with the extension `.faxsetup`.

```json
{
  "version": 1,
  "google_client": { "id": "…apps.googleusercontent.com", "secret": "…" },
  "jev_key": "…"
}
```

Each of `google_client` and `jev_key` is optional, but a file has at least one. The file never holds a token, an account, a mail address or a path. Fax refuses a file with an unknown field, another `version`, a value that is too long, a client ID that is not the ID of a Google OAuth client, or more than 16 kB.

- **Export.** In the section **Data** of the settings page (`⌘,`), click **Export…** (`⌘S`). Choose the parts (`C` for the client, `J` for the Jev key) and press `Enter`. Fax writes the file with mode 0600 to the place that you choose. The file contains the client secret and the Jev key as plain text. Share it in a password manager, not by mail or chat.
- **Import.** Click **Import…** (`⌘O`) in the settings or **Choose file…** (`⌘O`) on the setup screen, drop the file on the setup screen, or open it in Finder. Fax shows the client ID, the last 4 characters of the secret and of the key, and what the import adds or replaces on this Mac. Nothing changes before you press `Enter` or click **Import**. The import saves the secret and the key in the keychain and the client ID in `config.json`, or in the `client.json` of the account (see [Several accounts](#several-accounts)). It sends no request and does not sign in. When it replaces the client of a signed-in account with another client, Fax signs out. When changes [wait for Gmail](mail.md#offline-changes) or messages wait in the [outbox](writing.md#outbox), the first import of such a file does not act: the status line says how many are not in Gmail yet, and a second import in the next 10 seconds goes on and drops them. A client of the environment variables and a Jev key of `TYPESAFE_API_KEY` or `config.json` stay, and the confirmation says so.

The import also reads the JSON file that Google Cloud gives for a new client of the type Desktop app. It takes only the client ID and the client secret from the file. Fax refuses the file of a web application and a file without a client secret.

Finder opens a `.faxsetup` file with Fax only in a build of `scripts/build-app`, which declares the file type in `Info.plist`.

### Builds with a Google client

A release of GitHub has no Google client, and each user does the Google setup above. For a private build on your Mac, a build can carry the client of an organization, so that its users do not do the setup:

```sh
FAX_GOOGLE_CLIENT_ID=… FAX_GOOGLE_CLIENT_SECRET=… scripts/build-app
```

The script puts the two values into the `Info.plist` of the app. It prints only "set" or "not set" for each value. Each person with the app can read the values. Give such a build only to the people that the client is for. For an Internal client, that is the users of the organization. Never put the two values into a secret of the repository: the repository is public, so each person can download a release, and each signed-in GitHub user can download the artifacts of a run.

`scripts/build-app` writes `dist/Fax.app` with an `Info.plist` and the license files, and signs it. Its variables:

| Variable | Use |
| --- | --- |
| `FAX_GOOGLE_CLIENT_ID`, `FAX_GOOGLE_CLIENT_SECRET` | The client of a private build. Set both or neither. |
| `FAX_UPDATE_PUBLIC_KEY` | The public key of the release key, 64 hex characters. Without it, the app offers no install, only the release page. A malformed key fails the build. See [RELEASING.md](../RELEASING.md). |
| `FAX_BUNDLE_ID` | The bundle identifier. Default `io.github.dlhck.fax`. |
| `FAX_VERSION` | The version in `Info.plist`. Default: the version in `src/update.blood`. |
| `FAX_SIGN_IDENTITY` | A "Developer ID Application" identity in your keychain. Without it, the signature is ad hoc, and Gatekeeper blocks the app on other Macs. |
| `FAX_NOTARY_PROFILE` | A profile of `xcrun notarytool store-credentials`. With `FAX_SIGN_IDENTITY`, the script notarizes the app and staples the ticket. |
| `FAX_NOTARY_KEY`, `FAX_NOTARY_KEY_ID`, `FAX_NOTARY_ISSUER_ID` | In place of the profile: the path of an App Store Connect API key (`.p8`), its Key ID and its Issuer ID. |

With `FAX_SIGN_IDENTITY`, the script calls `scripts/sign-app`, which signs and notarizes. You can also run `scripts/sign-app <app>` on an app that you built before. It also adds the [share extension](writing.md#share-from-another-app) (`scripts/add-share-extension`, source in `share-extension/`), which needs the Swift compiler of Xcode. An app with an ad-hoc signature has no share extension, because macOS gives an App Group only to code of a signing team.

`scripts/release` runs the script for a tag `v<version>` and publishes the app on a GitHub Release. The workflow "Release" (`.github/workflows/release.yml`) is its fallback. See [RELEASING.md](../RELEASING.md). The workflow "Build app" (`.github/workflows/build-app.yml`) is for a test build of any branch without a release. It uploads `Fax.zip` for 1 day. All of them build without a Google client, and stop when the app contains one.

The app needs no file next to the binary. The fonts, the icons and the editor script are part of the binary. `scripts/build-app` puts the app icon `assets/icon/Fax.icns` into the bundle.

## Jev

Jev is a classification model of TypeSafe (`api.typesafe.ai`). Each call costs money, so a build never contains a Jev key. Each user adds a key of their own:

1. In the [TypeSafe console](https://console.typesafe.ai/), create an API key.
2. In Fax, press `⌘,`, click the settings button at the bottom of the sidebar, or click **Add key** in the sidebar to open the settings page. Paste the key in the row **Jev key** and click **Save to keychain**. Or import a setup file with a Jev key (see [Setup file](#setup-file)).

Fax reads the key from the first source that has one: the environment variable `TYPESAFE_API_KEY`, then `typesafe_api_key` in `config.json`, then the keychain. **Remove key** in the settings removes only a key in the keychain. Without a key, the sidebar says "Jev is off. Add key", and the inbox threads stay in an "Unsorted" section.
