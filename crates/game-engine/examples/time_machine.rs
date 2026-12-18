//! Local playable example. Only synthetic prices are used.
use game_engine::timeline::{Command, Currency, Session, practice};
use std::{
    fs,
    io::{self, BufRead, Write},
    path::Path,
};

fn parse(line: &str) -> Option<Command> {
    let parts: Vec<_> = line.split_whitespace().collect();
    match parts.as_slice() {
        ["next"] => Some(Command::Next),
        [side, name, n] => {
            let symbol = match *name {
                "A" => 0,
                "B" => 1,
                _ => return None,
            };
            let qty = n.parse().ok()?;
            match *side {
                "buy" => Some(Command::Buy { symbol, qty }),
                "sell" => Some(Command::Sell { symbol, qty }),
                _ => None,
            }
        }
        _ => None,
    }
}

fn persist(path: &Path, game: &Session) -> Result<(), String> {
    let tmp = path.with_extension("save.tmp");
    let bytes = game.save().map_err(|e| format!("{e:?}"))?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| format!("{tmp:?}: {e}"))?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    drop(file);
    fs::rename(tmp, path).map_err(|e| e.to_string())
}

fn main() -> Result<(), String> {
    let (currency, path) = match std::env::args().nth(1).as_deref() {
        Some("usd") => (Currency::USD, Path::new("practice-usd.save")),
        Some("krw") => (Currency::KRW, Path::new("practice-krw.save")),
        _ => return Err("Choose krw or usd".into()),
    };
    let episode = practice(currency);
    let mut game = match fs::read(path) {
        Ok(bytes) => Session::restore(episode, &bytes),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Session::start(episode),
        Err(e) => return Err(e.to_string()),
    }
    .map_err(|e| format!("{e:?}"))?;
    println!(
        "{} · {} · buy A 2 / sell B 1 / next / quit",
        game.attribution(),
        if currency == Currency::USD {
            "센트"
        } else {
            "원"
        }
    );
    let mut lines = io::stdin().lock().lines();
    loop {
        let day = game.visible().last().unwrap();
        println!("{} {}", day.date, day.news.join(" "));
        for ((name, q), p) in game.symbols().iter().zip(&day.quotes).zip(game.positions()) {
            let price = q
                .bar
                .as_ref()
                .map_or_else(|| "상장폐지".to_string(), |b| b.close.to_string());
            println!("{name} {price} · {}주", p.qty);
        }
        println!("{:?}", game.report());
        if game.finished() {
            println!("종료");
            break;
        }
        let Some(line) = lines.next() else { break };
        let line = line.map_err(|e| e.to_string())?;
        if line.trim() == "quit" {
            break;
        }
        let Some(cmd) = parse(&line) else {
            println!("입력을 확인하세요");
            continue;
        };
        match game.apply(cmd) {
            Ok(()) => persist(path, &game)?,
            Err(e) => println!("{e:?}"),
        }
    }
    Ok(())
}
