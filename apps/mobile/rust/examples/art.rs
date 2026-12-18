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
    let mut shade = Paint::default();
    shade.shader = LinearGradient::new(
        Point::from_xy(0., 0.),
        Point::from_xy(0., 432.),
        vec![
            GradientStop::new(0., Color::from_rgba8(75, 119, 255, 95)),
            GradientStop::new(1., Color::from_rgba8(75, 119, 255, 0)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap();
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
