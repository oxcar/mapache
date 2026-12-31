include!("../../build/version.rs");

fn main() {
    let _version = emit_version();
    embed_locales();
    emit_mapillary_token();
    #[cfg(windows)]
    embed_windows_resources(&_version);
}

#[cfg(windows)]
fn embed_windows_resources(version: &str) {
    let icon = "assets/icon/Mapache.ico";
    println!("cargo:rerun-if-changed={icon}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resources = winresource::WindowsResource::new();
    resources.set_icon(icon).set("ProductName", "Mapache").set("FileDescription", "Mapache");
    resources.set("FileVersion", version).set("ProductVersion", version);
    let number = windows_version(version);
    resources.set_version_info(winresource::VersionInfo::FILEVERSION, number).set_version_info(winresource::VersionInfo::PRODUCTVERSION, number);
    resources.compile().unwrap_or_else(|e| panic!("{icon} couldn't be put in the executable: {e}"));
}

#[cfg(windows)]
fn windows_version(version: &str) -> u64 {
    let date = version.trim_end_matches(|c: char| c.is_ascii_lowercase());
    let letter = version[date.len()..].bytes().next().map_or(0, |b| u64::from(b - b'a') + 1);
    date.split('.').map(|n| n.parse().unwrap_or(0)).chain([letter]).fold(0, |all, n: u64| all << 16 | n)
}

fn emit_mapillary_token() {
    let var = "MAPACHE_MAPILLARY_TOKEN";
    println!("cargo:rerun-if-env-changed={var}");
    let token: String = std::env::var(var).unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '|').collect();
    println!("cargo:rustc-env=MAPACHE_BUILT_MAPILLARY_TOKEN={token}");
}

fn embed_locales() {
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("locales");
    println!("cargo:rerun-if-changed=locales");
    let mut files: Vec<_> = std::fs::read_dir(&dir).map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "po")).collect()).unwrap_or_default();
    files.sort();
    let mut out = String::from("/// The translations: (language code of the file, its PO text).\nconst LOCALES: &[(&str, &str)] = &[\n");
    for path in files {
        let code = path.file_stem().unwrap().to_string_lossy();
        out.push_str(&format!("    ({code:?}, include_str!({:?})),\n", path.display().to_string()));
    }
    out.push_str("];\n");
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("locales.rs"), out).unwrap();
}
