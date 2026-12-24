# Contributing to FAQE

A stronger baseline, a missing hardware comparison and a wrong score are all worth reporting.

[README](README.md) · [Documentation](docs/README.md) · [Changelog](CHANGELOG.md)

## Report a problem

[Open an issue](https://github.com/Porismo/Faqe/issues/new) with the output of `faqe --version`, your platform, a minimal input and what you expected. Report security issues [privately](https://mikkokotila.com/contact/).

## Propose a change

1. Follow the [installation instructions](README.md#install) and create a branch from the latest `main`.
2. Keep the change focused on one result. For a new or revised solver, follow [Adding algorithms](docs/adding-algorithms.md) and the [pull request checklist](.github/pull_request_template.md).
3. Run the [checks](#checks) and note which ones you ran.
4. Open a pull request with a [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) title. Say what changed and how you checked it. Add a line to the [changelog](CHANGELOG.md) if a reader would notice the change.

Merging needs an approval from someone other than the last person to push.

## Checks

```sh
cargo test --release --locked
```

A change to a solver also needs the [release audit](docs/standalone.md), which can take tens of minutes.
