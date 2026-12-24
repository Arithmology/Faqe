//! The download allowlist is compiled into the executable. Verify existing
//! cache entries as strictly as downloads before passing data to a solver.
use anyhow::{anyhow, bail, ensure, Context, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Deserialize)]
struct Source {
    bytes: u64,
    sha256: String,
    url: String,
}

fn cache() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("FAQE_CACHE") {
        return Ok(p.into());
    }
    Ok(PathBuf::from(std::env::var_os("HOME").context("set FAQE_CACHE")?).join(".cache/faqe"))
}
fn check(data: &[u8], sha: &str) -> Result<()> {
    ensure!(
        format!("{:x}", Sha256::digest(data)) == sha,
        "checksum mismatch in FAQE cache"
    );
    Ok(())
}
fn store(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    std::fs::create_dir_all(path.parent().context("missing parent")?)?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = std::fs::File::create_new(&tmp)?;
    let result = std::io::Write::write_all(&mut f, bytes).and_then(|_| std::fs::rename(&tmp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    Ok(result?)
}
// A busy server turns requests away. Users report that GitHub does so for about a minute.
// Wait this many seconds before each further try.
const WAITS: [u64; 3] = [5, 20, 60];
fn download(url: &str, limit: u64, waits: [u64; 3]) -> Result<Vec<u8>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(120)))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    let get = || {
        let mut response = agent.get(url).call()?;
        response.body_mut().with_config().limit(limit).read_to_vec()
    };
    let mut waits = waits.into_iter();
    loop {
        match (get(), waits.next()) {
            (Err(ureq::Error::StatusCode(429 | 500..=599)), Some(wait)) => {
                std::thread::sleep(std::time::Duration::from_secs(wait));
            }
            (result, _) => return result.map_err(|e| anyhow!("could not download {url}: {e}")),
        }
    }
}
pub(crate) fn fetch(name: &str) -> Result<Vec<u8>> {
    static DATA: OnceLock<BTreeMap<String, Source>> = OnceLock::new();
    let data = DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../src/faqe/data/sources.json")).unwrap()
    });
    let source = data.get(name).context("unknown archive")?;
    let path = cache()?.join(name);
    if path.exists() {
        ensure!(
            path.metadata()?.len() == source.bytes,
            "wrong file length for {name}"
        );
        let bytes = std::fs::read(path)?;
        check(&bytes, &source.sha256)?;
        return Ok(bytes);
    }
    let bytes = download(&source.url, source.bytes, WAITS)?;
    check(&bytes, &source.sha256)?;
    store(&path, &bytes)?;
    Ok(bytes)
}

// Only the pinned MATLAB v5 byte mask is required. Skip the larger analog
// channel by compressed length and stream the mask one array at a time.
pub(super) fn lattice(i: usize) -> Result<Vec<u8>> {
    static PACKED: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    let files = PACKED.get_or_init(|| {
        serde_json::from_str(include_str!("../../src/faqe/data/packed.json")).unwrap()
    });
    let name = format!("{i}.bin");
    let path = cache()?.join("compact").join(&name);
    let digest = files.get(&name).context("unknown lattice")?;
    if path.exists() {
        ensure!(
            path.metadata()?.len() <= 4_000_000,
            "oversized packed lattice"
        );
        let bytes = std::fs::read(path)?;
        check(&bytes, digest)?;
        return Ok(bytes);
    }
    let data = fetch(&format!("Exp{i}.mat"))?;
    let mut rest = &data[128..];
    while rest.len() >= 8 {
        let len = u32::from_le_bytes(rest[4..8].try_into()?) as usize;
        let mut input = flate2::read::ZlibDecoder::new(&rest[8..8 + len]);
        rest = &rest[8 + len..];
        let mut header = [0; 80];
        input.read_exact(&mut header)?;
        if &header[56..70] != b"fluodigreshape" {
            continue;
        }
        let n = u32::from_le_bytes(header[40..44].try_into()?) as usize;
        ensure!(header[72] == 2 && n <= 55000, "bad occupancy matrix");
        let mut out = Vec::with_capacity(n * 72);
        for _ in 0..n {
            let mut row = [0; 396];
            input.read_exact(&mut row)?;
            for k in 0..2 {
                for j in 0..18 {
                    let mut col = 0u16;
                    for r in 0..11 {
                        let q = 18 * r + j;
                        let b = row[q] & (1 - k * row[q + 198]);
                        col |= (b as u16) << r
                    }
                    out.extend(col.to_le_bytes());
                }
            }
        }
        check(&out, digest)?;
        store(&path, &out)?;
        return Ok(out);
    }
    bail!("missing KAIST measurements")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    // Download from a server on this machine that answers with these statuses in turn.
    // Returns the outcome and the number of requests it took.
    fn attempt(statuses: &'static [u16]) -> (Result<Vec<u8>>, usize) {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/data", server.local_addr().unwrap());
        let requests = Arc::new(AtomicUsize::new(0));
        let count = requests.clone();
        std::thread::spawn(move || {
            for status in statuses {
                let (mut stream, _) = server.accept().unwrap();
                count.fetch_add(1, Ordering::SeqCst);
                stream.read(&mut [0; 4096]).unwrap();
                let head = format!("HTTP/1.1 {status} \r\ncontent-length: 3\r\n");
                write!(stream, "{head}connection: close\r\n\r\ncut").unwrap();
            }
        });
        let result = download(&url, 3, [0; 3]);
        (result, requests.load(Ordering::SeqCst))
    }

    #[test]
    fn busy_servers() {
        for (statuses, tries) in [
            (&[200][..], 1),
            (&[429, 200], 2),
            (&[503, 429, 500, 200], 4),
        ] {
            let (result, requests) = attempt(statuses);
            assert_eq!(result.unwrap(), b"cut");
            assert_eq!(requests, tries);
        }
        // Give up after four tries, or at once if waiting cannot help.
        for (statuses, tries) in [(&[429, 429, 429, 429, 200][..], 4), (&[404, 200], 1)] {
            let (result, requests) = attempt(statuses);
            let error = result.unwrap_err().to_string();
            assert!(error.contains(&statuses[0].to_string()), "{error}");
            assert_eq!(requests, tries);
        }
    }
}
