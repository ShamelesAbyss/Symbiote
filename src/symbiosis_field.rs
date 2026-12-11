//! Optional local nutrient and chemistry accounting for experimental ecology.
//! A nutrient unit is a field quantity, not an organism energy unit. Callers
//! should ledger any conversion separately.

use serde::{Deserialize, Serialize};

const MIN_WORLD: f32 = -1.2;
const MAX_WORLD: f32 = 1.2;
const MAX_DIMENSION: usize = 96;
const STOCK_INITIAL: f64 = 4.0;
const STOCK_CAP: f64 = 8.0;
const SIGNAL_CAP: f64 = 4.0;
const MAX_REQUEST: f64 = 1_024.0;
const SIGNAL_DECAY: f64 = 0.06;
const DIFFUSION: f64 = 0.12;

#[derive(Clone, Copy, Debug)]
pub(crate) struct FieldPoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ResourceRequest {
    pub at: FieldPoint,
    pub amount: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FieldSample {
    pub nutrient: f64,
    pub signal: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct FieldLedger {
    pub nutrient_start: f64,
    pub nutrient_source: f64,
    pub nutrient_recycled: f64,
    pub nutrient_consumed: f64,
    pub nutrient_end: f64,
    pub signal_start: f64,
    pub signal_emitted: f64,
    pub signal_decay: f64,
    pub signal_end: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct SymbiosisField {
    width: usize,
    height: usize,
    nutrients: Vec<f64>,
    signals: Vec<f64>,
    ledger: FieldLedger,
}

impl SymbiosisField {
    pub fn new(width: usize, height: usize) -> Option<Self> {
        if !(1..=MAX_DIMENSION).contains(&width) || !(1..=MAX_DIMENSION).contains(&height) {
            return None;
        }
        let cells = width * height;
        let nutrient_start = STOCK_INITIAL * cells as f64;
        Some(Self {
            width,
            height,
            nutrients: vec![STOCK_INITIAL; cells],
            signals: vec![0.0; cells],
            ledger: FieldLedger {
                nutrient_start,
                ..FieldLedger::default()
            },
        })
    }

    pub fn is_valid(&self) -> bool {
        if !(1..=MAX_DIMENSION).contains(&self.width) || !(1..=MAX_DIMENSION).contains(&self.height)
        {
            return false;
        }
        let len = self.width * self.height;
        let ledger = self.ledger;
        self.nutrients.len() == len
            && self.signals.len() == len
            && self.nutrients.iter().all(|v| (0.0..=STOCK_CAP).contains(v))
            && self.signals.iter().all(|v| (0.0..=SIGNAL_CAP).contains(v))
            && [
                ledger.nutrient_start,
                ledger.nutrient_source,
                ledger.nutrient_recycled,
                ledger.nutrient_consumed,
                ledger.nutrient_end,
                ledger.signal_start,
                ledger.signal_emitted,
                ledger.signal_decay,
                ledger.signal_end,
            ]
            .into_iter()
            .all(|v| v.is_finite() && v >= 0.0)
    }

    pub fn sample(&self, at: FieldPoint) -> Option<FieldSample> {
        let index = self.index(at)?;
        Some(FieldSample {
            nutrient: self.nutrients[index],
            signal: self.signals[index],
        })
    }

    pub fn deposit_stock(&mut self, at: FieldPoint, amount: f64) -> f64 {
        let Some(index) = self.index(at) else {
            return 0.0;
        };
        let added = fill(&mut self.nutrients[index], amount, STOCK_CAP);
        self.ledger.nutrient_recycled += added;
        added
    }

    pub fn emit(&mut self, at: FieldPoint, amount: f64) -> f64 {
        let Some(index) = self.index(at) else {
            return 0.0;
        };
        let added = fill(&mut self.signals[index], amount, SIGNAL_CAP);
        self.ledger.signal_emitted += added;
        added
    }

    /// Competing requests see the same initial stock and receive a
    /// proportional share, not first-come priority. Invalid inputs are zero.
    pub fn split_stock(&mut self, requests: &[ResourceRequest]) -> Vec<f64> {
        let mut totals = vec![0.0; self.nutrients.len()];
        let demands: Vec<_> = requests
            .iter()
            .map(|request| {
                let index = self.index(request.at)?;
                let amount = bounded_amount(request.amount);
                totals[index] += amount;
                Some((index, amount))
            })
            .collect();

        let ratios: Vec<_> = self
            .nutrients
            .iter()
            .zip(totals)
            .map(|(&stock, demand)| if demand > stock { stock / demand } else { 1.0 })
            .collect();

        demands
            .into_iter()
            .map(|demand| {
                let Some((index, amount)) = demand else {
                    return 0.0;
                };
                let available = &mut self.nutrients[index];
                let taken = (amount * ratios[index]).min(*available);
                let before = *available;
                *available -= taken;
                let removed = before - *available;
                self.ledger.nutrient_consumed += removed;
                removed
            })
            .collect()
    }

    /// One local abiotic-source/diffusion/decay tick. Diffusion has closed
    /// boundaries and redistributes existing signal; decay is the only sink.
    pub fn advance(&mut self) -> FieldLedger {
        for (position, stock) in self.nutrients.iter_mut().enumerate() {
            let x = position % self.width;
            let y = position / self.width;
            let source = 0.025 + ((x * 13 + y * 7) % 19) as f64 * 0.002;
            self.ledger.nutrient_source += fill(stock, source, STOCK_CAP);
        }

        let mut diffused = self.signals.clone();
        for at in 0..self.signals.len() {
            if at % self.width + 1 < self.width {
                self.flux(&mut diffused, at, at + 1);
            }
            if at + self.width < self.signals.len() {
                self.flux(&mut diffused, at, at + self.width);
            }
        }
        // Positive coefficients (sum <= 1) keep the exact solution in range;
        // tolerate sub-ulp subtraction/addition drift at the boundaries.
        for (next, previous) in diffused.into_iter().zip(self.signals.iter_mut()) {
            let next = next.clamp(0.0, SIGNAL_CAP);
            *previous = next * (1.0 - SIGNAL_DECAY);
            self.ledger.signal_decay += next - *previous;
        }

        let nutrient_end = self.nutrients.iter().sum();
        let signal_end = self.signals.iter().sum();
        self.ledger.nutrient_end = nutrient_end;
        self.ledger.signal_end = signal_end;
        std::mem::replace(
            &mut self.ledger,
            FieldLedger {
                nutrient_start: nutrient_end,
                signal_start: signal_end,
                ..FieldLedger::default()
            },
        )
    }

    fn flux(&self, scratch: &mut [f64], a: usize, b: usize) {
        let flux = (self.signals[a] - self.signals[b]) * DIFFUSION;
        scratch[a] -= flux;
        scratch[b] += flux;
    }

    fn index(&self, at: FieldPoint) -> Option<usize> {
        if !(MIN_WORLD..=MAX_WORLD).contains(&at.x) || !(MIN_WORLD..=MAX_WORLD).contains(&at.y) {
            return None;
        }
        let scale = |v: f32, size: usize| {
            (((v - MIN_WORLD) / (MAX_WORLD - MIN_WORLD) * size as f32) as usize)
                .min(size.saturating_sub(1))
        };
        let x = scale(at.x, self.width);
        let y = scale(at.y, self.height);
        let index = y.checked_mul(self.width)?.checked_add(x)?;
        (index < self.nutrients.len() && index < self.signals.len()).then_some(index)
    }
}

fn bounded_amount(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, MAX_REQUEST)
    } else {
        0.0
    }
}

fn fill(slot: &mut f64, amount: f64, cap: f64) -> f64 {
    let previous = *slot;
    *slot = (*slot + bounded_amount(amount)).min(cap);
    *slot - previous
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: FieldPoint = FieldPoint { x: -1.2, y: 0.0 };
    const RIGHT: FieldPoint = FieldPoint { x: 1.2, y: 0.0 };

    fn approx(left: f64, right: f64) {
        assert!((left - right).abs() < 1e-9, "{left} differs from {right}");
    }

    #[test]
    fn weighted_competition_only_drains_the_shared_patch() {
        let mut pond = SymbiosisField::new(2, 1).unwrap();
        let allocations = pond.split_stock(&[
            ResourceRequest {
                at: LEFT,
                amount: 3.0,
            },
            ResourceRequest {
                at: LEFT,
                amount: 9.0,
            },
            ResourceRequest {
                at: RIGHT,
                amount: 1.0,
            },
        ]);
        assert_eq!(allocations, vec![1.0, 3.0, 1.0]);
        assert_eq!(pond.sample(LEFT).unwrap().nutrient, 0.0);
        assert_eq!(pond.sample(RIGHT).unwrap().nutrient, 3.0);
        assert_eq!(pond.deposit_stock(LEFT, 20.0), STOCK_CAP);
        let m = pond.advance();
        approx(
            m.nutrient_end,
            m.nutrient_start + m.nutrient_source + m.nutrient_recycled - m.nutrient_consumed,
        );
    }

    #[test]
    fn sealed_diffusion_and_decay_have_explicit_signal_accounting() {
        let mut pond = SymbiosisField::new(2, 1).unwrap();
        assert_eq!(pond.emit(LEFT, 10.0), SIGNAL_CAP);
        let m = pond.advance();
        assert!(pond.sample(RIGHT).unwrap().signal > 0.0);
        approx(
            m.signal_end,
            m.signal_start + m.signal_emitted - m.signal_decay,
        );

        let mut uniform = SymbiosisField::new(2, 1).unwrap();
        uniform.emit(LEFT, 1.0);
        uniform.emit(RIGHT, 1.0);
        uniform.advance();
        approx(uniform.sample(LEFT).unwrap().signal, 1.0 - SIGNAL_DECAY);
        approx(uniform.sample(RIGHT).unwrap().signal, 1.0 - SIGNAL_DECAY);
    }

    #[test]
    fn invalid_input_is_inert_and_snapshot_resumes_exactly() {
        let mut pond = SymbiosisField::new(2, 1).unwrap();
        let exterior = FieldPoint { x: 1.21, y: 0.0 };
        assert!(pond.sample(exterior).is_none());
        assert_eq!(pond.deposit_stock(exterior, 42.0), 0.0);
        assert_eq!(pond.emit(LEFT, f64::NAN), 0.0);
        assert_eq!(
            pond.split_stock(&[ResourceRequest {
                at: exterior,
                amount: 5.0
            }]),
            vec![0.0]
        );
        assert!(SymbiosisField::new(97, 1).is_none());
        pond.emit(RIGHT, 2.0);
        let encoded = serde_json::to_vec(&pond).unwrap();
        let mut resumed: SymbiosisField = serde_json::from_slice(&encoded).unwrap();
        assert!(resumed.is_valid());
        assert_eq!(resumed.advance(), pond.advance());
        assert_eq!(resumed, pond);
    }
}
