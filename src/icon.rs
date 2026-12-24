// The game's icon, drawn pixel by pixel: a little boat upside down in the sea, under a
// pale sky. Used for the window (src/main.rs) and, on Windows, for the .exe file itself
// (build.rs includes this file). Plain Rust only, so both can use it.

/// RGBA pixels (4 bytes each, rows from the top) of a `size` x `size` icon.
pub fn icon_pixels(size: usize) -> Vec<u8> {
    // Each pixel is the average of 4 x 4 samples, for smooth edges.
    const N: usize = 4;
    let mut px = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let mut sum = [0u32; 4];
            for i in 0..N * N {
                let at = |p: usize, k: usize| (p as f32 + (k as f32 + 0.5) / N as f32) / size as f32;
                if let Some(rgb) = colour_at(at(x, i % N), at(y, i / N)) {
                    for (s, c) in sum.iter_mut().zip(rgb) {
                        *s += c as u32;
                    }
                    sum[3] += 1;
                }
            }
            let n = sum[3].max(1);
            px.extend([sum[0] / n, sum[1] / n, sum[2] / n, sum[3] * 255 / (N * N) as u32].map(|v| v as u8));
        }
    }
    px
}

/// The picture: the colour at (u, v), each from 0 to 1. None outside the rounded square.
fn colour_at(u: f32, v: f32) -> Option<[u8; 3]> {
    let (cu, cv) = ((u - 0.5).abs(), (v - 0.5).abs());
    let r = 0.18;
    if cu > 0.5 - r && cv > 0.5 - r && (cu - (0.5 - r)).hypot(cv - (0.5 - r)) > r {
        return None;
    }
    let sea = v > 0.44 + 0.018 * (u * 18.0).sin();
    // The hull, bottom up: narrower at the top.
    let hull = (0.22..0.46).contains(&v) && cu < 0.24 + (v - 0.22) * 0.65;
    // Under the water: two sails pointing down, either side of the mast.
    let big = u > 0.52 && v > 0.49 && (u - 0.52) / 0.29 + (v - 0.49) / 0.38 < 1.0;
    let small = u < 0.46 && v > 0.49 && (0.46 - u) / 0.24 + (v - 0.49) / 0.30 < 1.0;
    let mast = (0.475..0.505).contains(&u) && (0.44..0.92).contains(&v);
    Some(if hull {
        if v < 0.29 {
            [194, 61, 31]
        } else {
            [255, 107, 61]
        }
    } else if big && v < 0.60 {
        [255, 214, 51]
    } else if big {
        [255, 252, 246]
    } else if small {
        [214, 235, 242]
    } else if mast {
        [150, 105, 75]
    } else if sea {
        [13, 100, 124]
    } else {
        [160, 216, 230]
    })
}

/// A Windows .ico file holding the icon at several sizes (uncompressed 32-bit images).
#[allow(dead_code)] // used by build.rs, not by the game itself
pub fn ico_file(sizes: &[usize]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes
        .iter()
        .map(|&size| {
            let rgba = icon_pixels(size);
            let mut img = Vec::new();
            // BITMAPINFOHEADER; the height counts the image and its mask, hence * 2.
            img.extend_from_slice(&40u32.to_le_bytes());
            img.extend_from_slice(&(size as i32).to_le_bytes());
            img.extend_from_slice(&(size as i32 * 2).to_le_bytes());
            img.extend_from_slice(&1u16.to_le_bytes());
            img.extend_from_slice(&32u16.to_le_bytes());
            img.extend_from_slice(&[0u8; 24]);
            // Pixels bottom row first, as blue-green-red-alpha.
            for y in (0..size).rev() {
                for x in 0..size {
                    let i = (y * size + x) * 4;
                    img.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
                }
            }
            // The (unused) transparency mask: one bit per pixel, rows padded to 4 bytes.
            let row_bytes = size.div_ceil(32) * 4;
            img.extend(std::iter::repeat_n(0u8, row_bytes * size));
            img
        })
        .collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len();
    for (&size, img) in sizes.iter().zip(&images) {
        let dim = if size >= 256 { 0 } else { size as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(img.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += img.len();
    }
    for img in images {
        out.extend(img);
    }
    out
}
