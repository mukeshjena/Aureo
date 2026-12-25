# Security

## Reporting a problem

Please do not open a public issue. Use
[a private report](https://github.com/mukeshjena/Aureo/security/advisories/new) on GitHub instead and describe:

- what an attacker could do,
- how to see it, best with steps or a small example,
- the version of Aureo and Android.

You can expect a first answer within a week. Once a fix is released, the report is published, and you are named in it if
you like.

## Supported versions

Only the newest release receives fixes.

## Of special interest

- API keys or GitHub tokens that leave the phone or land in logs, backups or the memory
- Text from a web page, a file or the screen that makes Flora or Swift do something the person did not ask for
- Ways around the steps Flora never takes, see [docs/PERMISSIONS.md](docs/PERMISSIONS.md#what-flora-never-does)
- Content of an answer that breaks out of its sandboxed frame
- Files outside a project that are changed or deleted without leave

Swift runs commands without asking in Auto mode. That is on purpose, and Ask mode exists for those who want it
otherwise. What counts as a fault is a command that the [listed limits](docs/FEATURES.md#coding-agent) should have
stopped.

## Is my download genuine?

Every release lists the SHA-256 of its files. All releases are signed with the same key, whose certificate has this
SHA-256:

```
e403e1b5552b1f7912786e47a46620d4e2b19a61ecd09780ecdb0316169ff84e
```

`apksigner verify --print-certs Aureo-1.0.0.apk` shows the one of your file.
