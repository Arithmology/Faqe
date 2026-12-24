#![forbid(unsafe_code)]
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::io::Read;
fn execute() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let answer = match command.as_str() {
        "catalog" => faqe::catalog(),
        "mcp" => return faqe::serve(),
        "solve" | "judge" => {
            let mut bytes = Vec::new();
            std::io::stdin().take(16 << 20).read_to_end(&mut bytes)?;
            ensure!(bytes.len() < 16 << 20, "request too large");
            let input = serde_json::from_slice(&bytes)?;
            if command == "solve" {
                faqe::solve(input)?
            } else {
                faqe::judge(input)?
            }
        }
        "example" => {
            let name = args.next().unwrap_or("all".to_owned());
            if name == "all" {
                Value::Array(
                    faqe::TASKS
                        .into_iter()
                        .map(faqe::example)
                        .collect::<Result<_>>()?,
                )
            } else {
                faqe::example(&name)?
            }
        }
        "benchmark" => {
            let name = args.next().context("supply a benchmark name")?;
            let mut width = None;
            let mut backend = "auto".to_owned();
            while let Some(flag) = args.next() {
                match flag.as_str() {
                    "--width" => width = Some(args.next().context("missing width")?.parse()?),
                    "--backend" => backend = args.next().context("missing backend")?,
                    _ => bail!("unknown option"),
                }
            }
            if name == "all" {
                Value::Array(
                    faqe::TASKS
                        .into_iter()
                        .map(|t| {
                            if t == "rcs" {
                                faqe::benchmark(t, width, &backend)
                            } else {
                                faqe::benchmark(t, None, "auto")
                            }
                        })
                        .collect::<Result<_>>()?,
                )
            } else {
                faqe::benchmark(&name, width, &backend)?
            }
        }
        "--version" => {
            println!("faqe {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        "--help" | "-h" => {
            println!("faqe catalog | solve < request.json | judge < claim.json | example [task] | benchmark task [--width n] | mcp");
            return Ok(());
        }
        _ => bail!("expected catalog, solve, judge, example, benchmark or mcp"),
    };
    ensure!(args.next().is_none(), "unexpected argument");
    println!("{answer}");
    Ok(())
}
fn main() {
    if let Err(e) = execute() {
        eprintln!("{}", json!({"error":e.to_string()}));
        std::process::exit(2)
    }
}
