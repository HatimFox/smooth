//! Pure-Rust procedural living robot voice synthesizer (Cozmo / Vector inspired).
//! Generates 120+ distinct warm, click-free 16-bit mono WAV expressions across 24 interactive categories
//! with non-repeating phrase selection and organic pitch/tempo/timbre micro-modulation — zero external
//! audio files and 0% idle CPU.
use std::f32::consts::{PI, TAU};

/// Sample rate for synthesized clips (22.05 kHz is crisp for soft robot vocalizations while keeping buffers tiny ~3–18 KB).
pub const SAMPLE_RATE: u32 = 22_050;

/// Expressive audio category for every living Companion reaction (docked, floating, chat, and games).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RobotCue {
    Hello = 0,
    Wake = 1,
    Giggle = 2,
    Happy = 3,
    Curious = 4,
    Scan = 5,
    Idea = 6,
    Surprised = 7,
    Grumpy = 8,
    Lift = 9,
    Dizzy = 10,
    Sleepy = 11,
    Dance = 12,
    Weather = 13,
    Notify = 14,
    Ack = 15,
    FocusStart = 16,
    FocusDone = 17,
    GameMove = 18,
    GameDice = 19,
    GameCapture = 20,
    GameNervous = 21,
    GameWin = 22,
    GameLose = 23,
}

impl RobotCue {
    pub const COUNT: usize = 24;

    pub const ALL: [RobotCue; Self::COUNT] = [
        RobotCue::Hello,
        RobotCue::Wake,
        RobotCue::Giggle,
        RobotCue::Happy,
        RobotCue::Curious,
        RobotCue::Scan,
        RobotCue::Idea,
        RobotCue::Surprised,
        RobotCue::Grumpy,
        RobotCue::Lift,
        RobotCue::Dizzy,
        RobotCue::Sleepy,
        RobotCue::Dance,
        RobotCue::Weather,
        RobotCue::Notify,
        RobotCue::Ack,
        RobotCue::FocusStart,
        RobotCue::FocusDone,
        RobotCue::GameMove,
        RobotCue::GameDice,
        RobotCue::GameCapture,
        RobotCue::GameNervous,
        RobotCue::GameWin,
        RobotCue::GameLose,
    ];
}

#[derive(Clone, Copy)]
struct Tone {
    start_ms: u32,
    dur_ms: u32,
    f0: f32,
    f1: f32,
    gain: f32,
    warmth: f32,
    vibrato: (f32, f32),
}

#[allow(clippy::too_many_arguments)]
const fn t(start_ms: u32, dur_ms: u32, f0: f32, f1: f32, gain: f32, warmth: f32, vib_hz: f32, vib_depth: f32) -> Tone {
    Tone { start_ms, dur_ms, f0, f1, gain, warmth, vibrato: (vib_hz, vib_depth) }
}

type Phrase = &'static [Tone];

/// Returns all handcrafted expressive phrases for `cue` (4–6 unique phrases per category = 126 total).
fn phrases_for(cue: RobotCue) -> &'static [Phrase] {
    BANK[cue as usize]
}

const BANK: [&[Phrase]; RobotCue::COUNT] = [
    // Hello
    &[
        &[t(0, 80, 520.0, 680.0, 0.72, 0.18, 0.0, 0.0), t(76, 120, 660.0, 880.0, 0.80, 0.22, 18.0, 0.015)],
        &[t(0, 55, 587.0, 659.0, 0.68, 0.16, 0.0, 0.0), t(56, 60, 740.0, 784.0, 0.72, 0.18, 0.0, 0.0), t(116, 105, 880.0, 987.0, 0.78, 0.20, 14.0, 0.012)],
        &[t(0, 95, 480.0, 790.0, 0.74, 0.22, 20.0, 0.018), t(96, 80, 720.0, 920.0, 0.76, 0.20, 0.0, 0.0)],
        &[t(0, 65, 620.0, 540.0, 0.65, 0.18, 0.0, 0.0), t(68, 125, 600.0, 910.0, 0.80, 0.22, 16.0, 0.016)],
        &[t(0, 50, 500.0, 700.0, 0.68, 0.20, 0.0, 0.0), t(58, 50, 620.0, 820.0, 0.72, 0.20, 0.0, 0.0), t(116, 90, 780.0, 740.0, 0.74, 0.18, 12.0, 0.014)],
        &[t(0, 130, 540.0, 860.0, 0.76, 0.24, 24.0, 0.020)],
    ],
    // Wake
    &[
        &[t(0, 120, 340.0, 560.0, 0.60, 0.14, 10.0, 0.015), t(118, 110, 580.0, 780.0, 0.70, 0.18, 0.0, 0.0)],
        &[t(0, 90, 390.0, 510.0, 0.56, 0.14, 0.0, 0.0), t(92, 70, 540.0, 680.0, 0.64, 0.16, 0.0, 0.0), t(162, 95, 700.0, 820.0, 0.72, 0.18, 14.0, 0.012)],
        &[t(0, 150, 310.0, 690.0, 0.66, 0.16, 16.0, 0.018)],
        &[t(0, 80, 420.0, 380.0, 0.52, 0.14, 0.0, 0.0), t(86, 120, 460.0, 760.0, 0.70, 0.18, 12.0, 0.014)],
        &[t(0, 65, 450.0, 600.0, 0.58, 0.16, 0.0, 0.0), t(75, 115, 620.0, 880.0, 0.72, 0.18, 18.0, 0.015)],
    ],
    // Giggle
    &[
        &[t(0, 58, 640.0, 840.0, 0.70, 0.20, 0.0, 0.0), t(66, 58, 760.0, 960.0, 0.76, 0.22, 0.0, 0.0), t(132, 90, 820.0, 1080.0, 0.78, 0.24, 22.0, 0.018)],
        &[
            t(0, 45, 720.0, 920.0, 0.68, 0.22, 0.0, 0.0),
            t(52, 45, 680.0, 880.0, 0.70, 0.22, 0.0, 0.0),
            t(104, 48, 780.0, 1020.0, 0.74, 0.24, 0.0, 0.0),
            t(158, 65, 860.0, 1120.0, 0.76, 0.22, 24.0, 0.016),
        ],
        &[t(0, 62, 580.0, 900.0, 0.72, 0.20, 26.0, 0.022), t(72, 62, 660.0, 980.0, 0.74, 0.22, 26.0, 0.022), t(144, 70, 740.0, 1040.0, 0.72, 0.20, 22.0, 0.018)],
        &[t(0, 50, 880.0, 720.0, 0.66, 0.18, 0.0, 0.0), t(56, 55, 760.0, 1000.0, 0.74, 0.22, 0.0, 0.0), t(118, 75, 840.0, 1100.0, 0.76, 0.22, 20.0, 0.020)],
        &[t(0, 42, 660.0, 820.0, 0.64, 0.20, 0.0, 0.0), t(48, 42, 740.0, 920.0, 0.68, 0.20, 0.0, 0.0), t(96, 42, 820.0, 1020.0, 0.72, 0.22, 0.0, 0.0), t(144, 52, 900.0, 760.0, 0.70, 0.18, 0.0, 0.0)],
        &[t(0, 80, 690.0, 990.0, 0.72, 0.24, 30.0, 0.028), t(86, 95, 780.0, 1060.0, 0.74, 0.24, 28.0, 0.026)],
    ],
    // Happy
    &[
        &[t(0, 72, 587.3, 640.0, 0.66, 0.16, 0.0, 0.0), t(70, 110, 740.0, 880.0, 0.74, 0.18, 0.0, 0.0)],
        &[t(0, 60, 523.2, 659.2, 0.66, 0.16, 0.0, 0.0), t(58, 95, 784.0, 987.8, 0.74, 0.18, 14.0, 0.012)],
        &[t(0, 52, 659.2, 698.5, 0.64, 0.16, 0.0, 0.0), t(54, 52, 784.0, 830.6, 0.68, 0.18, 0.0, 0.0), t(108, 88, 987.8, 1046.5, 0.72, 0.18, 0.0, 0.0)],
        &[t(0, 88, 600.0, 840.0, 0.70, 0.20, 18.0, 0.016), t(90, 75, 760.0, 900.0, 0.72, 0.18, 0.0, 0.0)],
        &[t(0, 65, 554.4, 740.0, 0.66, 0.18, 0.0, 0.0), t(68, 90, 659.2, 880.0, 0.74, 0.18, 12.0, 0.010)],
        &[t(0, 110, 640.0, 920.0, 0.72, 0.20, 20.0, 0.018)],
    ],
    // Curious
    &[
        &[t(0, 115, 440.0, 660.0, 0.58, 0.14, 0.0, 0.0)],
        &[t(0, 60, 470.0, 430.0, 0.54, 0.14, 0.0, 0.0), t(64, 95, 460.0, 710.0, 0.62, 0.16, 12.0, 0.012)],
        &[t(0, 55, 520.0, 610.0, 0.56, 0.16, 0.0, 0.0), t(60, 85, 560.0, 760.0, 0.62, 0.16, 0.0, 0.0)],
        &[t(0, 125, 390.0, 640.0, 0.60, 0.16, 16.0, 0.016)],
        &[t(0, 50, 580.0, 520.0, 0.54, 0.14, 0.0, 0.0), t(56, 100, 540.0, 790.0, 0.64, 0.18, 0.0, 0.0)],
        &[t(0, 75, 410.0, 540.0, 0.56, 0.15, 0.0, 0.0), t(82, 70, 550.0, 690.0, 0.60, 0.16, 14.0, 0.012)],
    ],
    // Scan
    &[
        &[t(0, 52, 620.0, 780.0, 0.50, 0.18, 0.0, 0.0), t(60, 52, 780.0, 540.0, 0.52, 0.18, 0.0, 0.0), t(120, 65, 540.0, 840.0, 0.54, 0.20, 0.0, 0.0)],
        &[t(0, 68, 500.0, 860.0, 0.50, 0.20, 24.0, 0.020), t(76, 68, 860.0, 520.0, 0.50, 0.20, 24.0, 0.020)],
        &[t(0, 42, 700.0, 700.0, 0.48, 0.16, 0.0, 0.0), t(50, 42, 880.0, 880.0, 0.50, 0.16, 0.0, 0.0), t(100, 55, 660.0, 780.0, 0.52, 0.18, 0.0, 0.0)],
        &[t(0, 95, 480.0, 740.0, 0.50, 0.18, 28.0, 0.025), t(100, 60, 740.0, 640.0, 0.48, 0.16, 0.0, 0.0)],
        &[t(0, 48, 820.0, 640.0, 0.48, 0.18, 0.0, 0.0), t(56, 48, 640.0, 910.0, 0.52, 0.18, 0.0, 0.0)],
    ],
    // Idea
    &[
        &[t(0, 55, 659.2, 659.2, 0.66, 0.14, 0.0, 0.0), t(54, 130, 987.8, 1046.5, 0.78, 0.18, 12.0, 0.010)],
        &[t(0, 65, 587.3, 880.0, 0.70, 0.16, 0.0, 0.0), t(66, 125, 1174.7, 1174.7, 0.74, 0.14, 0.0, 0.0)],
        &[t(0, 45, 523.2, 659.2, 0.62, 0.14, 0.0, 0.0), t(46, 45, 784.0, 987.8, 0.68, 0.16, 0.0, 0.0), t(92, 115, 1046.5, 1100.0, 0.76, 0.16, 10.0, 0.010)],
        &[t(0, 80, 740.0, 1108.7, 0.74, 0.18, 16.0, 0.014)],
        &[t(0, 52, 698.5, 880.0, 0.66, 0.15, 0.0, 0.0), t(58, 120, 1046.5, 1046.5, 0.76, 0.14, 0.0, 0.0)],
    ],
    // Surprised
    &[
        &[t(0, 85, 420.0, 940.0, 0.74, 0.22, 0.0, 0.0)],
        &[t(0, 52, 520.0, 880.0, 0.70, 0.20, 0.0, 0.0), t(58, 55, 760.0, 980.0, 0.68, 0.20, 0.0, 0.0)],
        &[t(0, 95, 360.0, 860.0, 0.72, 0.24, 22.0, 0.020)],
        &[t(0, 45, 680.0, 980.0, 0.72, 0.20, 0.0, 0.0), t(52, 60, 620.0, 740.0, 0.64, 0.18, 0.0, 0.0)],
        &[t(0, 78, 490.0, 960.0, 0.74, 0.22, 18.0, 0.015)],
    ],
    // Grumpy
    &[
        &[t(0, 85, 230.0, 175.0, 0.72, 0.42, 28.0, 0.04), t(95, 110, 200.0, 145.0, 0.75, 0.45, 24.0, 0.045)],
        &[t(0, 55, 260.0, 210.0, 0.68, 0.40, 32.0, 0.045), t(62, 55, 230.0, 180.0, 0.72, 0.44, 30.0, 0.045), t(124, 85, 195.0, 140.0, 0.74, 0.46, 26.0, 0.050)],
        &[t(0, 145, 240.0, 150.0, 0.74, 0.46, 34.0, 0.055)],
        &[t(0, 70, 215.0, 250.0, 0.68, 0.42, 28.0, 0.04), t(76, 115, 240.0, 155.0, 0.76, 0.46, 26.0, 0.048)],
        &[t(0, 90, 275.0, 185.0, 0.70, 0.44, 36.0, 0.05), t(98, 90, 220.0, 160.0, 0.74, 0.44, 28.0, 0.045)],
    ],
    // Lift
    &[
        &[t(0, 95, 430.0, 820.0, 0.66, 0.18, 16.0, 0.016)],
        &[t(0, 55, 480.0, 660.0, 0.62, 0.18, 0.0, 0.0), t(55, 70, 660.0, 920.0, 0.68, 0.20, 0.0, 0.0)],
        &[t(0, 105, 380.0, 780.0, 0.66, 0.20, 22.0, 0.022)],
        &[t(0, 48, 540.0, 740.0, 0.64, 0.16, 0.0, 0.0), t(52, 65, 700.0, 880.0, 0.66, 0.18, 14.0, 0.014)],
        &[t(0, 88, 460.0, 870.0, 0.68, 0.18, 18.0, 0.018)],
    ],
    // Dizzy
    &[
        &[t(0, 130, 740.0, 380.0, 0.66, 0.20, 26.0, 0.05), t(120, 140, 520.0, 290.0, 0.62, 0.20, 22.0, 0.055)],
        &[t(0, 80, 680.0, 440.0, 0.62, 0.20, 28.0, 0.06), t(76, 80, 580.0, 360.0, 0.62, 0.20, 26.0, 0.06), t(152, 95, 460.0, 270.0, 0.60, 0.22, 22.0, 0.06)],
        &[t(0, 120, 440.0, 760.0, 0.62, 0.22, 30.0, 0.065), t(116, 130, 740.0, 310.0, 0.64, 0.22, 24.0, 0.06)],
        &[t(0, 210, 660.0, 290.0, 0.64, 0.20, 28.0, 0.070)],
        &[t(0, 95, 780.0, 420.0, 0.64, 0.22, 24.0, 0.055), t(96, 115, 420.0, 600.0, 0.60, 0.20, 24.0, 0.055)],
    ],
    // Sleepy
    &[
        &[t(0, 210, 380.0, 245.0, 0.44, 0.10, 6.0, 0.012)],
        &[t(0, 110, 410.0, 330.0, 0.42, 0.10, 0.0, 0.0), t(105, 140, 330.0, 230.0, 0.40, 0.08, 5.0, 0.010)],
        &[t(0, 185, 350.0, 220.0, 0.42, 0.08, 7.0, 0.014)],
        &[t(0, 95, 340.0, 410.0, 0.40, 0.10, 0.0, 0.0), t(96, 155, 400.0, 235.0, 0.44, 0.10, 6.0, 0.012)],
        &[t(0, 160, 390.0, 275.0, 0.40, 0.09, 5.0, 0.010)],
        &[t(0, 85, 310.0, 270.0, 0.38, 0.08, 0.0, 0.0), t(92, 130, 270.0, 210.0, 0.38, 0.08, 5.0, 0.010)],
    ],
    // Dance
    &[
        &[t(0, 52, 523.2, 587.3, 0.64, 0.22, 0.0, 0.0), t(60, 52, 659.2, 784.0, 0.68, 0.24, 0.0, 0.0), t(120, 68, 880.0, 784.0, 0.70, 0.22, 0.0, 0.0)],
        &[t(0, 48, 587.3, 587.3, 0.64, 0.24, 0.0, 0.0), t(56, 48, 740.0, 740.0, 0.66, 0.24, 0.0, 0.0), t(112, 48, 880.0, 987.8, 0.70, 0.24, 0.0, 0.0), t(166, 56, 740.0, 880.0, 0.66, 0.22, 0.0, 0.0)],
        &[t(0, 55, 493.9, 659.2, 0.64, 0.22, 0.0, 0.0), t(65, 55, 659.2, 880.0, 0.68, 0.24, 0.0, 0.0), t(128, 75, 784.0, 987.8, 0.70, 0.24, 16.0, 0.015)],
        &[t(0, 46, 659.2, 523.2, 0.62, 0.22, 0.0, 0.0), t(54, 46, 659.2, 784.0, 0.66, 0.24, 0.0, 0.0), t(108, 72, 987.8, 880.0, 0.70, 0.24, 0.0, 0.0)],
        &[t(0, 50, 554.4, 659.2, 0.64, 0.22, 0.0, 0.0), t(60, 46, 830.6, 740.0, 0.68, 0.22, 0.0, 0.0), t(114, 64, 659.2, 880.0, 0.70, 0.24, 0.0, 0.0)],
        &[
            t(0, 44, 600.0, 760.0, 0.62, 0.24, 0.0, 0.0),
            t(52, 44, 720.0, 900.0, 0.66, 0.24, 0.0, 0.0),
            t(104, 44, 640.0, 820.0, 0.66, 0.24, 0.0, 0.0),
            t(156, 60, 820.0, 980.0, 0.70, 0.22, 18.0, 0.016),
        ],
    ],
    // Weather
    &[
        // Chilly playful shiver
        &[t(0, 42, 460.0, 520.0, 0.56, 0.24, 38.0, 0.05), t(48, 42, 440.0, 500.0, 0.56, 0.24, 38.0, 0.05), t(96, 55, 420.0, 470.0, 0.54, 0.22, 34.0, 0.04)],
        // Soft raindrop plinks
        &[t(0, 52, 880.0, 620.0, 0.56, 0.12, 0.0, 0.0), t(68, 52, 740.0, 520.0, 0.54, 0.12, 0.0, 0.0), t(136, 64, 960.0, 680.0, 0.58, 0.12, 0.0, 0.0)],
        // Breezy wind glide
        &[t(0, 110, 420.0, 680.0, 0.54, 0.14, 14.0, 0.025), t(106, 115, 680.0, 460.0, 0.52, 0.12, 12.0, 0.022)],
        // Sunny sparkle
        &[t(0, 65, 659.2, 880.0, 0.62, 0.14, 0.0, 0.0), t(66, 95, 987.8, 1174.7, 0.64, 0.14, 12.0, 0.012)],
        // Cozy night hum
        &[t(0, 115, 440.0, 523.2, 0.50, 0.10, 8.0, 0.012), t(116, 120, 523.2, 493.9, 0.48, 0.10, 6.0, 0.010)],
        // Playful sky chime
        &[t(0, 60, 587.3, 740.0, 0.56, 0.14, 0.0, 0.0), t(64, 85, 880.0, 784.0, 0.58, 0.14, 0.0, 0.0)],
    ],
    // Notify
    &[
        &[t(0, 52, 680.0, 920.0, 0.58, 0.16, 0.0, 0.0), t(56, 65, 920.0, 1040.0, 0.60, 0.16, 0.0, 0.0)],
        &[t(0, 60, 784.0, 987.8, 0.58, 0.14, 0.0, 0.0)],
        &[t(0, 48, 620.0, 780.0, 0.54, 0.16, 0.0, 0.0), t(54, 58, 780.0, 940.0, 0.58, 0.16, 0.0, 0.0)],
        &[t(0, 55, 740.0, 880.0, 0.56, 0.15, 16.0, 0.014)],
        &[t(0, 45, 587.3, 880.0, 0.56, 0.16, 0.0, 0.0), t(52, 60, 880.0, 784.0, 0.54, 0.14, 0.0, 0.0)],
    ],
    // Ack
    &[
        &[t(0, 58, 540.0, 690.0, 0.54, 0.14, 0.0, 0.0)],
        &[t(0, 45, 620.0, 740.0, 0.54, 0.14, 0.0, 0.0), t(48, 52, 740.0, 820.0, 0.56, 0.14, 0.0, 0.0)],
        &[t(0, 64, 490.0, 640.0, 0.52, 0.16, 0.0, 0.0)],
        &[t(0, 48, 660.0, 784.0, 0.54, 0.14, 0.0, 0.0)],
        &[t(0, 42, 587.3, 659.2, 0.52, 0.14, 0.0, 0.0), t(46, 56, 659.2, 784.0, 0.56, 0.15, 0.0, 0.0)],
        &[t(0, 60, 520.0, 720.0, 0.54, 0.16, 14.0, 0.012)],
    ],
    // FocusStart
    &[
        &[t(0, 175, 523.25, 523.25, 0.62, 0.10, 0.0, 0.0)],
        &[t(0, 90, 440.0, 440.0, 0.56, 0.10, 0.0, 0.0), t(86, 145, 587.3, 587.3, 0.62, 0.10, 0.0, 0.0)],
        &[t(0, 165, 587.33, 587.33, 0.60, 0.10, 0.0, 0.0)],
        &[t(0, 85, 493.88, 493.88, 0.54, 0.10, 0.0, 0.0), t(82, 145, 659.25, 659.25, 0.62, 0.10, 0.0, 0.0)],
    ],
    // FocusDone
    &[
        &[t(0, 130, 523.25, 523.25, 0.70, 0.12, 0.0, 0.0), t(105, 140, 659.25, 659.25, 0.74, 0.12, 0.0, 0.0), t(210, 230, 783.99, 783.99, 0.78, 0.14, 0.0, 0.0)],
        &[t(0, 120, 587.33, 587.33, 0.68, 0.12, 0.0, 0.0), t(100, 130, 739.99, 739.99, 0.72, 0.12, 0.0, 0.0), t(200, 220, 880.0, 880.0, 0.78, 0.14, 0.0, 0.0)],
        &[
            t(0, 110, 523.25, 523.25, 0.68, 0.12, 0.0, 0.0),
            t(95, 110, 659.25, 659.25, 0.72, 0.12, 0.0, 0.0),
            t(190, 110, 783.99, 783.99, 0.74, 0.12, 0.0, 0.0),
            t(285, 200, 1046.5, 1046.5, 0.78, 0.14, 0.0, 0.0),
        ],
        &[t(0, 130, 493.88, 523.25, 0.66, 0.12, 0.0, 0.0), t(110, 130, 659.25, 659.25, 0.72, 0.12, 0.0, 0.0), t(220, 210, 987.77, 987.77, 0.76, 0.14, 0.0, 0.0)],
        &[t(0, 120, 440.0, 440.0, 0.66, 0.12, 0.0, 0.0), t(100, 130, 659.25, 659.25, 0.72, 0.12, 0.0, 0.0), t(200, 220, 880.0, 880.0, 0.78, 0.14, 0.0, 0.0)],
    ],
    // GameMove
    &[
        &[t(0, 46, 460.0, 540.0, 0.48, 0.12, 0.0, 0.0)],
        &[t(0, 44, 510.0, 590.0, 0.48, 0.12, 0.0, 0.0)],
        &[t(0, 48, 430.0, 500.0, 0.48, 0.14, 0.0, 0.0)],
        &[t(0, 42, 540.0, 480.0, 0.46, 0.12, 0.0, 0.0)],
        &[t(0, 46, 490.0, 560.0, 0.48, 0.14, 0.0, 0.0)],
    ],
    // GameDice
    &[
        &[t(0, 24, 760.0, 580.0, 0.54, 0.26, 0.0, 0.0), t(32, 24, 920.0, 680.0, 0.58, 0.26, 0.0, 0.0), t(66, 36, 640.0, 860.0, 0.62, 0.22, 0.0, 0.0)],
        &[t(0, 22, 840.0, 620.0, 0.54, 0.26, 0.0, 0.0), t(30, 22, 700.0, 900.0, 0.58, 0.26, 0.0, 0.0), t(60, 22, 960.0, 720.0, 0.56, 0.24, 0.0, 0.0), t(88, 34, 680.0, 840.0, 0.62, 0.22, 0.0, 0.0)],
        &[t(0, 25, 680.0, 520.0, 0.54, 0.26, 0.0, 0.0), t(34, 25, 880.0, 660.0, 0.58, 0.24, 0.0, 0.0), t(68, 38, 720.0, 940.0, 0.62, 0.22, 0.0, 0.0)],
        &[t(0, 22, 900.0, 700.0, 0.54, 0.26, 0.0, 0.0), t(28, 26, 640.0, 820.0, 0.58, 0.26, 0.0, 0.0), t(62, 36, 780.0, 980.0, 0.62, 0.22, 0.0, 0.0)],
        &[t(0, 24, 720.0, 880.0, 0.54, 0.24, 0.0, 0.0), t(32, 24, 620.0, 760.0, 0.58, 0.24, 0.0, 0.0), t(64, 38, 820.0, 660.0, 0.60, 0.24, 0.0, 0.0)],
    ],
    // GameCapture
    &[
        &[t(0, 52, 510.0, 720.0, 0.70, 0.22, 0.0, 0.0), t(50, 82, 740.0, 980.0, 0.76, 0.24, 0.0, 0.0)],
        &[t(0, 48, 587.3, 880.0, 0.70, 0.22, 0.0, 0.0), t(48, 78, 880.0, 1174.7, 0.76, 0.22, 0.0, 0.0)],
        &[t(0, 42, 480.0, 640.0, 0.66, 0.22, 0.0, 0.0), t(44, 42, 640.0, 820.0, 0.72, 0.22, 0.0, 0.0), t(88, 68, 820.0, 1020.0, 0.76, 0.24, 0.0, 0.0)],
        &[t(0, 55, 620.0, 920.0, 0.72, 0.24, 18.0, 0.016), t(56, 70, 780.0, 1040.0, 0.74, 0.22, 0.0, 0.0)],
        &[t(0, 50, 523.2, 784.0, 0.70, 0.20, 0.0, 0.0), t(52, 85, 784.0, 1046.5, 0.76, 0.22, 14.0, 0.012)],
    ],
    // GameNervous
    &[
        &[t(0, 66, 560.0, 470.0, 0.64, 0.22, 20.0, 0.025), t(62, 88, 450.0, 340.0, 0.66, 0.24, 18.0, 0.030)],
        &[t(0, 58, 620.0, 480.0, 0.64, 0.22, 24.0, 0.028), t(60, 82, 500.0, 360.0, 0.66, 0.24, 22.0, 0.030)],
        &[t(0, 46, 540.0, 460.0, 0.60, 0.22, 20.0, 0.022), t(50, 46, 480.0, 400.0, 0.62, 0.22, 20.0, 0.025), t(100, 68, 420.0, 320.0, 0.66, 0.24, 18.0, 0.028)],
        &[t(0, 115, 580.0, 350.0, 0.66, 0.24, 26.0, 0.035)],
        &[t(0, 52, 480.0, 560.0, 0.60, 0.20, 0.0, 0.0), t(56, 95, 540.0, 330.0, 0.66, 0.24, 22.0, 0.032)],
    ],
    // GameWin
    &[
        &[
            t(0, 72, 523.25, 523.25, 0.72, 0.18, 0.0, 0.0),
            t(68, 72, 659.25, 659.25, 0.76, 0.18, 0.0, 0.0),
            t(136, 76, 783.99, 783.99, 0.80, 0.20, 0.0, 0.0),
            t(210, 170, 1046.5, 1080.0, 0.84, 0.20, 14.0, 0.012),
        ],
        &[
            t(0, 64, 587.33, 587.33, 0.70, 0.18, 0.0, 0.0),
            t(62, 64, 739.99, 739.99, 0.74, 0.18, 0.0, 0.0),
            t(124, 68, 880.0, 880.0, 0.78, 0.20, 0.0, 0.0),
            t(192, 165, 1174.66, 1200.0, 0.82, 0.20, 14.0, 0.012),
        ],
        &[
            t(0, 60, 523.25, 659.25, 0.70, 0.20, 0.0, 0.0),
            t(64, 60, 783.99, 659.25, 0.74, 0.20, 0.0, 0.0),
            t(128, 70, 783.99, 987.77, 0.78, 0.20, 0.0, 0.0),
            t(198, 160, 1046.5, 1046.5, 0.84, 0.20, 16.0, 0.014),
        ],
        &[
            t(0, 55, 659.25, 659.25, 0.70, 0.18, 0.0, 0.0),
            t(56, 55, 783.99, 783.99, 0.74, 0.18, 0.0, 0.0),
            t(112, 55, 987.77, 987.77, 0.78, 0.20, 0.0, 0.0),
            t(168, 175, 1046.5, 1100.0, 0.84, 0.20, 15.0, 0.012),
        ],
        &[t(0, 70, 493.88, 587.33, 0.70, 0.20, 0.0, 0.0), t(72, 70, 739.99, 880.0, 0.76, 0.20, 0.0, 0.0), t(144, 170, 987.77, 1174.66, 0.84, 0.20, 16.0, 0.014)],
    ],
    // GameLose
    &[
        &[t(0, 82, 500.0, 440.0, 0.66, 0.18, 0.0, 0.0), t(80, 88, 430.0, 360.0, 0.66, 0.18, 0.0, 0.0), t(164, 135, 350.0, 270.0, 0.64, 0.20, 10.0, 0.015)],
        &[t(0, 75, 587.3, 523.2, 0.64, 0.18, 0.0, 0.0), t(76, 80, 493.9, 440.0, 0.64, 0.18, 0.0, 0.0), t(156, 145, 392.0, 293.7, 0.64, 0.20, 12.0, 0.016)],
        &[t(0, 95, 520.0, 410.0, 0.64, 0.20, 14.0, 0.018), t(96, 150, 400.0, 255.0, 0.64, 0.20, 12.0, 0.018)],
        &[t(0, 68, 460.0, 420.0, 0.62, 0.18, 0.0, 0.0), t(72, 68, 410.0, 350.0, 0.64, 0.18, 0.0, 0.0), t(144, 130, 340.0, 250.0, 0.62, 0.20, 10.0, 0.015)],
        &[t(0, 65, 540.0, 580.0, 0.60, 0.18, 0.0, 0.0), t(68, 85, 520.0, 390.0, 0.64, 0.20, 0.0, 0.0), t(152, 135, 380.0, 275.0, 0.64, 0.20, 12.0, 0.016)],
    ],
];

/// Stateful living voice picker ensuring the same cue never repeats identically twice in a row
/// and applying subtle organic pitch/tempo/timbre variation like a real Cozmo/Vector robot.
#[derive(Clone, Debug)]
pub struct RobotVoice {
    seed: u32,
    last_variant: [u8; RobotCue::COUNT],
}

impl Default for RobotVoice {
    fn default() -> Self {
        Self::new(0xC020_5A1D)
    }
}

impl RobotVoice {
    pub fn new(seed: u32) -> Self {
        Self { seed: seed.max(1), last_variant: [u8::MAX; RobotCue::COUNT] }
    }

    fn next_rand(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.seed >> 16
    }

    /// Synthesizes a fresh, non-repeating, organically modulated WAV for `cue`.
    pub fn speak(&mut self, cue: RobotCue, volume_pct: u8) -> Vec<u8> {
        if volume_pct == 0 {
            return Vec::new();
        }
        let bank = phrases_for(cue);
        let slot = cue as usize;
        let mut idx = (self.next_rand() as usize) % bank.len();
        if bank.len() > 1 && idx as u8 == self.last_variant[slot] {
            idx = (idx + 1 + (self.next_rand() as usize % (bank.len() - 1))) % bank.len();
        }
        self.last_variant[slot] = idx as u8;

        // Subtle organic pitch (±7%), tempo (±8%), and harmonic warmth variation so the voice feels alive.
        let pitch_scale = 0.93 + ((self.next_rand() % 150) as f32 / 1000.0);
        let tempo_scale = 0.92 + ((self.next_rand() % 170) as f32 / 1000.0);
        let warmth_delta = ((self.next_rand() % 130) as f32 / 1000.0) - 0.065;
        render_phrase(bank[idx], volume_pct, pitch_scale, tempo_scale, warmth_delta)
    }

    /// Decides organically whether the robot should vocalize during a game moment —
    /// so routine rolls/moves stay mostly quiet instead of sounding like mechanical game SFX.
    ///
    /// - `GameWin` / `GameLose`: always react emotionally.
    /// - `GameCapture` / `GameNervous`: react often with cooldown (`>= 1.4s`) and varied phrasing.
    /// - `GameDice` / `GameMove` (routine): stay mostly silent (~22% chance, cooldown `>= 2.6s`)
    ///   and mix in natural reaction cues so consecutive turns never loop sound1 → sound2.
    pub fn pick_game_cue(&mut self, cue: RobotCue, now_ms: u64, last_sound_ms: u64) -> Option<RobotCue> {
        let elapsed = now_ms.saturating_sub(last_sound_ms);
        match cue {
            RobotCue::GameWin | RobotCue::GameLose => Some(cue),
            RobotCue::GameCapture => {
                if elapsed < 1_400 || (self.next_rand() % 100) >= 75 {
                    return None;
                }
                let pool = [RobotCue::GameCapture, RobotCue::Happy, RobotCue::Giggle, RobotCue::Surprised];
                Some(pool[(self.next_rand() as usize) % pool.len()])
            }
            RobotCue::GameNervous => {
                if elapsed < 1_400 || (self.next_rand() % 100) >= 65 {
                    return None;
                }
                let pool = [RobotCue::GameNervous, RobotCue::Curious, RobotCue::Surprised, RobotCue::Grumpy];
                Some(pool[(self.next_rand() as usize) % pool.len()])
            }
            RobotCue::GameDice => {
                if elapsed < 2_600 || (self.next_rand() % 100) >= 22 {
                    return None;
                }
                let pool = [RobotCue::GameDice, RobotCue::Curious, RobotCue::Ack, RobotCue::GameMove];
                Some(pool[(self.next_rand() as usize) % pool.len()])
            }
            RobotCue::GameMove => {
                if elapsed < 2_600 || (self.next_rand() % 100) >= 20 {
                    return None;
                }
                let pool = [RobotCue::GameMove, RobotCue::Ack, RobotCue::Curious, RobotCue::Happy];
                Some(pool[(self.next_rand() as usize) % pool.len()])
            }
            other => Some(other),
        }
    }
}

/// Context flags checked before playing any Companion sound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundGate {
    pub enabled: bool,
    pub volume: u8,
    pub dnd: bool,
    pub shared: bool,
    pub fullscreen: bool,
    pub asleep: bool,
    pub focus_active: bool,
}

/// Smart auto-mute policy:
/// - Always silent when muted, in Do Not Disturb, screen sharing, fullscreen games/media, or while asleep.
/// - During an active Focus session, silence everything except `RobotCue::FocusDone`.
/// - `RobotCue::Wake` is allowed right as the robot wakes from sleep (unless another mute gate is active).
pub fn should_play(cue: RobotCue, gate: SoundGate) -> bool {
    if !gate.enabled || gate.volume == 0 {
        return false;
    }
    if gate.dnd || gate.shared || gate.fullscreen {
        return false;
    }
    if gate.asleep && cue != RobotCue::Wake {
        return false;
    }
    if gate.focus_active && cue != RobotCue::FocusDone {
        return false;
    }
    true
}

/// Deterministic helper (renders variant 0 with neutral modulation).
pub fn synthesize_wav(cue: RobotCue, volume_pct: u8) -> Vec<u8> {
    if volume_pct == 0 {
        return Vec::new();
    }
    render_phrase(phrases_for(cue)[0], volume_pct, 1.0, 1.0, 0.0)
}

fn render_phrase(tones: Phrase, volume_pct: u8, pitch_scale: f32, tempo_scale: f32, warmth_delta: f32) -> Vec<u8> {
    let scaled_ms = |ms: u32| ((ms as f32 * tempo_scale).round().max(1.0)) as u32;
    let total_ms = tones.iter().map(|t| scaled_ms(t.start_ms) + scaled_ms(t.dur_ms)).max().unwrap_or(0) + 12;
    let total_samples = ((SAMPLE_RATE as u64 * total_ms as u64) / 1000) as usize;
    let mut mix = vec![0.0f32; total_samples];

    // Gentle perceptual master scaling (max ~0.34 peak so robot vocalizations stay cozy and never loud).
    let master = (volume_pct.min(100) as f32 / 100.0).powf(1.4) * 0.34;
    let sr = SAMPLE_RATE as f32;

    for t in tones {
        let s0 = ((SAMPLE_RATE as u64 * scaled_ms(t.start_ms) as u64) / 1000) as usize;
        let len = ((SAMPLE_RATE as u64 * scaled_ms(t.dur_ms) as u64) / 1000) as usize;
        if len == 0 {
            continue;
        }
        let mut phase = 0.0f32;
        let atk = (len as f32 * 0.14).clamp(55.0, 260.0);
        let rel = (len as f32 * 0.36).clamp(110.0, 700.0);
        let warmth = (t.warmth + warmth_delta).clamp(0.05, 0.52);
        let f0 = (t.f0 * pitch_scale).clamp(110.0, 2600.0);
        let f1 = (t.f1 * pitch_scale).clamp(110.0, 2600.0);

        for i in 0..len {
            let idx = s0 + i;
            if idx >= mix.len() {
                break;
            }
            let u = i as f32 / len as f32;
            let ease = 0.5 - 0.5 * (u * PI).cos();
            let mut freq = f0 + (f1 - f0) * ease;
            if t.vibrato.0 > 0.0 {
                let sec = i as f32 / sr;
                freq *= 1.0 + (TAU * t.vibrato.0 * sec).sin() * t.vibrato.1;
            }
            phase += TAU * freq / sr;
            if phase >= TAU {
                phase -= TAU;
            }

            let base = phase.sin();
            let h2 = (phase * 2.0).sin() * (warmth * 0.38);
            let h3 = (phase * 3.0).sin() * (warmth * 0.12);
            let wave = (base + h2 + h3) / (1.0 + warmth * 0.5);

            let fi = i as f32;
            let rem = (len - 1 - i) as f32;
            let env_a = if fi < atk { 0.5 - 0.5 * ((fi / atk) * PI).cos() } else { 1.0 };
            let env_r = if rem < rel { 0.5 - 0.5 * ((rem / rel) * PI).cos() } else { 1.0 };
            mix[idx] += wave * env_a * env_r * t.gain * master;
        }
    }

    let data_bytes = (mix.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for s in mix {
        let clamped = s.clamp(-0.95, 0.95);
        wav.extend_from_slice(&((clamped * i16::MAX as f32) as i16).to_le_bytes());
    }
    wav
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesizes_all_24_categories_and_over_120_phrases_without_clipping() {
        assert!(synthesize_wav(RobotCue::Hello, 0).is_empty());
        let mut total_phrases = 0usize;
        for cue in RobotCue::ALL {
            let bank = phrases_for(cue);
            assert!(bank.len() >= 4, "{cue:?} should have at least 4 distinct phrases");
            total_phrases += bank.len();
            for &phrase in bank {
                let wav = render_phrase(phrase, 55, 1.0, 1.0, 0.0);
                assert!(wav.len() > 44);
                assert_eq!(&wav[0..4], b"RIFF");
                assert_eq!(&wav[8..12], b"WAVE");
                let data_len = u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize;
                assert_eq!(wav.len(), 44 + data_len);
                let peak = wav[44..].as_chunks::<2>().0.iter().map(|&c| i16::from_le_bytes(c).unsigned_abs()).max().unwrap_or(0);
                assert!(peak > 150 && peak < 32_000, "{cue:?} peak={peak}");
            }
        }
        assert!(total_phrases >= 120, "expected 120+ distinct phrases, got {total_phrases}");
    }

    #[test]
    fn living_voice_varies_consecutive_expressions_for_the_same_cue() {
        let mut voice = RobotVoice::new(42);
        let a = voice.speak(RobotCue::Hello, 60);
        let b = voice.speak(RobotCue::Hello, 60);
        let c = voice.speak(RobotCue::Hello, 60);
        assert_ne!(a, b, "consecutive greetings must sound different");
        assert_ne!(b, c, "consecutive greetings must keep varying");
    }

    #[test]
    fn smart_auto_mute_silences_games_focus_dnd_sleep_and_sharing() {
        let open = SoundGate { enabled: true, volume: 60, ..Default::default() };
        assert!(should_play(RobotCue::Hello, open));
        assert!(should_play(RobotCue::GameWin, open));
        assert!(!should_play(RobotCue::Hello, SoundGate { enabled: false, ..open }));
        assert!(!should_play(RobotCue::Hello, SoundGate { volume: 0, ..open }));
        assert!(!should_play(RobotCue::FocusDone, SoundGate { dnd: true, ..open }));
        assert!(!should_play(RobotCue::FocusDone, SoundGate { shared: true, ..open }));
        assert!(!should_play(RobotCue::GameWin, SoundGate { fullscreen: true, ..open }));
        assert!(!should_play(RobotCue::FocusDone, SoundGate { fullscreen: true, ..open }));
        assert!(!should_play(RobotCue::Sleepy, SoundGate { asleep: true, ..open }));
        assert!(should_play(RobotCue::Wake, SoundGate { asleep: true, ..open }));
        // During Focus mode, stay silent except for FocusDone completion chime.
        let focus = SoundGate { focus_active: true, ..open };
        assert!(!should_play(RobotCue::Hello, focus));
        assert!(!should_play(RobotCue::FocusStart, focus));
        assert!(!should_play(RobotCue::GameMove, focus));
        assert!(!should_play(RobotCue::Notify, focus));
        assert!(should_play(RobotCue::FocusDone, focus));
    }

    #[test]
    fn game_voice_stays_organic_and_never_spams_routine_rolls_or_moves() {
        let mut voice = RobotVoice::new(12345);
        assert_eq!(voice.pick_game_cue(RobotCue::GameWin, 100, 90), Some(RobotCue::GameWin));
        assert_eq!(voice.pick_game_cue(RobotCue::GameLose, 100, 90), Some(RobotCue::GameLose));
        // Rapid consecutive dice rolls and moves stay silent during cooldown.
        assert_eq!(voice.pick_game_cue(RobotCue::GameDice, 1_000, 500), None);
        assert_eq!(voice.pick_game_cue(RobotCue::GameMove, 1_500, 500), None);
        // Across 40 spaced-out dice rolls, most stay silent instead of firing every single press.
        let mut played = 0;
        let mut last = 0u64;
        for i in 1..=40u64 {
            let now = i * 3_500;
            if voice.pick_game_cue(RobotCue::GameDice, now, last).is_some() {
                played += 1;
                last = now;
            }
        }
        assert!(played > 0 && played < 22, "expected occasional organic reactions, got {played}/40");
    }
}
