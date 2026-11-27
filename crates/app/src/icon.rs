//! The app icon, drawn in code (no image decoder needed): a rounded blue square with a check mark.
//! `packaging/icons` holds the same picture as PNG/ICO, produced by `tasker --write-icons`.

pub const BLUE: [u8; 3] = [0x2F, 0x6F, 0xEB];
pub const RED: [u8; 3] = [0xE0, 0x3E, 0x3E];

/// RGBA pixels, `size` x `size`. `badge` draws a red dot (overdue tasks exist).
pub fn rgba(size: u32, badge: bool) -> Vec<u8> {
    let s = size as f32;
    let mut px = vec![0u8; (size * size * 4) as usize];
    let r = s * 0.22;
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // rounded square coverage
            let dx = (fx - s / 2.0).abs() - (s / 2.0 - r);
            let dy = (fy - s / 2.0).abs() - (s / 2.0 - r);
            let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() - r;
            let a_box = (0.5 - outside).clamp(0.0, 1.0);
            if a_box <= 0.0 {
                continue;
            }
            let mut c = BLUE;
            // check mark: two thick segments
            let d = seg(fx / s, fy / s, 0.26, 0.52, 0.43, 0.69).min(seg(fx / s, fy / s, 0.43, 0.69, 0.76, 0.33));
            let w = 0.075;
            let a_check = ((w - d) * s + 0.5).clamp(0.0, 1.0);
            for ch in c.iter_mut() {
                *ch = lerp(*ch, 255, a_check);
            }
            if badge {
                let bd = ((fx / s - 0.8).powi(2) + (fy / s - 0.2).powi(2)).sqrt();
                let a_b = ((0.18 - bd) * s + 0.5).clamp(0.0, 1.0);
                for (ch, r) in c.iter_mut().zip(RED) {
                    *ch = lerp(*ch, r, a_b);
                }
            }
            let o = ((y * size + x) * 4) as usize;
            px[o..o + 3].copy_from_slice(&c);
            px[o + 3] = (a_box * 255.0) as u8;
        }
    }
    px
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).round() as u8
}

fn seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (vx, vy, wx, wy) = (bx - ax, by - ay, px - ax, py - ay);
    let t = ((wx * vx + wy * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
    ((wx - t * vx).powi(2) + (wy - t * vy).powi(2)).sqrt()
}

/// Minimal PNG encoder (stored/uncompressed deflate blocks) for writing packaging icons.
pub fn png(size: u32, rgba: &[u8]) -> Vec<u8> {
    png_rect(size, size, rgba)
}

/// Same for any `w` x `h` RGBA image (used for `--screenshot`).
pub fn png_rect(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    fn crc32(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut c = kind.to_vec();
        c.extend(data);
        out.extend(&c);
        out.extend(crc32(&c).to_be_bytes());
    }
    let mut raw = Vec::new();
    for row in rgba.chunks((w * 4) as usize) {
        raw.push(0);
        raw.extend(row);
    }
    let mut z = vec![0x78, 0x01];
    for (i, block) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        z.push(last as u8);
        z.extend((block.len() as u16).to_le_bytes());
        z.extend((!(block.len() as u16)).to_le_bytes());
        z.extend(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// .ico containing PNG images (supported since Windows Vista).
pub fn ico(sizes: &[u32]) -> Vec<u8> {
    let pngs: Vec<Vec<u8>> = sizes.iter().map(|&s| png(s, &rgba(s, false))).collect();
    let mut out = vec![0, 0, 1, 0];
    out.extend((sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (s, p) in sizes.iter().zip(&pngs) {
        let d = if *s >= 256 { 0 } else { *s as u8 };
        out.extend([d, d, 0, 0, 1, 0, 32, 0]);
        out.extend((p.len() as u32).to_le_bytes());
        out.extend(offset.to_le_bytes());
        offset += p.len() as u32;
    }
    for p in pngs {
        out.extend(p);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn icon_has_opaque_center_and_transparent_corner() {
        let px = super::rgba(64, true);
        assert_eq!(px.len(), 64 * 64 * 4);
        assert_eq!(px[3], 0, "corner transparent");
        let c = ((32 * 64 + 32) * 4) as usize;
        assert_eq!(px[c + 3], 255);
        let png = super::png(16, &super::rgba(16, false));
        assert_eq!(&png[1..4], b"PNG");
        assert_eq!(&super::ico(&[16, 32])[..4], &[0, 0, 1, 0]);
    }
}
