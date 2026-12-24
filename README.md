# FAQE

FAQE runs eleven classical solvers on a laptop and scores them against archived results from quantum hardware, for researchers and engineers who want to know what a quantum result is worth.

## Why FAQE?

How close can a laptop get to a result measured on quantum hardware? A published score means little without a classical one beside it that you can run yourself. FAQE is for people who have to judge such a claim, or who only need the answer and wonder whether a quantum computer would help.

A quantum SDK lets you submit a job to hardware. FAQE goes the other way: it solves the same task on your machine, offline and without credentials, and scores both results with the same metric.

**What it leaves out.** FAQE never submits a quantum job. Each benchmark measures one outcome, such as cut weight or energy error. Some comparisons cover only a published special case, and backtracking has no matching hardware result. The [evidence limits](docs/discovery.md) are stated per task.

## Demonstration

Split 34 vertices into two sides so that as many of the 49 edges as possible run between them. [This request](examples/cut.json) describes the graph, and the solver colors it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/figures/demonstration-night.svg">
  <img src="docs/figures/demonstration-paper.svg" width="480" alt="A graph of 34 vertices in two colors. Solid edges join different colors and dotted edges join equal ones.">
</picture>

```console
$ faqe solve < examples/cut.json
{"answer":[0,0,0,0,1,0,0,0,1,0,0,0,0,1,1,0,1,0,0,1,1,0,1,1,1,1,1,1,1,1,0,1,1,1],"best":42.0,"mode":"solve","task":"maxcut"}
```

Forty-two edges cross. The seven dotted ones do not.

## Status

- **Version.** 0.3.2, pre-1.0.
- **Maturity.** Actively maintained. Requests and results can still change between minor versions.
- **Platforms.** macOS 15 on Apple silicon and Linux on x86-64, both tested by [CI](https://github.com/Porismo/Faqe/actions/workflows/test.yml).
- **Maintainer.** [Mikko Kotila](https://github.com/mikkokotila), as part of [Porismo](https://github.com/Porismo).
- **Changes.** See the [changelog](CHANGELOG.md).

## Install

You need Git, [rustup](https://rustup.rs/) and a system linker. The checkout pins Rust 1.100.0.

```sh
git clone https://github.com/Porismo/Faqe.git
cd Faqe
cargo install --locked --path .
```

[Prebuilt binaries](docs/guide.md#install-a-prebuilt-binary) need neither Rust nor Python.

## Quickstart

Run the built-in example of any task, then compare one task with the archived hardware runs. Both work offline.

```sh
faqe example maxcut
faqe benchmark maxcut
```

The first prints `"best":6.0` for a graph with four vertices. The second takes a few seconds and reports a `local` and a `hardware` score, where higher is better.

## Usage

| To | Run |
| --- | --- |
| Solve your own input | `faqe solve < request.json` |
| See the request format and an example of each task | `faqe catalog` |
| Try all eleven tasks | `faqe example` |
| Compare every task with its archive | `faqe benchmark all` |
| Serve the solvers to an agent | `faqe mcp` |

The tasks are `maxcut`, `independent_set`, `knapsack`, `spin`, `nitrogen`, `rcs`, `backtracking`, `polynomial_learning`, `simon`, `amplitude_estimation` and `group_testing`. The first three are heuristics, so their answers are good but not proved optimal.

**Full documentation:** [Guide](docs/guide.md) · [Reference](docs/reference.md) · [All pages](docs/README.md)

## Help

- **Questions.** Ask in [GitHub Issues](https://github.com/Porismo/Faqe/issues).
- **Bugs.** [Open an issue](https://github.com/Porismo/Faqe/issues/new) with the output of `faqe --version`, your platform, a minimal input and what you expected.
- **Security.** [Write to the maintainer privately](https://mikkokotila.com/contact/). Keep sensitive details out of public issues.

## Contributing

Contributions are welcome. New solvers and stronger baselines are both useful. The [contribution guide](CONTRIBUTING.md) covers the checks to run before you open a pull request.

## License

No license has been granted yet. You can read the source here. To reuse or redistribute it, [ask the maintainer](https://mikkokotila.com/contact/).

The [benchmark data](src/faqe/data/NOTICE.md) comes with the terms of each source.

## Citation

If you use FAQE in your research, please cite it. Both forms mirror [CITATION.cff](CITATION.cff), which also feeds **Cite this repository** on GitHub. There is no DOI yet.

Kotila, M. (2026). FAQE (Version 0.3.2) [Computer software]. https://github.com/Porismo/Faqe

```bibtex
@software{Kotila_FAQE_2026,
  author = {Kotila, Mikko},
  month = dec,
  title = {{FAQE}},
  url = {https://github.com/Porismo/Faqe},
  version = {0.3.2},
  year = {2026}
}
```
