//! Verify all three company marks actually appeared in the simulator.
use tiny_skia::Pixmap;
fn visible(img: &Pixmap) -> bool {
    let mut last = img.height() / 3;
    for target in [[0u8, 133, 98], [52, 83, 191], [197, 85, 28]] {
        let mut hits = 0;
        'scan: for y in last..img.height() {
            for x in 0..img.width() / 3 {
                let p = img.pixel(x, y).unwrap();
                if p.alpha() > 239
                    && [p.red(), p.green(), p.blue()]
                        .iter()
                        .zip(target)
                        .all(|(a, b)| a.abs_diff(b) <= 20)
                {
                    hits += 1;
                    if hits == 20 {
                        last = y + img.height() / 40;
                        break 'scan;
                    }
                }
            }
        }
        if hits < 20 {
            return false;
        }
    }
    true
}
fn main() {
    let file = std::env::args_os().nth(1).expect("simulator screenshot");
    assert!(
        visible(&Pixmap::load_png(file).unwrap()),
        "missing company marks on home screen"
    );
}
#[test]
fn rejects_missing_or_reversed_marks() {
    for order in [[0, 1, 2], [0, 2, 1]] {
        let mut screen = Pixmap::new(720, 1560).unwrap();
        for (i, id) in order.into_iter().enumerate() {
            assert!(!visible(&screen));
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../assets/mark{id}.png"));
            let icon = Pixmap::load_png(path).unwrap();
            screen.draw_pixmap(
                40,
                820 + i as i32 * 160,
                icon.as_ref(),
                &Default::default(),
                Default::default(),
                None,
            );
        }
        assert_eq!(visible(&screen), order == [0, 1, 2]);
    }
}
