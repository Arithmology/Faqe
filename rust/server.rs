//! MCP over line-delimited JSON-RPC on standard input and output.
use crate::{benchmark, catalog, example, judge, solve, TASKS};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};

fn tools() -> Value {
    let mut tasks = TASKS.to_vec();
    tasks.push("discovery");
    let mut request = catalog()["schema"].take();
    let defs = request.as_object_mut().unwrap().remove("$defs").unwrap();
    let judged =
        ["Cut", "Independent", "Pack"].map(|name| json!({"$ref":format!("#/$defs/{name}")}));
    let rules = json!({"Cut":defs["Cut"],"Independent":defs["Independent"],"Pack":defs["Pack"]});
    json!({"tools":[
        {"name":"catalog","description":"Request schema and eleven runnable examples","inputSchema":{"type":"object","properties":{},"additionalProperties":false}},
        {"name":"example","description":"Run an offline example","inputSchema":{"type":"object","properties":{"task":{"enum":TASKS,"type":"string"}},"required":["task"],"additionalProperties":false}},
        {"name":"solve","description":"Run a supplied FAQE instance","inputSchema":{"type":"object","$defs":defs,"properties":{"request":request},"required":["request"],"additionalProperties":false}},
        {"name":"judge","description":"Rule on a claimed answer to a maxcut, independent_set or knapsack request: best_possible, beaten, impossible, invalid or open","inputSchema":{"type":"object","$defs":rules,"properties":{"request":{"oneOf":judged},"claim":{"type":"object","description":"An answer in the form that solve returns, its value or both","properties":{"answer":{"type":"array","items":{"type":"integer"}},"value":{"type":"number"}},"minProperties":1,"additionalProperties":false}},"required":["request","claim"],"additionalProperties":false}},
        {"name":"benchmark","description":"Compare against pinned benchmarks. Some datasets download on first use.","inputSchema":{"type":"object","properties":{"task":{"type":"string","enum":tasks},"width":{"type":["integer","null"]},"backend":{"enum":["auto","fresh"]}},"required":["task"],"additionalProperties":false}}
    ]})
}
fn call(p: &Value) -> Result<Value> {
    let a = &p["arguments"];
    let task = || a["task"].as_str().context("missing task");
    match p["name"].as_str() {
        Some("catalog") => Ok(catalog()),
        Some("solve") => solve(a["request"].clone()),
        Some("judge") => judge(a.clone()),
        Some("example") => example(task()?),
        Some("benchmark") => {
            let width = serde_json::from_value(a["width"].clone())?;
            let backend = if a["backend"].is_null() {
                "auto"
            } else {
                a["backend"].as_str().context("invalid backend")?
            };
            benchmark(task()?, width, backend)
        }
        _ => bail!("unknown tool"),
    }
}
fn handle(v: Value) -> Option<Value> {
    let id = v.get("id")?;
    let result = match v["method"].as_str() {
        Some("initialize") => {
            let version = match v["params"]["protocolVersion"].as_str() {
                Some(s @ ("2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25")) => s,
                _ => "2025-06-18",
            };
            json!({"protocolVersion":version,"capabilities":{"tools":{}},"serverInfo":{"name":"faqe","version":env!("CARGO_PKG_VERSION")}})
        }
        Some("ping") => json!({}),
        Some("tools/list") => tools(),
        Some("tools/call") => match call(&v["params"]) {
            Ok(data) => {
                json!({"content":[{"type":"text","text":data.to_string()}],"structuredContent":data,"isError":false})
            }
            Err(e) => json!({"content":[{"type":"text","text":e.to_string()}],"isError":true}),
        },
        _ => {
            return Some(
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"unknown method"}}),
            )
        }
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
pub fn serve() -> Result<()> {
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let n = input.by_ref().take(16 << 20).read_until(b'\n', &mut buf)?;
        if n == 0 {
            break;
        }
        ensure!(n < 16 << 20, "request too large");
        let answer = match serde_json::from_slice(&buf) {
            Ok(v) => handle(v),
            Err(_) => Some(
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"parse error"}}),
            ),
        };
        if let Some(reply) = answer {
            writeln!(output, "{reply}")?;
            output.flush()?
        }
    }
    Ok(())
}
