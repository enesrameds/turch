//! Local dependency prototype for the TURCH package-manager design.
//!
//! This is intentionally small: a line-based manifest (`turch.pkg`), path
//! dependencies, transitive resolution with cycle detection, and a lock file
//! with content hashes for offline integrity checks. There is no registry, no
//! network access, and no code execution from packages. See
//! `TURCH_PACKAGE_MANAGER_DESIGN.md`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// One manifest entry: a name and a directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dependency {
    pub name: String,
    /// Path, or `None` when the dependency is resolved from `turch.index`.
    pub path: Option<PathBuf>,
    /// Optional version requirement, e.g. `^1.2` in
    /// `dependency helper = ../helper ^1.2`.
    pub constraint: Option<String>,
}

/// A parsed `turch.pkg` file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    pub dependencies: Vec<Dependency>,
    /// Workspace members: `member <name> = <path>`.
    pub members: Vec<Dependency>,
}

const MANIFEST_FILE: &str = "turch.pkg";
const LOCK_FILE: &str = "turch.lock";

impl Manifest {
    /// Parse a manifest from text. Unknown keys are an error, not ignored.
    pub fn parse(text: &str) -> Result<Self, String> {
        // A UTF-8 BOM is common in files saved by Windows editors (and the
        // TURCH lexer already accepts one).
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut manifest = Manifest::default();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(format!("Line {}: expected `key = value`", index + 1));
            };
            let key = key.trim();
            // Quotes are kept here so a dependency path may contain spaces;
            // the dependency branch unwraps them, simple values trim them.
            let value = value.trim();
            if let Some(name) = key
                .strip_prefix("dependency ")
                .or_else(|| key.strip_prefix("member "))
            {
                let name = name.trim();
                if name.is_empty() {
                    return Err(format!("Line {}: entry needs a name", index + 1));
                }
                // A path may be quoted to allow spaces:
                // `dependency helper = "../my dependency" ^1.0`.
                let quoted = value.starts_with('"');
                let (path, constraint) = if let Some(rest) = value.strip_prefix('"') {
                    match rest.split_once('"') {
                        Some((path, constraint)) => {
                            let constraint = constraint.trim();
                            (
                                path,
                                if constraint.is_empty() {
                                    None
                                } else {
                                    Some(constraint.to_owned())
                                },
                            )
                        }
                        None => {
                            return Err(format!("Line {}: unterminated quoted path", index + 1))
                        }
                    }
                } else {
                    match value.split_once(char::is_whitespace) {
                        Some((path, constraint)) => {
                            let constraint = constraint.trim();
                            (
                                path,
                                if constraint.is_empty() {
                                    None
                                } else {
                                    Some(constraint.to_owned())
                                },
                            )
                        }
                        None => (value, None),
                    }
                };
                // A value that starts like a version is an index dependency:
                // `dependency helper = ^1.2` (no path, resolved from turch.index).
                let looks_like_version = path
                    .chars()
                    .next()
                    .map(|ch| {
                        ch.is_ascii_digit() || matches!(ch, '^' | '~' | '=' | '>' | '<' | 'v')
                    })
                    .unwrap_or(false);
                let (path, constraint) = if looks_like_version && !quoted {
                    let constraint = match constraint {
                        Some(constraint) => format!("{path} {constraint}"),
                        None => path.to_owned(),
                    };
                    (None, Some(constraint))
                } else {
                    (Some(PathBuf::from(path)), constraint)
                };
                let entry = Dependency {
                    name: name.to_owned(),
                    path,
                    constraint,
                };
                if key.starts_with("member ") {
                    manifest.members.push(entry);
                } else {
                    manifest.dependencies.push(entry);
                }
            } else {
                match key {
                    "name" => manifest.name = value.trim_matches('"').to_owned(),
                    "version" => manifest.version = value.trim_matches('"').to_owned(),
                    other => {
                        return Err(format!("Line {}: unknown key `{other}`", index + 1));
                    }
                }
            }
        }
        Ok(manifest)
    }

    /// Load `turch.pkg` from a directory.
    pub fn load(directory: &Path) -> Result<Self, String> {
        let path = directory.join(MANIFEST_FILE);
        let text = fs::read_to_string(&path)
            .map_err(|error| format!("Cannot read `{}`: {error}", path.display()))?;
        Self::parse(&text)
    }
}

/// A resolved dependency (transitive) with its integrity hash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub name: String,
    /// Version declared by the dependency's own manifest (empty when absent).
    pub version: String,
    pub path: PathBuf,
    pub hash: u64,
}

/// Resolve the dependency graph of the manifest in `root`.
///
/// Paths are relative to the manifest that declares them. Each dependency
/// directory may declare its own dependencies. A repeated name must resolve to
/// the same directory, and cycles are rejected.
pub fn resolve(root: &Path) -> Result<Vec<Resolved>, String> {
    let manifest = Manifest::load(root)?;
    let mut resolved: BTreeMap<String, Resolved> = BTreeMap::new();
    let mut constraints: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut stack = Vec::new();
    resolve_manifest(root, &manifest, &mut resolved, &mut constraints, &mut stack)?;
    // Workspace members share one dependency namespace and one lock file.
    for member in &manifest.members {
        let member_path = match &member.path {
            Some(path) => root.join(path),
            None => return Err(format!("Workspace member `{}` needs a path", member.name)),
        };
        if !member_path.is_dir() {
            return Err(format!(
                "Workspace member `{}` not found at `{}`",
                member.name,
                member_path.display()
            ));
        }
        let member_manifest = Manifest::load(&member_path)?;
        resolve_manifest(
            &member_path,
            &member_manifest,
            &mut resolved,
            &mut constraints,
            &mut stack,
        )?;
    }
    reconcile(&resolved, &constraints)?;
    Ok(resolved.into_values().collect())
}

/// Resolve a dependency that has no path from `turch.index`, caching it.
fn resolve_from_index(root: &Path, dependency: &Dependency) -> Result<PathBuf, String> {
    let index_path = root.join("turch.index");
    let index = PackageIndex::load(&index_path).map_err(|error| {
        format!(
            "Dependency `{}` has no path and no index: {error}",
            dependency.name
        )
    })?;
    let constraints: Vec<String> = dependency.constraint.iter().cloned().collect();
    let Some(entry) = index.resolve(&dependency.name, &constraints)? else {
        return Err(format!(
            "No version of `{}` in `{}` matches `{}`",
            dependency.name,
            index_path.display(),
            constraints.join("`, `")
        ));
    };
    // Index paths are relative to the index file.
    let entry = IndexEntry {
        name: entry.name.clone(),
        version: entry.version.clone(),
        path: root.join(&entry.path),
    };
    cache_package(&entry, &root.join(".turch").join("cache"))
}

/// Every constraint declared for a dependency (root, workspace members,
/// transitive manifests) must be satisfied by the single resolved version.
fn reconcile(
    resolved: &BTreeMap<String, Resolved>,
    constraints: &BTreeMap<String, Vec<String>>,
) -> Result<(), String> {
    for (name, requirements) in constraints {
        let Some(entry) = resolved.get(name) else {
            continue;
        };
        for requirement in requirements {
            if entry.version.is_empty() {
                return Err(format!(
                    "Dependency `{name}` declares `{requirement}` but its manifest has no version"
                ));
            }
            match version_satisfies(&entry.version, requirement) {
                Ok(true) => {}
                Ok(false) => {
                    return Err(format!(
                        "Dependency `{name}` requires `{requirement}`, but `{}` is {}",
                        entry.path.display(),
                        entry.version
                    ))
                }
                Err(reason) => {
                    return Err(format!(
                        "Invalid version constraint `{requirement}` for `{name}`: {reason}"
                    ))
                }
            }
        }
    }
    Ok(())
}

fn resolve_manifest(
    root: &Path,
    manifest: &Manifest,
    resolved: &mut BTreeMap<String, Resolved>,
    constraints: &mut BTreeMap<String, Vec<String>>,
    stack: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let canonical = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    if stack.contains(&canonical) {
        return Err(format!("Dependency cycle detected at `{}`", root.display()));
    }
    stack.push(canonical.clone());
    for dependency in &manifest.dependencies {
        let dependency_path = match &dependency.path {
            Some(path) => fs::canonicalize(root.join(path)).unwrap_or_else(|_| root.join(path)),
            None => resolve_from_index(root, dependency)?,
        };
        if !dependency_path.is_dir() {
            stack.pop();
            return Err(format!(
                "Dependency `{}` not found at `{}`",
                dependency.name,
                dependency_path.display()
            ));
        }
        let nested = Manifest::load(&dependency_path)?;
        if let Some(constraint) = &dependency.constraint {
            constraints
                .entry(dependency.name.clone())
                .or_default()
                .push(constraint.clone());
        }
        let entry = Resolved {
            name: dependency.name.clone(),
            version: nested.version.clone(),
            path: dependency_path.clone(),
            hash: hash_directory(&dependency_path)?,
        };
        if let Some(existing) = resolved.get(&dependency.name) {
            if existing.path != entry.path {
                stack.pop();
                return Err(format!(
                    "Dependency `{}` resolves to two different directories: `{}` and `{}`",
                    dependency.name,
                    existing.path.display(),
                    entry.path.display()
                ));
            }
        } else {
            resolved.insert(dependency.name.clone(), entry);
            let nested = Manifest::load(&dependency_path)?;
            resolve_manifest(&dependency_path, &nested, resolved, constraints, stack)?;
        }
    }
    stack.pop();
    Ok(())
}

/// FNV-1a over the sorted contents of every `.turch` file in a directory.
/// Not cryptographic; it detects accidental drift, not a malicious rewrite.
pub fn hash_directory(directory: &Path) -> Result<u64, String> {
    let mut files = Vec::new();
    collect_files(directory, &mut files)?;
    files.sort();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for file in files {
        let bytes = fs::read(&file)
            .map_err(|error| format!("Cannot read `{}`: {error}", file.display()))?;
        for byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    Ok(hash)
}

fn collect_files(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(directory)
        .map_err(|error| format!("Cannot read `{}`: {error}", directory.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, files)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == "turch")
        {
            files.push(path);
        }
    }
    Ok(())
}

/// Parse a dotted version (`1`, `1.2`, `1.2.3`, optional leading `v`) into a
/// comparable triple.
pub fn parse_version(version: &str) -> Result<(u64, u64, u64), String> {
    let text = version.trim().trim_start_matches('v');
    if text.is_empty() {
        return Err("Empty version".to_owned());
    }
    let mut parts = text.split('.');
    let mut numbers = [0u64; 3];
    let mut count = 0usize;
    for part in &mut parts {
        if count == 3 {
            return Err(format!("Too many components in version `{version}`"));
        }
        numbers[count] = part
            .parse()
            .map_err(|_| format!("Invalid version component `{part}` in `{version}`"))?;
        count += 1;
    }
    if count == 0 {
        return Err(format!("Invalid version `{version}`"));
    }
    Ok((numbers[0], numbers[1], numbers[2]))
}

/// Pick the highest candidate version satisfying every constraint.
///
/// Returns `Ok(None)` when no candidate satisfies all constraints. This is
/// the core of registry-style resolution; the registry itself is not
/// implemented (it is ecosystem-owned).
pub fn select_version(
    candidates: &[String],
    constraints: &[String],
) -> Result<Option<String>, String> {
    let mut best: Option<((u64, u64, u64), String)> = None;
    for candidate in candidates {
        let parsed = parse_version(candidate)?;
        let mut satisfies_all = true;
        for constraint in constraints {
            if !version_satisfies(candidate, constraint)? {
                satisfies_all = false;
                break;
            }
        }
        if satisfies_all && best.as_ref().map_or(true, |(version, _)| parsed > *version) {
            best = Some((parsed, candidate.clone()));
        }
    }
    Ok(best.map(|(_, version)| version))
}

/// Append a dependency line to a manifest, preserving the rest of the text.
pub fn add_dependency(
    manifest_text: &str,
    name: &str,
    path: &str,
    constraint: Option<&str>,
) -> Result<String, String> {
    let manifest = Manifest::parse(manifest_text)?;
    if manifest.dependencies.iter().any(|dep| dep.name == name) {
        return Err(format!("Dependency `{name}` already exists"));
    }
    if name.is_empty() || path.is_empty() {
        return Err("A dependency needs a name and a path".to_owned());
    }
    // The name must be a TURCH identifier, otherwise `import name` can never
    // refer to it (Lab finding LAB-LIVE-033).
    let mut characters = name.chars();
    let starts_well = matches!(characters.next(), Some(ch) if ch == '_' || ch.is_alphabetic());
    if !starts_well || !characters.all(|ch| ch == '_' || ch.is_alphanumeric()) {
        return Err(format!("`{name}` is not a valid TURCH identifier"));
    }
    let mut text = manifest_text.to_owned();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    // Quote paths with spaces so the manifest round-trips.
    let path = if path.chars().any(char::is_whitespace) {
        format!("\"{path}\"")
    } else {
        path.to_owned()
    };
    match constraint {
        Some(constraint) => text.push_str(&format!("dependency {name} = {path} {constraint}\n")),
        None => text.push_str(&format!("dependency {name} = {path}\n")),
    }
    Ok(text)
}

/// Remove a dependency declaration from a manifest.
pub fn remove_dependency(manifest_text: &str, name: &str) -> Result<String, String> {
    let manifest = Manifest::parse(manifest_text)?;
    if !manifest.dependencies.iter().any(|dep| dep.name == name) {
        return Err(format!("Dependency `{name}` does not exist"));
    }
    let mut output = String::new();
    for line in manifest_text.lines() {
        let trimmed = line.trim_start();
        let is_name = trimmed
            .strip_prefix("dependency ")
            .map(|rest| rest.split([' ', '=']).next() == Some(name))
            .unwrap_or(false);
        if !is_name {
            output.push_str(line);
            output.push('\n');
        }
    }
    Ok(output)
}

/// Whether `version` satisfies `constraint`.
/// Supported operators: `=`, `^` (same major, >=), `~` (same minor, >=),
/// `>=`, `>`, `<=`, `<`. A bare version means `=`.
pub fn version_satisfies(version: &str, constraint: &str) -> Result<bool, String> {
    let constraint = constraint.trim();
    let (operator, rest) = if let Some(rest) = constraint.strip_prefix(">=") {
        (">=", rest)
    } else if let Some(rest) = constraint.strip_prefix("<=") {
        ("<=", rest)
    } else if let Some(rest) = constraint.strip_prefix('>') {
        (">", rest)
    } else if let Some(rest) = constraint.strip_prefix('<') {
        ("<", rest)
    } else if let Some(rest) = constraint.strip_prefix('^') {
        ("^", rest)
    } else if let Some(rest) = constraint.strip_prefix('~') {
        ("~", rest)
    } else if let Some(rest) = constraint.strip_prefix('=') {
        ("=", rest)
    } else {
        ("=", constraint)
    };
    let required = parse_version(rest.trim())?;
    let actual = parse_version(version)?;
    Ok(match operator {
        "=" => actual == required,
        "^" => actual >= required && actual.0 == required.0,
        "~" => actual >= required && actual.0 == required.0 && actual.1 == required.1,
        ">=" => actual >= required,
        ">" => actual > required,
        "<=" => actual <= required,
        "<" => actual < required,
        other => return Err(format!("Unknown version operator `{other}`")),
    })
}

/// One available package version in a local index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexEntry {
    pub name: String,
    pub version: String,
    pub path: PathBuf,
}

/// A local package index (`turch.index`): `package <name> <version> <path>`
/// lines, `#` comments and blank lines ignored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackageIndex {
    pub entries: Vec<IndexEntry>,
}

impl PackageIndex {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut index = PackageIndex::default();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split_whitespace();
            let (Some("package"), Some(name), Some(version)) =
                (parts.next(), parts.next(), parts.next())
            else {
                return Err(format!(
                    "Line {}: expected `package <name> <version> <path>`",
                    number + 1
                ));
            };
            let path: String = parts.collect::<Vec<_>>().join(" ");
            if path.is_empty() {
                return Err(format!("Line {}: missing package path", number + 1));
            }
            parse_version(version).map_err(|reason| format!("Line {}: {reason}", number + 1))?;
            index.entries.push(IndexEntry {
                name: name.to_owned(),
                version: version.to_owned(),
                path: PathBuf::from(path),
            });
        }
        Ok(index)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|error| format!("Cannot read `{}`: {error}", path.display()))?;
        Self::parse(&text)
    }

    /// Entries for one package name, in index order.
    pub fn candidates(&self, name: &str) -> Vec<&IndexEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.name == name)
            .collect()
    }

    /// The highest version of `name` that satisfies every constraint.
    pub fn resolve(
        &self,
        name: &str,
        constraints: &[String],
    ) -> Result<Option<&IndexEntry>, String> {
        let candidates = self.candidates(name);
        let versions: Vec<String> = candidates
            .iter()
            .map(|entry| entry.version.clone())
            .collect();
        let Some(chosen) = select_version(&versions, constraints)? else {
            return Ok(None);
        };
        Ok(candidates.into_iter().find(|entry| entry.version == chosen))
    }
}

/// Copy a package into a local cache (`<cache>/<name>/<version>`) and return
/// the cached directory. An existing copy is reused.
///
/// This is the cache half of a registry workflow; there is no downloader yet.
pub fn cache_package(entry: &IndexEntry, cache_root: &Path) -> Result<PathBuf, String> {
    let target = cache_root.join(&entry.name).join(&entry.version);
    if target.is_dir() {
        return Ok(target);
    }
    // Copy into a staging directory and rename, so an interrupted copy can
    // never be reused as a complete cache entry.
    let staging = target.with_extension(format!("tmp{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    copy_directory(&entry.path, &staging)?;
    fs::rename(&staging, &target).map_err(|error| {
        format!(
            "Cannot finalize cache entry `{}`: {error}",
            target.display()
        )
    })?;
    Ok(target)
}

fn copy_directory(source: &Path, target: &Path) -> Result<(), String> {
    fs::create_dir_all(target)
        .map_err(|error| format!("Cannot create `{}`: {error}", target.display()))?;
    let entries = fs::read_dir(source)
        .map_err(|error| format!("Cannot read `{}`: {error}", source.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let destination = target.join(entry.file_name());
        if path.is_dir() {
            copy_directory(&path, &destination)?;
        } else {
            fs::copy(&path, &destination).map_err(|error| {
                format!(
                    "Cannot copy `{}` to `{}`: {error}",
                    path.display(),
                    destination.display()
                )
            })?;
        }
    }
    Ok(())
}

/// Find a module supplied by a resolved package dependency.
///
/// Looks for the nearest `turch.pkg` at or above `base`, resolves its
/// dependency graph, and returns `<package>/<module>.turch` when a resolved
/// package has that name. Returns `None` when nothing matches (the caller
/// reports the usual module-not-found diagnostic).
pub fn find_module(base: &Path, module: &str) -> Option<PathBuf> {
    let mut directory = Some(base);
    while let Some(dir) = directory {
        if dir.join(MANIFEST_FILE).is_file() {
            let resolved = resolve(dir).ok()?;
            for entry in resolved {
                if entry.name == module {
                    let candidate = entry.path.join(format!("{module}.turch"));
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
            return None;
        }
        directory = dir.parent();
    }
    None
}

/// One line of `turch.lock`.
pub fn lock_text(resolved: &[Resolved]) -> String {
    let mut text = String::from("# Generated by `turch deps`. Do not edit.\nlock-format 2\n");
    for entry in resolved {
        // The path is last so it can contain spaces; the hash has a fixed
        // width, so the fields stay unambiguous.
        text.push_str(&format!(
            "package {} {} {:016x} {}\n",
            entry.name,
            if entry.version.is_empty() {
                "-".to_owned()
            } else {
                entry.version.clone()
            },
            entry.hash,
            entry.path.display()
        ));
    }
    text
}

/// Write `turch.lock` next to the manifest.
pub fn write_lock(root: &Path, resolved: &[Resolved]) -> Result<PathBuf, String> {
    let path = root.join(LOCK_FILE);
    fs::write(&path, lock_text(resolved))
        .map_err(|error| format!("Cannot write `{}`: {error}", path.display()))?;
    Ok(path)
}

/// Verify `turch.lock` against the current dependency contents.
///
/// Returns the names whose recorded hash no longer matches (missing entries
/// included). An absent lock file is an error.
pub fn verify_lock(root: &Path) -> Result<Vec<String>, String> {
    let path = root.join(LOCK_FILE);
    let text = fs::read_to_string(&path)
        .map_err(|error| format!("Cannot read `{}`: {error}", path.display()))?;
    let mut recorded: BTreeMap<String, (PathBuf, u64)> = BTreeMap::new();
    let mut structured = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "lock-format 2" {
            // Format 2: `package <name> <version> <hash> <path>` - the path is
            // the rest of the line and may contain spaces (LAB50-003).
            structured = true;
            continue;
        }
        if structured {
            let mut parts = line.splitn(5, ' ');
            let (Some("package"), Some(name), Some(_version), Some(hash), Some(path)) = (
                parts.next(),
                parts.next(),
                parts.next(),
                parts.next(),
                parts.next(),
            ) else {
                return Err(format!("Malformed lock line: `{line}`"));
            };
            let hash = u64::from_str_radix(hash, 16)
                .map_err(|_| format!("Malformed hash in lock line: `{line}`"))?;
            recorded.insert(name.to_owned(), (PathBuf::from(path), hash));
            continue;
        }
        // Legacy formats: `package <name> <path> <hash>` or
        // `package <name> <version> <path> <hash>`.
        let parts: Vec<&str> = line.split_whitespace().collect();
        let (name, path, hash) = match parts.as_slice() {
            ["package", name, _version, path, hash] => (*name, *path, *hash),
            ["package", name, path, hash] => (*name, *path, *hash),
            _ => return Err(format!("Malformed lock line: `{line}`")),
        };
        let hash = u64::from_str_radix(hash, 16)
            .map_err(|_| format!("Malformed hash in lock line: `{line}`"))?;
        recorded.insert(name.to_owned(), (PathBuf::from(path), hash));
    }
    let mut drifted = Vec::new();
    let recorded_paths: BTreeMap<String, PathBuf> = recorded
        .iter()
        .map(|(name, (path, _))| (name.clone(), path.clone()))
        .collect();
    for (name, (path, hash)) in recorded {
        match hash_directory(&path) {
            Ok(current) if current == hash => {}
            _ => drifted.push(name),
        }
    }
    // A dependency added to (or removed from) the manifest after locking, or
    // one whose path changed, is drift even when the old copy is unchanged.
    // A resolution error (for example a deleted dependency directory) is left
    // to the hash check above, which already reports it.
    if let Ok(entries) = resolve(root) {
        for entry in entries {
            let recorded = recorded_paths.get(&entry.name);
            let same = match recorded {
                Some(path) => {
                    *path == entry.path
                        || (fs::canonicalize(path).ok().is_some()
                            && fs::canonicalize(path).ok() == fs::canonicalize(&entry.path).ok())
                }
                None => false,
            };
            if !same {
                drifted.push(entry.name);
            }
        }
    }
    drifted.sort();
    drifted.dedup();
    Ok(drifted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_manifest() {
        let manifest = Manifest::parse(
            "# demo\nname = demo\nversion = 0.1.0\ndependency helper = ../helper\n",
        )
        .unwrap();
        assert_eq!(manifest.name, "demo");
        assert_eq!(manifest.dependencies.len(), 1);
        assert_eq!(manifest.dependencies[0].name, "helper");
    }

    #[test]
    fn rejects_unknown_keys_and_bad_lines() {
        assert!(Manifest::parse("unknown = 1\n").is_err());
        assert!(Manifest::parse("no equals sign\n").is_err());
    }

    #[test]
    fn hashes_are_stable_and_sensitive_to_content() {
        let directory = std::env::temp_dir().join(format!("turch_hash_{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("a.turch"), "print(1)\n").unwrap();
        let first = hash_directory(&directory).unwrap();
        assert_eq!(first, hash_directory(&directory).unwrap());
        std::fs::write(directory.join("a.turch"), "print(2)\n").unwrap();
        assert_ne!(first, hash_directory(&directory).unwrap());
        let _ = std::fs::remove_dir_all(&directory);
    }
}
