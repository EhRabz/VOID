# The service that takes VOID's reports

VOID sends a report here, a summary with the session's whole log below it, packed into a zip file, and this files it in a private GitHub repository: `version/engine/kind/date_time_number.zip`. The kinds are `ok`, `crash`, `nostart` (the game did not start) and `sent` (the player pressed Send log). It runs on Cloudflare Workers, whose free plan takes 100,000 requests a day.

The key for GitHub is only ever in Cloudflare. **Never put it in VOID, in a file of this folder or in a chat.**

## Set it up once

1. On GitHub, make a **private** repository called `VOID-reports`, with a README in it. If you choose another name, change `REPOSITORY` in `wrangler.toml`.
2. On GitHub, open Settings → Developer settings → Personal access tokens → Fine-grained tokens and make a new one. Under Repository access, choose **only** `VOID-reports`. Under Permissions, set **Contents** to **Read and write**, and nothing else. Copy the key. Note when it runs out: reports stop then until there is a new one.
3. Make a free account at cloudflare.com.
4. Open a terminal in this folder and put the service online. The browser opens once to sign in, and you may be asked to choose a name for your address:

   ```powershell
   npx wrangler@4 deploy
   ```

   It prints the address, such as `https://void-reports.yourname.workers.dev`.
5. Give the service the key. Paste it when asked; it isn't shown:

   ```powershell
   npx wrangler@4 secret put GITHUB_TOKEN
   ```

6. Put the address on a line of its own in `launcher/src-tauri/reports-address.txt` and build VOID.

After a change to `worker.js`, run `npx wrangler@4 deploy` again. The key stays.

Without an address in that file, VOID asks nobody for reports and shows no Send log button. Copy log works either way.

## Try it

Press **Send log** in VOID's Console. A file should appear in the repository under `sent`. If VOID says the service did not take it (502), the key or the repository's name is wrong. `npx wrangler@4 tail` shows what GitHub answered.

## Turn it off

`npx wrangler@4 delete` takes the service offline. VOID then says in its Console that no report was sent, and nothing else changes for the player.

Anyone can find the address in VOID and send texts to it. They can only add files to this one repository, five a minute from one connection. Treat what is in a report as something from a stranger.

An hour of play makes about 7 MB of log, and about 0.7 MB when packed. To read one, download the zip file and open it; `void-log.txt` is in it. GitHub advises to keep a repository under 5 GB: when it gets that large, make a new private one, give the key access to it, and change `REPOSITORY` in `wrangler.toml`.
