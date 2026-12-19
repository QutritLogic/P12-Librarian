//! On Windows, puts the app's icon and version details into the .exe, so that Explorer, the
//! Start menu and Task Manager show them.

use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=assets/windows/p12-librarian.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let mut numbers = version
        .split(['.', '-', '+'])
        .map(|part| part.parse::<u16>().unwrap_or(0));
    let [major, minor, patch] = [(); 3].map(|_| numbers.next().unwrap_or(0));
    let icon = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("assets/windows/p12-librarian.ico")
        .display()
        .to_string()
        .replace('\\', "\\\\");
    let resource = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Daniel Sandberg"
      VALUE "FileDescription", "P12 Librarian"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "p12-librarian"
      VALUE "LegalCopyright", "Copyright (c) 2026 Daniel Sandberg. MIT License."
      VALUE "OriginalFilename", "p12-librarian.exe"
      VALUE "ProductName", "P12 Librarian"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let path = Path::new(&env::var("OUT_DIR").unwrap()).join("p12-librarian.rc");
    fs::write(&path, resource).unwrap();
    embed_resource::compile(&path, embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
