use cpui::Bitmap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconBadge {
    Idle,
    Running,
    Error,
}

/// Generate a crisp, supersampled 32x32 RGBA icon matching `assets/icon.svg`
/// (Obsidian Slate · Over-the-Wall Zigzag Bridge: A -> Relay -> B).
pub fn app_icon(badge: IconBadge) -> Bitmap {
    render_icon(32, badge)
}

/// Generate a high-resolution logo bitmap for in-UI branding (sidebar, About card).
pub fn logo_bitmap(size: u32) -> Bitmap {
    render_icon(size, IconBadge::Idle)
}

fn render_icon(size: u32, badge: IconBadge) -> Bitmap {
    let size = size as usize;
    let ss = if size <= 48 { 4usize } else { 2usize };
    let scale = 256.0 / size as f32;
    let inv_n = 1.0 / (ss * ss) as f32;
    let mut rgba = vec![0u8; size * size * 4];

    for y in 0..size {
        for x in 0..size {
            let mut ar = 0.0f32;
            let mut ag = 0.0f32;
            let mut ab = 0.0f32;
            let mut aa = 0.0f32;

            for sy in 0..ss {
                for sx in 0..ss {
                    let u = (x as f32 + (sx as f32 + 0.5) / ss as f32) * scale;
                    let v = (y as f32 + (sy as f32 + 0.5) / ss as f32) * scale;
                    let [r, g, b, a] = sample_icon(u, v, badge);
                    ar += r * a;
                    ag += g * a;
                    ab += b * a;
                    aa += a;
                }
            }

            aa *= inv_n;
            let idx = (y * size + x) * 4;
            if aa > 1e-6 {
                rgba[idx] = (ar * inv_n / aa).clamp(0.0, 255.0).round() as u8;
                rgba[idx + 1] = (ag * inv_n / aa).clamp(0.0, 255.0).round() as u8;
                rgba[idx + 2] = (ab * inv_n / aa).clamp(0.0, 255.0).round() as u8;
            }
            rgba[idx + 3] = (aa.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

    Bitmap::from_rgba(size as u32, size as u32, rgba).expect("valid RGBA icon")
}

fn sample_icon(x: f32, y: f32, badge: IconBadge) -> [f32; 4] {
    let mut col = if sd_rounded_rect(x, y, 12.0, 12.0, 232.0, 232.0, 58.0) <= 0.0 {
        let t = (((x - 12.0) + (y - 12.0)) / 464.0).clamp(0.0, 1.0);
        let r = lerp(30.0, 11.0, t); // #1E293B -> #0B1120
        let g = lerp(41.0, 17.0, t);
        let b = lerp(59.0, 32.0, t);
        let mut c = [r, g, b, 1.0];

        // NAT / firewall vertical wall pill (white @ 22%)
        if sd_rounded_rect(x, y, 119.0, 124.0, 18.0, 74.0, 9.0) <= 0.0 {
            c = blend(c, [255.0, 255.0, 255.0], 0.22);
        }

        // Over-the-wall zigzag bridge: A(66,176) -> Relay(128,82) -> B(190,176)
        let d1 = sd_segment(x, y, 66.0, 176.0, 128.0, 82.0);
        let d2 = sd_segment(x, y, 128.0, 82.0, 190.0, 176.0);
        if d1.min(d2) <= 8.5 {
            c = blend(c, [255.0, 255.0, 255.0], 1.0);
        }

        // Machine A (cyan) & Machine B (white)
        if hypot(x - 66.0, y - 176.0) <= 17.0 {
            c = blend(c, [56.0, 189.0, 248.0], 1.0); // #38BDF8
        }
        if hypot(x - 190.0, y - 176.0) <= 17.0 {
            c = blend(c, [255.0, 255.0, 255.0], 1.0);
        }

        // Elevated Relay node ring (frps)
        let d_relay = hypot(x - 128.0, y - 82.0);
        if d_relay <= 23.0 {
            c = blend(c, [56.0, 189.0, 248.0], 1.0);
        }
        if d_relay <= 9.0 {
            c = blend(c, [11.0, 17.0, 32.0], 1.0); // #0B1120 cutout
        }

        c
    } else {
        [0.0, 0.0, 0.0, 0.0]
    };

    // Tray status dot at bottom-right
    if badge != IconBadge::Idle {
        let dist = hypot(x - 208.0, y - 208.0);
        if dist <= 40.0 {
            let dot_rgb = match badge {
                IconBadge::Running => [34.0, 197.0, 94.0],
                IconBadge::Error => [239.0, 68.0, 68.0],
                IconBadge::Idle => [148.0, 163.0, 184.0],
            };
            if dist >= 30.0 {
                col = blend(col, [255.0, 255.0, 255.0], 1.0);
            } else {
                col = blend(col, dot_rgb, 1.0);
            }
        }
    }

    col
}

fn sd_rounded_rect(x: f32, y: f32, rx: f32, ry: f32, rw: f32, rh: f32, radius: f32) -> f32 {
    let cx = rx + rw * 0.5;
    let cy = ry + rh * 0.5;
    let hx = rw * 0.5 - radius;
    let hy = rh * 0.5 - radius;
    let dx = (x - cx).abs() - hx;
    let dy = (y - cy).abs() - hy;
    hypot(dx.max(0.0), dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let denom = bax * bax + bay * bay;
    let h = if denom > 0.0 {
        ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    hypot(pax - bax * h, pay - bay * h)
}

fn blend(dst: [f32; 4], src_rgb: [f32; 3], src_a: f32) -> [f32; 4] {
    let out_a = src_a + dst[3] * (1.0 - src_a);
    if out_a <= 1e-6 {
        return [0.0, 0.0, 0.0, 0.0];
    }
    [
        (src_rgb[0] * src_a + dst[0] * dst[3] * (1.0 - src_a)) / out_a,
        (src_rgb[1] * src_a + dst[1] * dst[3] * (1.0 - src_a)) / out_a,
        (src_rgb[2] * src_a + dst[2] * dst[3] * (1.0 - src_a)) / out_a,
        out_a,
    ]
}

fn hypot(a: f32, b: f32) -> f32 {
    (a * a + b * b).sqrt()
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}
