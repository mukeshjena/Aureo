# Releasing

A release is made by GitHub Actions. Nothing is built or signed by hand.

## Making a new version

1. Raise `version` in `Cargo.toml` and run `cargo check`, so that `Cargo.lock` follows.
2. In `CHANGELOG.md`, give the changes a section `## [1.2.0] - YYYY-MM-DD` and add its link at the end of the file.
3. Bring both to `main`.

The [Release workflow](../.github/workflows/release.yml) sees the new version, checks and builds it, sets the tag
`v1.2.0` and publishes the release with the notes from the changelog.

Pushing the tag yourself works too, and stops with an error if tag and `Cargo.toml` disagree:

```sh
git tag v1.2.0
git push origin v1.2.0
```

A version with a hyphen, such as `1.2.0-beta.1`, becomes a pre-release. A version that was released once is never built
again; fix a fault with a new version.

```mermaid
flowchart LR
    push["New version on main, or a tag"] --> plan["Is it released already?"]
    plan -- no --> check["Format, lints, tests"]
    plan -- no --> build["Build and sign"]
    check --> publish["Release with APK, AAB, check sums, licences"]
    build --> publish
```

## On your phone

With the phone attached and the [GitHub CLI](https://cli.github.com) signed in, this fetches the newest release, checks it
and installs it. Chats and settings stay.

```sh
bash scripts/install_release.sh
```

## The signing key

Android installs an update only if it is signed with the same key as the app on the phone. The key is kept in the
secrets of the repository and is available to the build step alone:

| Secret | Content |
| --- | --- |
| `AUREO_KEYSTORE_BASE64` | The keystore file, as base64 |
| `AUREO_KEYSTORE_PASSWORD` | Password of the keystore and the key |
| `AUREO_KEY_ALIAS` | Name of the key in the keystore |

GitHub does not show secrets again. **Keep a copy of the keystore and its password in a safe place.** If they are lost,
nobody can update the installed apps any more.

In a fork, add a key of your own under the same names. Make one with:

```sh
keytool -genkeypair -keystore my.jks -alias my-key -keyalg RSA -keysize 4096 -validity 10000
gh secret set AUREO_KEYSTORE_BASE64 --body "$(base64 -w0 my.jks)"
gh secret set AUREO_KEYSTORE_PASSWORD
gh secret set AUREO_KEY_ALIAS --body my-key
```
