use std::{env, fs, path::PathBuf};

fn main() {
    ensure_windows_icon();
    tauri_build::build();
}

fn ensure_windows_icon() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let icon_dir = manifest.join("icons");
    let icon_path = icon_dir.join("icon.ico");
    if icon_path.exists() { return; }
    fs::create_dir_all(&icon_dir).expect("create Tauri icon directory");

    // Minimal 16x16, 32-bit ICO: dark tile with a bronze pixel-art M.
    let width = 16usize;
    let height = 16usize;
    let xor_size = width * height * 4;
    let mask_size = height * 4;
    let image_size = 40 + xor_size + mask_size;
    let mut bytes = Vec::with_capacity(22 + image_size);

    // ICONDIR
    bytes.extend_from_slice(&0u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());

    // ICONDIRENTRY
    bytes.push(width as u8);
    bytes.push(height as u8);
    bytes.push(0);
    bytes.push(0);
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&32u16.to_le_bytes());
    bytes.extend_from_slice(&(image_size as u32).to_le_bytes());
    bytes.extend_from_slice(&22u32.to_le_bytes());

    // BITMAPINFOHEADER
    bytes.extend_from_slice(&40u32.to_le_bytes());
    bytes.extend_from_slice(&(width as i32).to_le_bytes());
    bytes.extend_from_slice(&((height * 2) as i32).to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&32u16.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&(xor_size as u32).to_le_bytes());
    bytes.extend_from_slice(&0i32.to_le_bytes());
    bytes.extend_from_slice(&0i32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());

    // BGRA pixels, bottom-up.
    for y in (0..height).rev() {
        for x in 0..width {
            let bronze = x == 3 || x == 12 || (y >= 4 && y <= 9 && (x == 3 + (y - 3) / 2 || x == 12 - (y - 3) / 2));
            if bronze {
                bytes.extend_from_slice(&[94, 164, 201, 255]);
            } else {
                bytes.extend_from_slice(&[10, 7, 9, 255]);
            }
        }
    }

    // AND mask (transparent mask bits are all zero).
    bytes.resize(22 + image_size, 0);
    fs::write(icon_path, bytes).expect("write generated Movus icon");
}
