// The Rust packager supplies prices, stock labels and scenario text before Ibex compilation.
function won(value: number): string {
  let digits = String(Math.abs(value));
  let suffix = "";
  while (digits.length > 3) {
    suffix = "," + digits.slice(-3) + suffix;
    digits = digits.slice(0, -3);
  }
  return (value < 0 ? "-" : "") + digits + suffix + "원";
}

function replay(events: string) {
  let cash = capital;
  const shares = [0, 0, 0];
  const reviews: string[] = [];
  let techGain = 0, industryGain = 0, lifeGain = 0;
  let day = 0;
  let message = "";
  for (let i = 0; i < events.length && day < 3; i++) {
    const event = events.charAt(i);
    const order = "abcABC".indexOf(event);
    message = "";
    if (order >= 0) {
      const stock = order % 3;
      const quantity = order < 3 ? lot : -lot;
      const cost = prices.at(day)!.at(stock)! * quantity;
      const next = shares.at(stock)! + quantity;
      if (cash < cost) message = "현금이 부족해요.";
      else if (next < 0) message = "매도할 주식이 없어요.";
      else {
        cash -= cost;
        if (stock === 0) shares[0] = next;
        else if (stock === 1) shares[1] = next;
        else shares[2] = next;
        message = quantity > 0 ? "100주를 매수했어요." : "100주를 매도했어요.";
      }
    } else {
      const reason = "01234".indexOf(event);
      if (reason < 0) {
        message = "알 수 없는 선택이에요.";
        continue;
      }
      let change = 0;
      for (let j = 0; j < 3; j++) change += shares.at(j)! * deltas.at(day)!.at(j)!;
      const move = deltas.at(day)!;
      techGain += shares[0] * move[0];
      industryGain += shares[1] * move[1];
      lifeGain += shares[2] * move[2];
      reviews.push((day + 1) + "차  ·  " + reasons.at(reason) + "  /  손익 " + won(change)
        + "\n현금 " + won(cash) + "  ·  보유 " + shares.join(" / ") + "주");
      day++;
    }
  }
  return {day, cash, shares, reviews, message, techGain, industryGain, lifeGain};
}

export function portfolio(events: string) {
  const {day, cash, shares, reviews, message, techGain, industryGain, lifeGain} = replay(events);
  let assets = cash;
  const rows: string[] = [];
  for (let i = 0; i < 3; i++) {
    assets += shares.at(i)! * prices.at(day)!.at(i)!;
    rows.push(won(prices.at(day)!.at(i)!) + "   " + changes.at(day)!.at(i)! + "   ·   " + shares.at(i)! + "주");
  }
  const gain = assets - capital;
  return {
    finished: day === 3, stage: day === 3 ? "투자 리포트" : (day + 1) + " / 3차 선택",
    assets: won(assets), cash: "현금  " + won(cash),
    profit: won(gain) + "  (" + (gain >= 0 ? "+" : "") + (100 * gain / capital).toFixed(2) + "%)",
    headline: headlines.at(day)!, news: stories.at(day)!, message,
    tech: rows[0], industry: rows[1], life: rows[2],
    first: reviews[0] || "", second: reviews[1] || "", third: reviews[2] || "",
    techGain: won(techGain), industryGain: won(industryGain), lifeGain: won(lifeGain),
    equity: won(assets - cash), day,
  };
}

export function ticket(events: string, code: string, lots: number, point: number) {
  const {day, cash, shares} = replay(events);
  const side = "abcABC".indexOf(code);
  const stock = side % 3;
  const price = prices.at(day)!.at(stock)!;
  const owned = shares.at(stock)!;
  const limit = day === 3 ? 0 : Math.floor((side < 3 ? cash / price : owned) / lot);
  const valid = lots > 0 && lots <= limit && Math.floor(lots) === lots;
  const amount = price * lots * lot;
  const heights = charts.at(day)!.at(stock)!;
  let receipt = events;
  if (valid) {
    for (let i = 0; i < lots; i++) receipt += code;
  }
  return {
    request: events + ":" + code + ":" + lots + ":" + point,
    limit, valid, receipt, price: won(price), change: changes.at(day)!.at(stock)!,
    owned: owned + "주", amount: won(amount),
    after: valid ? won(cash + (side < 3 ? -amount : amount)) : "—",
    selected: won(windows.at(day)!.at(stock)!.at(point)!),
    h0: heights[0], h1: heights[1], h2: heights[2], h3: heights[3],
    h4: heights[4], h5: heights[5], h6: heights[6], h7: heights[7],
  };
}
