use crate::{
    game::{Game, LOT, PRICES},
    won,
};
use exact_data_seam::Value;

// The seven sessions before the demo. Each eight-point window ends at today's quote.
const HISTORY: [[i64; 3]; 7] = [
    [8200, 9500, 10300],
    [8900, 9700, 9900],
    [8700, 9300, 10100],
    [9600, 9600, 9800],
    [9300, 10100, 9700],
    [10200, 9800, 10200],
    [9500, 9900, 10100],
];
pub fn window(day: usize, stock: usize) -> [i64; 8] {
    std::array::from_fn(|offset| {
        let i = day + offset;
        if i < HISTORY.len() {
            HISTORY[i][stock]
        } else {
            PRICES[i - HISTORY.len()][stock]
        }
    })
}
pub fn change(day: usize, stock: usize) -> String {
    let prices = window(day, stock);
    let delta = prices[7] - prices[6];
    format!("{:+.2}%", delta as f64 * 100.0 / prices[6] as f64)
}
pub fn chart(day: usize, stock: usize) -> [i64; 8] {
    window(day, stock).map(|p| (p - 7000) / 50)
}
pub fn fields(log: &str, code: &str, lots: usize, point: usize) -> Vec<(&'static str, Value)> {
    let game = Game::replay(log);
    let day = game.history.len();
    let side = "abcABC".find(code).expect("validated order");
    let stock = side % 3;
    let price = game.quotes()[stock];
    let limit = if game.finished() {
        0
    } else if side < 3 {
        game.cash / price / LOT
    } else {
        game.shares[stock] / LOT
    };
    let valid = lots > 0 && lots <= limit as usize;
    let amount = price * lots as i64 * LOT;
    let after = if side < 3 {
        game.cash - amount
    } else {
        game.cash + amount
    };
    let mut result = vec![
        (
            "request",
            Value::from(format!("{log}:{code}:{lots}:{point}")),
        ),
        ("limit", Value::Number(limit as f64)),
        ("valid", Value::Bool(valid)),
        (
            "receipt",
            Value::from(if valid {
                format!("{log}{}", code.repeat(lots))
            } else {
                log.to_owned()
            }),
        ),
        ("price", Value::from(won(price))),
        ("change", Value::from(change(day, stock))),
        ("owned", Value::from(format!("{}주", game.shares[stock]))),
        ("amount", Value::from(won(amount))),
        (
            "after",
            Value::from(if valid { won(after) } else { "—".into() }),
        ),
        ("selected", Value::from(won(window(day, stock)[point]))),
    ];
    for (key, height) in ["h0", "h1", "h2", "h3", "h4", "h5", "h6", "h7"]
        .into_iter()
        .zip(chart(day, stock))
    {
        result.push((key, Value::Number(height as f64)));
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rolling_quote_history_never_looks_ahead() {
        for stock in 0..3 {
            for (day, prices) in PRICES.iter().enumerate() {
                let w = window(day, stock);
                assert_eq!(w[7], prices[stock]);
                if day == 0 {
                    assert_eq!(w[..7], HISTORY.map(|r| r[stock]));
                } else {
                    assert_eq!(w[..7], window(day - 1, stock)[1..]);
                }
                assert!(chart(day, stock).iter().all(|h| (1..=80).contains(h)));
            }
        }
        assert_eq!(change(0, 0), "+5.26%");
        assert_eq!(change(2, 0), "-28.44%");
    }
    #[test]
    fn order_limits_are_atomic_for_every_stock_and_day() {
        for log in ["", "abc1", "abc1abc2", "abc123"] {
            let game = Game::replay(log);
            for (side, code) in ["a", "b", "c", "A", "B", "C"].iter().enumerate() {
                let stock = side % 3;
                let unit = game.quotes()[stock] * 100;
                let max = if game.finished() {
                    0
                } else if side < 3 {
                    game.cash / unit
                } else {
                    game.shares[stock] / 100
                };
                for n in 0..=14 {
                    let quote = fields(log, code, n, 7);
                    let valid = n > 0 && n <= max as usize;
                    assert_eq!(quote[1].1, Value::Number(max as f64));
                    assert_eq!(quote[2].1, Value::Bool(valid));
                    let receipt = quote[3].1.as_str().unwrap();
                    if !valid {
                        assert_eq!(receipt, log);
                        continue;
                    }
                    let next = Game::replay(receipt);
                    let delta = if side < 3 { n as i64 } else { -(n as i64) };
                    assert_eq!(next.shares[stock], game.shares[stock] + delta * 100);
                    assert_eq!(next.cash, game.cash - delta * unit);
                    assert_eq!(next.assets(), game.assets());
                    assert_eq!(quote[8].1, Value::from(won(next.cash)));
                }
            }
        }
    }
}
