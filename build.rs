use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icon = out.join("rail.ico");
    let mut data = vec![0, 0, 1, 0, 1, 0, 32, 32, 0, 0, 1, 0, 32, 0];
    data.extend_from_slice(&4264u32.to_le_bytes());
    data.extend_from_slice(&22u32.to_le_bytes());
    for n in [40u32, 32, 64, 0x200001, 0, 4096, 0, 0, 0, 0] {
        data.extend_from_slice(&n.to_le_bytes())
    }
    for y in 0i32..32 {
        for x in 0i32..32 {
            let dx = x - x.clamp(8, 23);
            let dy = y - y.clamp(8, 23);
            let mut pixel = if dx * dx + dy * dy <= 64 {
                [39, 29, 22, 255]
            } else {
                [0; 4]
            };
            for (i, (top, color)) in [
                (17, [198, 226, 95, 255]),
                (25, [137, 167, 255, 255]),
                (20, [255, 199, 132, 255]),
                (13, [255, 161, 193, 255]),
            ]
            .into_iter()
            .enumerate()
            {
                if (x - 5 - 6 * i as i32).abs() <= 1 && (7..top).contains(&y) {
                    pixel = color
                }
            }
            data.extend_from_slice(&pixel);
        }
    }
    data.extend_from_slice(&[0u8; 128]);
    fs::write(&icon, data).unwrap();
    let rc = out.join("rail.rc");
    // Windows version resource, taken from the version in Cargo.toml.
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = ["MAJOR", "MINOR", "PATCH"]
        .map(|part| env::var(format!("CARGO_PKG_VERSION_{part}")).unwrap())
        .join(",");
    let info = format!(
        r#"1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "AI Usage Bar"
      VALUE "FileVersion", "{version}"
      VALUE "OriginalFilename", "AIUsageBar.exe"
      VALUE "ProductName", "AI Usage Bar"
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
    fs::write(
        &rc,
        format!(
            "1 ICON \"{}\"\n{info}",
            icon.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    embed_resource::compile(rc, embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
