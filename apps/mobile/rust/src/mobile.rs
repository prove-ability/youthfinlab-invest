use youthfinlab_data::{
    STORIES,
    game::{CAPITAL, LOT, PRICES, REASONS},
};

pub fn source() -> String {
    let mut deltas = Vec::new();
    for pair in PRICES.windows(2) {
        let changes: [i64; 3] = std::array::from_fn(|i| pair[1][i] - pair[0][i]);
        deltas.push(changes);
    }
    let windows: [[[i64; 8]; 3]; 4] =
        std::array::from_fn(|d| std::array::from_fn(|s| youthfinlab_data::order::window(d, s)));
    let headlines = STORIES.map(|s| s.0);
    let stories = STORIES.map(|s| s.1);
    let charts: [[[i64; 8]; 3]; 4] =
        std::array::from_fn(|d| std::array::from_fn(|s| youthfinlab_data::order::chart(d, s)));
    let changes: [[String; 3]; 4] =
        std::array::from_fn(|d| std::array::from_fn(|s| youthfinlab_data::order::change(d, s)));
    format!(
        "const capital={CAPITAL}, lot={LOT};
 const prices={PRICES:?}, deltas={deltas:?}, reasons={REASONS:?};
 const headlines={headlines:?}, stories={stories:?};
 const windows={windows:?}, charts={charts:?}, changes={changes:?};
 {}",
        format_args!(
            "{}\n{}\n{}\n{}",
            include_str!("../mobile.ts"),
            youthfinlab_data::desk::tape(),
            youthfinlab_data::game::scenario::adapter_data(),
            include_str!("../desk.ts")
        )
    )
}
