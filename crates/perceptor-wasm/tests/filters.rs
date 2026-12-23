//! Os filtros da demo contra os kernels que eles compõem.

use perceptor_core::{Image, Rgba8};
use perceptor_testkit::patterns::noise;
use perceptor_wasm::filters;

const RED: Rgba8 = Rgba8::new(220, 20, 30, 255);
const GREEN: Rgba8 = Rgba8::new(20, 200, 40, 255);

/// Metade esquerda vermelha, metade direita verde.
fn halves() -> Image<Rgba8> {
    Image::from_fn(20, 12, |x, _| if x < 10 { RED } else { GREEN }).unwrap()
}

#[test]
fn every_filter_keeps_the_size_and_returns_an_opaque_image() {
    let image = noise::<Rgba8>(33, 21, 4);
    let view = image.view();
    let outputs = [
        filters::grayscale(view),
        filters::gaussian_blur(view, 1.5),
        filters::sobel(view),
        filters::canny(view, 1.4, 40.0, 100.0),
        filters::adaptive_threshold(view, 11, 5),
        filters::clahe(view, 3.0, 4),
        filters::color_pop(view, 0, 20, 80),
    ];
    for (i, output) in outputs.into_iter().enumerate() {
        let output = output.unwrap();
        assert_eq!(output.dimensions(), (33, 21), "filtro {i}");
        assert!(output.pixels().all(|p| p.a() == 255), "filtro {i}");
    }
}

#[test]
fn canny_draws_the_line_between_the_halves() {
    let edges = filters::canny(halves().view(), 1.0, 40.0, 100.0).unwrap();
    for y in 0..12 {
        let marked: Vec<usize> = (0..20).filter(|&x| edges[(x, y)].r() == 255).collect();
        assert_eq!(marked.len(), 1, "linha {y}: {marked:?}");
        assert!((8..=11).contains(&marked[0]));
    }
}

#[test]
fn color_pop_keeps_the_chosen_hue_across_the_red_wrap() {
    let image = halves();
    // O vermelho do teste tem matiz 357°: só entra na faixa que dá a volta.
    let out = filters::color_pop(image.view(), 2, 20, 80).unwrap();
    assert_eq!(out[(3, 3)], RED);
    let gray = out[(15, 3)];
    assert!(gray.r() == gray.g() && gray.g() == gray.b());

    let out = filters::color_pop(image.view(), 126, 20, 80).unwrap();
    assert_eq!(out[(15, 3)], GREEN);
    assert_ne!(out[(3, 3)], RED);
}

#[test]
fn the_widest_tolerance_keeps_every_saturated_color() {
    let image = halves();
    let out = filters::color_pop(image.view(), 200, 180, 80).unwrap();
    assert_eq!(out.as_pixels(), image.as_pixels());
}

#[test]
fn invalid_parameters_are_errors() {
    let image = halves();
    let view = image.view();
    assert!(filters::gaussian_blur(view, 0.0).is_err());
    assert!(filters::gaussian_blur(view, f64::NAN).is_err());
    assert!(filters::canny(view, 1.0, 100.0, 40.0).is_err());
    assert!(filters::adaptive_threshold(view, 4, 0).is_err());
    assert!(filters::clahe(view, 2.0, 64).is_err());
}
