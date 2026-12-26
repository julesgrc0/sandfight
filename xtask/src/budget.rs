use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result, bail};
use flate2::Compression;
use flate2::write::GzEncoder;
use serde::Deserialize;

pub const BUDGETS_FILE: &str = "docs/perf-budgets.json";

#[derive(Deserialize)]
pub struct Budgets {
    pub web_gzip_bytes: u64,
    #[serde(default)]
    pub instructions: BTreeMap<String, u64>,
}

pub fn read(path: &Path) -> Result<Budgets> {
    let contents = std::fs::read(path).with_context(|| format!("lecture de {}", path.display()))?;
    serde_json::from_slice(&contents)
        .with_context(|| format!("budget illisible : {}", path.display()))
}

pub fn gzip_bytes(contents: &[u8]) -> Result<u64> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(contents)?;
    Ok(encoder.finish()?.len() as u64)
}

pub fn enforce(total: u64, budget: u64) -> Result<()> {
    if u128::from(total) * 100 <= u128::from(budget) * 101 {
        return Ok(());
    }
    let excess = (total as f64 - budget as f64) * 100.0 / budget as f64;
    let excess = format!("{excess:.1}").replace('.', ",");
    bail!(
        "taille gzip {total} octets, budget {budget} (+{excess} %) : réduire la taille ou relever le budget dans {BUDGETS_FILE}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::workspace_root;

    #[test]
    fn a_bundle_within_one_percent_of_the_budget_is_accepted() {
        assert!(enforce(1_000, 1_000).is_ok());
        assert!(enforce(1_010, 1_000).is_ok());
        assert!(enforce(400, 1_000).is_ok());
    }

    #[test]
    fn a_heavier_bundle_is_refused_with_both_ways_out() {
        let error = enforce(1_011, 1_000).unwrap_err().to_string();
        assert_eq!(
            error,
            "taille gzip 1011 octets, budget 1000 (+1,1 %) : réduire la taille ou relever le budget dans docs/perf-budgets.json"
        );
    }

    #[test]
    fn gzip_shrinks_repeated_bytes_and_is_repeatable() {
        let zeros = vec![0u8; 100_000];
        let size = gzip_bytes(&zeros).unwrap();
        assert!(size < 1_000, "{size}");
        assert_eq!(size, gzip_bytes(&zeros).unwrap());
    }

    #[test]
    fn the_versioned_budget_is_readable() {
        let budgets = read(&workspace_root().join(BUDGETS_FILE)).unwrap();
        assert!(budgets.web_gzip_bytes > 100_000);
    }
}
