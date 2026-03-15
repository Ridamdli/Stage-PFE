fn main() {
  /*
  if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
    let mut res = winres::WindowsResource::new();
    res.set_manifest_file("windows-manifest.xml");
    if let Err(e) = res.compile() {
      eprintln!("Failed to compile windows resource: {}", e);
    }
  }
  */
  tauri_build::build()
}
