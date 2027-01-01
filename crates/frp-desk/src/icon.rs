use cpui::Bitmap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconBadge {
    Idle,
    Running,
    Error,
}

/// Generate a crisp 32x32 procedural RGBA icon for the window & system tray.
pub fn app_icon(badge: IconBadge) -> Bitmap {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let idx = (y * size + x) * 4;

            // Rounded square background (r = 7)
            if inside_rounded_rect(fx, fy, 1.0, 1.0, 30.0, 30.0, 7.5) {
                let t = (fx + fy) / 64.0;
                let r = lerp(79.0, 37.0, t) as u8;
                let g = lerp(70.0, 99.0, t) as u8;
                let b = lerp(229.0, 235.0, t) as u8;
                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = 255;

                // Stylized "F" tunnel glyph in white
                let in_stem = (9.0..=13.0).contains(&fx) && (7.5..=24.5).contains(&fy);
                let in_top = (9.0..=22.5).contains(&fx) && (7.5..=11.5).contains(&fy);
                let in_mid = (9.0..=19.5).contains(&fx) && (14.5..=18.2).contains(&fy);
                if in_stem || in_top || in_mid {
                    rgba[idx] = 255;
                    rgba[idx + 1] = 255;
                    rgba[idx + 2] = 255;
                }
            }

            // Status dot at bottom-right
            if badge != IconBadge::Idle {
                let dx = fx - 24.5;
                let dy = fy - 24.5;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist <= 5.5 {
                    let (r, g, b) = match badge {
                        IconBadge::Running => (34, 197, 94),
                        IconBadge::Error => (239, 68, 68),
                        IconBadge::Idle => (148, 163, 184),
                    };
                    if dist >= 4.2 {
                        rgba[idx] = 255;
                        rgba[idx + 1] = 255;
                        rgba[idx + 2] = 255;
                        rgba[idx + 3] = 255;
                    } else {
                        rgba[idx] = r;
                        rgba[idx + 1] = g;
                        rgba[idx + 2] = b;
                        rgba[idx + 3] = 255;
                    }
                }
            }
        }
    }

    Bitmap::from_rgba(size as u32, size as u32, rgba).expect("valid RGBA icon")
}

fn inside_rounded_rect(x: f32, y: f32, rx: f32, ry: f32, rw: f32, rh: f32, radius: f32) -> bool {
    let cx = x.clamp(rx + radius, rx + rw - radius);
    let cy = y.clamp(ry + radius, ry + rh - radius);
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= radius * radius
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}
