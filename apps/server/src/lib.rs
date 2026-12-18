//! Offline Phase 1 replay verifier. No network listener or account storage.
use game_engine::Game;

#[derive(Debug, PartialEq)]
pub enum InvalidReplay {
    TooLong,
    UnknownAction,
    Incomplete,
    AfterClose,
}

pub fn closing_assets(events: &str) -> Result<i64, InvalidReplay> {
    if events.len() > 4096 {
        return Err(InvalidReplay::TooLong);
    }
    let mut days = 0;
    for action in events.bytes() {
        if days == game_engine::PRICES.len() - 1 {
            return Err(InvalidReplay::AfterClose);
        }
        match action {
            b'a'..=b'c' | b'A'..=b'C' => (),
            b'0'..=b'4' => days += 1,
            _ => return Err(InvalidReplay::UnknownAction),
        }
    }
    let game = Game::replay(events);
    game.finished()
        .then(|| game.assets())
        .ok_or(InvalidReplay::Incomplete)
}

/// The caller supplies a trusted episode, never a price table submitted by the player.
pub fn settle_timeline(
    episode: game_engine::timeline::Episode,
    checkpoint: &[u8],
) -> Result<game_engine::timeline::Report, game_engine::timeline::Error> {
    use game_engine::timeline::{Error, Session};
    let session = Session::restore(episode, checkpoint)?;
    if !session.finished() {
        return Err(Error::Incomplete);
    }
    Ok(session.report().clone())
}

/// Supply the episodes, H.10 snapshot and fee policy from trusted server storage.
pub fn settle_global(
    kr: game_engine::timeline::Episode,
    us: game_engine::timeline::Episode,
    fed: &[u8],
    fee_bps: u16,
    checkpoint: &[u8],
) -> Result<game_engine::timeline::global::Summary, game_engine::timeline::Error> {
    use game_engine::timeline::{Error, fx::Rates, global::Global};
    let game = Global::start(kr, us, &Rates::federal_reserve(fed)?, fee_bps)?.resume(checkpoint)?;
    if !game.finished() {
        return Err(Error::Incomplete);
    }
    Ok(game.report())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_prices_and_rejected_orders() {
        assert_eq!(closing_assets("a0A12"), Ok(10_090_000));
        assert_eq!(closing_assets("ABC012"), Ok(10_000_000));
        assert_eq!(closing_assets("aaaaaaaaaaa012"), Ok(9_200_000));
    }

    #[test]
    fn rejects_ambiguous_logs() {
        use InvalidReplay::*;
        for s in ["", "a", "00"] {
            assert_eq!(closing_assets(s), Err(Incomplete));
        }
        for s in ["501", "가012", "d012", "0\n12"] {
            assert_eq!(closing_assets(s), Err(UnknownAction));
        }
        assert_eq!(closing_assets("012A"), Err(AfterClose));
        assert_eq!(closing_assets("0123"), Err(AfterClose));
        assert_eq!(closing_assets(&"a".repeat(4097)), Err(TooLong));
    }

    #[test]
    fn all_reason_combinations_preserve_holdings() {
        for a in 0..5 {
            for b in 0..5 {
                for c in 0..5 {
                    assert_eq!(closing_assets(&format!("bc{a}{b}{c}")), Ok(10_000_000));
                }
            }
        }
    }
}
