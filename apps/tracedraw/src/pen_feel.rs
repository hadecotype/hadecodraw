//! Pen-feel layer: live stroke stabilization, pressure
//! smoothing/curve, end taper and named starting presets.
//!
//! This module is intentionally independent from any proprietary brush
//! assets or names. It only transforms points and pressure readings that
//! TraceDraw already receives, so the existing drawing tools,
//! shortcuts, document model and exporters remain in charge.

use serde::{Deserialize, Serialize};
use tracedraw_core::geometry::Point;

/// A monotonic cubic pressure response. The two adjustable values are
/// the output heights of the inner control points; the curve always
/// passes through (0, 0) and (1, 1).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PressureCurve {
    /// Output for a light touch, 0..1. Higher makes light pressure wider.
    pub light: f64,
    /// Output for a heavy touch, 0..1. Lower keeps heavy pressure narrower.
    pub heavy: f64,
}

impl Default for PressureCurve {
    fn default() -> Self {
        Self {
            light: 0.25,
            heavy: 0.75,
        }
    }
}

impl PressureCurve {
    pub fn map(self, pressure: f64) -> f64 {
        if !pressure.is_finite() {
            return 0.0;
        }
        let t = pressure.clamp(0.0, 1.0);
        let light = finite_clamp(self.light, 0.0, 1.0, 0.25);
        let heavy = finite_clamp(self.heavy, 0.0, 1.0, 0.75).max(light);
        let u = 1.0 - t;
        (3.0 * u * u * t * light + 3.0 * u * t * t * heavy + t * t * t).clamp(0.0, 1.0)
    }
}

/// Settings shared by Freehand (F5) and Brush Strokes (I).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PenFeelSettings {
    /// Live rope stabilization, 0..100. Zero follows the pointer exactly.
    pub streamline: f64,
    /// Pressure smoothing, 0..100. Zero keeps every reading as reported.
    pub streamline_pressure: f64,
    pub pressure_curve: PressureCurve,
    /// Share of stroke length tapered at the start, 0..0.45.
    pub taper_start: f64,
    /// Share of stroke length tapered at the end, 0..0.45.
    pub taper_end: f64,
    /// Last named preset applied, if any. Manual edits clear it in the UI.
    pub preset: Option<PenFeelPreset>,
}

impl Default for PenFeelSettings {
    fn default() -> Self {
        Self {
            streamline: 35.0,
            streamline_pressure: 35.0,
            pressure_curve: PressureCurve::default(),
            taper_start: 0.0,
            taper_end: 0.0,
            preset: None,
        }
    }
}

impl PenFeelSettings {
    pub fn sanitized(self) -> Self {
        Self {
            streamline: finite_clamp(self.streamline, 0.0, 100.0, 35.0),
            streamline_pressure: finite_clamp(self.streamline_pressure, 0.0, 100.0, 35.0),
            pressure_curve: PressureCurve {
                light: finite_clamp(self.pressure_curve.light, 0.0, 1.0, 0.25),
                heavy: finite_clamp(self.pressure_curve.heavy, 0.0, 1.0, 0.75),
            },
            taper_start: finite_clamp(self.taper_start, 0.0, 0.45, 0.0),
            taper_end: finite_clamp(self.taper_end, 0.0, 0.45, 0.0),
            preset: self.preset,
        }
    }

    /// Rope length in screen pixels. The quadratic mapping keeps the
    /// useful, subtle range wide and reserves a long rope for high values.
    pub fn rope_px(self) -> f64 {
        let amount = self.sanitized().streamline / 100.0;
        amount * amount * 72.0
    }

    pub fn map_pressure(self, pressure: f64) -> f64 {
        self.sanitized().pressure_curve.map(pressure)
    }

    pub fn taper_scale(self, t: f64) -> f64 {
        taper_scale(t, self.taper_start, self.taper_end)
    }
}

/// Named starting points. Applying one also maps the existing Brush
/// Strokes mode/width/pressure/smoothing in the property bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PenFeelPreset {
    HadecoGlyph,
    StudioInk,
    Technical,
    PencilSketch,
    Calligraphy,
    BlobFill,
}

impl PenFeelPreset {
    pub const ALL: [Self; 6] = [
        Self::HadecoGlyph,
        Self::StudioInk,
        Self::Technical,
        Self::PencilSketch,
        Self::Calligraphy,
        Self::BlobFill,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::HadecoGlyph => "pen_feel.preset_hadeco_glyph",
            Self::StudioInk => "pen_feel.preset_studio_ink",
            Self::Technical => "pen_feel.preset_technical",
            Self::PencilSketch => "pen_feel.preset_pencil_sketch",
            Self::Calligraphy => "pen_feel.preset_calligraphy",
            Self::BlobFill => "pen_feel.preset_blob_fill",
        }
    }

    pub fn settings(self) -> PenFeelSettings {
        let (streamline, streamline_pressure, light, heavy, taper_start, taper_end) = match self {
            // Narrow pressure response: on a 100 mm glyph page, a 5.5 mm
            // brush stays close to the intended 52-58 glyph units.
            Self::HadecoGlyph => (42.0, 45.0, 0.42, 0.58, 0.01, 0.01),
            Self::StudioInk => (55.0, 50.0, 0.32, 0.78, 0.08, 0.14),
            Self::Technical => (72.0, 65.0, 0.46, 0.54, 0.0, 0.0),
            Self::PencilSketch => (22.0, 28.0, 0.18, 0.68, 0.05, 0.10),
            Self::Calligraphy => (48.0, 42.0, 0.24, 0.86, 0.12, 0.18),
            Self::BlobFill => (38.0, 40.0, 0.40, 0.62, 0.02, 0.02),
        };
        PenFeelSettings {
            streamline,
            streamline_pressure,
            pressure_curve: PressureCurve { light, heavy },
            taper_start,
            taper_end,
            preset: Some(self),
        }
    }
}

/// Live rope stabilizer in page coordinates. It is the vector-tool
/// counterpart of the pixel editor's rope: the drawn point trails the
/// pointer until the rope is pulled tight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Streamline {
    at: Point,
    len: f64,
}

impl Streamline {
    pub fn new(at: Point, len: f64) -> Self {
        Self {
            at,
            len: if len.is_finite() { len.max(0.0) } else { 0.0 },
        }
    }

    pub fn pull(&mut self, to: Point) -> Point {
        let delta = to - self.at;
        let dist = delta.hypot();
        if dist > self.len && dist.is_finite() {
            let k = (dist - self.len) / dist;
            self.at = Point::new(self.at.x + delta.x * k, self.at.y + delta.y * k);
        }
        self.at
    }

    pub fn at(self) -> Point {
        self.at
    }
}

/// Exponential pressure smoothing. The first reading is kept; later
/// readings move toward the reported pressure by an amount derived from
/// the 0..100 setting. This is frame-based because TraceDraw currently
/// receives one pen sample per frame and no timestamps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PressureSmoother {
    value: Option<f64>,
    amount: f64,
}

impl PressureSmoother {
    pub fn new(amount: f64) -> Self {
        Self {
            value: None,
            amount: finite_clamp(amount, 0.0, 100.0, 0.0),
        }
    }

    pub fn push(&mut self, pressure: f64) -> f64 {
        let pressure = finite_clamp(pressure, 0.0, 1.0, 0.0);
        let Some(previous) = self.value else {
            self.value = Some(pressure);
            return pressure;
        };
        // 0 -> alpha 1 (raw), 100 -> alpha 0.08 (very calm).
        let alpha = 1.0 - (self.amount / 100.0) * 0.92;
        let next = previous + (pressure - previous) * alpha;
        self.value = Some(next);
        next
    }
}

/// Smoothstep taper at both ends. A zero taper leaves that end full
/// width; overlapping tapers multiply, which keeps short strokes sane.
pub fn taper_scale(t: f64, start: f64, end: f64) -> f64 {
    if !t.is_finite() {
        return 0.0;
    }
    let t = t.clamp(0.0, 1.0);
    let start = finite_clamp(start, 0.0, 0.45, 0.0);
    let end = finite_clamp(end, 0.0, 0.45, 0.0);
    let head = if start <= f64::EPSILON {
        1.0
    } else {
        smoothstep((t / start).clamp(0.0, 1.0))
    };
    let tail = if end <= f64::EPSILON {
        1.0
    } else {
        smoothstep(((1.0 - t) / end).clamp(0.0, 1.0))
    };
    (head * tail).clamp(0.0, 1.0)
}

fn smoothstep(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

fn finite_clamp(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamline_keeps_small_wobble_inside_the_rope() {
        let mut rope = Streamline::new(Point::ZERO, 10.0);
        assert_eq!(rope.pull(Point::new(3.0, 4.0)), Point::ZERO);
        let pulled = rope.pull(Point::new(30.0, 0.0));
        assert!((pulled.x - 20.0).abs() < 1e-9);
        assert!(pulled.y.abs() < 1e-9);
        assert_eq!(rope.at(), pulled);
    }

    #[test]
    fn streamline_zero_length_follows_the_pointer() {
        let mut rope = Streamline::new(Point::ZERO, 0.0);
        assert_eq!(rope.pull(Point::new(2.0, 3.0)), Point::new(2.0, 3.0));
    }

    #[test]
    fn pressure_smoothing_reduces_a_jump_without_losing_direction() {
        let mut raw = PressureSmoother::new(0.0);
        assert_eq!(raw.push(0.2), 0.2);
        assert_eq!(raw.push(1.0), 1.0);

        let mut smooth = PressureSmoother::new(100.0);
        assert_eq!(smooth.push(0.2), 0.2);
        let next = smooth.push(1.0);
        assert!(next > 0.2 && next < 0.3, "{next}");
        assert!(smooth.push(1.0) > next);
    }

    #[test]
    fn pressure_curve_is_monotonic_and_keeps_its_endpoints() {
        let curve = PressureCurve {
            light: 0.45,
            heavy: 0.55,
        };
        assert_eq!(curve.map(0.0), 0.0);
        assert_eq!(curve.map(1.0), 1.0);
        let mut previous = 0.0;
        for i in 1..=20 {
            let value = curve.map(f64::from(i) / 20.0);
            assert!(value >= previous, "{value} < {previous}");
            previous = value;
        }
        assert!(curve.map(0.25) > 0.25, "light pressure is boosted");
        assert!(curve.map(0.75) < 0.75, "heavy pressure is restrained");
    }

    #[test]
    fn taper_only_narrows_the_requested_ends() {
        assert_eq!(taper_scale(0.0, 0.0, 0.0), 1.0);
        assert_eq!(taper_scale(0.0, 0.2, 0.0), 0.0);
        assert_eq!(taper_scale(1.0, 0.0, 0.2), 0.0);
        assert!((taper_scale(0.5, 0.2, 0.2) - 1.0).abs() < 1e-9);
        assert!(taper_scale(0.1, 0.2, 0.0) > 0.0);
        assert!(taper_scale(0.1, 0.2, 0.0) < 1.0);
    }

    #[test]
    fn presets_are_sanitized_and_remember_their_name() {
        for preset in PenFeelPreset::ALL {
            let settings = preset.settings();
            assert_eq!(settings.preset, Some(preset));
            assert_eq!(settings, settings.sanitized());
            assert!(settings.rope_px() >= 0.0);
        }
        let glyph = PenFeelPreset::HadecoGlyph.settings();
        assert!(glyph.pressure_curve.map(0.25) > 0.35);
        assert!(glyph.pressure_curve.map(0.75) < 0.65);
    }

    #[test]
    fn old_settings_without_pen_feel_deserialize_with_defaults() {
        let settings: PenFeelSettings = serde_json::from_str("{}").expect("defaults");
        assert_eq!(settings, PenFeelSettings::default());
    }
}
