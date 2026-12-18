//! H.10 KRW per USD in 1/10,000 won. A cent multiplied by the rate gives microwon.
use super::*;
pub const SOURCE: &str =
    "Board of Governors of the Federal Reserve System (US), H.10, South Korean Won";
pub const SCALE: i128 = 1_000_000;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Fix {
    pub date: u32,
    pub rate: u32,
}

pub struct Rates(Vec<Fix>);

fn ordinal(d: u32) -> i64 {
    let m = (d / 100 % 100) as i64;
    let y = (d / 10000) as i64 - i64::from(m <= 2);
    365 * y + y / 4 - y / 100 + y / 400 + (153 * ((m + 9) % 12) + 2) / 5 + i64::from(d % 100)
}

impl Rates {
    pub fn new(rows: Vec<Fix>) -> Result<Self> {
        if rows.is_empty()
            || rows.len() > 100_000
            || rows.iter().any(|r| !date_ok(r.date) || r.rate == 0)
            || rows.windows(2).any(|w| w[0].date >= w[1].date)
        {
            return Err(Error::Format);
        }
        Ok(Self(rows))
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > 800_000 || !bytes.len().is_multiple_of(8) {
            return Err(Error::Format);
        }
        Self::new(
            bytes
                .as_chunks::<8>()
                .0
                .iter()
                .map(|b| Fix {
                    date: u32::from_le_bytes(b[..4].try_into().unwrap()),
                    rate: u32::from_le_bytes(b[4..].try_into().unwrap()),
                })
                .collect(),
        )
    }
    pub fn history(&self, date: u32, market: Currency) -> Result<&[Fix]> {
        if !date_ok(date) {
            return Err(Error::Calendar);
        }
        let end = self
            .0
            .partition_point(|f| f.date < date || (market == Currency::USD && f.date == date));
        let row = self.0[..end].last().ok_or(Error::RateUnavailable)?;
        if ordinal(date) - ordinal(row.date) > 7 {
            return Err(Error::RateUnavailable);
        }
        Ok(&self.0[..end])
    }
    pub fn at(&self, date: u32, market: Currency) -> Result<Fix> {
        self.history(date, market)?
            .last()
            .copied()
            .ok_or(Error::RateUnavailable)
    }
}

pub const SNAPSHOT_SHA256: &str =
    "20b303310ae20213dbe92cf1c41af3adf56867808f1064c5eb18e90e521f7203";
impl Rates {
    pub fn federal_reserve(data: &[u8]) -> Result<Self> {
        if data.len() != 11412 * 8 || format!("{:x}", Sha256::digest(data)) != SNAPSHOT_SHA256 {
            return Err(Error::Corrupt);
        }
        Self::from_bytes(data)
    }
}
pub(super) fn value(cents: i64, rate: u32) -> Result<i64> {
    bounded(i128::from(cents) * i128::from(rate) / SCALE)
}
/// A positive cost buys cents. Selling credits the wallet with the net proceeds.
pub(super) fn conversion(cents: i64, rate: u32, bps: u16, buy: bool) -> Result<(i64, i64)> {
    if !(1..=MAX).contains(&cents) || bps > 1000 || rate == 0 {
        return Err(Error::Quantity);
    }
    let exact = i128::from(cents) * i128::from(rate);
    let base = bounded((exact + if buy { SCALE - 1 } else { 0 }) / SCALE)?;
    let fee = bounded((exact * i128::from(bps) + SCALE * 10000 - 1) / (SCALE * 10000))?;
    if !buy && fee >= base {
        return Err(Error::Quantity);
    }
    Ok((if buy { total(base, fee)? } else { base - fee }, fee))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_never_prints_won() {
        for r in [6754000, 13243000, 11178500, 20000000] {
            for cents in 1..=2000 {
                for bps in [0, 1, 25, 100] {
                    let (paid, a) = conversion(cents, r, bps, true).unwrap();
                    let (received, b) = conversion(cents, r, bps, false).unwrap();
                    assert!((0..=1).contains(&(paid - received - a - b)));
                }
            }
        }
    }
    #[test]
    fn fees_and_precision() {
        assert_eq!(conversion(101, 13243000, 10, true), Ok((1340, 2)));
        assert_eq!(conversion(101, 13243000, 10, false), Ok((1335, 2)));
        for n in [0, -1, i64::MAX] {
            assert_eq!(conversion(n, 13243000, 10, true), Err(Error::Quantity))
        }
        assert_eq!(conversion(MAX, u32::MAX, 0, true), Err(Error::Overflow));
    }
    #[test]
    fn as_of_dates() {
        let f = Fix {
            date: 20240229,
            rate: 13100000,
        };
        let t = Rates::new(vec![
            f,
            Fix {
                date: 20240304,
                rate: 13200000,
            },
        ])
        .unwrap();
        assert_eq!(t.at(20240229, Currency::KRW), Err(Error::RateUnavailable));
        assert_eq!(t.at(20240303, Currency::USD), Ok(f));
        assert_eq!(t.at(20240304, Currency::KRW), Ok(f));
        assert_eq!(t.at(20240304, Currency::USD).unwrap().rate, 13200000);
        assert_eq!(t.at(20240312, Currency::USD), Err(Error::RateUnavailable));
        assert_eq!(t.at(20240230, Currency::USD), Err(Error::Calendar));
    }
    #[test]
    fn reject_broken_tables() {
        let f = Fix {
            date: 20240301,
            rate: 12000000,
        };
        assert!(Rates::new(vec![f, f]).is_err());
        assert!(Rates::new(vec![Fix { rate: 0, ..f }]).is_err());
        assert!(Rates::from_bytes(&[0; 9]).is_err());
        assert!(Rates::federal_reserve(&[0; 11412 * 8]).is_err());
    }
}
