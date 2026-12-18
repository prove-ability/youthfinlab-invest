pub mod timeline;
// Offline practice market only. The classroom server owns all live quotes.
pub const CAPITAL: i64 = 10_000_000;
pub const LOT: i64 = 100;
pub const PRICES: [[i64; 3]; 4] = [
    [10000, 10000, 10000],
    [10900, 10300, 10100],
    [7800, 8900, 9500],
    [9200, 9700, 10300],
];
pub const REASONS: [&str; 5] = [
    "현금 확보",
    "위험 분산",
    "기업 가치",
    "관망",
    "기존 판단 유지",
];
pub struct Review {
    pub reason: &'static str,
    pub cash: i64,
    pub shares: [i64; 3],
    pub change: i64,
}
pub struct Game {
    pub cash: i64,
    pub shares: [i64; 3],
    pub history: Vec<Review>,
    pub message: &'static str,
}
impl Game {
    // Replay the Contract input deterministically even if Exact repeats a resource query.
    pub fn replay(events: &str) -> Self {
        let mut game = Self {
            cash: CAPITAL,
            shares: [0; 3],
            history: Vec::new(),
            message: "",
        };
        for event in events.bytes() {
            if game.finished() {
                break;
            }
            game.message = "";
            match event {
                b'a'..=b'c' => game.trade((event - b'a') as usize, LOT),
                b'A'..=b'C' => game.trade((event - b'A') as usize, -LOT),
                b'0'..=b'4' => game.advance(REASONS[(event - b'0') as usize]),
                _ => game.message = "알 수 없는 선택이에요.",
            }
        }
        game
    }
    pub fn finished(&self) -> bool {
        self.history.len() == PRICES.len() - 1
    }
    pub fn quotes(&self) -> [i64; 3] {
        PRICES[self.history.len()]
    }
    fn value_at(&self, prices: [i64; 3]) -> i64 {
        self.cash
            + self
                .shares
                .iter()
                .zip(prices)
                .map(|(qty, price)| qty * price)
                .sum::<i64>()
    }
    pub fn assets(&self) -> i64 {
        self.value_at(self.quotes())
    }
    fn trade(&mut self, index: usize, qty: i64) {
        let cost = qty * self.quotes()[index];
        if self.cash < cost {
            self.message = "현금이 부족해요.";
            return;
        }
        if self.shares[index] + qty < 0 {
            self.message = "매도할 주식이 없어요.";
            return;
        }
        self.cash -= cost;
        self.shares[index] += qty;
        self.message = if qty > 0 {
            "100주를 매수했어요."
        } else {
            "100주를 매도했어요."
        };
    }
    fn advance(&mut self, reason: &'static str) {
        let change = self.value_at(PRICES[self.history.len() + 1]) - self.assets();
        self.history.push(Review {
            reason,
            cash: self.cash,
            shares: self.shares,
            change,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_orders() {
        let empty = Game::replay("ABC");
        assert_eq!(empty.shares, [0; 3]);
        let full = Game::replay("aaaaaaaaaab");
        assert_eq!(full.cash, 0);
        assert_eq!(full.shares, [1000, 0, 0]);
        assert!(!full.message.is_empty());
    }
    #[test]
    fn settles_sales_and_snapshots() {
        let game = Game::replay("aaaaaaaaaa2AAAAAAAAAA03");
        assert_eq!(game.assets(), 10_900_000);
        assert_eq!(game.history[0].shares, [1000, 0, 0]);
        assert_eq!(game.history[1].cash, 10_900_000);
        assert_eq!(game.history[2].reason, "관망");
    }
    #[test]
    fn terminal_state_is_locked() {
        let game = Game::replay("aaaaa012AAA012");
        assert_eq!(game.assets(), 9_600_000);
        assert_eq!(game.history.len(), 3);
        assert_eq!(game.shares, [500, 0, 0]);
        assert_eq!(Game::replay("333").assets(), CAPITAL);
    }
    #[test]
    fn mixed_trades_use_current_quotes_and_preserve_prior_holdings() {
        let game = Game::replay("abc1Ab2Bc4");
        // Trade-day holdings in lots: (1,1,1), (0,2,1), (0,1,2).
        let expected = [
            (7_000_000, [100, 100, 100], 130_000, "위험 분산"),
            (7_060_000, [0, 200, 100], -340_000, "기업 가치"),
            (7_000_000, [0, 100, 200], 240_000, "기존 판단 유지"),
        ];
        assert!(game.finished());
        for (entry, (cash, shares, change, reason)) in game.history.iter().zip(expected) {
            assert_eq!(
                (entry.cash, entry.shares, entry.change, entry.reason),
                (cash, shares, change, reason)
            );
        }
        assert_eq!(game.assets(), 10_030_000);
    }
    #[test]
    fn rejected_orders_never_create_money_or_change_the_day() {
        for (day, prices) in PRICES.iter().enumerate().take(PRICES.len() - 1) {
            for (index, (buy, sell)) in [('a', 'A'), ('b', 'B'), ('c', 'C')].into_iter().enumerate()
            {
                let mut log = "3".repeat(day);
                let cost = prices[index] * LOT;
                let lots = CAPITAL / cost;
                log.push_str(&buy.to_string().repeat(lots as usize + 1));
                let rejected = Game::replay(&log);
                assert_eq!(rejected.message, "현금이 부족해요.");
                assert_eq!(rejected.cash, CAPITAL % cost);
                assert_eq!(rejected.shares[index], lots * LOT);
                assert_eq!(rejected.assets(), CAPITAL);
                log.push_str(&sell.to_string().repeat(lots as usize + 1));
                let sold = Game::replay(&log);
                assert_eq!(sold.message, "매도할 주식이 없어요.");
                assert_eq!(sold.history.len(), day);
                assert_eq!(sold.cash, CAPITAL);
                assert_eq!(sold.shares, [0; 3]);
            }
        }
    }
    #[test]
    fn reconciles_every_opening_allocation() {
        for a in 0..=10 {
            for b in 0..=10 - a {
                for c in 0..=10 - a - b {
                    let game = Game::replay(&format!(
                        "{}{}{}102",
                        "a".repeat(a),
                        "b".repeat(b),
                        "c".repeat(c)
                    ));
                    assert_eq!(
                        game.assets() - CAPITAL,
                        game.history.iter().map(|h| h.change).sum::<i64>()
                    );
                    let [a, b, c] = [a, b, c].map(|n| n as i64);
                    assert_eq!(game.cash, 10_000_000 - 1_000_000 * (a + b + c));
                    assert_eq!(
                        game.assets(),
                        10_000_000 - 80_000 * a - 30_000 * b + 30_000 * c
                    );
                }
            }
        }
    }
}
pub mod scenario;
