use tiny_skia::*;
use youthfinlab_data::order::chart;
fn paint(rgb: [u8; 3]) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(rgb[0], rgb[1], rgb[2], 255);
    p
}
fn fill(img: &mut Pixmap, path: Path, p: &Paint) {
    img.fill_path(&path, p, FillRule::Winding, Transform::identity(), None);
}
fn symbol(i: usize) -> Pixmap {
    let mut img = Pixmap::new(128, 128).unwrap();
    let color = paint([[0, 133, 98], [52, 83, 191], [197, 85, 28]][i]);
    let mut b = PathBuilder::new();
    match i {
        0 => {
            // paired leaves and stem
            b.move_to(60., 102.);
            b.line_to(60., 78.);
            b.cubic_to(28., 79., 20., 60., 20., 42.);
            b.cubic_to(53., 42., 64., 56., 64., 73.);
            b.cubic_to(64., 38., 75., 24., 109., 23.);
            b.cubic_to(109., 54., 95., 69., 70., 70.);
            b.line_to(70., 102.);
            b.close();
        }
        1 => {
            for (x, y) in [(21., 47.), (52., 24.), (83., 47.)] {
                b.move_to(x, 103.);
                b.line_to(x, y + 12.);
                b.line_to(x + 24., y);
                b.line_to(x + 24., 103.);
                b.close();
            }
        }
        _ => {
            for a in 0..8 {
                let t = a as f32 * std::f32::consts::FRAC_PI_4;
                b.push_circle(64. + 31. * t.cos(), 64. + 31. * t.sin(), 15.);
            }
        }
    }
    fill(&mut img, b.finish().unwrap(), &color);
    if i == 2 {
        fill(
            &mut img,
            PathBuilder::from_circle(64., 64., 11.).unwrap(),
            &color,
        );
    }
    img
}
fn plot(day: usize, stock: usize) -> Pixmap {
    // 320 × 144 logical units at 3x. Each tap strip is centered on a close.
    let mut img = Pixmap::new(960, 432).unwrap();
    let mut b = PathBuilder::new();
    for (i, h) in chart(day, stock).into_iter().enumerate() {
        let x = 60. + i as f32 * 120.;
        let y = 408. - h as f32 * 4.8;
        if i == 0 {
            b.move_to(x, y)
        } else {
            b.line_to(x, y)
        }
    }
    let path = b.clone().finish().unwrap();
    let mut area = b;
    area.line_to(900., 432.);
    area.line_to(60., 432.);
    area.close();
    let shade = Paint {
        shader: LinearGradient::new(
            Point::from_xy(0., 0.),
            Point::from_xy(0., 432.),
            vec![
                GradientStop::new(0., Color::from_rgba8(75, 119, 255, 95)),
                GradientStop::new(1., Color::from_rgba8(75, 119, 255, 0)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap(),
        ..Paint::default()
    };
    fill(&mut img, area.finish().unwrap(), &shade);
    img.stroke_path(
        &path,
        &paint([72, 110, 238]),
        &Stroke {
            width: 8.,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        },
        Transform::identity(),
        None,
    );
    img
}
fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets");
    std::fs::create_dir_all(&root).unwrap();
    for i in 0..3 {
        badge(i)
            .save_png(root.join(format!("badge{i}.png")))
            .unwrap();
    }
    for i in 1..=5 {
        for s in 0..2 {
            if s == 0 || i <= 3 {
                stock_curve(i, s)
                    .save_png(root.join(format!("stock{i}{s}.png")))
                    .unwrap();
            }
        }
    }
    for i in 0..7 {
        fx_curve(i)
            .save_png(root.join(format!("rate{i}.png")))
            .unwrap();
    }
    for i in 0..3 {
        symbol(i)
            .save_png(root.join(format!("mark{i}.png")))
            .unwrap();
        for day in 0..3 {
            plot(day, i)
                .save_png(root.join(format!("quote{day}{i}.png")))
                .unwrap();
        }
    }
}
#[test]
fn every_close_intersects_its_tap_center() {
    for day in 0..3 {
        for s in 0..3 {
            let img = plot(day, s);
            for (i, h) in chart(day, s).into_iter().enumerate() {
                assert_eq!(
                    img.pixel(60 + i as u32 * 120, (408. - h as f32 * 4.8).round() as u32)
                        .unwrap()
                        .alpha(),
                    255
                );
            }
        }
    }
}
#[test]
fn symbols_are_distinct_and_transparent() {
    for i in 0..3 {
        let img = symbol(i);
        assert_eq!(img.pixel(0, 0).unwrap().alpha(), 0);
        assert_ne!(img.data(), symbol((i + 1) % 3).data());
    }
}
#[test]
fn shipped_images_match_the_price_tables() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets");
    for i in 0..3 {
        let check = |name: String, img: Pixmap| {
            let bytes = std::fs::read(root.join(&name)).unwrap();
            assert_eq!(
                Pixmap::decode_png(&bytes).unwrap().data(),
                Pixmap::decode_png(&img.encode_png().unwrap())
                    .unwrap()
                    .data(),
                "{name} needs regeneration"
            );
        };
        check(format!("mark{i}.png"), symbol(i));
        for day in 0..3 {
            check(format!("quote{day}{i}.png"), plot(day, i));
        }
    }
}
#[test]
fn area_fills_below_the_line_without_crossing_it() {
    for day in 0..3 {
        for stock in 0..3 {
            let img = plot(day, stock);
            for (i, h) in chart(day, stock).into_iter().enumerate() {
                let x = 60 + i as u32 * 120 - (i == 7) as u32;
                let y = (408. - h as f32 * 4.8).round() as u32;
                assert_eq!(img.pixel(x, y - 18).unwrap().alpha(), 0);
                for row in y + 12..408 {
                    assert!(img.pixel(x, row).unwrap().alpha() > 0);
                }
            }
        }
    }
}

// Rolling 13 observations. No future sample participates in the y-axis scale.
fn fx_curve(end: usize) -> Pixmap {
    use youthfinlab_data::desk::OBS;
    let rows = &OBS[end..end + 13];
    curve(rows)
}
// Both markets use the same fictional percentage path; normalize the pre-split observations.
fn stock_curve(day: usize, symbol: usize) -> Pixmap {
    use youthfinlab_data::game::timeline::{Currency, practice};
    let episode = practice(Currency::KRW);
    let points: Vec<_> = episode
        .days
        .iter()
        .take(day + 1)
        .filter_map(|d| {
            let close = d.quotes[symbol].bar.as_ref()?.close;
            let split = symbol == 0 && day >= 2 && d.date < 20240311;
            Some((d.date, (if split { close / 2 } else { close }) as u32))
        })
        .collect();
    curve(&points)
}
fn curve(rows: &[(u32, u32)]) -> Pixmap {
    let low = rows.iter().map(|x| x.1).min().unwrap() as f32;
    let high = rows.iter().map(|x| x.1).max().unwrap() as f32;
    let mut p = Pixmap::new(1080, 288).unwrap();
    for y in [44., 144., 244.] {
        for x in (10..1070).step_by(22) {
            let mut paint = Paint::default();
            paint.set_color_rgba8(188, 210, 248, 46);
            p.fill_rect(
                Rect::from_xywh(x as f32, y, 11., 2.).unwrap(),
                &paint,
                Transform::identity(),
                None,
            );
        }
    }
    let mut b = PathBuilder::new();
    let mut last = 0.;
    for (i, (_, n)) in rows.iter().enumerate() {
        last = 244. - (*n as f32 - low) * 199. / (high - low).max(1.);
        let x = 16. + i as f32 * 1044. / (rows.len() - 1) as f32;
        if i == 0 {
            b.move_to(x, last)
        } else {
            b.line_to(x, last)
        }
    }
    let path = b.clone().finish().unwrap();
    b.line_to(1060., 288.);
    b.line_to(16., 288.);
    b.close();
    let shade = Paint {
        shader: LinearGradient::new(
            Point::from_xy(0., 30.),
            Point::from_xy(0., 288.),
            vec![
                GradientStop::new(0., Color::from_rgba8(66, 236, 197, 88)),
                GradientStop::new(1., Color::from_rgba8(66, 236, 197, 0)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap(),
        ..Paint::default()
    };
    fill(&mut p, b.finish().unwrap(), &shade);
    let mint = paint([101, 245, 205]);
    p.stroke_path(
        &path,
        &mint,
        &Stroke {
            width: 7.,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        },
        Transform::identity(),
        None,
    );
    fill(
        &mut p,
        PathBuilder::from_circle(1060., last, 16.).unwrap(),
        &paint([255, 255, 255]),
    );
    fill(
        &mut p,
        PathBuilder::from_circle(1060., last, 10.).unwrap(),
        &mint,
    );
    p
}
#[test]
fn fx_windows_match_packaged_art() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets");
    for i in 0..7 {
        let image = Pixmap::load_png(root.join(format!("rate{i}.png"))).unwrap();
        assert_eq!(
            image.data(),
            Pixmap::decode_png(&fx_curve(i).encode_png().unwrap())
                .unwrap()
                .data()
        );
    }
}

fn badge(id: usize) -> Pixmap {
    let mut image = Pixmap::new(144, 144).unwrap();
    let ink = paint([[124, 74, 213], [13, 113, 174], [197, 85, 28]][id]);
    fill(
        &mut image,
        PathBuilder::from_circle(72., 72., 68.).unwrap(),
        &ink,
    );
    let white = paint([255, 255, 255]);
    let mut polygon = |points: &[(f32, f32)]| {
        let mut b = PathBuilder::new();
        b.move_to(points[0].0, points[0].1);
        for &(x, y) in &points[1..] {
            b.line_to(x, y)
        }
        b.close();
        fill(&mut image, b.finish().unwrap(), &white);
    };
    match id {
        0 => {
            polygon(&[(25., 102.), (68., 29.), (86., 29.), (44., 102.)]);
            polygon(&[
                (62., 102.),
                (87., 58.),
                (114., 102.),
                (94., 102.),
                (87., 90.),
                (81., 102.),
            ]);
        }
        1 => polygon(&[
            (22., 61.),
            (120., 28.),
            (84., 118.),
            (68., 83.),
            (94., 54.),
            (57., 76.),
        ]),
        _ => {
            polygon(&[
                (29., 46.),
                (84., 46.),
                (84., 29.),
                (117., 54.),
                (84., 78.),
                (84., 62.),
                (29., 62.),
            ]);
            polygon(&[
                (115., 98.),
                (60., 98.),
                (60., 115.),
                (27., 90.),
                (60., 66.),
                (60., 82.),
                (115., 82.),
            ]);
        }
    }
    image
}
#[test]
fn symbols_and_split_adjusted_series_are_current() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets");
    let check = |name: String, img: Pixmap| {
        assert_eq!(
            Pixmap::load_png(dir.join(name)).unwrap().data(),
            Pixmap::decode_png(&img.encode_png().unwrap())
                .unwrap()
                .data()
        );
    };
    for i in 0..3 {
        check(format!("badge{i}.png"), badge(i))
    }
    for day in 1..=5 {
        for s in 0..2 {
            if s == 0 || day <= 3 {
                check(format!("stock{day}{s}.png"), stock_curve(day, s))
            }
        }
    }
}
