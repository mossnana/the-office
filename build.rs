use std::fmt::Write;
use std::path::Path;

fn main() {
    println!("cargo::rerun-if-changed=assets/app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        embed_resource::compile("assets/app.rc", embed_resource::NONE).manifest_optional().expect("assets/app.rc compiles");
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/art");
    println!("cargo::rerun-if-changed={}", root.display());
    let mut names: Vec<String> = std::fs::read_dir(&root)
        .expect("assets/art exists")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok()?.strip_suffix(".png").map(str::to_owned))
        .collect();
    names.sort();
    let mut code = String::from("static FILES: &[(&str, &[u8])] = &[\n");
    for name in names {
        let path = root.join(format!("{name}.png"));
        writeln!(code, "    ({name:?}, include_bytes!({:?})),", path.display().to_string()).expect("writable string");
    }
    code.push_str("];\n");
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    std::fs::write(Path::new(&out).join("art.rs"), code).expect("writable OUT_DIR");
}
