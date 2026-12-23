# Contributing to SES

[简体中文](CONTRIBUTING.zh-CN.md) · [Build the project](manual/development/README.md) · [Tests](manual/development/testing.md) · [Manual](manual/README.md)

## Report a problem

Tell us what you did, what you expected and what happened. Include `ses --version`, installation method, compositor version and the smallest configuration that shows the issue. For a missing button, it helps to know which screen you used and whether the corresponding panel opens.

Replace personal data with examples. Review screenshots and logs for account names, paths, wireless names, addresses, secrets, clipboard text, notifications and titles. For a security issue use a private maintainer channel when available. Keep sensitive details out of public issues.

## Propose a change

For a feature, describe the action it supports and show the TOML or command you have in mind. Explain how to turn it off and how it coexists with other desktop tools. Window management, global shortcuts and monitor placement belong to the compositor. For a documentation change, edit [both language versions](manual/wiki.md) in the repository.

Write a regression test close to the failure. Keep Native and Mock behavior consistent where they share a contract. Use private buses and disposable compositors for device and session tests. Keep pairing, networking and shutdown tests away from your login. Run rustfmt, Clippy with warnings denied and the locked workspace tests for code changes.

## Open a pull request

Keep each [Conventional Commit](https://www.conventionalcommits.org/en/v1.0.0/) focused, with an imperative subject. Separate file moves from logic changes. Include the reproducer, tests, limitations and rollback implications. For UI changes, show matching before and after images and explain visible differences. For performance changes, give both revisions, settings, measurement scope and anonymized raw results.

Contribute only material you can share under [GPL-3.0-or-later](LICENSE). Cite the origin and permission for each asset or adaptation. Keep original terms and update the [third-party notices](THIRD_PARTY_NOTICES.md).
