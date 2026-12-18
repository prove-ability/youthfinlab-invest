// Ibex presentation adapter for this fixed six-session episode. Rust supplies the
// market tape and validates receipts and every accounting field in mobile_parity.
function dollars(n: number): string { return "$" + (n / 100).toFixed(2); }
function pct(n: number): string { return (n > 0 ? "+" : "") + (n / 100).toFixed(2) + "%"; }
function markFx(cents: number, fix: number): number { return Math.floor(cents * fix / 1000000); }
function deskValue(kr: number, cents: number, ka: number, kb: number, ua: number, ub: number, step: number) {
  const korea = tape.at(step - step % 2)!;
  const us = tape.at(step % 2 === 1 ? step : Math.max(1,step-1))!;
  const krStock = ka * korea[1] + kb * korea[2];
  const usStock = step === 0 ? 0 : ua * us[1] + ub * us[2];
  const dollarsHeld = cents + usStock;
  const assets = kr + krStock + markFx(dollarsHeld, tape.at(step)![0]);
  return {assets, dollarsHeld};
}
export function desk(key: string, side: string, count: number) {
  const log = key === "~" ? "" : key;
  let kr = seedWon, cents = 0, step = 0;
  let ka = 0, kb = 0, ua = 0, ub = 0;
  let fee = 0, fx = 0, income = 0, domestic = 0, foreign = 0, peak = seedWon, dd = 0;
  let issue = "", amount = "", funded = 0, charge = 0, remaining = "", receipt = "";
  let trades = 0;
  for (let i = 0; i <= log.length; i += 2) {
    const pending = i === log.length;
    const cmd = pending ? side : log.charAt(i);
    const n = pending ? count : "0123456789".indexOf(log.charAt(i+1));
    const row = tape.at(step)!;
    const fix = row[0];
    const us = step % 2 === 1;
    const before = deskValue(kr,cents,ka,kb,ua,ub,step);
    if (step === 11) { issue = "투자가 종료됐어요"; break; }
    if (cmd === "n") {
      if (pending) break;
      step++;
      const next = tape.at(step)!;
      const move = markFx(before.dollarsHeld,next[0]) - markFx(before.dollarsHeld,fix);
      fx += move;
      let div = 0;
      if (!us) {
        div = ua * next[3]; cents += div; ua *= next[4];
        if (next[5] >= 0) { cents += ub * next[5]; ub = 0; }
        div = markFx(div,next[0]);
      } else {
        div = ka * next[3]; kr += div; ka *= next[4];
        if (next[5] >= 0) { kr += kb * next[5]; kb = 0; }
      }
      const now = deskValue(kr,cents,ka,kb,ua,ub,step).assets;
      if (us) domestic += now - before.assets - move - div;
      else foreign += now - before.assets - move - div;
      income += div;
    } else {
      const exchange = cmd === "x" || cmd === "X";
      const selling = cmd === "A" || cmd === "B" || cmd === "X";
      const b = cmd === "b" || cmd === "B";
      const price = row[b ? 2 : 1];
      const held = us ? (b ? ub : ua) : (b ? kb : ka);
      const cost = price * n;
      const convert = exchange ? n * 100 : (us && !selling ? Math.max(0,cost-cents) : 0);
      const exact = convert * fix;
      const fees = Math.ceil(exact * feeBps / 10000000000);
      const sent = exchange && selling ? Math.floor(exact/1000000)-fees : Math.ceil(exact/1000000)+fees;
      if (pending) {
        amount = exchange ? won(sent) : (us ? dollars(cost) : won(cost));
        funded = convert;
        charge = fees;
        receipt = log + side + count;
      }
      if (n < 1 || n > 9 || "abABxX".indexOf(cmd) < 0) issue = "수량을 확인해 주세요";
      else if (pending && log.length >= 490 + 2*step) issue = "다음 장으로 이동해 주세요";
      else if (!exchange && price === 0) issue = "상장폐지된 종목이에요";
      else if (!exchange && selling && n > held) issue = "보유 수량이 부족해요";
      else if (exchange && selling && convert > cents) issue = "달러가 부족해요";
      else if (!selling && sent + (!us && !exchange ? cost : 0) > kr) issue = "원화가 부족해요";
      if (issue !== "") break;
      const delta = selling ? -n : n;
      const sign = selling ? -1 : 1;
      const nextKr = kr - sign * (sent + (!us && !exchange ? cost : 0));
      const nextCents = cents + sign * (convert - (us && !exchange ? cost : 0));
      if (pending) {
        remaining = won(nextKr) + "  ·  " + dollars(nextCents);
        break;
      }
      kr = nextKr; cents = nextCents; fee += fees;
      if (!exchange) {
        trades++;
        if (us) { if (b) ub += delta; else ua += delta; }
        else { if (b) kb += delta; else ka += delta; }
      }
    }
    const end = deskValue(kr,cents,ka,kb,ua,ub,step).assets;
    peak = Math.max(peak,end);
    dd = Math.max(dd,Math.floor((peak-end)*10000/peak));
  }
  const row = tape.at(step)!;
  const us = step % 2 === 1;
  const equity = deskValue(kr,cents,ka,kb,ua,ub,step).assets;
  const gain = equity - seedWon;
  const loss = domestic + foreign + income + fx - fee - gain;
  const bp = Math.floor(Math.abs(gain)*10000/seedWon)*(gain < 0 ? -1 : 1);
  const ownedA = us ? ua : ka, ownedB = us ? ub : kb;
  return {
    request:key + ":" + side + ":" + count, step, us, done:step===11, stamp:stamps.at(step)!,
    total:won(equity), gain:won(gain), percent:pct(bp), cash:won(kr), usd:dollars(cents),
    rate:rateLabels.at(step)!, chart:row[6], eventKey:cues.at(step)!, story:headlinesFx.at(step)!,
    pa:us ? dollars(row[1]) : won(row[1]), pb:row[2]===0 ? "상장폐지" : (us ? dollars(row[2]) : won(row[2])),
    qa:ownedA+"주", qb:ownedB+"주", gone:row[2]===0,
    titleA:us?"오로라 모터스":"새싹테크", titleB:us?"웨스트 항공":"든든산업",
    krHold:ka+"주  /  "+kb+"주", usHold:ua+"주  /  "+ub+"주",
    domestic:won(domestic), foreign:won(foreign), fx:won(fx), income:won(income), fees:won(-fee), rounding:won(-loss),
    draw:pct(-dd), trades:trades+"건", issue, amount, funding:dollars(funded), charge:won(charge), remaining, receipt, history:log, storage:"세션 전용"
  };
}

// Portable Exact preview. Packaged hosts dispatch to Rust scenario_answer.
export function scenario(request:string) {
  const movie=request.charAt(0)==="@";
  const key=request.charAt(0)==="+"?request.slice(3):movie?request.slice(1,2+"0123456".indexOf(request.charAt(8))):request.charAt(0)==="~"?request.slice(1):request;
  const bars=[0,0,0,0,0,0];
  const id = key.charAt(0)==="1"?1:key.charAt(0)==="2"?2:key.charAt(0)==="3"?3:0;
  const step=key.length-1;
  let ni=0,nm=0,nc=0;
  let assets=10000, base=10000, peak=10000, loss=0, hits=0, change=0;
  let receipt="첫 주의 종가를 확인하세요", cue="opening";
  for(let i=1;i<=step;i++){
    const row=weeks.at(id*6+i)!;
    const pick=key.charAt(i);
    if(pick==="i")ni++;else if(pick==="m")nm++;else nc++;
    const a=pick==="i"?row[1]:row[3], b=pick==="i"?row[2]:row[4];
    change=pick==="c"?0:b-a;
    bars[i-1]=change;
    assets+=change;
    base+=row[2]-row[1];
    peak=Math.max(peak,assets);
    loss=Math.max(loss,peak-assets);
    if(change>0)hits++;
    receipt=pick==="c"?"현금 보유  ·  거래 없음":(pick==="i"?"INTC":"MSFT")+"  "+dollars(a)+" → "+dollars(b);
    cue=pick==="c"?"cash":change>0?"rise":change<0?"fall":"flat";
  }
  const row=weeks.at(id*6+step)!;
  const info=storyRows.at(id*7+step)!;
  return {request,title:chapters.at(id)!,step,done:step===6,
    date:"2011."+Math.floor(row[0]/100)%100+"."+row[0]%100,
    total:dollars(assets),intel:dollars(row[2]),msft:dollars(row[4]),receipt,cue,
    benchmark:dollars(base),draw:dollars(loss),wins:hits+"회",
    delta:(change<0?"-":change>0?"+":"")+dollars(Math.abs(change)), history:key, storage:movie?"리플레이":"세션 전용",slot:key.charAt(0),
    bulletin:weeklyNews.at(id*7+step)!, medal:step<6?"":assets>base&&assets>10000?"★ ★ ★   시장의 승부사":assets>10000?"★ ★ ☆   수익 달성":assets===10000?"★ ☆ ☆   원금 지킴이":"★ ☆ ☆   완주 투자자",
    b1:bars[0],b2:bars[1],b3:bars[2],b4:bars[3],b5:bars[4],b6:bars[5], shock:info[0],flash:info[1],mission:info[2],goal:step<6?"":(id===0?assets>=10000:id===1?loss<=50:id===2?hits>=3:assets>base)?"미션 성공":"미션 재도전",
    profile:step!==6?"":nc>=3?"기회를 기다리는 관망형":Math.max(ni,nm)>=4?"한 종목에 집중하는 신념형":"흐름을 바꾸는 전환형"};
}
