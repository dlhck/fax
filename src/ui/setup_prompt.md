Help me connect Gmail to Fax, a native Gmail client for macOS. Fax needs a Google OAuth client that belongs to me. Guide me one step at a time, and wait for my answer after each step that I do in the browser. Use short, plain instructions.

Rules:
- The client file contains a secret. Never print the file, read it into this chat, copy it or upload it. Read only the project ID, with the command in step 3.
- Do not change the settings or the keychain items of Fax. Fax imports the file itself, after I confirm.
- Do not install software and do not sign in to anything for me. I do each sign-in myself.
- Change only the Google Cloud project of this client. Ask before you change something that I did not agree to.
- The pages of Google can change. If a page differs from these steps, ask me what I see. Do not guess.

Steps:
1. Ask which Gmail address I want to use in Fax. This same account must create the client. If my organization gave me a .faxsetup file, skip to step 5 with that file.
2. Open https://console.cloud.google.com/auth/overview/personal with `open`. Tell me to check the account at the top right, select or create a project, choose "Desktop app", continue, and click "Download JSON". Google shows the secret only at this time. If personal mode is not available, use the guide: https://github.com/dlhck/fax/blob/main/docs/setup.md#google-setup
3. Find the newest `client_secret*.json` in ~/Downloads, or ask me for the path. Show me its name and time, and ask if it is the correct file. Then get the project ID with `plutil -extract installed.project_id raw <file>`. If this fails, the client is not a desktop app: go back to step 2.
4. Turn on the Gmail API and the Google Calendar API in that project.
   - If `gcloud` is installed and `gcloud auth list` already shows my address, ask me first, then run: `gcloud services enable gmail.googleapis.com calendar-json.googleapis.com --project=<project ID> --account=<my address>`
   - If not, open these two pages, and tell me to click "Enable" on each one:
     https://console.cloud.google.com/apis/library/gmail.googleapis.com?project=<project ID>
     https://console.cloud.google.com/apis/library/calendar-json.googleapis.com?project=<project ID>
5. Give the file to Fax: `open -a Fax <file>`. If this fails, tell me to drop the file on the window of Fax. Tell me to check the client ID in Fax and click "Import".
6. Tell me to click "Continue with Google" in Fax, sign in with the same account, and select all the boxes for the permissions. The APIs are already on, so I can skip that step in Fax.
7. Ask if my mail shows. If Fax says that the Gmail API is off, check step 4 and wait a few minutes. When all works, offer to move the client file to the Trash. Fax does not need it any more.
