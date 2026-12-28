<p align="center">
  <img src="assets/readme/banner.png" alt="Fax. A native Gmail client for macOS." width="1280" />
</p>

<p align="center">
  <a href="https://github.com/dlhck/fax/releases/latest"><img src="https://img.shields.io/github/v/release/dlhck/fax?color=00aaff&label=release" alt="Latest release" /></a>
  <a href="https://github.com/dlhck/fax/actions/workflows/ci.yml"><img src="https://github.com/dlhck/fax/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-00aaff" alt="License: Apache-2.0" /></a>
</p>

Fax is a keyboard-first Gmail client for macOS. It is written in [Blood](https://blood-lang.org/) and draws its interface on the GPU. HTML mail and the editor use the WebKit view of macOS. There is no Electron and no server between you and Gmail.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/readme/thread-dark.webp" />
    <img src="assets/readme/thread-light.webp" alt="The Fax inbox, sorted into Action required and Everything else, with an open email. All messages are invented demo data." width="1280" />
  </picture>
</p>

> [!NOTE]
> Fax is in early development. To read your mail, you need [your own Google OAuth client](#connect-gmail), which you create once in Google Cloud. Read the [limits](docs/limits.md) before you connect an account.

## What it does

- **Keyboard first.** `j` and `k` move, `e` archives, `x` selects, `z` undoes. See [all keys](docs/keys.md).
- **Search.** `⌘K` shows mail in memory at once and adds the results of Gmail. Operators such as `from:` and `has:attachment` work.
- **Works offline.** Archive, star, label and send without a connection. The changes wait on your Mac until it is back.
- **Several accounts.** Change between your Gmail accounts with `⌘1` to `⌘9`, or see all inboxes in one list with `⌘0`. All of them stay in sync. See [which Google client you need](docs/setup.md#several-accounts).
- **Markdown composer.** Write in Markdown, with your Gmail signatures and templates. You can undo a send or [send later](docs/writing.md).
- **Share from other apps.** Send a file from Finder or a link from Safari to a new message with the Share menu. See [Share from another app](docs/writing.md#share-from-another-app).
- **Calendar invites.** Answer an invite next to the agenda of that day.
- **Optional AI sorting.** With a [Jev](docs/setup.md#jev) key, Fax sorts the 50 newest inbox threads into "Action required" and "Everything else". You can also describe a [smart filter](docs/triage.md#smart-filters) in plain words. Without a key, Fax sends no mail to an AI service.

<table>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/readme/search-dark.webp" />
        <img src="assets/readme/search-light.webp" alt="The search palette with the operators from:maya and label:clients" />
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/readme/invite-dark.webp" />
        <img src="assets/readme/invite-light.webp" alt="A calendar invite with its guests, the answer buttons and the agenda of the day" />
      </picture>
    </td>
  </tr>
</table>

## Install a release

You need macOS 15 or later and a Mac with Apple silicon. Fax 0.12.0 is the last version for macOS 13 and 14.

1. Download `Fax-<version>.dmg` from the [latest release](https://github.com/dlhck/fax/releases/latest). `SHA256SUMS` has its SHA-256.
2. Open the disk image and drag `Fax.app` to `Applications`.
3. Open Fax. When macOS asks if you want to open an app from the internet, click **Open**.

> [!IMPORTANT]
> Apple did not notarize 0.10.1 and older versions, so macOS blocks them at the first start. Open **System Settings › Privacy & Security** and click **Open Anyway** next to the message about Fax.

Fax looks for new versions and [updates itself](docs/updates.md) when you click **Install**. It checks an Ed25519 signature first.

## Try it without an account

In versions after 0.10.1, click **Try with demo mail** on the first screen. Fax then shows invented mail. It sends nothing and saves nothing. **Connect Gmail** in the sidebar goes back to the setup.

You can also start the demo from the source code. You need the [Blood toolchain](docs/setup.md#requirements) and the Xcode Command Line Tools.

```sh
git clone https://github.com/dlhck/fax.git
cd fax
blood pkg fetch
FAX_DEMO=1 blood run --release
```

## Connect Gmail

Fax has no shared Google client, so you create one in Google Cloud. The app shows the steps with links to the pages of Google Cloud, and [Google setup](docs/setup.md#google-setup) explains each one.

A Personal client permits one Google account. For more accounts, see [Several accounts](docs/setup.md#several-accounts). A Google Workspace organization can make one client for all its members and share it with a [setup file](docs/setup.md#setup-file).

## Privacy

Fax has no server and no analytics. It talks to Google, to GitHub for updates, and to TypeSafe only if you add a Jev key. Tokens and keys are in the macOS keychain. Mail loads remote images by default, and you can turn this off in the settings. [Privacy](docs/privacy.md) lists each service and each file on your Mac.

## Documentation

- [Setup](docs/setup.md): Google, Jev, themes, configuration and builds
- [Mail](docs/mail.md), [Writing](docs/writing.md), [Triage and smart filters](docs/triage.md), [Notifications](docs/notifications.md)
- [Keys](docs/keys.md) and [Limits](docs/limits.md)
- [Privacy](docs/privacy.md), [Updates](docs/updates.md), [Sync and Gmail quota](docs/sync-and-quota.md)

## Contribute

Report a bug or an idea in the [issues](https://github.com/dlhck/fax/issues), or press `⌘⇧I` in the app. [CONTRIBUTING.md](CONTRIBUTING.md) has the build, the tests and the screenshot rule. Report a security problem as [SECURITY.md](SECURITY.md) says.

## License

[Apache License 2.0](LICENSE). Copyright David Höck. [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) lists the licenses of the libraries, the fonts and the icons.

Fax is not affiliated with Google. Gmail is a trademark of Google LLC.
