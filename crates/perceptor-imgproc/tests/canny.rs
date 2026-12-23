//! Detector de Canny: espessura, histerese, golden e comparação com o `OpenCV`.
//!
//! Regenerar os goldens: `PERCEPTOR_UPDATE_GOLDEN=1 cargo test -p perceptor-imgproc --test canny`

use perceptor_core::{BorderMode, Error, Image, Rect, L8, LF32};
use perceptor_imgproc::blur::gaussian_blur;
use perceptor_imgproc::canny::{canny, canny_from_gradients};
use perceptor_testkit::patterns::noise;
use perceptor_testkit::strategies::small_image;
use perceptor_testkit::{assert_golden, assert_images_eq};
use proptest::prelude::*;

/// `#` onde há borda, `.` onde não há.
fn drawing(edges: &Image<L8>) -> Vec<String> {
    let symbol = |p: &L8| match p.luma() {
        0 => '.',
        255 => '#',
        other => panic!("valor {other} na saída"),
    };
    edges
        .rows()
        .map(|row| row.iter().map(symbol).collect())
        .collect()
}

fn count(edges: &Image<L8>) -> usize {
    edges.pixels().filter(|p| p.luma() == 255).count()
}

/// Disco com degradê, retângulo texturizado e linha diagonal sobre uma rampa.
fn scene() -> Image<L8> {
    Image::from_fn(40, 24, |x, y| {
        let mut level = 40 + x;
        if x.abs_diff(12).pow(2) + y.abs_diff(11).pow(2) <= 49 {
            level = 170 - 3 * y;
        }
        if (24..36).contains(&x) && (5..18).contains(&y) {
            level = 110 + (x * 7 + y * 13) % 23;
        }
        if x.abs_diff(y + 8) <= 1 {
            level = 230;
        }
        L8::new(u8::try_from(level).unwrap())
    })
    .unwrap()
}

#[test]
fn a_square_has_a_one_pixel_outline() {
    let image = Image::from_fn(12, 12, |x, y| {
        let inside = (3..9).contains(&x) && (3..9).contains(&y);
        L8::new(if inside { 200 } else { 20 })
    })
    .unwrap();
    let edges = canny(image.view(), 100.0, 300.0).unwrap();
    // Cada linha e cada coluna que corta o quadrado longe dos cantos cruza a
    // borda duas vezes, com um pixel em cada cruzamento.
    for i in 4..8 {
        let row = edges.row(i).iter().filter(|p| p.luma() == 255).count();
        let column = (0..12).filter(|&y| edges[(i, y)].luma() == 255).count();
        assert_eq!((row, column), (2, 2), "linha e coluna {i}");
    }
    assert_eq!(edges[(5, 5)].luma(), 0, "o interior é plano");
    assert_eq!(edges[(0, 0)].luma(), 0, "o fundo é plano");
}

#[test]
fn a_flat_image_has_no_edges_even_at_zero_threshold() {
    let image = Image::filled(9, 9, L8::new(130)).unwrap();
    assert_eq!(count(&canny(image.view(), 0.0, 0.0).unwrap()), 0);
}

#[test]
fn weak_edges_survive_only_when_connected_to_a_strong_one() {
    // À direita, um degrau cujo contraste cai de 100 a 20 níveis de cima para
    // baixo; à esquerda, um degrau fraco (30 níveis) isolado.
    let image = Image::from_fn(24, 9, |x, y| {
        L8::new(match x {
            0..=5 => 50,
            6..=15 => 20,
            _ => 20 + u8::try_from(100 - 10 * y).unwrap(),
        })
    })
    .unwrap();
    // No degrau que perde contraste o gradiente é maior no lado claro (16).
    let in_column = |low, x| {
        let edges = canny(image.view(), low, 300.0).unwrap();
        (0..9).filter(|&y| edges[(x, y)].luma() == 255).count()
    };
    assert_eq!(in_column(300.0, 16), 3, "só a parte de alto contraste");
    assert_eq!(in_column(60.0, 16), 9, "a parte fraca segue a forte");
    assert_eq!(in_column(60.0, 5), 0, "o degrau fraco isolado sai");

    let low_enough = canny(image.view(), 60.0, 100.0).unwrap();
    assert_eq!(
        (0..9).filter(|&y| low_enough[(5, y)].luma() == 255).count(),
        9
    );
}

#[test]
fn matches_opencv_on_the_scene() {
    // cv2.Canny(scene, 60, 200, L2gradient=True), OpenCV 5.1.0.
    let expected = [
        ".......#..#.............................",
        ".......##..#............................",
        "........##..#...........................",
        ".........##.##..........................",
        ".........##..##..........##..##.##......",
        "........##.#..###.......#..##..#..##....",
        ".......##...#...##.....#...........#....",
        "......##.....#...##....#...........#....",
        "......#.......#...#....#...........#....",
        ".....#.........#..##...#............#...",
        ".....#..........#..##..#............#...",
        ".....#...........#..##..#...........#...",
        ".....#............#...#.#..........#....",
        ".....#.............##..##..........#....",
        "......#...........#.##..#..........#....",
        "......##.........##..##..#.........#....",
        ".......##.......##....##..#........#....",
        "........###...###......##..#.#.##..#....",
        "...........###..........##..#....##.....",
        ".........................##..#..........",
        "..........................##..#.........",
        "...........................##..#........",
        "............................##.##.......",
        ".............................#..#.......",
    ];
    let edges = canny(scene().view(), 60.0, 200.0).unwrap();
    assert_eq!(drawing(&edges), expected);
}

#[test]
fn golden_scene() {
    assert_golden!(scene(), "canny_scene_input.png");
    let edges = canny(scene().view(), 60.0, 200.0).unwrap();
    assert_golden!(edges, "canny_scene_60_200.png");
}

#[test]
#[cfg_attr(target_family = "wasm", ignore = "o alvo não tem threads")]
fn the_parallel_path_is_deterministic_and_matches_a_single_thread() {
    // Acima do limiar de paralelismo, com muitas ligações entre as faixas.
    let image = gaussian_blur(
        noise::<L8>(400, 300, 3).view(),
        7,
        1.5,
        BorderMode::Reflect101,
    )
    .unwrap();
    let run = |threads| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| canny(image.view(), 40.0, 90.0).unwrap())
    };
    let single = run(1);
    assert!(count(&single) > 1000);
    for _ in 0..5 {
        assert_images_eq!(run(8), single);
    }
}

#[test]
fn ready_gradients_give_the_same_edges() {
    let image = scene();
    let at = |x: isize, y: isize| {
        f32::from(
            image
                .view()
                .get_bordered(x, y, BorderMode::Replicate)
                .luma(),
        )
    };
    let gradient = |horizontal: bool| {
        Image::from_fn(40, 24, |x, y| {
            let (x, y) = (isize::try_from(x).unwrap(), isize::try_from(y).unwrap());
            let sum: f32 = [(-1, 1.0), (0, 2.0), (1, 1.0)]
                .into_iter()
                .map(|(d, weight)| {
                    weight
                        * if horizontal {
                            at(x + 1, y + d) - at(x - 1, y + d)
                        } else {
                            at(x + d, y + 1) - at(x + d, y - 1)
                        }
                })
                .sum();
            LF32::new(sum)
        })
        .unwrap()
    };
    let (dx, dy) = (gradient(true), gradient(false));
    let edges = canny_from_gradients(dx.view(), dy.view(), 60.0, 200.0).unwrap();
    assert_images_eq!(edges, canny(image.view(), 60.0, 200.0).unwrap());
}

#[test]
fn non_finite_gradients_are_not_edges() {
    let dx = Image::filled(5, 5, LF32::new(f32::NAN)).unwrap();
    let edges = canny_from_gradients(dx.view(), dx.view(), 0.0, 1.0).unwrap();
    assert_eq!(count(&edges), 0);
}

#[test]
fn invalid_thresholds_and_shapes_are_errors() {
    let image = Image::<L8>::new(4, 4).unwrap();
    for (low, high) in [
        (-1.0, 5.0),
        (5.0, 1.0),
        (f32::NAN, 1.0),
        (1.0, f32::INFINITY),
    ] {
        assert!(matches!(
            canny(image.view(), low, high),
            Err(Error::InvalidParameter { .. })
        ));
    }
    let (dx, dy) = (
        Image::<LF32>::new(4, 4).unwrap(),
        Image::<LF32>::new(4, 3).unwrap(),
    );
    assert!(matches!(
        canny_from_gradients(dx.view(), dy.view(), 1.0, 2.0),
        Err(Error::ShapeMismatch { .. })
    ));
}

#[test]
fn a_region_is_treated_like_a_copy_of_it() {
    let image = scene();
    let region = image.roi(Rect::new(5, 3, 25, 15)).unwrap();
    let copy = region.to_image().unwrap();
    assert_images_eq!(
        canny(region, 60.0, 200.0).unwrap(),
        canny(copy.view(), 60.0, 200.0).unwrap()
    );
}

proptest! {
    #[test]
    fn a_lower_low_threshold_only_adds_edges(
        image in small_image::<L8>(),
        low in 0.0f32..300.0,
        extra in 0.0f32..300.0,
    ) {
        let high = low + extra;
        let more = canny(image.view(), low / 2.0, high).unwrap();
        let fewer = canny(image.view(), low, high).unwrap();
        for (a, b) in fewer.pixels().zip(more.pixels()) {
            prop_assert!(a.luma() <= b.luma());
        }
    }
}
