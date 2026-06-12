use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Default)]
struct WhitelistConfig {
    bypass_domains: Vec<String>,
}

pub struct MitmBypass {
    path: PathBuf,
    domains: HashSet<String>,
}

impl MitmBypass {
    pub fn load(path: PathBuf) -> Result<Self> {
        let domains = if path.exists() {
            let content = std::fs::read_to_string(&path)?;
            let config: WhitelistConfig = toml::from_str(&content)?;
            config.bypass_domains.into_iter().collect()
        } else {
            HashSet::new()
        };
        Ok(Self { path, domains })
    }

    pub fn should_bypass(&self, host: &str) -> bool {
        self.domains.contains(host)
    }

    pub fn add_domain(&mut self, domain: String) -> Result<()> {
        self.domains.insert(domain);
        self.save()
    }

    pub fn remove_domain(&mut self, domain: &str) -> Result<()> {
        self.domains.remove(domain);
        self.save()
    }

    fn save(&self) -> Result<()> {
        let config = WhitelistConfig {
            bypass_domains: self.domains.iter().cloned().collect(),
        };
        let content = toml::to_string(&config)?;
        std::fs::write(&self.path, content)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitelist_bypasses_configured_domains() {
        let temp = std::env::temp_dir().join("mitm_bypass_test.toml");
        let _ = std::fs::remove_file(&temp);

        let mut bypass = MitmBypass::load(temp.clone()).expect("load bypass");
        assert!(!bypass.should_bypass("bank.com"));

        bypass.add_domain("bank.com".to_string()).expect("add domain");
        assert!(bypass.should_bypass("bank.com"));
        assert!(!bypass.should_bypass("other.com"));

        let reloaded = MitmBypass::load(temp.clone()).expect("reload bypass");
        assert!(reloaded.should_bypass("bank.com"));

        std::fs::remove_file(&temp).ok();
    }
}
