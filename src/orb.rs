//! The character: a golden holographic orb, drawn as light on the CPU.

use std::f32::consts::TAU;

pub const SIZE: usize = 320;
const CENTRE: f32 = SIZE as f32 / 2.0;
const RADIUS: f32 = 128.0;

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

struct Light(Vec<f32>);

impl Light {
    fn dot(&mut self, x: f32, y: f32, amount: f32) {
        if x < 0.0 || y < 0.0 || x >= (SIZE - 1) as f32 || y >= (SIZE - 1) as f32 {
            return;
        }
        let (i, j, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
        let at = j * SIZE + i;
        self.0[at] += amount * (1.0 - fx) * (1.0 - fy);
        self.0[at + 1] += amount * fx * (1.0 - fy);
        self.0[at + SIZE] += amount * (1.0 - fx) * fy;
        self.0[at + SIZE + 1] += amount * fx * fy;
    }

    /// A line between two points in space; nearer is brighter.
    fn line(&mut self, a: [f32; 3], b: [f32; 3], amount: f32) {
        let (a, b) = (project(a), project(b));
        let steps = (b.0 - a.0).hypot(b.1 - a.1).ceil().max(1.0) as usize;
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            let near = a.2 + (b.2 - a.2) * t;
            self.dot(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, amount * near);
        }
    }
}

/// Screen position and how bright that depth is.
fn project(p: [f32; 3]) -> (f32, f32, f32) {
    let scale = 3.2 / (3.2 - p[2]);
    (CENTRE + p[0] * RADIUS * scale * 0.88, CENTRE + p[1] * RADIUS * scale * 0.88, 0.65 + 0.35 * p[2])
}

/// Turn about the upright axis, then lean toward or away from the viewer, then roll.
fn turn([x, y, z]: [f32; 3], yaw: f32, pitch: f32, roll: f32) -> [f32; 3] {
    let (x, z) = (x * yaw.cos() + z * yaw.sin(), z * yaw.cos() - x * yaw.sin());
    let (y, z) = (y * pitch.cos() - z * pitch.sin(), y * pitch.sin() + z * pitch.cos());
    [x * roll.cos() - y * roll.sin(), x * roll.sin() + y * roll.cos(), z]
}

/// `angle` is how far it has spun, `time` seconds since it appeared.
/// Writes premultiplied BGRA, `SIZE` x `SIZE`, top row first.
pub fn draw(mood: Mood, angle: f32, time: f32, pixels: &mut [u8]) {
    let mut light = Light(vec![0.0; SIZE * SIZE]);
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
        let spark = project(at(t, (t * 6.0) as u32));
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
            let p = project(point(u));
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
        let p = project(turn([a.cos() * 0.80, 0.0, a.sin() * 0.80], 0.0, 0.42, -0.06));
        let (dx, dy) = ((random(i + 700) - 0.5) * 16.0, (random(i + 800) - 0.5) * 8.0);
        let bright = 2.5 * (0.5 + 0.5 * (time * 2.0 + i as f32).sin()) * p.2;
        for (ox, oy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
            light.dot(p.0 + dx + ox, p.1 + dy + oy, bright);
        }
    }

    // Bloom: the same light, small and blurred, laid back over itself.
    const SMALL: usize = SIZE / 4;
    let mut small = vec![0.0f32; SMALL * SMALL];
    for (i, &v) in light.0.iter().enumerate() {
        small[(i / SIZE / 4) * SMALL + i % SIZE / 4] += v / 16.0;
    }
    for step in [1, SMALL, 1, SMALL] {
        let from = small.clone();
        for i in 2 * step..from.len() - 2 * step {
            small[i] = (from[i - 2 * step] + from[i - step] + from[i] + from[i + step] + from[i + 2 * step]) / 5.0;
        }
    }

    for y in 0..SIZE {
        for x in 0..SIZE {
            let d = (x as f32 - CENTRE).hypot(y as f32 - CENTRE) / RADIUS;
            // Bilinear, or the bloom shows as squares.
            let (sx, sy) = (((x as f32 - 1.5) / 4.0).clamp(0.0, (SMALL - 2) as f32), ((y as f32 - 1.5) / 4.0).clamp(0.0, (SMALL - 2) as f32));
            let (i, fx, fy) = (sy as usize * SMALL + sx as usize, sx.fract(), sy.fract());
            let bloom = (small[i] * (1.0 - fx) + small[i + 1] * fx) * (1.0 - fy)
                + (small[i + SMALL] * (1.0 - fx) + small[i + SMALL + 1] * fx) * fy;
            let core = 1.7 * swell * swell * (-(d / (0.085 * swell)).powi(2)).exp() + 0.16 * (-(d / 0.4).powi(2)).exp();
            let v = (light.0[y * SIZE + x] * 1.7 + bloom * 2.2 + core) * mood.light;

            let glow = 1.0 - (-v * 1.5).exp();
            // Deep orange when faint, gold, then nearly white where the light piles up.
            let colour = [glow, glow * (0.42 + 0.50 * (v * 0.5).min(1.0)), glow * (v - 0.9).clamp(0.0, 1.0) * 0.75 + glow * 0.04];
            // A faint smoked glass behind it, so it still reads over a white window.
            let shade = 0.82 * ((1.15 - d) * 2.5).clamp(0.0, 1.0);
            let alpha = glow + shade * (1.0 - glow);
            let p = &mut pixels[(y * SIZE + x) * 4..][..4];
            for (channel, value) in [colour[2], colour[1], colour[0], alpha].into_iter().enumerate() {
                p[channel] = (value.min(alpha) * 255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Also writes the four states side by side on black and on white, to look at:
    /// `%TEMP%\power-orb.png`.
    #[test]
    fn every_state_draws_a_valid_orb() {
        let mut sheet = vec![0u8; SIZE * 4 * SIZE * 2 * 3];
        let mut pixels = vec![0u8; SIZE * SIZE * 4];
        for (n, mood) in MOODS.into_iter().enumerate() {
            draw(mood, 1.0 + n as f32, 2.1, &mut pixels);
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
