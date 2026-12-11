//! Seeded, bounded environmental dynamics for digital ecosystems. Gaia's
//! nutrient field is a habitat stock index, not the particles' energy currency.
use serde::{Deserialize, Serialize};

const WIDTH: usize = 32;
const COUNT: usize = WIDTH * WIDTH;
const LIMIT: f32 = 1.25;
const SEASON_TICKS: u64 = 192;
const YEAR: u64 = 4 * SEASON_TICKS;
const CURRENT_MAX: f32 = 0.015;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum GaiaScenario {
    #[default]
    Temperate,
    Arid,
    Estuary,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum GaiaSeason {
    #[default]
    Spring,
    Summer,
    Autumn,
    Winter,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct GaiaStage {
    pub scenario: GaiaScenario,
    pub tick: u64,
    pub season: GaiaSeason,
    pub drought: bool,
    pub bloom: bool,
    pub active_disturbances: usize,
    pub mean_temperature: f32,
    pub mean_moisture: f32,
    pub mean_nutrient: f32,
    /// Index units introduced through replenishment, not particle energy.
    pub nutrient_sources: f64,
    /// Index units lost through decay and disturbance.
    pub nutrient_sinks: f64,
    /// Residual from f32 storage and discrete diffusion, not a source/sink.
    pub nutrient_residual: f64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct GaiaSample {
    pub temperature: f32,
    pub moisture: f32,
    pub nutrient: f32,
    pub current_x: f32,
    pub current_y: f32,
    pub hazard: f32,
    pub scar: f32,
}

impl GaiaSample {
    fn valid(self) -> bool {
        [
            self.temperature,
            self.moisture,
            self.nutrient,
            self.hazard,
            self.scar,
        ]
        .into_iter()
        .all(|v| (0.0..=1.0).contains(&v))
            && (-CURRENT_MAX..=CURRENT_MAX).contains(&self.current_x)
            && (-CURRENT_MAX..=CURRENT_MAX).contains(&self.current_y)
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
struct StockLedger {
    sources: f64,
    sinks: f64,
    residual: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Gaia {
    scenario: GaiaScenario,
    seed: u64,
    tick: u64,
    cells: Vec<GaiaSample>,
    ledger: StockLedger,
}

#[derive(Clone, Copy)]
struct Terrain {
    // Vary on coarse contiguous patches, not individually random cells.
    relief: f32,
    channel: f32,
    basin: f32,
}

#[derive(Clone, Copy)]
struct Weather {
    season: GaiaSeason,
    warmth: f32,
    drought: bool,
    bloom: bool,
    event: Option<Disturbance>,
}

#[derive(Clone, Copy)]
struct Disturbance {
    x: f32,
    y: f32,
    radius: f32,
    force: f32,
}

fn jitter(seed: u64, key: u64) -> f32 {
    let mut z = seed.wrapping_add(key.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 40) as f32 / 16_777_216.0
}

fn lerp(a: f32, b: f32, w: f32) -> f32 {
    a + (b - a) * w
}

fn smooth(w: f32) -> f32 {
    w * w * (3.0 - 2.0 * w)
}

fn terrain(seed: u64, x: usize, y: usize) -> Terrain {
    let (rx, ry) = (x / 8, y / 8);
    let (tx, ty) = (smooth((x % 8) as f32 / 8.0), smooth((y % 8) as f32 / 8.0));
    let corner = |u: usize, v: usize| jitter(seed, (v * 8 + u) as u64 + 1);
    let relief = lerp(
        lerp(corner(rx, ry), corner(rx + 1, ry), tx),
        lerp(corner(rx, ry + 1), corner(rx + 1, ry + 1), tx),
        ty,
    );
    let (wx, wy) = world_xy(x, y);
    let bend = 0.47 * wx * wx - 0.28 + 0.25 * (jitter(seed, 71) - 0.5);
    let channel = (1.0 - ((wy - bend) / 0.34).abs()).clamp(0.0, 1.0);
    let bx = 0.48 + (jitter(seed, 73) - 0.5) * 0.42;
    let by = -0.55 + (jitter(seed, 74) - 0.5) * 0.38;
    let basin = (1.0 - ((wx - bx).abs() + (wy - by).abs()) * 1.7).clamp(0.0, 1.0);
    Terrain {
        relief,
        channel,
        basin,
    }
}

fn world_xy(x: usize, y: usize) -> (f32, f32) {
    let to_world = |i| 2.0 * LIMIT * (i as f32 / (WIDTH - 1) as f32) - LIMIT;
    (to_world(x), to_world(y))
}

fn weather(seed: u64, scenario: GaiaScenario, tick: u64) -> Weather {
    let month = tick % YEAR;
    let season = match month / SEASON_TICKS {
        0 => GaiaSeason::Spring,
        1 => GaiaSeason::Summer,
        2 => GaiaSeason::Autumn,
        _ => GaiaSeason::Winter,
    };
    let progress = smooth((month % SEASON_TICKS) as f32 / SEASON_TICKS as f32);
    let warmth = match season {
        GaiaSeason::Spring => lerp(0.25, 1.0, progress),
        GaiaSeason::Summer => lerp(1.0, 0.35, progress),
        GaiaSeason::Autumn => lerp(0.35, 0.0, progress),
        GaiaSeason::Winter => lerp(0.0, 0.25, progress),
    };
    let wet_cycle = tick / YEAR;
    let drought = match scenario {
        GaiaScenario::Temperate => {
            (222..310).contains(&month) && jitter(seed, wet_cycle + 99) > 0.44
        }
        GaiaScenario::Arid => (132..406).contains(&month),
        GaiaScenario::Estuary => false,
    };
    let bloom = match scenario {
        GaiaScenario::Temperate => (46..128).contains(&month),
        GaiaScenario::Arid => false,
        GaiaScenario::Estuary => (18..175).contains(&month) || (475..527).contains(&month),
    };
    let spacing = match scenario {
        GaiaScenario::Arid => 1153,
        GaiaScenario::Temperate => 887,
        GaiaScenario::Estuary => 1009,
    };
    let epoch = tick / spacing;
    let key = epoch.wrapping_mul(17).wrapping_add(211);
    let start = 55 + (jitter(seed, key) * (spacing - 150) as f32) as u64;
    let age = (tick % spacing).checked_sub(start);
    let event = age.filter(|&age| age < 30).map(|age| Disturbance {
        x: (jitter(seed, key + 1) - 0.5) * 1.65,
        y: (jitter(seed, key + 2) - 0.5) * 1.65,
        radius: 0.18 + 0.23 * jitter(seed, key + 3),
        force: 1.0 - (age as f32 / 30.0),
    });
    Weather {
        season,
        warmth,
        drought,
        bloom,
        event,
    }
}

fn targets(scenario: GaiaScenario, climate: Weather, t: Terrain, x: f32, y: f32) -> GaiaSample {
    let (temperature, moisture, nutrient, flow) = match scenario {
        GaiaScenario::Temperate => (
            0.42 + 0.28 * climate.warmth + 0.16 * x / LIMIT - 0.18 * t.relief,
            0.25 + 0.32 * t.channel + 0.24 * t.basin + 0.19 * (1.0 - t.relief),
            0.13 + 0.26 * t.channel + 0.15 * t.basin + 0.15 * t.relief,
            0.0045,
        ),
        GaiaScenario::Arid => (
            0.64 + 0.25 * climate.warmth + 0.10 * x / LIMIT - 0.21 * t.relief,
            0.095 + 0.52 * t.basin + 0.13 * t.channel + 0.09 * (1.0 - t.relief),
            0.035 + 0.42 * t.basin + 0.09 * t.channel + 0.09 * t.relief,
            0.002,
        ),
        GaiaScenario::Estuary => (
            0.36 + 0.24 * climate.warmth + 0.10 * x / LIMIT - 0.16 * t.relief,
            0.27 + 0.59 * t.channel + 0.14 * t.basin + 0.11 * (1.0 - t.relief),
            0.095 + 0.50 * t.channel + 0.15 * t.basin + 0.10 * t.relief,
            0.013,
        ),
    };
    let heat = if climate.drought { 0.065 } else { 0.0 };
    let dry = if climate.drought {
        0.14 * (1.0 - 0.65 * t.basin)
    } else {
        0.0
    };
    let burst = if climate.bloom {
        0.21 * (t.channel + t.basin).min(1.0)
    } else {
        0.0
    };
    let tempo = 0.58 + 0.42 * climate.warmth;
    // The channel bends through the terrain; away from it only a weaker
    // counterflow remains, and normal velocity falls to zero at hard edges.
    let strength = flow * tempo * (1.26 * t.channel - 0.15);
    GaiaSample {
        temperature: (temperature + heat).clamp(0.0, 1.0),
        moisture: (moisture - dry).clamp(0.0, 1.0),
        nutrient: (nutrient + burst).clamp(0.0, 1.0),
        current_x: (strength * (1.0 - x.abs() / LIMIT)).clamp(-CURRENT_MAX, CURRENT_MAX),
        current_y: (0.78 * x * strength * (1.0 - y.abs() / LIMIT)).clamp(-CURRENT_MAX, CURRENT_MAX),
        ..GaiaSample::default()
    }
}

impl Gaia {
    pub fn new(seed: u64, scenario: GaiaScenario) -> Self {
        let climate = weather(seed, scenario, 0);
        let cells = (0..COUNT)
            .map(|i| {
                let (x, y) = (i % WIDTH, i / WIDTH);
                let (wx, wy) = world_xy(x, y);
                let mut sample = targets(scenario, climate, terrain(seed, x, y), wx, wy);
                sample.nutrient *= sample.moisture;
                sample
            })
            .collect();
        Self {
            scenario,
            seed,
            tick: 0,
            cells,
            ledger: StockLedger::default(),
        }
    }

    pub fn stage(&self) -> GaiaStage {
        let climate = weather(self.seed, self.scenario, self.tick);
        let (mut temperature, mut moisture, mut nutrient) = (0.0_f64, 0.0_f64, 0.0_f64);
        for cell in &self.cells {
            temperature += f64::from(cell.temperature);
            moisture += f64::from(cell.moisture);
            nutrient += f64::from(cell.nutrient);
        }
        GaiaStage {
            scenario: self.scenario,
            tick: self.tick,
            season: climate.season,
            drought: climate.drought,
            bloom: climate.bloom,
            active_disturbances: usize::from(climate.event.is_some()),
            mean_temperature: (temperature / COUNT as f64) as f32,
            mean_moisture: (moisture / COUNT as f64) as f32,
            mean_nutrient: (nutrient / COUNT as f64) as f32,
            nutrient_sources: self.ledger.sources,
            nutrient_sinks: self.ledger.sinks,
            nutrient_residual: self.ledger.residual,
        }
    }

    pub fn sample(&self, x: f32, y: f32) -> Option<GaiaSample> {
        if !(-LIMIT..=LIMIT).contains(&x)
            || !(-LIMIT..=LIMIT).contains(&y)
            || self.cells.len() != COUNT
        {
            return None;
        }
        let index = |world: f32| ((world + LIMIT) / (2.0 * LIMIT)) * (WIDTH - 1) as f32;
        let (sx, sy) = (index(x), index(y));
        let (x0, y0) = (sx as usize, sy as usize);
        let (x1, y1) = ((x0 + 1).min(WIDTH - 1), (y0 + 1).min(WIDTH - 1));
        let (tx, ty) = (sx - x0 as f32, sy - y0 as f32);
        let (a, b, c, d) = (
            self.cells[y0 * WIDTH + x0],
            self.cells[y0 * WIDTH + x1],
            self.cells[y1 * WIDTH + x0],
            self.cells[y1 * WIDTH + x1],
        );
        let blend = |f: fn(GaiaSample) -> f32| lerp(lerp(f(a), f(b), tx), lerp(f(c), f(d), tx), ty);
        Some(GaiaSample {
            temperature: blend(|p| p.temperature),
            moisture: blend(|p| p.moisture),
            nutrient: blend(|p| p.nutrient),
            current_x: blend(|p| p.current_x),
            current_y: blend(|p| p.current_y),
            hazard: blend(|p| p.hazard),
            scar: blend(|p| p.scar),
        })
    }

    pub fn validate_snapshot(&self) -> Result<(), &'static str> {
        if self.cells.len() != COUNT
            || self.cells.iter().any(|cell| !cell.valid())
            || !(0.0..=COUNT as f64).contains(&self.ledger.sources)
            || !(0.0..=COUNT as f64).contains(&self.ledger.sinks)
            || !(-0.001..=0.001).contains(&self.ledger.residual)
        {
            return Err("invalid Gaia climate snapshot");
        }
        Ok(())
    }

    /// Diffusion uses previous-tick values and reflective (zero flux) edges.
    /// Each update is a convex combination at D=.10 (<.25); sources and sinks
    /// are accounted after diffusion. Scenario changes are fresh worlds.
    pub fn advance(&mut self) -> GaiaStage {
        if self.cells.len() != COUNT || self.tick == u64::MAX {
            return self.stage();
        }
        self.tick += 1;
        let climate = weather(self.seed, self.scenario, self.tick);
        let old = self.cells.clone();
        let mut ledger = StockLedger::default();
        let mut total_change = 0.0_f64;
        for (i, cell) in self.cells.iter_mut().enumerate() {
            let (x, y) = (i % WIDTH, i / WIDTH);
            let (wx, wy) = world_xy(x, y);
            let t = terrain(self.seed, x, y);
            let target = targets(self.scenario, climate, t, wx, wy);
            let previous = old[i];
            let pulse = climate.event.map_or(0.0, |event| {
                let d2 = (wx - event.x) * (wx - event.x) + (wy - event.y) * (wy - event.y);
                ((1.0 - d2 / (event.radius * event.radius)).clamp(0.0, 1.0)) * event.force
            });
            let scar = (previous.scar * 0.9975 + pulse * 0.083).min(1.0);
            let temperature = lerp(previous.temperature, target.temperature, 0.055);
            let moisture = lerp(
                previous.moisture,
                (target.moisture - 0.23 * scar).max(0.0),
                0.048,
            );
            let hazard = (pulse * 0.83
                + 0.09 * scar
                + 0.13 * (temperature - 0.76).max(0.0)
                + 0.2 * (0.12 - moisture).max(0.0))
            .min(1.0);
            let neighbors = [
                y * WIDTH + x.saturating_sub(1),
                y * WIDTH + (x + 1).min(WIDTH - 1),
                y.saturating_sub(1) * WIDTH + x,
                (y + 1).min(WIDTH - 1) * WIDTH + x,
            ];
            let base = f64::from(previous.nutrient);
            let diffused = 0.6 * base
                + 0.1
                    * neighbors
                        .into_iter()
                        .map(|n| f64::from(old[n].nutrient))
                        .sum::<f64>();
            // Scar suppresses replenishment long after the hazard pulse ends;
            // diversity survives as locally paced regrowth, not a world reset.
            let desired = f64::from(target.nutrient * moisture * (1.0 - 0.64 * scar));
            let source = (desired - diffused).max(0.0) * 0.056;
            let sink =
                ((diffused - desired).max(0.0) * 0.034 + f64::from(pulse) * 0.065).min(diffused);
            let nutrient = (diffused + source - sink).clamp(0.0, 1.0) as f32;
            ledger.sources += source;
            ledger.sinks += sink;
            total_change += f64::from(nutrient) - base;
            *cell = GaiaSample {
                temperature,
                moisture,
                nutrient,
                hazard,
                scar,
                current_x: target.current_x,
                current_y: target.current_y,
            };
        }
        ledger.residual = total_change - ledger.sources + ledger.sinks;
        self.ledger = ledger;
        self.stage()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_contains_distinct_gradients_and_no_flow_through_boundary() {
        let world = Gaia::new(15, GaiaScenario::Estuary);
        let a = world.sample(-LIMIT, 0.0).unwrap();
        let b = world.sample(LIMIT, 0.0).unwrap();
        assert!(b.temperature > a.temperature);
        assert_eq!(a.current_x, 0.0);
        assert_eq!(b.current_x, 0.0);
        assert_eq!(world.sample(0.0, -LIMIT).unwrap().current_y, 0.0);
        assert_eq!(world.sample(0.0, LIMIT).unwrap().current_y, 0.0);
        assert!(world.sample(f32::NAN, 0.0).is_none());
        assert!(world.sample(1.26, 0.0).is_none());
        let low = world
            .cells
            .iter()
            .map(|p| p.moisture)
            .fold(1.0_f32, f32::min);
        let high = world
            .cells
            .iter()
            .map(|p| p.moisture)
            .fold(0.0_f32, f32::max);
        assert!(high - low > 0.4);
    }

    #[test]
    fn climates_exhibit_distinct_scenarios_and_seasons() {
        let mut arid = Gaia::new(15, GaiaScenario::Arid);
        let mut wet = Gaia::new(15, GaiaScenario::Estuary);
        assert!(arid.stage().mean_moisture < wet.stage().mean_moisture);
        assert!(arid.stage().mean_temperature > wet.stage().mean_temperature);
        let mut ever_bloomed = false;
        for _ in 0..240 {
            arid.advance();
            let s = wet.advance();
            ever_bloomed |= s.bloom;
            assert!(!s.drought);
        }
        assert!(ever_bloomed);
        assert!(arid.stage().drought && !arid.stage().bloom);
        assert_eq!(arid.stage().season, GaiaSeason::Summer);
        arid.validate_snapshot().unwrap();
        wet.validate_snapshot().unwrap();
    }

    #[test]
    fn rare_local_pulse_leaves_a_scar_then_recovers_gradually() {
        let mut world = Gaia::new(1234, GaiaScenario::Temperate);
        let began = (1..885)
            .find(|tick| {
                weather(1234, GaiaScenario::Temperate, *tick)
                    .event
                    .is_some()
            })
            .unwrap();
        for _ in 0..began + 29 {
            world.advance();
        }
        assert_eq!(world.stage().active_disturbances, 1);
        let scarred = world.cells.iter().filter(|cell| cell.scar > 0.02).count();
        assert!(scarred > 0 && scarred < COUNT / 4);
        let top = world.cells.iter().map(|p| p.scar).fold(0.0_f32, f32::max);
        let s = world.advance();
        assert_eq!(s.active_disturbances, 0);
        for _ in 0..40 {
            world.advance();
        }
        let later = world.cells.iter().map(|p| p.scar).fold(0.0_f32, f32::max);
        assert!(later > 0.1 && later < top);
        assert!(world.sample(-LIMIT, -LIMIT).unwrap().scar == 0.0);
    }

    #[test]
    fn seeded_resume_is_exact_and_stock_delta_has_bounded_residual() {
        let mut continuous = Gaia::new(31415, GaiaScenario::Estuary);
        let different = Gaia::new(31416, GaiaScenario::Estuary);
        assert_ne!(continuous.cells, different.cells);
        for _ in 0..47 {
            continuous.advance();
        }
        let mut restored: Gaia =
            serde_json::from_slice(&serde_json::to_vec(&continuous).unwrap()).unwrap();
        restored.validate_snapshot().unwrap();
        assert_eq!(restored, continuous);
        let stock = |g: &Gaia| g.cells.iter().map(|p| f64::from(p.nutrient)).sum::<f64>();
        for _ in 0..220 {
            let before = stock(&restored);
            let a = restored.advance();
            let b = continuous.advance();
            let actual_change = stock(&restored) - before;
            assert_eq!(a, b);
            assert!(
                (actual_change - a.nutrient_sources + a.nutrient_sinks - a.nutrient_residual).abs()
                    < 1e-8
            );
            assert!(a.nutrient_residual.abs() < 1e-4);
        }
        assert_eq!(restored, continuous);
    }

    #[test]
    fn malformed_archives_and_terminal_tick_do_not_advance() {
        let mut world = Gaia::new(1, GaiaScenario::default());
        world.tick = u64::MAX;
        let before = world.clone();
        assert_eq!(world.advance().tick, u64::MAX);
        assert_eq!(world, before);
        world.cells[0].current_x = 0.1;
        assert!(world.validate_snapshot().is_err());
        world.cells.clear();
        assert!(world.validate_snapshot().is_err());
        assert!(world.sample(0.0, 0.0).is_none());
    }
}
