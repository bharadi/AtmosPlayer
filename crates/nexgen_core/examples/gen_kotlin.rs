use camino::Utf8Path;
use uniffi_bindgen::bindings::KotlinBindingGenerator;
use uniffi_bindgen::cargo_metadata::CrateConfigSupplier;
use uniffi_bindgen::library_mode::generate_bindings;

fn main() {
    let lib_path = Utf8Path::new("target/release/nexgen_core.dll");
    let out_dir = Utf8Path::new("crates/nexgen_core/android_bindings");
    let mut cmd = cargo_metadata::MetadataCommand::new();
    cmd.no_deps();
    let metadata = cmd.exec().expect("cargo metadata failed");
    let supplier = CrateConfigSupplier::from(metadata);

    generate_bindings(
        lib_path,
        Some("nexgen_core".to_string()),
        &KotlinBindingGenerator,
        &supplier,
        None,
        out_dir,
        false,
    )
    .expect("Failed to generate Kotlin bindings");

    println!("Generated Kotlin bindings in {}", out_dir);
}
