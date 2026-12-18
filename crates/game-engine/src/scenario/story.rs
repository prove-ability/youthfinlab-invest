//! Price story. Observations are weekly closes, never interpolated ticks.
use super::{ROUNDS, Snapshot, WEEKS};
pub const MISSIONS: [&str; 4] = [
    "첫 출근  ·  6주 뒤 원금을 지켜 보세요",
    "흔들리는 봄  ·  최대 하락액을 50센트 이하로",
    "실적 시즌  ·  수익이 난 주를 3번 만드세요",
    "여름의 갈림길  ·  매주 인텔 전략을 이겨 보세요",
];
pub fn points(chapter: usize, step: usize) -> Option<Vec<[i32; 2]>> {
    if chapter >= 4 || step > ROUNDS {
        return None;
    }
    let start = chapter * ROUNDS;
    Some(
        WEEKS[start..=start + step]
            .iter()
            .map(|r| [r[2], r[4]])
            .collect(),
    )
}
fn classify(open: i32, close: i32) -> i32 {
    let bp = (close - open) * 10000 / open;
    if bp >= 400 || bp <= -400 { bp } else { 0 }
}
/// Pick the largest open-to-close move, even when the player held cash.
pub fn scene(s: &Snapshot) -> [String; 4] {
    let mut kind = "calm";
    let mut flash = String::new();
    if s.step > 0 {
        let r = WEEKS[s.chapter * ROUNDS + s.step];
        let a = classify(r[1], r[2]);
        let b = classify(r[3], r[4]);
        let (name, bp) = if a.abs() >= b.abs() {
            ("INTC", a)
        } else {
            ("MSFT", b)
        };
        if bp != 0 {
            let word = if bp > 0 {
                kind = "surge";
                "급등"
            } else {
                kind = "crash";
                "폭락"
            };
            flash = format!("{name} {word}  {:+}.{:02}%", bp / 100, bp.abs() % 100);
        }
    }
    let goal = match s.chapter {
        0 => s.cash >= 10000,
        1 => s.drawdown <= 50,
        2 => s.wins >= 3,
        _ => s.cash > s.benchmark,
    };
    [
        kind.into(),
        flash,
        MISSIONS[s.chapter].into(),
        if !s.finished() {
            ""
        } else if goal {
            "미션 성공"
        } else {
            "미션 재도전"
        }
        .into(),
    ]
}
pub fn ending(key: &str) -> &'static str {
    if key.len() != 7 {
        return "";
    }
    let n = |b| key.bytes().filter(|c| *c == b).count();
    if n(b'c') >= 3 {
        "기회를 기다리는 관망형"
    } else if n(b'i').max(n(b'm')) >= 4 {
        "한 종목에 집중하는 신념형"
    } else {
        "흐름을 바꾸는 전환형"
    }
}
pub fn cue(s: &Snapshot) -> u8 {
    match scene(s)[0].as_str() {
        "surge" => 4,
        "crash" => 5,
        _ if s.finished() => 6,
        _ => match s.event() {
            "rise" => 2,
            "fall" => 3,
            "opening" => 0,
            _ => 1,
        },
    }
}
/// Mono PCM16 with attack, damped harmonics and a release to prevent clicks.
pub fn wav(id: u8) -> Vec<u8> {
    use std::f32::consts::TAU;
    let notes: &[f32] = match id {
        1 => &[523.25],
        2 => &[523.25, 783.99],
        3 => &[392., 293.66],
        4 => &[523.25, 659.25, 783.99, 1046.5],
        5 => &[392., 293.66, 196., 130.81],
        6 => &[392., 523.25, 659.25, 783.99, 1046.5],
        _ => return vec![],
    };
    let rate = 24000u32;
    let spacing = if id == 5 { 3200 } else { 2304 };
    let release = if id == 1 { 2600 } else { 7200 };
    let mut samples = vec![0f32; spacing * (notes.len() - 1) + release];
    for (j, hz) in notes.iter().enumerate() {
        for i in 0..release {
            let t = i as f32 / rate as f32;
            let envelope = (t * 180.).min(1.) * (1. - i as f32 / release as f32).powi(3);
            let phase = t * TAU * hz;
            samples[j * spacing + i] += 0.31 * envelope * (phase.sin() + 0.13 * (phase * 2.).sin());
        }
    }
    let len = (samples.len() * 2) as u32;
    let mut b = b"RIFF".to_vec();
    b.extend((36 + len).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend([1, 0, 1, 0]);
    b.extend(rate.to_le_bytes());
    b.extend((rate * 2).to_le_bytes());
    b.extend([2, 0, 16, 0]);
    b.extend(b"data");
    b.extend(len.to_le_bytes());
    for x in samples {
        b.extend(((x * 32767.) as i16).to_le_bytes());
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::replay;
    #[test]
    fn thresholds_and_direction() {
        assert_eq!(classify(10000, 10399), 0);
        assert_eq!(classify(10000, 9601), 0);
        assert_eq!(classify(10000, 9600), -400);
        assert_eq!(classify(10000, 10400), 400);
        let up = replay("2cci").unwrap();
        assert_eq!(scene(&up)[1], "INTC 급등  +9.88%");
        assert_eq!(cue(&up), 4);
        let down = replay("3ccc").unwrap();
        assert_eq!(scene(&down)[1], "MSFT 폭락  -4.24%");
        assert_eq!(cue(&down), 5);
        assert_eq!(down.cash, 10000);
    }
    #[test]
    fn indexed_prefix_only() {
        assert!(points(4, 0).is_none());
        assert!(points(0, 7).is_none());
        for n in 0..4 {
            for t in 0..=6 {
                let pts = points(n, t).unwrap();
                assert_eq!(pts.len(), t + 1);
                assert_eq!(
                    *pts.last().unwrap(),
                    replay(&format!("{n}{}", "c".repeat(t))).unwrap().closes
                );
                if t > 0 {
                    assert_eq!(points(n, t - 1).unwrap(), pts[..t]);
                }
            }
        }
    }
    #[test]
    fn pcm_header_envelope_peak_and_distinct_voices() {
        let mut voices = std::collections::HashSet::new();
        for i in 1..=6 {
            let buf = wav(i);
            assert_eq!(&buf[..4], b"RIFF");
            assert_eq!(&buf[8..12], b"WAVE");
            assert_eq!(&buf[24..28], &24000u32.to_le_bytes());
            assert_eq!(&buf[40..44], &((buf.len() - 44) as u32).to_le_bytes());
            let samples: Vec<_> = buf[44..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|v| i16::from_le_bytes(*v))
                .collect();
            assert_eq!(samples[0], 0);
            assert_eq!(samples.last(), Some(&0));
            let peak = samples.iter().map(|v| v.unsigned_abs()).max().unwrap();
            assert!((4000..22000).contains(&peak));
            assert!(voices.insert(buf));
        }
        assert!(wav(0).is_empty());
    }
    #[test]
    fn endings_and_goals() {
        assert_eq!(ending("0ii"), "");
        assert!(ending("0iiicci").contains("집중"));
        assert!(ending("0mcicci").contains("관망"));
        assert!(ending("0imimim").contains("전환"));
        assert_eq!(scene(&replay("0cccccc").unwrap())[3], "미션 성공");
        assert_eq!(scene(&replay("2cccccc").unwrap())[3], "미션 재도전");
    }
}
