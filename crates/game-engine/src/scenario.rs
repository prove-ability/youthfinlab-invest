//! One share, next weekly open through close. Prices in integer USD cents.
//! Michael Brown, Dow Jones Index (2013), doi:10.24432/C5788V, CC BY 4.0.
use crate::timeline::Error;
mod prices {
    include!("weeks.rs");
}
use prices::WEEKS;
pub const TITLES: [&str; 4] = ["연초의 기술주", "봄의 변동성", "실적 시즌", "초여름의 선택"];
pub const ROUNDS: usize = 6;
pub const CAPITAL: i32 = 10000;
#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub chapter: usize,
    pub step: usize,
    pub date: i32,
    pub closes: [i32; 2],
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
    let mut cash = CAPITAL;
    let mut benchmark = CAPITAL;
    let mut peak = cash;
    let mut drawdown = 0;
    let mut wins = 0;
    let mut last = None;
    for (&choice, row) in choices.iter().zip(&WEEKS[start + 1..]) {
        let (asset, open, close) = match choice {
            b'i' => (0, row[1], row[2]),
            b'm' => (1, row[3], row[4]),
            b'c' => (2, 0, 0),
            _ => return Err(Error::Format),
        };
        if open > cash {
            return Err(Error::Funds);
        }
        cash += close - open;
        benchmark += row[2] - row[1];
        wins += usize::from(close > open);
        peak = peak.max(cash);
        drawdown = drawdown.max(peak - cash);
        last = Some((asset, open, close));
    }
    let row = WEEKS[start + choices.len()];
    Ok(Snapshot {
        chapter,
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
    format!("const weeks={WEEKS:?};\nconst chapters={TITLES:?};")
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
                }
            }
        }
    }
}
