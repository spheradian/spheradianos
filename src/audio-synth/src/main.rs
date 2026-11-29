#![no_std]
#![no_main]

use core::ffi::CStr;
use core::panic::PanicInfo;

#[link(name = "c")]
extern "C" {
    fn abort() -> !;
    fn write(fd: i32, buf: *const u8, count: usize) -> isize;
}

#[link(name = "m")]
extern "C" {
    fn cosf(x: f32) -> f32;
    fn expf(x: f32) -> f32;
    fn powf(x: f32, y: f32) -> f32;
    fn sinf(x: f32) -> f32;
    fn tanhf(x: f32) -> f32;
}

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    // SAFETY: abort() terminates immediately on unrecoverable panic in no_std.
    unsafe { abort() }
}

const SAMPLE_RATE: u32 = 44_100;
const SR_F32: f32 = 44_100.0;
const SR_F64: f64 = 44_100.0;
const CHUNK_FRAMES: usize = 1024;
const TWO_PI: f32 = 6.283_185_5;
const PI: f32 = 3.141_592_7;
const PEAK_CAP: f32 = 0.251_188_64; // 10^(-12/20) = -12 dBFS

const T_IGNITE: f64 = 1.0;
const T_GATHER: f64 = 2.5;
const T_WAKE: f64 = 4.5;
const T_RESOLVE: f64 = 8.0;
const T_UNFOLD: f64 = 8.8;
const T_END: f64 = 13.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Variant {
    Normal,
    Playful,
    Dojo,
    Retro,
    Console,
}

#[derive(Clone, Copy)]
struct BellNote {
    onset: f64,
    freq: f32,
    level: f32,
    pan: f32,
    decay: f32,
}

/// Compact score (< 1 KiB): Ignite/Gather, Wake milestones, Resolve run, Unfold glint.
const SCORE_BELLS: [BellNote; 15] = [
    BellNote { onset: T_IGNITE + 0.05, freq: 1174.66, level: 0.13, pan: 0.50, decay: 0.95 },
    BellNote { onset: T_GATHER,        freq: 146.83,  level: 0.17, pan: 0.45, decay: 0.95 },
    BellNote { onset: T_GATHER + 1.0,  freq: 220.00,  level: 0.17, pan: 0.55, decay: 0.85 },
    BellNote { onset: 4.70, freq: 293.66, level: 0.21, pan: 0.30, decay: 0.55 },
    BellNote { onset: 5.30, freq: 369.99, level: 0.24, pan: 0.70, decay: 0.55 },
    BellNote { onset: 5.80, freq: 440.00, level: 0.27, pan: 0.30, decay: 0.55 },
    BellNote { onset: 6.50, freq: 493.88, level: 0.30, pan: 0.70, decay: 0.55 },
    BellNote { onset: 7.00, freq: 587.33, level: 0.33, pan: 0.30, decay: 0.55 },
    BellNote { onset: 7.50, freq: 659.25, level: 0.36, pan: 0.70, decay: 0.55 },
    BellNote { onset: 8.05, freq: 739.99, level: 0.15, pan: 0.70, decay: 0.38 },
    BellNote { onset: 8.27, freq: 880.00, level: 0.17, pan: 0.30, decay: 0.38 },
    BellNote { onset: 8.45, freq: 987.77, level: 0.19, pan: 0.70, decay: 0.38 },
    BellNote { onset: 8.59, freq: 1174.66, level: 0.21, pan: 0.30, decay: 0.38 },
    BellNote { onset: 8.70, freq: 1318.51, level: 0.23, pan: 0.70, decay: 0.38 },
    BellNote { onset: T_UNFOLD + 0.06, freq: 1174.66, level: 0.18, pan: 0.50, decay: 1.20 },
];

const RELEASE_CHORD: [f32; 6] = [146.83, 220.00, 293.66, 369.99, 440.00, 659.25];
const PARTIAL_RATIO: [f32; 4] = [1.0, 2.004, 2.996, 4.18];
const PARTIAL_WEIGHT: [f32; 4] = [1.0, 0.28, 0.12, 0.05];
const PARTIAL_FADE: [f32; 4] = [1.0, 0.55, 0.35, 0.20];

#[inline]
fn clampf(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn smoothf(start: f64, end: f64, t: f64) -> f32 {
    let u = (t - start) / (end - start);
    if u <= 0.0 {
        0.0
    } else if u >= 1.0 {
        1.0
    } else {
        (u * u * (3.0 - 2.0 * u)) as f32
    }
}

#[inline]
fn rng_next(state: &mut u32) -> f32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    ((x & 0x00FF_FFFF) as f32 / 8_388_608.0) - 1.0
}

#[inline]
fn svf_step(rng: &mut u32, cutoff: f32, q: f32, st: &mut [f32; 2], highpass: bool) -> f32 {
    let c = if cutoff > SR_F32 / 7.0 {
        SR_F32 / 7.0
    } else {
        cutoff
    };
    let f = 2.0 * unsafe { sinf(PI * c / SR_F32) };
    st[0] += f * st[1];
    let high = rng_next(rng) - st[0] - q * st[1];
    st[1] += f * high;
    if highpass {
        high
    } else {
        st[1]
    }
}

/// Fast quadrature oscillator using rotation recurrence (avoids per-sample sinf).
#[derive(Clone, Copy)]
struct Phasor {
    c: f32,
    s: f32,
    dc: f32,
    ds: f32,
}

impl Phasor {
    const ZERO: Self = Self { c: 0.0, s: 0.0, dc: 0.0, ds: 0.0 };

    fn new(freq_hz: f32, phase: f32) -> Self {
        let w = TWO_PI * freq_hz / SR_F32;
        unsafe {
            Self {
                c: cosf(phase),
                s: sinf(phase),
                dc: cosf(w),
                ds: sinf(w),
            }
        }
    }

    #[inline]
    fn step(&mut self) -> f32 {
        let nc = self.c * self.dc - self.s * self.ds;
        let ns = self.s * self.dc + self.c * self.ds;
        self.c = nc;
        self.s = ns;
        ns
    }

    #[inline]
    fn renorm(&mut self) {
        let inv = 0.5 * (3.0 - (self.c * self.c + self.s * self.s));
        self.c *= inv;
        self.s *= inv;
    }
}

#[derive(Clone, Copy)]
struct BellVoice {
    start_frame: u64,
    end_frame: u64,
    level: f32,
    pan: f32,
    partials: [Phasor; 4],
    env: [f32; 4],
    decay_mul: [f32; 4],
    fm: Phasor,
    fm_env: f32,
    fm_mul: f32,
    trans_env: f32,
    trans_mul: f32,
    trans_cut: f32,
    noise_st: [f32; 2],
}

impl BellVoice {
    const ZERO: Self = Self {
        start_frame: 0,
        end_frame: 0,
        level: 0.0,
        pan: 0.0,
        partials: [Phasor::ZERO; 4],
        env: [0.0; 4],
        decay_mul: [0.0; 4],
        fm: Phasor::ZERO,
        fm_env: 0.0,
        fm_mul: 0.0,
        trans_env: 0.0,
        trans_mul: 0.0,
        trans_cut: 0.0,
        noise_st: [0.0; 2],
    };

    fn init(&mut self, note: BellNote, jitter: f64, variant: Variant) {
        let onset = note.onset + jitter;
        self.start_frame = (onset * SR_F64) as u64;
        let dur = (note.decay as f64) * 7.0;
        self.end_frame = ((onset + dur) * SR_F64) as u64;
        self.level = note.level;
        self.pan = note.pan;

        let freq = match variant {
            Variant::Playful => note.freq * 1.122_46, // +2 semitones bright
            Variant::Dojo => note.freq * 0.5,         // deep octave-down resonance
            Variant::Retro | Variant::Normal | Variant::Console => note.freq,
        };

        for p in 0..4 {
            self.partials[p] = Phasor::new(freq * PARTIAL_RATIO[p], 0.0);
            self.env[p] = PARTIAL_WEIGHT[p];
            self.decay_mul[p] = unsafe { expf(-1.0 / (note.decay * PARTIAL_FADE[p] * SR_F32)) };
        }
        self.fm = Phasor::new(freq * 2.76, 0.0);
        self.fm_env = if variant == Variant::Dojo { 0.85 } else { 0.45 };
        self.fm_mul = unsafe { expf(-1.0 / (0.018 * SR_F32)) };
        self.trans_env = 0.24;
        self.trans_mul = unsafe { expf(-1.0 / (0.004 * SR_F32)) };
        self.trans_cut = if freq * 3.5 > 6500.0 { 6500.0 } else { freq * 3.5 };
        self.noise_st = [0.0; 2];
    }

    #[inline]
    fn sample(&mut self, frame: u64, rng: &mut u32, variant: Variant) -> (f32, f32) {
        if frame < self.start_frame || frame >= self.end_frame {
            return (0.0, 0.0);
        }
        let age_frames = frame - self.start_frame;
        let att = if age_frames < 265 {
            let u = age_frames as f32 / 265.0;
            u * u * (3.0 - 2.0 * u)
        } else {
            1.0
        };

        let fm_mod = self.fm_env * self.fm.step();
        self.fm_env *= self.fm_mul;

        let mut tone = 0.0f32;
        if variant == Variant::Retro {
            let s0 = self.partials[0].step();
            let sq = if s0 >= 0.0 { 0.55 } else { -0.55 };
            let s1 = self.partials[1].step();
            tone = sq * self.env[0] + 0.3 * s1 * self.env[1];
            self.env[0] *= self.decay_mul[0];
            self.env[1] *= self.decay_mul[1];
        } else {
            for p in 0..4 {
                let s = self.partials[p].step();
                // Linearized phase-modulation approximation for crisp mallet onset.
                let mod_s = s + (fm_mod / PARTIAL_RATIO[p]) * self.partials[p].c;
                tone += self.env[p] * mod_s;
                self.env[p] *= self.decay_mul[p];
            }
        }

        if age_frames < 800 {
            tone += self.trans_env * svf_step(rng, self.trans_cut, 0.65, &mut self.noise_st, false);
            self.trans_env *= self.trans_mul;
        }

        let s = self.level * att * tone;
        (s * (1.0 - self.pan), s * self.pan)
    }

    fn renorm(&mut self) {
        for p in 0..4 {
            self.partials[p].renorm();
        }
        self.fm.renorm();
    }
}

#[derive(Clone, Copy)]
struct ChordVoice {
    start_frame: u64,
    level: f32,
    pan: f32,
    fund: Phasor,
    oct: Phasor,
    fm: Phasor,
    env: f32,
    env_mul: f32,
    oct_env: f32,
    oct_mul: f32,
    fm_env: f32,
    fm_mul: f32,
}

impl ChordVoice {
    const ZERO: Self = Self {
        start_frame: 0,
        level: 0.0,
        pan: 0.0,
        fund: Phasor::ZERO,
        oct: Phasor::ZERO,
        fm: Phasor::ZERO,
        env: 0.0,
        env_mul: 0.0,
        oct_env: 0.0,
        oct_mul: 0.0,
        fm_env: 0.0,
        fm_mul: 0.0,
    };

    fn init(&mut self, idx: usize, variant: Variant) {
        let onset = T_UNFOLD + 0.022 * (idx as f64);
        self.start_frame = (onset * SR_F64) as u64;
        self.pan = 0.5 + 0.35 * unsafe { sinf((idx as f32) * 2.1) };
        self.level = 0.14 / (1.0 + 0.22 * (idx as f32));
        let base_f = RELEASE_CHORD[idx];
        let freq = match variant {
            Variant::Dojo => base_f * 0.5,
            Variant::Playful => base_f * 1.122_46,
            _ => base_f,
        };
        self.fund = Phasor::new(freq, 0.0);
        self.oct = Phasor::new(freq * 2.0, 0.0);
        self.fm = Phasor::new(freq * 2.0, 0.0);
        self.env = 1.0;
        self.env_mul = unsafe { expf(-1.0 / (2.2 * SR_F32)) };
        self.oct_env = 0.20;
        self.oct_mul = unsafe { expf(-1.0 / (1.1 * SR_F32)) };
        self.fm_env = 0.28;
        self.fm_mul = unsafe { expf(-1.0 / (0.12 * SR_F32)) };
    }

    #[inline]
    fn sample(&mut self, frame: u64, variant: Variant) -> (f32, f32) {
        if frame < self.start_frame {
            return (0.0, 0.0);
        }
        let age = frame - self.start_frame;
        let att = if age < 3528 {
            let u = age as f32 / 3528.0;
            u * u * (3.0 - 2.0 * u)
        } else {
            1.0
        };
        let fm_mod = self.fm_env * self.fm.step();
        self.fm_env *= self.fm_mul;

        let s1 = self.fund.step();
        let s2 = self.oct.step();
        let tone = if variant == Variant::Retro {
            let sq = if s1 >= 0.0 { 0.45 } else { -0.45 };
            sq + 0.15 * s2
        } else {
            (s1 + fm_mod * self.fund.c) + self.oct_env * s2
        };

        let amp = self.level * att * self.env;
        self.env *= self.env_mul;
        self.oct_env *= self.oct_mul;
        (amp * tone * (1.0 - self.pan), amp * tone * self.pan)
    }

    fn renorm(&mut self) {
        self.fund.renorm();
        self.oct.renorm();
        self.fm.renorm();
    }
}

const PRE_MAX: usize = 1300;
const COMB_MAX: usize = 2320;
const AP_MAX: usize = 600;

struct Reverb {
    pre: [f32; PRE_MAX],
    pre_pos: usize,
    pre_len: usize,
    comb: [[f32; COMB_MAX]; 4],
    comb_len: [usize; 4],
    comb_pos: [usize; 4],
    damp: [f32; 4],
    ap: [[f32; AP_MAX]; 3],
    ap_len: [usize; 3],
    ap_pos: [usize; 3],
}

impl Reverb {
    const ZERO: Self = Self {
        pre: [0.0; PRE_MAX],
        pre_pos: 0,
        pre_len: 0,
        comb: [[0.0; COMB_MAX]; 4],
        comb_len: [0; 4],
        comb_pos: [0; 4],
        damp: [0.0; 4],
        ap: [[0.0; AP_MAX]; 3],
        ap_len: [0; 3],
        ap_pos: [0; 3],
    };

    fn init(&mut self, offset: usize) {
        const CLENS: [usize; 4] = [1699, 1877, 2053, 2267];
        const ALENS: [usize; 3] = [557, 229, 113];
        self.pre = [0.0; PRE_MAX];
        self.pre_pos = 0;
        self.pre_len = ((0.028 * SR_F64) as usize + offset).min(PRE_MAX);
        self.comb = [[0.0; COMB_MAX]; 4];
        self.comb_pos = [0; 4];
        self.damp = [0.0; 4];
        self.ap = [[0.0; AP_MAX]; 3];
        self.ap_pos = [0; 3];
        for i in 0..4 {
            self.comb_len[i] = (CLENS[i] + offset).min(COMB_MAX);
        }
        for i in 0..3 {
            self.ap_len[i] = (ALENS[i] + offset).min(AP_MAX);
        }
    }

    #[inline]
    fn step(&mut self, dry: f32, wet: f32) -> f32 {
        let src = self.pre[self.pre_pos];
        self.pre[self.pre_pos] = dry;
        self.pre_pos += 1;
        if self.pre_pos >= self.pre_len {
            self.pre_pos = 0;
        }

        let mut mixed = 0.0f32;
        for i in 0..4 {
            let p = self.comb_pos[i];
            let d = self.comb[i][p];
            self.damp[i] = d * 0.55 + self.damp[i] * 0.45;
            self.comb[i][p] = src + self.damp[i] * 0.80;
            let np = p + 1;
            self.comb_pos[i] = if np >= self.comb_len[i] { 0 } else { np };
            mixed += d;
        }
        mixed *= 0.25;
        for i in 0..3 {
            let p = self.ap_pos[i];
            let d = self.ap[i][p];
            self.ap[i][p] = mixed + d * 0.5;
            let np = p + 1;
            self.ap_pos[i] = if np >= self.ap_len[i] { 0 } else { np };
            mixed = d - mixed * 0.5;
        }
        dry + wet * mixed
    }
}

struct SynthState {
    rev_l: Reverb,
    rev_r: Reverb,
    bells: [BellVoice; 15],
    chord: [ChordVoice; 6],
    pad_osc: [Phasor; 6], // 3 voices * L/R
    pad_mod: [Phasor; 6],
    pcm: [i16; CHUNK_FRAMES * 2],
}

static mut STATE: SynthState = SynthState {
    rev_l: Reverb::ZERO,
    rev_r: Reverb::ZERO,
    bells: [BellVoice::ZERO; 15],
    chord: [ChordVoice::ZERO; 6],
    pad_osc: [Phasor::ZERO; 6],
    pad_mod: [Phasor::ZERO; 6],
    pcm: [0; CHUNK_FRAMES * 2],
};

fn write_all(buf: &[u8]) {
    let mut off = 0;
    while off < buf.len() {
        let n = unsafe { write(1, buf.as_ptr().add(off), buf.len() - off) };
        if n <= 0 {
            break;
        }
        off += n as usize;
    }
}

fn write_wav_header(frames: u32) {
    let data_bytes = frames * 4;
    let riff_size = 36 + data_bytes;
    let mut hdr = [0u8; 44];
    hdr[0..4].copy_from_slice(b"RIFF");
    hdr[4..8].copy_from_slice(&riff_size.to_le_bytes());
    hdr[8..12].copy_from_slice(b"WAVE");
    hdr[12..16].copy_from_slice(b"fmt ");
    hdr[16..20].copy_from_slice(&16u32.to_le_bytes());
    hdr[20..22].copy_from_slice(&1u16.to_le_bytes());
    hdr[22..24].copy_from_slice(&2u16.to_le_bytes());
    hdr[24..28].copy_from_slice(&SAMPLE_RATE.to_le_bytes());
    hdr[28..32].copy_from_slice(&(SAMPLE_RATE * 4).to_le_bytes());
    hdr[32..34].copy_from_slice(&4u16.to_le_bytes());
    hdr[34..36].copy_from_slice(&16u16.to_le_bytes());
    hdr[36..40].copy_from_slice(b"data");
    hdr[40..44].copy_from_slice(&data_bytes.to_le_bytes());
    write_all(&hdr);
}

fn parse_u32(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() {
        return None;
    }
    let mut val = 0u32;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val.saturating_mul(10).saturating_add((b - b'0') as u32);
    }
    Some(val)
}

#[no_mangle]
pub extern "C" fn main(argc: isize, argv: *const *const u8) -> i32 {
    let mut t_offset = T_UNFOLD;
    let mut sig: u32 = 2026;
    let mut wav = false;
    let mut variant = Variant::Normal;

    let mut i = 1isize;
    while i < argc {
        // SAFETY: argv[i] is a valid NUL-terminated C string for i < argc.
        let arg = unsafe { CStr::from_ptr(*argv.offset(i) as *const core::ffi::c_char) }.to_bytes();
        if arg == b"--mode" && i + 1 < argc {
            i += 1;
            let val = unsafe { CStr::from_ptr(*argv.offset(i) as *const core::ffi::c_char) }.to_bytes();
            match val {
                b"full" => t_offset = 0.0,
                b"resolve" => t_offset = T_RESOLVE,
                b"arrival" => t_offset = T_UNFOLD,
                _ => return 2,
            }
        } else if arg == b"--signature" && i + 1 < argc {
            i += 1;
            let val = unsafe { CStr::from_ptr(*argv.offset(i) as *const core::ffi::c_char) }.to_bytes();
            sig = parse_u32(val).unwrap_or(2026);
            if sig == 0 {
                sig = 1;
            }
        } else if arg == b"--variant" && i + 1 < argc {
            i += 1;
            let val = unsafe { CStr::from_ptr(*argv.offset(i) as *const core::ffi::c_char) }.to_bytes();
            variant = match val {
                b"normal" => Variant::Normal,
                b"playful" => Variant::Playful,
                b"dojo" => Variant::Dojo,
                b"retro" => Variant::Retro,
                b"console" => Variant::Console,
                _ => return 2,
            };
        } else if arg == b"--wav" {
            wav = true;
        } else {
            return 2;
        }
        i += 1;
    }

    let total_frames = ((T_END - t_offset) * SR_F64) as u32;
    if wav {
        write_wav_header(total_frames);
    }

    // SAFETY: Single-threaded entry point; STATE is accessed exclusively here.
    let st = unsafe { &mut *core::ptr::addr_of_mut!(STATE) };
    st.rev_l.init(0);
    st.rev_r.init(37);

    let mut rng = sig ^ 0x9E37_79B9;
    for (idx, note) in SCORE_BELLS.iter().enumerate() {
        let jitter = if (3..=8).contains(&idx) {
            0.015 * (rng_next(&mut rng) as f64 + 1.0)
        } else {
            0.0
        };
        st.bells[idx].init(*note, jitter, variant);
    }
    for idx in 0..6 {
        st.chord[idx].init(idx, variant);
    }

    const PF: [f32; 3] = [146.83, 220.00, 293.66];
    const PP: [f32; 3] = [0.0, 1.3, 2.1];
    for v in 0..3 {
        st.pad_osc[v * 2] = Phasor::new(PF[v] * 0.9985, PP[v]);
        st.pad_osc[v * 2 + 1] = Phasor::new(PF[v] * 1.0015, PP[v]);
        st.pad_mod[v * 2] = Phasor::new(PF[v] * 1.998, PP[v]);
        st.pad_mod[v * 2 + 1] = Phasor::new(PF[v] * 2.002, PP[v]);
    }

    let mut lfo_a = Phasor::new(0.31, 0.0);
    let mut lfo_b = Phasor::new(0.83, 1.0);
    let mut lfo_seed = Phasor::new(0.45, 0.0);
    let mut lfo_cut = Phasor::new(0.20, 0.0);

    let mut seed_st = [[0.0f32; 2]; 2];
    let mut sweep_st = [[0.0f32; 2]; 2];
    let mut air_st = [[0.0f32; 2]; 2];
    let mut bloom_ph = [0.0f64; 3];
    const BLOOM_FREQ: [f64; 3] = [36.71, 73.42, 146.83];
    const BLOOM_LVL: [f32; 3] = [0.14, 0.24, 0.12];

    let start_frame = (t_offset * SR_F64) as u64;
    let reverb_wet = if variant == Variant::Console { 0.12 } else { 0.34 };

    let mut base: u32 = 0;
    while base < total_frames {
        let nframes = (total_frames - base).min(CHUNK_FRAMES as u32) as usize;
        for k in 0..nframes {
            let abs_frame = start_frame + (base as u64) + (k as u64);
            let t = t_offset + ((base as f64) + (k as f64)) / SR_F64;
            let mut l = 0.0f32;
            let mut r = 0.0f32;

            // 1. Breathing harmonic pad (Ignite -> Unfold+1).
            if (T_IGNITE..(T_UNFOLD + 1.0)).contains(&t) {
                let s_wake = smoothf(T_WAKE, T_UNFOLD, t);
                let build = 0.35 * smoothf(T_IGNITE, T_IGNITE + 1.0, t) + 0.65 * s_wake * s_wake;
                let lvl = 0.09 * build * (1.0 - smoothf(T_UNFOLD, T_UNFOLD + 1.0, t));
                let br = 1.0 + 0.15 * lfo_a.step() + 0.08 * lfo_b.step();
                let bright = 0.12 + 0.38 * s_wake;
                for v in 0..3 {
                    let ml = bright * st.pad_mod[v * 2].step();
                    let mr = bright * st.pad_mod[v * 2 + 1].step();
                    let sl = st.pad_osc[v * 2].step() + ml * st.pad_osc[v * 2].c;
                    let sr = st.pad_osc[v * 2 + 1].step() + mr * st.pad_osc[v * 2 + 1].c;
                    l += lvl * br * sl;
                    r += lvl * br * sr;
                }
            }

            // 2. Physical crystal/metal bells (or Dojo/Retro/Playful voices).
            for bell in st.bells.iter_mut() {
                let (bl, br) = bell.sample(abs_frame, &mut rng, variant);
                l += bl;
                r += br;
            }

            // 3. Seed breath (Ignite+0.4 -> Wake+0.5).
            if t >= T_IGNITE + 0.4 && t < T_WAKE + 0.5 {
                let sw = 0.6 + 0.4 * lfo_seed.step();
                let lvl = 0.03
                    * smoothf(T_IGNITE + 0.4, T_IGNITE + 1.8, t)
                    * (1.0 - smoothf(T_WAKE - 0.3, T_WAKE + 0.5, t))
                    * sw;
                let cut = 700.0 + 300.0 * lfo_cut.step();
                l += lvl * svf_step(&mut rng, cut, 0.7, &mut seed_st[0], false);
                r += lvl * svf_step(&mut rng, cut, 0.7, &mut seed_st[1], false);
            }

            // 4. Resolve resonant whoosh riser (SFX movement).
            if t >= T_RESOLVE && t < T_UNFOLD + 0.1 && variant != Variant::Console {
                let u = clampf(((t - T_RESOLVE) / (T_UNFOLD - T_RESOLVE)) as f32, 0.0, 1.0);
                let cut = 250.0 * unsafe { powf(14.0, u) };
                let lvl = 0.10 * unsafe { powf(u, 1.5) }
                    * (1.0 - smoothf(T_UNFOLD - 0.02, T_UNFOLD + 0.1, t));
                l += lvl * svf_step(&mut rng, cut, 0.45, &mut sweep_st[0], false);
                r += lvl * svf_step(&mut rng, cut, 0.45, &mut sweep_st[1], false);
            }

            // 5. Unfold sub-punch, low bloom, air shimmer, and release chord.
            if t >= T_UNFOLD {
                let uage = t - T_UNFOLD;
                let uage_f = uage as f32;
                let env = smoothf(0.0, 0.018, uage) * unsafe { expf(-uage_f / 1.5) };
                let settle = 1.0 + (if variant == Variant::Dojo { 0.85 } else { 0.42 })
                    * unsafe { expf(-uage_f / 0.028) } as f64;
                let mut bsum = 0.0f32;
                for v in 0..3 {
                    bloom_ph[v] += (TWO_PI as f64) * BLOOM_FREQ[v] * settle / SR_F64;
                    bsum += BLOOM_LVL[v] * unsafe { sinf(bloom_ph[v] as f32) };
                }
                let warm = unsafe { tanhf(bsum * 1.5) } / 1.5;
                l += env * warm;
                r += env * warm;

                if uage < 1.2 && variant != Variant::Console {
                    let alvl = 0.048 * smoothf(0.0, 0.025, uage) * unsafe { expf(-uage_f / 0.32) };
                    l += alvl * svf_step(&mut rng, 5000.0, 0.7, &mut air_st[0], true);
                    r += alvl * svf_step(&mut rng, 5000.0, 0.7, &mut air_st[1], true);
                }
            }

            for cv in st.chord.iter_mut() {
                let (cl, cr) = cv.sample(abs_frame, variant);
                l += cl;
                r += cr;
            }

            // 6. Spatial reverb with subtle L/R cross-bleed, tail fade, and -12 dBFS cap.
            let rl = st.rev_l.step(l, reverb_wet);
            let rr = st.rev_r.step(r, reverb_wet);
            let tail = 1.0 - smoothf(T_END - 1.0, T_END - 0.05, t);
            let out_l = unsafe { tanhf((rl + 0.06 * rr) * 1.1) } * PEAK_CAP * tail;
            let out_r = unsafe { tanhf((rr + 0.06 * rl) * 1.1) } * PEAK_CAP * tail;
            st.pcm[k * 2] = (clampf(out_l, -PEAK_CAP, PEAK_CAP) * 32_767.0) as i16;
            st.pcm[k * 2 + 1] = (clampf(out_r, -PEAK_CAP, PEAK_CAP) * 32_767.0) as i16;
        }

        // Renormalize phasors once per chunk to eliminate drift.
        for bell in st.bells.iter_mut() {
            bell.renorm();
        }
        for cv in st.chord.iter_mut() {
            cv.renorm();
        }
        for osc in st.pad_osc.iter_mut().chain(st.pad_mod.iter_mut()) {
            osc.renorm();
        }
        lfo_a.renorm();
        lfo_b.renorm();
        lfo_seed.renorm();
        lfo_cut.renorm();

        // SAFETY: pcm is initialized for nframes * 2 i16 samples (= nframes * 4 bytes).
        let bytes = unsafe {
            core::slice::from_raw_parts(st.pcm.as_ptr() as *const u8, nframes * 4)
        };
        write_all(bytes);
        base += nframes as u32;
    }

    0
}
