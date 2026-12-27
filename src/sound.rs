//! Âm thanh tự tổng hợp: mỗi tiếng là một công thức, ghi thành WAV trong bộ nhớ rồi nạp vào macroquad.
use macroquad::audio::*;
use macroquad::rand::RandGenerator;
use std::f32::consts::TAU;

const RATE: u32 = 22050;
/// Trên Linux, macroquad cần libasound để phát tiếng nên phải bật feature `alsa`.
const SILENT: bool = cfg!(all(target_os = "linux", not(feature = "alsa")));

/// WAV mono 16 bit dài `secs` giây từ sóng f(t) trong khoảng -1..1.
fn wav(secs: f32, mut f: impl FnMut(f32) -> f32) -> Vec<u8> {
    let n = (secs * RATE as f32) as u32;
    let mut out = Vec::with_capacity(44 + n as usize * 2);
    out.extend(b"RIFF");
    out.extend((36 + n * 2).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    for v in [1u16, 1] { out.extend(v.to_le_bytes()) }
    for v in [RATE, RATE * 2] { out.extend(v.to_le_bytes()) }
    for v in [2u16, 16] { out.extend(v.to_le_bytes()) }
    out.extend(b"data");
    out.extend((n * 2).to_le_bytes());
    for i in 0..n {
        let s = f(i as f32 / RATE as f32).clamp(-1.0, 1.0);
        out.extend(((s * 32767.0) as i16).to_le_bytes());
    }
    out
}

fn sine(hz: f32, t: f32) -> f32 {
    (t * hz * TAU).sin()
}

/// Các nốt nối nhau, mỗi nốt dài `len` giây và tắt dần.
fn notes(hz: &'static [f32], len: f32) -> Vec<u8> {
    wav(len * hz.len() as f32, |t| {
        let u = t % len;
        let f = hz[((t / len) as usize).min(hz.len() - 1)];
        (sine(f, t) + 0.3 * sine(f * 2.0, t)) * 0.5 * (u * 200.0).min(1.0) * (1.0 - u / len)
    })
}

/// Tiếng xe rì rầm; mọi tần số đều chẵn chu kỳ trong 2 giây nên lặp không nghe vấp.
fn hum() -> Vec<u8> {
    wav(2.0, |t| {
        let engines = sine(55.0, t) + 0.7 * sine(82.5, t) + 0.5 * sine(110.0, t) * sine(3.0, t) + 0.3 * sine(165.0, t) * sine(4.5, t);
        engines * 0.3 * (0.8 + 0.2 * sine(1.0, t))
    })
}

fn crash() -> Vec<u8> {
    let rng = RandGenerator::new();
    let mut low = 0.0;
    wav(0.5, |t| {
        low += (rng.gen_range(-1.0f32, 1.0) - low) * 0.35;
        (low * 0.9 + 0.5 * sine(70.0, t)) * (-t * 9.0).exp()
    })
}

/// Còi xe "tin tin".
fn horn() -> Vec<u8> {
    wav(0.42, |t| {
        let on = t < 0.14 || t > 0.22;
        if on { (sine(420.0, t) + sine(528.0, t) + 0.4 * sine(1260.0, t)) * 0.3 } else { 0.0 }
    })
}

pub struct Sounds {
    pub build: Sound,
    pub deny: Sound,
    pub crash: Sound,
    pub horn: Sound,
    pub over: Sound,
    hum: Sound,
    hum_volume: f32,
    pub muted: bool,
}

impl Sounds {
    pub async fn new() -> Self {
        let load = |data: Vec<u8>| async move { load_sound_from_bytes(&data).await.expect("WAV tự tổng hợp") };
        let s = Sounds {
            build: load(notes(&[523.0, 784.0], 0.09)).await,
            deny: load(notes(&[196.0, 147.0], 0.1)).await,
            crash: load(crash()).await,
            horn: load(horn()).await,
            over: load(notes(&[440.0, 392.0, 330.0, 220.0], 0.25)).await,
            hum: load(hum()).await,
            hum_volume: 0.0,
            muted: false,
        };
        if !SILENT { play_sound(&s.hum, PlaySoundParams { looped: true, volume: 0.0 }) }
        s
    }

    /// `level` 0..=10 theo cài đặt.
    pub fn play(&self, s: &Sound, level: u32) {
        if !SILENT && !self.muted && level > 0 { play_sound(s, PlaySoundParams { looped: false, volume: level as f32 * 0.07 }) }
    }

    /// Tiếng xe nền to dần theo mức đông 0..1.
    pub fn traffic(&mut self, level: f32) {
        // Nấc 1/50 để không gửi lệnh cho luồng âm thanh ở mọi khung hình.
        let v = if self.muted { 0.0 } else { (level * 25.0).round() / 50.0 };
        if !SILENT && v != self.hum_volume { set_sound_volume(&self.hum, v) }
        self.hum_volume = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesized_sounds_are_audible_and_loop_cleanly() {
        for data in [notes(&[523.0, 784.0], 0.09), crash(), horn(), hum()] {
            assert_eq!(u32::from_le_bytes(data[40..44].try_into().unwrap()) as usize, data.len() - 44);
            let pcm: Vec<i16> = data[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
            let peak = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap();
            assert!((3000..32767).contains(&peak), "đỉnh {peak}: quá nhỏ hoặc bị cắt ngọn");
        }
        let h = hum();
        let at = |i: usize| i16::from_le_bytes([h[i], h[i + 1]]) as i32;
        assert!((at(44) - at(h.len() - 2)).abs() < 1500, "chỗ nối vòng lặp bị giật");
    }
}
