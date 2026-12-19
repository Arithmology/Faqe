//! The download allowlist is compiled into the executable. Verify existing
//! cache entries as strictly as downloads before passing data to a solver.
use anyhow::{bail, ensure, Context, Result};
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
pub(super) fn fetch(name: &str) -> Result<Vec<u8>> {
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
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(120)))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    let bytes = agent
        .get(&source.url)
        .call()?
        .body_mut()
        .with_config()
        .limit(source.bytes)
        .read_to_vec()?;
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
