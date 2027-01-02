# Releasing

For maintainers.

## Publish a version

1. Write what is new for users into `apps/desktop/src-tauri/news.md`, in Vietnamese and below that in English. Keep its two headings and add no others, and tell the same in both parts. The app shows this text, and the release begins with it.
2. Add the same to [CHANGELOG.md](../CHANGELOG.md), in English, under the new version.
3. Set the version, commit and push:

   ```bash
   npm --prefix apps/desktop version 0.2.0 --no-git-tag-version
   ```

4. Wait until CI is green.
5. On GitHub, open **Actions**, choose **Release** and press **Run workflow**. It builds the installers for Windows and for both kinds of Macs without any cache, installs them on fresh machines, writes documents with the app, and leaves a draft. That takes about 50 minutes, most of them for Macs with an Intel chip. Until the draft is there, do not push changes in `.github/workflows`: GitHub then refuses to make the draft (`Resource not accessible by integration`).
   If a job fails for a reason outside of Fuku, choose **Re-run failed jobs**. What has been built already is kept.
6. Read the draft under **Releases** and press **Publish release**. Nobody can see it before that.

The app tells users about the new version when it starts, or within a few hours while it is open. It ignores drafts and pre-releases. With a [key for updates](#updates-from-within-the-app), it can also install it.

Versions follow [Semantic Versioning](https://semver.org). Before 1.0, a minor version can change how things work, but projects written by older versions must always open.

## Updates from within the app

The app downloads a new version when the user asks for it, checks its signature, and installs it when the user agrees to start Fuku again. The signature is not the one that Windows or macOS look for: it only proves to Fuku that the package comes from its makers. Each signature also names its version, so that nobody can offer an old version as a new one.

The public half of the key is `pubkey` in `tauri.conf.json`. A build without it, such as one of a fork, sends its users to the download page instead. This is how the key was made, and how a fork makes its own:

1. On your own computer, make a pair of keys with a password:

   ```bash
   npx @tauri-apps/cli signer generate -w fuku-update.key
   ```

2. At GitHub, under **Settings → Secrets and variables → Actions**, add the content of `fuku-update.key` as the secret `TAURI_SIGNING_PRIVATE_KEY`, and the password as `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
3. Put the content of `fuku-update.key.pub` into `plugins.updater.pubkey` in `apps/desktop/src-tauri/tauri.conf.json`, and commit it. This half is public.
4. Keep the private key and the password in a safe place, such as a password manager. **Whoever loses them cannot update the apps that are out there**, and whoever gets them can make packages that these apps install.

The release workflow then signs the packages with `apps/desktop/updates.mjs`, checks them with the public key, and adds `latest.json`. Versions up to 0.1.10 cannot update themselves. Their users have to install the next version by hand once.

## Code signing

Without a signature, Windows warns people who install Fuku. The workflow is ready for the free programme of the [SignPath Foundation](https://signpath.org), but **has never been run with a real account**. The [code signing policy](../CODE_SIGNING.md) explains who approves what.

A signature does not remove the warning at once: SmartScreen also looks at how often a file has been downloaded ([Microsoft](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation)). Only apps from the Microsoft Store never show it.

After the project has been accepted:

1. At SignPath, create a project with the slug `fuku`, connect it to this repository and to GitHub Actions, and use this configuration for artifacts:

   ```xml
   <artifact-configuration xmlns="http://signpath.io/artifact-configuration/v1">
     <zip-file>
       <pe-file-set>
         <include path="*.exe" product-name="Fuku" />
         <for-each>
           <authenticode-sign />
         </for-each>
       </pe-file-set>
     </zip-file>
   </artifact-configuration>
   ```

2. At GitHub, under **Settings → Secrets and variables → Actions**, add the secret `SIGNPATH_API_TOKEN` and the variable `SIGNPATH_ORGANIZATION_ID`. If the slugs differ, also set `SIGNPATH_PROJECT` and `SIGNPATH_POLICY`.
3. Run **Release** as usual. It sends `Fuku.exe` and then the installer to SignPath, and waits until somebody approves each of them there. If a signature is not valid, no draft is made.
4. Change the status in `CODE_SIGNING.md`, and what the README and the security documents say about signatures.

The uninstaller is not signed separately.

### macOS

The app for macOS has a seal without a name (`signingIdentity` is `-` in `tauri.macos.conf.json`). Without any seal, Macs with an Apple chip would call the app damaged. As it is, people have to allow it once under **System Settings → Privacy & Security**, and macOS may ask again after an update whether Fuku may read the API keys that it has kept.

Only a paid membership in the [Apple Developer Program](https://developer.apple.com/programs/) removes both. Tauri can then sign and notarise the app; see [its guide](https://v2.tauri.app/distribute/sign/macos/).
