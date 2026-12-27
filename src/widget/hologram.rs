//! Draws the hologram: circuit traces on turning spheres, as light on a transparent picture.

use std::{
    f32::consts::{PI, TAU},
    sync::LazyLock,
};

/// How the hologram behaves; the window eases from one to the next.
#[derive(Clone, Copy)]
pub struct Mood {
    pub spin: f32,
    pub pulse: f32,
    pub bright: f32,
    /// How far the shells are drawn in towards the core.
    pub gather: f32,
}

impl Mood {
    pub fn ease(&mut self, to: Mood, by: f32) {
        for (now, to) in
            [(&mut self.spin, to.spin), (&mut self.pulse, to.pulse), (&mut self.bright, to.bright), (&mut self.gather, to.gather)]
        {
            *now += (to - *now) * by;
        }
    }
}

/// A square-cornered path over a sphere, like a track on a circuit board.
struct Trace {
    shell: usize,
    phase: f32,
    points: Vec<[f32; 3]>,
}

struct Shell {
    radius: f32,
    spin: f32,
    traces: usize,
}

const SHELLS: [Shell; 3] = [
    Shell { radius: 1.0, spin: 1.0, traces: 95 },
    Shell { radius: 0.72, spin: -1.6, traces: 50 },
    Shell { radius: 0.42, spin: 2.4, traces: 22 },
];
/// Steps in a full turn; every trace runs along this grid.
const GRID: i32 = 60;
/// Lines that carry energy from the core out to the middle shell.
const SPOKES: usize = 16;
const MOTES: usize = 260;

pub struct Hologram {
    traces: Vec<Trace>,
    /// Loose points between the shells.
    motes: Vec<[f32; 3]>,
    angle: f32,
    flow: f32,
    time: f32,
}

/// Light on a `width` wide picture: 0 is nothing, 1 and up is bright.
pub struct Light<'a> {
    pub pixels: &'a mut [f32],
    pub width: usize,
    pub height: usize,
}

fn on_sphere(lon: i32, lat: i32) -> [f32; 3] {
    let (lon, lat) = (lon as f32 / GRID as f32 * TAU, lat as f32 / GRID as f32 * TAU);
    [lat.cos() * lon.sin(), lat.sin(), lat.cos() * lon.cos()]
}

impl Hologram {
    pub fn new() -> Self {
        // A fixed seed: Power looks the same every day.
        let mut seed = 0x9E37_79B9u32;
        let mut random = move |below: i32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % below as u32) as i32
        };
        let mut traces = Vec::new();
        for (shell, about) in SHELLS.iter().enumerate() {
            for _ in 0..about.traces {
                let (mut lon, mut lat) = (random(GRID), random(23) - 11);
                let mut points = vec![on_sphere(lon, lat)];
                let mut along = random(2) == 0;
                for _ in 0..2 + random(4) {
                    let way = random(2) * 2 - 1;
                    for _ in 0..1 + random(if along { 6 } else { 3 }) {
                        if along {
                            lon += way;
                        } else {
                            lat = (lat + way).clamp(-13, 13);
                        }
                        points.push(on_sphere(lon, lat));
                    }
                    along = !along;
                }
                traces.push(Trace { shell, phase: random(1000) as f32 / 1000.0, points });
            }
        }
        for _ in 0..SPOKES {
            let end = on_sphere(random(GRID), random(25) - 12);
            let points = (2..=10).map(|i| end.map(|c| c * i as f32 / 10.0)).collect();
            traces.push(Trace { shell: 1, phase: random(1000) as f32 / 1000.0, points });
        }
        let motes = (0..MOTES)
            .map(|_| {
                let far = 0.45 + random(1000) as f32 / 1000.0 * 0.7;
                on_sphere(random(GRID), random(29) - 14).map(|c| c * far)
            })
            .collect();
        Self { traces, motes, angle: 0.0, flow: 0.0, time: 0.0 }
    }

    pub fn advance(&mut self, seconds: f32, mood: &Mood) {
        self.angle = (self.angle + mood.spin * seconds) % (TAU * 10.0);
        self.flow += mood.pulse * seconds;
        self.time += seconds;
    }

    /// `level` is how loud the voice is, 0 to 1.
    pub fn draw(&self, light: &mut Light, centre: (f32, f32), radius: f32, mood: &Mood, level: f32) {
        let (tilt_sin, tilt_cos) = (0.38 + 0.08 * (self.time * 0.4).sin()).sin_cos();
        let thin = (radius / 110.0).clamp(0.55, 1.5);
        let (sin, cos) = (self.angle * 0.6).sin_cos();
        for (i, m) in self.motes.iter().enumerate() {
            let (x, z) = (m[0] * cos + m[2] * sin, m[2] * cos - m[0] * sin);
            let far = (1.0 - mood.gather + level * 0.25) * radius;
            let twinkle = 0.5 + 0.5 * (self.time * 1.7 + i as f32).sin();
            light.glow((centre.0 + x * far, centre.1 - m[1] * far), thin * 1.1, (0.3 + 0.35 * z) * twinkle * mood.bright);
        }
        for trace in &self.traces {
            // One in five is a main line.
            let width = if trace.phase < 0.2 { thin * 1.7 } else { thin };
            let shell = &SHELLS[trace.shell];
            let (sin, cos) = (self.angle * shell.spin).sin_cos();
            // The voice pushes traces outwards, each in its own rhythm.
            let push = level * 0.24 * (0.5 + 0.5 * (self.time * 11.0 + trace.phase * TAU).sin());
            let size = shell.radius * (1.0 - mood.gather * (1.0 - 0.4 * trace.phase)) + push;
            let place = |p: &[f32; 3]| {
                let (x, z) = (p[0] * cos + p[2] * sin, p[2] * cos - p[0] * sin);
                let (y, z) = (p[1] * tilt_cos - z * tilt_sin, p[1] * tilt_sin + z * tilt_cos);
                let near = 1.0 / (1.0 - 0.22 * z * size);
                (centre.0 + x * size * radius * near, centre.1 - y * size * radius * near, z)
            };
            let count = trace.points.len() - 1;
            // A spark that runs along the trace, then rests.
            let spark = (self.flow + trace.phase * 2.4) % 2.4 * count as f32;
            let mut from = place(&trace.points[0]);
            for (i, point) in trace.points[1..].iter().enumerate() {
                let to = place(point);
                let front = ((from.2 + to.2) * 0.25 + 0.5).clamp(0.0, 1.0);
                let behind = spark - i as f32;
                let lit = if (0.0..3.0).contains(&behind) { 1.6 * (1.0 - behind / 3.0) } else { 0.0 };
                let power = (0.10 + 0.75 * front * front) * mood.bright * (1.0 + level) + lit * (0.25 + front) * mood.bright;
                light.line((from.0, from.1), (to.0, to.1), width, power);
                from = to;
            }
            let front = (from.2 * 0.5 + 0.5).clamp(0.0, 1.0);
            light.glow((from.0, from.1), width * 2.2, (0.15 + front) * mood.bright);
        }
        self.brackets(light, centre, radius, mood, level, thin);
        let beat = 1.0 + 0.08 * (self.time * 2.2).sin() + level * 0.9;
        light.glow(centre, radius * 0.13 * beat, 1.5 * mood.bright);
        light.glow(centre, radius * 0.42 * beat, 0.42 * mood.bright);
    }

    /// Broken arcs with square ends that turn around the sphere.
    fn brackets(&self, light: &mut Light, centre: (f32, f32), radius: f32, mood: &Mood, level: f32, width: f32) {
        for (reach, start, length, way) in [(1.2, 0.0, 0.9, 0.5), (1.2, PI, 0.9, 0.5), (1.27, 1.7, 0.45, -0.35), (1.27, 4.6, 0.7, -0.35)] {
            let reach = (reach + level * 0.06 - mood.gather * 0.15) * radius;
            let begin = start + self.angle * way;
            let at = |a: f32, r: f32| (centre.0 + a.cos() * r, centre.1 + a.sin() * r);
            let steps = 14;
            for i in 0..steps {
                let angle = |i: i32| begin + length * i as f32 / steps as f32;
                light.line(at(angle(i), reach), at(angle(i + 1), reach), width, 0.5 * mood.bright);
            }
            for end in [begin, begin + length] {
                light.line(at(end, reach), at(end, reach - radius * 0.06), width, 0.6 * mood.bright);
            }
        }
    }
}

/// A curve worked out once: an exponential for every pixel of every frame took a third of a processor core.
struct Curve {
    values: Vec<f32>,
    per_step: f32,
}

impl Curve {
    fn new(end: f32, f: fn(f32) -> f32) -> Self {
        let steps = 2048;
        Self { values: (0..=steps).map(|i| f(i as f32 * end / steps as f32)).collect(), per_step: steps as f32 / end }
    }

    fn at(&self, x: f32) -> f32 {
        self.values[((x * self.per_step + 0.5) as usize).min(self.values.len() - 1)]
    }
}

/// By the square of the distance from a line, and from the middle of a glow.
static LINE: LazyLock<Curve> = LazyLock::new(|| Curve::new(16.0, |d2| (-d2 * 1.8).exp() + 0.10 * (-d2 * 0.35).exp()));
static GLOW: LazyLock<Curve> = LazyLock::new(|| Curve::new(4.84, |d2| (-d2 * 1.4).exp() * (1.0 - d2.sqrt() / 2.2)));
static SHADE: LazyLock<Curve> = LazyLock::new(|| Curve::new(8.0, |light| 1.0 - (-light).exp()));

impl Light<'_> {
    fn add(&mut self, x: i32, y: i32, power: f32) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            self.pixels[y as usize * self.width + x as usize] += power;
        }
    }

    /// A soft-edged line with a faint halo.
    fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, power: f32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let steep = dy.abs() > dx.abs();
        let length = dx.abs().max(dy.abs()).max(1.0);
        let steps = length.ceil() as i32;
        // Slanted lines cross more of each row, so distances shrink by this much.
        let slant = length / dx.hypot(dy).max(1.0);
        let reach = (width * 3.0).ceil() as i32;
        let curve = &*LINE;
        for i in 0..steps {
            let t = (i as f32 + 0.5) / steps as f32;
            let (x, y) = (a.0 + dx * t, a.1 + dy * t);
            let (main, cross) = if steep { (y, x) } else { (x, y) };
            let base = cross.floor() as i32;
            for off in -reach..=reach {
                let d = ((base + off) as f32 + 0.5 - cross) * slant / width;
                let p = power * curve.at(d * d);
                let (main, cross) = (main.floor() as i32, base + off);
                if steep {
                    self.add(cross, main, p)
                } else {
                    self.add(main, cross, p)
                }
            }
        }
    }

    pub fn glow(&mut self, centre: (f32, f32), size: f32, power: f32) {
        let reach = (size * 2.2).ceil() as i32;
        let (cx, cy) = (centre.0.floor() as i32, centre.1.floor() as i32);
        let curve = &*GLOW;
        for y in cy - reach..=cy + reach {
            for x in cx - reach..=cx + reach {
                let (dx, dy) = ((x as f32 + 0.5 - centre.0) / size, (y as f32 + 0.5 - centre.1) / size);
                let d2 = dx * dx + dy * dy;
                if d2 < 4.84 {
                    self.add(x, y, power * curve.at(d2));
                }
            }
        }
    }
}

/// Red, green, blue of faint and of bright light; None is the original gold.
pub type Tint = Option<[[f32; 3]; 2]>;

pub const TINTS: [(&str, Tint); 6] = [
    ("gold", None),
    ("blue", Some([[0.05, 0.45, 1.0], [0.6, 0.92, 1.0]])),
    ("red", Some([[1.0, 0.12, 0.08], [1.0, 0.6, 0.45]])),
    ("green", Some([[0.05, 0.8, 0.3], [0.65, 1.0, 0.75]])),
    ("purple", Some([[0.6, 0.2, 1.0], [0.9, 0.72, 1.0]])),
    ("white", Some([[0.6, 0.66, 0.76], [1.0, 1.0, 1.0]])),
];

/// Premultiplied BGRA for some light over a dark backing: deep colour, then bright, then near white.
pub fn colour(light: f32, backing: f32, tint: Tint) -> [u8; 4] {
    if light == 0.0 && backing == 0.0 {
        return [0; 4];
    }
    let t = SHADE.at(light);
    let green = t * (0.36 + 0.54 * t);
    let blue = t * (0.04 + 0.66 * t * t);
    let [red, green, blue] = match tint {
        None => [t, green, blue],
        Some([faint, bright]) => std::array::from_fn(|i| t * (faint[i] + (bright[i] - faint[i]) * t)),
    };
    [blue, green, red, t.max(backing)].map(|c| (c * 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_validly_premultiplied() {
        for i in 0..100 {
            let [b, g, r, a] = colour(i as f32 / 10.0, 0.3, None);
            assert!(a >= r && r >= g && g >= b, "{i}");
            for (name, tint) in TINTS {
                let [b, g, r, a] = colour(i as f32 / 10.0, 0.3, tint);
                assert!(a >= r.max(g).max(b), "{name} {i}");
            }
        }
        assert_eq!(colour(0.0, 0.0, None), [0; 4], "empty pixels let clicks through");
    }

    /// The same numbers are in the phone app's GeometryTest: change the shape in both, and in panel.html.
    #[test]
    fn the_shape_is_the_one_the_phone_draws() {
        let hologram = Hologram::new();
        assert_eq!(hologram.traces.iter().map(|t| t.points.len() - 1).sum::<usize>(), 1642);
        let last = hologram.motes.last().unwrap();
        for (is, should) in last.iter().zip([0.119257, -0.416740, -0.561059]) {
            assert!((is - should).abs() < 1e-4, "{last:?}");
        }
    }

    #[test]
    fn it_draws_and_never_leaves_the_picture() {
        let mut hologram = Hologram::new();
        let mood = Mood { spin: 1.0, pulse: 1.0, bright: 1.0, gather: 0.0 };
        hologram.advance(0.5, &mood);
        let mut pixels = vec![0.0; 80 * 60];
        // Bigger than the picture on purpose.
        hologram.draw(&mut Light { pixels: &mut pixels, width: 80, height: 60 }, (40.0, 30.0), 90.0, &mood, 1.0);
        assert!(pixels.iter().all(|p| p.is_finite()));
        assert!(pixels.iter().sum::<f32>() > 100.0);
    }
}
