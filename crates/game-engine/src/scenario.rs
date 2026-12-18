//! One share, next weekly open through close. Prices in integer USD cents.
//! Michael Brown, Dow Jones Index (2013), doi:10.24432/C5788V, CC BY 4.0.
use crate::timeline::Error;
mod prices {
    include!("weeks.rs");
}
use prices::WEEKS;
pub mod story;
pub const TITLES: [&str; 4] = ["연초의 기술주", "봄의 변동성", "실적 시즌", "초여름의 선택"];
pub const ROUNDS: usize = 6;
pub const CAPITAL: i32 = 10000;
#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub chapter: usize,
    pub step: usize,
    pub date: i32,
    pub closes: [i32; 2],
    pub changes: [i32; ROUNDS],
    pub cash: i32,
    pub benchmark: i32,
    pub drawdown: i32,
    pub wins: usize,
    pub last: Option<(usize, i32, i32)>,
}
impl Snapshot {
    pub fn event(&self) -> &'static str {
        match self.last {
            None => "opening",
            Some((2, _, _)) => "cash",
            Some((_, a, b)) if b > a => "rise",
            Some((_, a, b)) if b < a => "fall",
            _ => "flat",
        }
    }
    pub fn achievement(&self) -> &'static str {
        if !self.finished() {
            return "";
        }
        if self.cash > self.benchmark && self.cash > CAPITAL {
            "★ ★ ★   시장의 승부사"
        } else if self.cash > CAPITAL {
            "★ ★ ☆   수익 달성"
        } else if self.cash == CAPITAL {
            "★ ☆ ☆   원금 지킴이"
        } else {
            "★ ☆ ☆   완주 투자자"
        }
    }
    pub fn news(&self) -> String {
        if self.step == 0 {
            return "두 기술주의 다음 주 흐름을 예측해 보세요".into();
        }
        let r = WEEKS[self.chapter * ROUNDS + self.step];
        let (a, b) = (r[2] - r[1], r[4] - r[3]);
        match (a, b) {
            (1.., 1..) => "두 종목 모두 주간 시가보다 높게 마감",
            (..=-1, ..=-1) => "두 종목 모두 주간 시가보다 낮게 마감",
            (0, _) | (_, 0) => "한 종목은 주간 시가와 같은 가격에 마감",
            _ if a > b => "인텔 상승 · 마이크로소프트 하락",
            _ => "마이크로소프트 상승 · 인텔 하락",
        }
        .into()
    }
    pub fn finished(&self) -> bool {
        self.step == ROUNDS
    }
}
/// Each chapter overlaps the previous one only at the initial observation.
/// The first digit selects a chapter. Each later byte commits exactly one week.
pub fn replay(key: &str) -> Result<Snapshot, Error> {
    let (&id, choices) = key.as_bytes().split_first().ok_or(Error::Format)?;
    let chapter = usize::from(id.checked_sub(b'0').ok_or(Error::Format)?);
    if chapter >= TITLES.len() {
        return Err(Error::WrongEpisode);
    }
    if choices.len() > ROUNDS {
        return Err(Error::Finished);
    }
    let start = chapter * ROUNDS;
    let mut changes = [0; ROUNDS];
    let mut cash = CAPITAL;
    let mut benchmark = CAPITAL;
    let mut peak = cash;
    let mut drawdown = 0;
    let mut wins = 0;
    let mut last = None;
    for (i, (&choice, row)) in choices.iter().zip(&WEEKS[start + 1..]).enumerate() {
        let (asset, open, close) = match choice {
            b'i' => (0, row[1], row[2]),
            b'm' => (1, row[3], row[4]),
            b'c' => (2, 0, 0),
            _ => return Err(Error::Format),
        };
        if open > cash {
            return Err(Error::Funds);
        }
        changes[i] = close - open;
        cash += changes[i];
        benchmark += row[2] - row[1];
        wins += usize::from(close > open);
        peak = peak.max(cash);
        drawdown = drawdown.max(peak - cash);
        last = Some((asset, open, close));
    }
    let row = WEEKS[start + choices.len()];
    Ok(Snapshot {
        chapter,
        changes,
        step: choices.len(),
        date: row[0],
        closes: [row[2], row[4]],
        cash,
        benchmark,
        drawdown,
        wins,
        last,
    })
}
/// Static packaging input only. Gameplay consumes the visible snapshot.
pub fn adapter_data() -> String {
    let news: Vec<_> = (0..4)
        .flat_map(|n| {
            (0..=6).map(move |i| replay(&format!("{n}{}", "c".repeat(i))).unwrap().news())
        })
        .collect();
    let stories: Vec<_> = (0..4)
        .flat_map(|n| {
            (0..=6).map(move |i| story::scene(&replay(&format!("{n}{}", "c".repeat(i))).unwrap()))
        })
        .collect();
    format!(
        "const storyRows={stories:?};\nconst weeks={WEEKS:?};\nconst chapters={TITLES:?}, weeklyNews={news:?};"
    )
}
/// Validate both episode and content before restoring any choice.
pub fn checkpoint(key: &str) -> Result<Vec<u8>, Error> {
    use sha2::{Digest, Sha256};
    let s = replay(key)?;
    let mut hash = Sha256::new();
    hash.update(b"weekly-us-2011-v1");
    for r in &WEEKS[s.chapter * ROUNDS..=s.chapter * ROUNDS + ROUNDS] {
        for v in r {
            hash.update(v.to_le_bytes());
        }
    }
    hash.update(key);
    let mut out = key.as_bytes().to_vec();
    out.extend(hash.finalize());
    Ok(out)
}
pub fn recover(slot: &str, data: &[u8]) -> Result<String, Error> {
    if !(33..=39).contains(&data.len()) {
        return Err(Error::Corrupt);
    }
    let key = std::str::from_utf8(&data[..data.len() - 32]).map_err(|_| Error::Corrupt)?;
    if slot.len() != 1 || !key.starts_with(slot) || checkpoint(key)? != data {
        return Err(Error::Corrupt);
    }
    Ok(key.to_owned())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_history() {
        for key in ["", "4", "-", "1a", "0iiiccci", "3가", "2 "] {
            assert!(replay(key).is_err())
        }
    }
    #[test]
    fn next_open_is_execution_price() {
        let s = replay("0").unwrap();
        assert_eq!((s.date, s.closes, s.last), (20110107, [2066, 2860], None));
        let s = replay("0i").unwrap();
        assert_eq!(
            (s.last, s.cash, s.benchmark),
            (Some((0, 2071, 2108)), 10037, 10037)
        );
        let s = replay("0m").unwrap();
        assert_eq!((s.cash, s.drawdown, s.event()), (10010, 0, "rise"));
        let s = replay("0im").unwrap();
        assert_eq!((s.cash, s.drawdown, s.wins), (10023, 14, 1));
    }
    #[test]
    fn calendar_and_cash() {
        assert_eq!(replay("2ccc").unwrap().date, 20110421);
        assert_eq!(replay("3cccccc").unwrap().date, 20110624);
        for n in 0..4 {
            let s = replay(&format!("{n}cccccc")).unwrap();
            assert!(s.finished());
            assert_eq!((s.cash, s.wins, s.drawdown), (CAPITAL, 0, 0));
        }
    }
    #[test]
    fn checkpoint_detects_each_changed_byte_and_mismatched_episode() {
        let original = checkpoint("1imcimc").unwrap();
        assert!(recover("0", &original).is_err());
        for i in 0..original.len() {
            let mut data = original.clone();
            data[i] ^= 1;
            assert!(recover("1", &data).is_err());
            assert!(recover("1", &original[..i]).is_err());
        }
    }
    #[test]
    fn news_and_badges_are_based_on_settled_weeks() {
        assert!(replay("0").unwrap().achievement().is_empty());
        assert_eq!(replay("0i").unwrap().news(), replay("0c").unwrap().news());
        assert_eq!(replay("0im").unwrap().event(), "fall");
        assert_eq!(replay("0cccm").unwrap().event(), "flat");
        assert!(replay("0cccccc").unwrap().achievement().contains("원금"));
        assert!(replay("0imiiii").unwrap().achievement().contains("승부사"));
    }
    #[test]
    fn exhaustive_paths() {
        for n in 0..4 {
            for mut path in 0..729 {
                let mut key = n.to_string();
                let mut expected = CAPITAL;
                for t in 1..=6 {
                    let pick = path % 3;
                    path /= 3;
                    key.push(b"imc"[pick] as char);
                    let row = WEEKS[n * 6 + t];
                    if pick < 2 {
                        expected += row[2 + pick * 2] - row[1 + pick * 2];
                    }
                    let s = replay(&key).unwrap();
                    assert_eq!(s.cash, expected);
                    assert_eq!(s.finished(), t == 6);
                    assert!(s.cash > 0);
                    assert_eq!(s.changes.iter().sum::<i32>(), s.cash - CAPITAL);
                    assert!(s.changes[t..].iter().all(|v| *v == 0));
                    let file = checkpoint(&key).unwrap();
                    assert_eq!(recover(&key[..1], &file).unwrap(), key);
                    assert_eq!(s.achievement().is_empty(), t < 6);
                }
            }
        }
    }
}
