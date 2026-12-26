//! The character: a holographic orb, gold by default, drawn as light on the CPU.

use std::f32::consts::TAU;

/// The size the shape was designed at; other sizes are scaled from it.
const DESIGN: f32 = 320.0;

/// Red, green, blue of the faint light and of the bright.
pub type Palette = [[f32; 3]; 2];

pub fn palette(name: &str) -> Option<Palette> {
    Some(match name {
        "gold" | "orange" | "yellow" => [[1.0, 0.42, 0.0], [1.0, 0.92, 0.5]],
        "blue" | "cyan" => [[0.0, 0.45, 1.0], [0.55, 0.9, 1.0]],
        "red" => [[1.0, 0.1, 0.05], [1.0, 0.55, 0.4]],
        "green" => [[0.0, 0.75, 0.3], [0.6, 1.0, 0.7]],
        "purple" | "violet" => [[0.55, 0.15, 1.0], [0.9, 0.7, 1.0]],
        "pink" => [[1.0, 0.15, 0.55], [1.0, 0.7, 0.85]],
        "white" | "silver" => [[0.55, 0.62, 0.72], [1.0, 1.0, 1.0]],
        _ => {
            let hex = name.strip_prefix('#').filter(|h| h.len() == 6)?;
            let rgb = u32::from_str_radix(hex, 16).ok()?;
            let colour = [16, 8, 0].map(|shift| ((rgb >> shift) & 255) as f32 / 255.0);
            [colour, colour.map(|c| c * 0.4 + 0.6)]
        }
    })
}

/// How the orb moves in one state; blended so a change of state never jumps.
#[derive(Clone, Copy)]
pub struct Mood {
    pub spin: f32,
    pub light: f32,
    /// How far the core swells, and how fast.
    pub pulse: f32,
    pub beat: f32,
}

/// Idle, listening, thinking, speaking.
pub const MOODS: [Mood; 4] = [
    Mood { spin: 0.25, light: 0.65, pulse: 0.06, beat: 1.6 },
    Mood { spin: 0.45, light: 1.0, pulse: 0.16, beat: 3.5 },
    Mood { spin: 1.9, light: 0.95, pulse: 0.08, beat: 7.0 },
    Mood { spin: 0.6, light: 1.1, pulse: 0.40, beat: 9.0 },
];

impl Mood {
    pub fn toward(&mut self, to: Mood, amount: f32) {
        let mix = |a: &mut f32, b: f32| *a += (b - *a) * amount;
        mix(&mut self.spin, to.spin);
        mix(&mut self.light, to.light);
        mix(&mut self.pulse, to.pulse);
        mix(&mut self.beat, to.beat);
    }
}

/// The same "random" number for the same seed, so the shape holds still between frames.
fn random(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ 0x5851_F42D;
    x = (x ^ (x >> 16)).wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35);
    (x ^ (x >> 16)) as f32 / u32::MAX as f32
}

/// Buffers kept from one frame to the next.
#[derive(Default)]
pub struct Light {
    v: Vec<f32>,
    small: Vec<f32>,
    blur: Vec<f32>,
    size: usize,
    weight: f32,
}

impl Light {
    fn dot(&mut self, x: f32, y: f32, amount: f32) {
        let size = self.size;
        if x < 0.0 || y < 0.0 || x >= (size - 1) as f32 || y >= (size - 1) as f32 {
            return;
        }
        let (i, j, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
        let (at, amount) = (j * size + i, amount * self.weight);
        self.v[at] += amount * (1.0 - fx) * (1.0 - fy);
        self.v[at + 1] += amount * fx * (1.0 - fy);
        self.v[at + size] += amount * (1.0 - fx) * fy;
        self.v[at + size + 1] += amount * fx * fy;
    }

    /// Screen position and how bright that depth is.
    fn project(&self, p: [f32; 3]) -> (f32, f32, f32) {
        let (centre, radius) = (self.size as f32 / 2.0, self.size as f32 * 0.4);
        let scale = 3.2 / (3.2 - p[2]) * radius * 0.88;
        (centre + p[0] * scale, centre + p[1] * scale, 0.65 + 0.35 * p[2])
    }

    /// A line between two points in space; nearer is brighter.
    fn line(&mut self, a: [f32; 3], b: [f32; 3], amount: f32) {
        let (a, b) = (self.project(a), self.project(b));
        let steps = (b.0 - a.0).hypot(b.1 - a.1).ceil().max(1.0) as usize;
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            let near = a.2 + (b.2 - a.2) * t;
            self.dot(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, amount * near);
        }
    }
}

/// Turn about the upright axis, then lean toward or away from the viewer, then roll.
fn turn([x, y, z]: [f32; 3], yaw: f32, pitch: f32, roll: f32) -> [f32; 3] {
    let (x, z) = (x * yaw.cos() + z * yaw.sin(), z * yaw.cos() - x * yaw.sin());
    let (y, z) = (y * pitch.cos() - z * pitch.sin(), y * pitch.sin() + z * pitch.cos());
    [x * roll.cos() - y * roll.sin(), x * roll.sin() + y * roll.cos(), z]
}

/// `angle` is how far it has spun, `time` seconds since it appeared.
/// Writes premultiplied BGRA, `size` x `size` (a multiple of 4), top row first.
pub fn draw(light: &mut Light, mood: Mood, angle: f32, time: f32, size: usize, [faint, bright]: Palette, pixels: &mut [u8]) {
    let scale = size as f32 / DESIGN;
    light.size = size;
    light.weight = scale.sqrt();
    light.v.clear();
    light.v.resize(size * size, 0.0);
    let swell = 1.0 + mood.pulse * (time * mood.beat).sin() * (0.6 + 0.4 * (time * mood.beat * 0.37).sin());

    // Broken rings, each on its own tilt, with teeth on the edge.
    // (radius, pitch, roll, speed, brightness)
    let rings = [
        (1.00, 1.25, 0.10, 1.0, 0.75),
        (0.97, 1.32, 0.12, -0.6, 0.40),
        (0.80, 0.35, -0.50, -1.4, 0.45),
        (0.62, -0.20, 0.30, 1.8, 0.50),
        (0.98, 0.10, 0.00, 0.3, 0.35),
        (0.43, 1.10, -0.35, -2.2, 0.60),
        (0.80, 0.42, -0.06, 0.8, 1.10),
        (0.77, 0.42, -0.06, 0.8, 0.60),
    ];
    for (r, &(radius, pitch, roll, speed, bright)) in rings.iter().enumerate() {
        const PARTS: u32 = 120;
        let on = |i: u32, radius: f32| {
            let a = i as f32 / PARTS as f32 * TAU + angle * speed;
            turn([a.cos() * radius, 0.0, a.sin() * radius], 0.0, pitch, roll)
        };
        for i in 0..PARTS {
            let seed = r as u32 * 1000 + i / 4;
            if random(seed) < 0.22 {
                continue;
            }
            light.line(on(i, radius), on(i + 1, radius), bright);
            light.line(on(i, radius * 0.94), on(i + 1, radius * 0.94), bright * 0.35);
            if random(seed * 7 + i) > 0.72 {
                light.line(on(i, radius * 0.90), on(i, radius * (1.02 + 0.08 * random(i + seed))), bright * 0.9);
            }
        }
    }

    // Spokes: crooked threads from the core to the shell, with a spark running out along each.
    for i in 0..26u32 {
        let (u, v) = (random(i + 50) * TAU, (random(i + 90) * 2.0 - 1.0) * 0.8);
        let flat = (1.0 - v * v).sqrt();
        let way = turn([u.cos() * flat, v, u.sin() * flat], angle * 0.5, 0.25, 0.0);
        let at = |t: f32, k: u32| {
            let jitter = |n: u32| (random(i * 40 + k * 3 + n) - 0.5) * 0.07 * t;
            [way[0] * t + jitter(0), way[1] * t + jitter(1), way[2] * t + jitter(2)]
        };
        let reach = 0.6 + 0.45 * random(i + 7);
        for k in 0..6 {
            let t = |k: u32| 0.16 + (reach - 0.16) * k as f32 / 6.0;
            light.line(at(t(k), k), at(t(k + 1), k + 1), 0.42 * (1.0 - k as f32 / 8.0));
        }
        let t = 0.16 + (reach - 0.16) * (time * (0.4 + random(i)) * (0.5 + mood.spin) + random(i + 3)).fract();
        let spark = light.project(at(t, (t * 6.0) as u32));
        light.dot(spark.0, spark.1, 3.0 * spark.2);
    }

    for i in 0..11u32 {
        let a = (i as f32 + 0.5 * random(i + 400)) / 11.0 * TAU + angle * 0.15;
        let bend = (random(i + 500) - 0.5) * 0.25;
        let at = |r: f32, off: f32| [(a + off).cos() * r, (a + off).sin() * r, 0.15];
        light.line(at(0.19, 0.0), at(0.58, bend * 0.4), 0.8);
        light.line(at(0.58, bend * 0.4), at(1.0, 0.0), 0.55);
        light.line(at(0.25, 0.04), at(0.9, 0.04 + bend), 0.3);
    }

    // Shell: short plates and loose sparks over a sphere.
    for i in 0..520u32 {
        let (u, v) = (random(i + 1000) * TAU, random(i + 2000) * 2.0 - 1.0);
        let radius = 0.86 + 0.2 * random(i + 3000);
        let flat = (1.0 - v * v).sqrt();
        let point = |u: f32| turn([u.cos() * flat * radius, v * radius, u.sin() * flat * radius], angle * 0.8, 0.3, 0.12);
        let twinkle = 0.6 + 0.4 * (time * 3.0 + i as f32).sin();
        if i % 5 == 0 {
            light.line(point(u), point(u + 0.05 + 0.18 * random(i)), 0.55 * twinkle);
        } else {
            let p = light.project(point(u));
            light.dot(p.0, p.1, 1.1 * twinkle * p.2);
        }
    }

    // The eye: a bright ring around a hot point.
    for i in 0..90 {
        let (a, b) = (i as f32 / 90.0 * TAU, (i + 1) as f32 / 90.0 * TAU);
        for (radius, bright) in [(0.15, 1.3), (0.175, 0.6), (0.24, 0.3)] {
            let r = radius * swell;
            light.line([a.cos() * r, a.sin() * r, 0.3], [b.cos() * r, b.sin() * r, 0.3], bright);
        }
    }

    // Hot knots where the hologram piles up.
    for i in 0..70u32 {
        let a = random(i + 600) * TAU + angle * 0.8;
        let p = light.project(turn([a.cos() * 0.80, 0.0, a.sin() * 0.80], 0.0, 0.42, -0.06));
        let (dx, dy) = ((random(i + 700) - 0.5) * 16.0 * scale, (random(i + 800) - 0.5) * 8.0 * scale);
        let bright = 2.5 * (0.5 + 0.5 * (time * 2.0 + i as f32).sin()) * p.2;
        for (ox, oy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
            light.dot(p.0 + dx + ox, p.1 + dy + oy, bright);
        }
    }

    // Bloom: the same light, small and blurred, laid back over itself.
    let across = size / 4;
    light.small.clear();
    light.small.resize(across * across, 0.0);
    for (i, &v) in light.v.iter().enumerate() {
        light.small[(i / size / 4) * across + i % size / 4] += v / 16.0;
    }
    for step in [1, across, 1, across] {
        light.blur.clone_from(&light.small);
        let from = &light.blur;
        for i in 2 * step..from.len() - 2 * step {
            light.small[i] = (from[i - 2 * step] + from[i - step] + from[i] + from[i + step] + from[i + 2 * step]) / 5.0;
        }
    }

    let (centre, radius, small) = (size as f32 / 2.0, size as f32 * 0.4, &light.small);
    for y in 0..size {
        for x in 0..size {
            let d = (x as f32 - centre).hypot(y as f32 - centre) / radius;
            // Bilinear, or the bloom shows as squares.
            let (sx, sy) = (((x as f32 - 1.5) / 4.0).clamp(0.0, (across - 2) as f32), ((y as f32 - 1.5) / 4.0).clamp(0.0, (across - 2) as f32));
            let (i, fx, fy) = (sy as usize * across + sx as usize, sx.fract(), sy.fract());
            let bloom = (small[i] * (1.0 - fx) + small[i + 1] * fx) * (1.0 - fy)
                + (small[i + across] * (1.0 - fx) + small[i + across + 1] * fx) * fy;
            // Outside the sphere there is no core, and no need to work one out.
            let core = if d < 1.0 {
                1.7 * swell * swell * (-(d / (0.085 * swell)).powi(2)).exp() + 0.16 * (-(d / 0.4).powi(2)).exp()
            } else {
                0.0
            };
            let v = (light.v[y * size + x] * 1.7 + bloom * 2.2 + core) * mood.light;

            let p = &mut pixels[(y * size + x) * 4..][..4];
            // A faint smoked glass behind it, so it still reads over a white window.
            let shade = 0.82 * ((1.15 - d) * 2.5).clamp(0.0, 1.0);
            if v < 0.004 && shade == 0.0 {
                p.fill(0);
                continue;
            }
            let glow = 1.0 - (-v * 1.5).exp();
            // The faint colour, warming to the bright one, then nearly white where the light piles up.
            let warm = (v * 0.5).min(1.0);
            let white = (v - 0.9).clamp(0.0, 1.0) * 0.55;
            let alpha = glow + shade * (1.0 - glow);
            for channel in 0..3 {
                let colour = faint[channel] + (bright[channel] - faint[channel]) * warm;
                let value = glow * (colour + (1.0 - colour) * white);
                p[2 - channel] = (value.min(alpha) * 255.0) as u8;
            }
            p[3] = (alpha * 255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_by_name_or_hex() {
        assert!(palette("blue").is_some() && palette("#FF8800").is_some());
        assert!(palette("#12345").is_none() && palette("mauve").is_none());
    }

    #[test]
    fn small_sizes_draw_too() {
        let mut pixels = vec![0u8; 120 * 120 * 4];
        draw(&mut Light::default(), MOODS[0], 1.0, 1.0, 120, palette("gold").unwrap(), &mut pixels);
        assert!(pixels[(60 * 120 + 60) * 4 + 3] > 200);
    }

    /// Also writes the four states side by side on black and on white, to look at:
    /// `%TEMP%\power-orb.png`.
    #[test]
    fn every_state_draws_a_valid_orb() {
        const SIZE: usize = 320;
        let mut sheet = vec![0u8; SIZE * 4 * SIZE * 2 * 3];
        let mut pixels = vec![0u8; SIZE * SIZE * 4];
        let mut light = Light::default();
        for (n, mood) in MOODS.into_iter().enumerate() {
            let colour = palette(["gold", "blue", "purple", "#20c060"][n]).unwrap();
            draw(&mut light, mood, 1.0 + n as f32, 2.1, SIZE, colour, &mut pixels);
            assert!(pixels.chunks(4).all(|p| p[..3].iter().all(|&c| c <= p[3])), "not premultiplied");
            assert!(pixels[(SIZE / 2 * SIZE + SIZE / 2) * 4 + 3] > 200, "no core");
            assert_eq!(pixels[3], 0, "corner not transparent");
            for (row, under) in [(0, 8), (1, 235)] {
                for (i, p) in pixels.chunks(4).enumerate() {
                    let at = ((row * SIZE + i / SIZE) * SIZE * 4 + n * SIZE + i % SIZE) * 3;
                    for c in 0..3 {
                        sheet[at + c] = p[2 - c].saturating_add((under * (255 - p[3] as u32) / 255) as u8);
                    }
                }
            }
        }
        let file = std::fs::File::create(std::env::temp_dir().join("power-orb.png")).unwrap();
        let mut encoder = png::Encoder::new(file, (SIZE * 4) as u32, (SIZE * 2) as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.write_header().unwrap().write_image_data(&sheet).unwrap();
    }
}
