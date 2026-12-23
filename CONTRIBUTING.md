# Contributing to SES

[简体中文](CONTRIBUTING.zh-CN.md)

Start with a small, reproducible problem. For new features, describe the user action, the proposed TOML or CLI, what happens when disabled and how SES coexists with other desktop services. Keep window management, global shortcuts and monitor arrangement with the compositor.

- Follow [the development guide](manual/development/README.md). Run rustfmt, Clippy with warnings denied and locked workspace tests. Add a regression test that exercises the failure.
- Use a focused [Conventional Commit](https://www.conventionalcommits.org/en/v1.0.0/) for each change, with an imperative subject. Keep moves separate from logic. Avoid unrelated dependency updates.
- Keep mock and native paths consistent. Use private buses and disposable compositors for integration tests. Do not test shutdown, pairing or network changes on a contributor's session.
- Include the reproducer, tests run, limitations and rollback implications in a pull request. Document public changes in English and Simplified Chinese. For visual changes, include before and after renders at matching sizes, changed regions and the reason. For performance changes, include both revisions, identical settings, sampling scope and raw measurements stripped of identifying data.
- Reproduce with synthetic inputs. Remove usernames, paths, addresses, wireless names, tokens, clipboard content, notifications and window titles before sharing. Never post private configurations, real credentials or a security exploit publicly. Use a maintainer's private reporting channel if available.
- Record the source and permission for every asset and adapted excerpt. Submit only work you are entitled to contribute under [GPL-3.0-or-later](LICENSE). Identify third-party material in [the notices](THIRD_PARTY_NOTICES.md) and retain its original terms.
