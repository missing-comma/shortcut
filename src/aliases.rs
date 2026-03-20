use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use json_comments::StripComments;
use regex::Regex;
use strsim::jaro_winkler;

pub type AliasMap = BTreeMap<String, String>;

pub struct AliasStore {
    path: PathBuf,
}

impl AliasStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn ensure_exists(&self) -> Result<()> {
        if self.path.exists() {
            return Ok(());
        }

        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("failed to create aliases directory {}", parent.display())
            })?;
        }

        fs::write(&self.path, b"{}\n")
            .with_context(|| format!("failed to create {}", self.path.display()))?;
        Ok(())
    }

    pub fn load(&self) -> Result<AliasMap> {
        if !self.path.exists() {
            return Ok(BTreeMap::new());
        }

        let raw = fs::read_to_string(&self.path)
            .with_context(|| format!("failed to read {}", self.path.display()))?;
        let mut stripped = String::new();
        StripComments::new(raw.as_bytes())
            .read_to_string(&mut stripped)
            .with_context(|| format!("failed to parse JSONC in {}", self.path.display()))?;

        let parsed: AliasMap = serde_json::from_str(&stripped)
            .with_context(|| format!("invalid aliases format in {}", self.path.display()))?;
        Ok(parsed)
    }

    pub fn save(&self, aliases: &AliasMap) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("failed to create aliases directory {}", parent.display())
            })?;
        }

        let content = format!(
            "{}\n",
            serde_json::to_string_pretty(aliases).context("failed to serialize aliases")?
        );
        fs::write(&self.path, content)
            .with_context(|| format!("failed to write {}", self.path.display()))?;
        Ok(())
    }
}

pub struct Resolver<'a> {
    aliases: &'a AliasMap,
    env_re: Regex,
    alias_re: Regex,
}

impl<'a> Resolver<'a> {
    pub fn new(aliases: &'a AliasMap) -> Result<Self> {
        Ok(Self {
            aliases,
            env_re: Regex::new(r"\$([A-Z_][A-Z0-9_]*)").context("invalid env regex")?,
            alias_re: Regex::new(r"\{([a-zA-Z0-9_-]+)\}").context("invalid alias regex")?,
        })
    }

    pub fn resolve_alias(&self, alias: &str) -> Result<String> {
        let mut cache = HashMap::<String, String>::new();
        let mut stack = Vec::<String>::new();
        self.resolve_alias_internal(alias, &mut cache, &mut stack)
    }

    fn resolve_alias_internal(
        &self,
        alias: &str,
        cache: &mut HashMap<String, String>,
        stack: &mut Vec<String>,
    ) -> Result<String> {
        if let Some(resolved) = cache.get(alias) {
            return Ok(resolved.clone());
        }
        if stack.iter().any(|it| it == alias) {
            let mut cycle = stack.clone();
            cycle.push(alias.to_string());
            bail!("cyclic alias reference: {}", cycle.join(" -> "));
        }

        let raw = self.aliases.get(alias).ok_or_else(|| {
            let suggestions = suggest_aliases(self.aliases.keys().map(String::as_str), alias);
            if suggestions.is_empty() {
                anyhow!("unknown alias '{}'", alias)
            } else {
                anyhow!(
                    "unknown alias '{}'. did you mean: {}",
                    alias,
                    suggestions.join(", ")
                )
            }
        })?;

        stack.push(alias.to_string());
        let resolved = self.resolve_template(raw, cache, stack)?;
        stack.pop();

        cache.insert(alias.to_string(), resolved.clone());
        Ok(resolved)
    }

    fn resolve_template(
        &self,
        value: &str,
        cache: &mut HashMap<String, String>,
        stack: &mut Vec<String>,
    ) -> Result<String> {
        let expanded = self.expand_env(value)?;
        let mut resolved = expanded;

        for _ in 0..256 {
            let Some(caps) = self.alias_re.captures(&resolved) else {
                return Ok(resolved);
            };
            let full_match = caps
                .get(0)
                .ok_or_else(|| anyhow!("internal alias match error"))?;
            let alias_name = caps
                .get(1)
                .ok_or_else(|| anyhow!("internal alias group error"))?
                .as_str();
            let alias_value = self.resolve_alias_internal(alias_name, cache, stack)?;

            let mut next = String::with_capacity(resolved.len() + alias_value.len());
            next.push_str(&resolved[..full_match.start()]);
            next.push_str(&alias_value);
            next.push_str(&resolved[full_match.end()..]);
            resolved = next;
        }

        bail!("too many nested alias substitutions in '{}'", value)
    }

    fn expand_env(&self, value: &str) -> Result<String> {
        let mut out = String::new();
        let mut last = 0usize;
        for cap in self.env_re.captures_iter(value) {
            let m = cap
                .get(0)
                .ok_or_else(|| anyhow!("internal env match error"))?;
            let name = cap
                .get(1)
                .ok_or_else(|| anyhow!("internal env group error"))?
                .as_str();
            let env_value = std::env::var(name)
                .map_err(|_| anyhow!("environment variable ${} is not set", name))?;

            out.push_str(&value[last..m.start()]);
            out.push_str(&env_value);
            last = m.end();
        }
        out.push_str(&value[last..]);
        Ok(out)
    }
}

pub fn ensure_path_exists(path: &str) -> Result<()> {
    if Path::new(path).exists() {
        return Ok(());
    }

    let suggestions = suggest_paths(path);
    if suggestions.is_empty() {
        bail!("path does not exist: {}", path);
    }
    bail!(
        "path does not exist: {}. similar paths: {}",
        path,
        suggestions.join(", ")
    );
}

pub fn suggest_aliases<'a>(aliases: impl Iterator<Item = &'a str>, needle: &str) -> Vec<String> {
    let mut scored: Vec<(f64, String)> = aliases
        .map(|name| (jaro_winkler(name, needle), name.to_string()))
        .filter(|(score, _)| *score >= 0.75)
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().take(3).map(|(_, n)| n).collect()
}

pub fn suggest_paths(path: &str) -> Vec<String> {
    let target = Path::new(path);
    let mut anchor = target.to_path_buf();
    while !anchor.exists() {
        let Some(parent) = anchor.parent() else {
            return Vec::new();
        };
        anchor = parent.to_path_buf();
    }

    let wanted = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();
    if wanted.is_empty() {
        return Vec::new();
    }

    let mut candidates = Vec::<(f64, String)>::new();
    let Ok(entries) = fs::read_dir(&anchor) else {
        return Vec::new();
    };

    for entry in entries.flatten().take(300) {
        let candidate_name = entry.file_name();
        let Some(candidate_name_str) = candidate_name.to_str() else {
            continue;
        };
        let score = jaro_winkler(candidate_name_str, &wanted);
        if score >= 0.75 {
            let full = anchor.join(candidate_name_str).display().to_string();
            candidates.push((score, full));
        }
    }

    candidates.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    candidates
        .into_iter()
        .take(5)
        .map(|(_, path)| path)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_env_and_alias_refs() {
        let mut aliases = AliasMap::new();
        aliases.insert("root".to_string(), "$HOME".to_string());
        aliases.insert("proj".to_string(), "{root}/Projects".to_string());
        let resolver = Resolver::new(&aliases).expect("resolver");

        let proj = resolver.resolve_alias("proj").expect("resolve");
        assert!(proj.ends_with("/Projects"), "unexpected resolved path: {proj}");
    }

    #[test]
    fn detects_cycles() {
        let mut aliases = AliasMap::new();
        aliases.insert("a".to_string(), "{b}".to_string());
        aliases.insert("b".to_string(), "{a}".to_string());
        let resolver = Resolver::new(&aliases).expect("resolver");
        let err = resolver.resolve_alias("a").expect_err("must fail");
        assert!(err.to_string().contains("cyclic alias reference"));
    }
}
