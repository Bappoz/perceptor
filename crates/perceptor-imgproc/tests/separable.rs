//! Filtro separável comparado com a correlação 2D de referência.

// Os esperados em `f32` são inteiros pequenos, exatos em binário.
#![allow(clippy::float_cmp)]

use perceptor_core::{BorderMode, BufferPool, Error, Image, Rect, Rgb8, RgbF32, L16, L8, LF32};
use perceptor_imgproc::convolve::{correlate2d, Kernel};
use perceptor_imgproc::separable::{
    correlate_separable, correlate_separable_with, scratch_dimensions, SeparableKernel,
};
use perceptor_testkit::assert_images_eq;
use perceptor_testkit::patterns::noise;
use perceptor_testkit::strategies::small_image;
use proptest::prelude::*;

fn any_border() -> impl Strategy<Value = BorderMode<L8>> {
    prop_oneof![
        any::<u8>().prop_map(|v| BorderMode::Constant(L8::new(v))),
        Just(BorderMode::Replicate),
        Just(BorderMode::Reflect),
        Just(BorderMode::Reflect101),
        Just(BorderMode::Wrap),
    ]
}

/// Pesos inteiros em `[-4, 4]`, de 1 a 7 deles: a conta fica exata em `f32`.
fn integer_weights() -> impl Strategy<Value = Vec<f32>> {
    (0usize..4)
        .prop_flat_map(|n| proptest::collection::vec((-4i8..=4).prop_map(f32::from), 2 * n + 1))
}

/// Pesos positivos que somam 1, como os de um blur.
fn blur_weights() -> impl Strategy<Value = Vec<f32>> {
    (0usize..4).prop_flat_map(|n| {
        proptest::collection::vec(0.05f32..1.0, 2 * n + 1).prop_map(|weights| {
            let sum: f32 = weights.iter().sum();
            weights.iter().map(|w| w / sum).collect()
        })
    })
}

#[test]
fn kernel_rejects_even_empty_and_non_finite_weights() {
    for (row, column) in [
        (vec![1.0, 1.0], vec![1.0]),
        (vec![1.0], vec![]),
        (vec![f32::NAN], vec![1.0]),
        (vec![1.0], vec![f32::INFINITY]),
    ] {
        assert!(matches!(
            SeparableKernel::new(row, column),
            Err(Error::InvalidParameter { .. })
        ));
    }
}

#[test]
fn outer_product_puts_the_column_weights_on_the_lines() {
    let kernel = SeparableKernel::new(vec![-1.0, 0.0, 1.0], vec![1.0, 2.0, 1.0]).unwrap();
    let sobel_x = Kernel::from_rows([[-1.0, 0.0, 1.0], [-2.0, 0.0, 2.0], [-1.0, 0.0, 1.0]]);
    assert_eq!(kernel.to_kernel().unwrap(), sobel_x.unwrap());
}

#[test]
fn the_two_axes_are_not_swapped() {
    // Só a linha tem vizinhos: o impulso se espalha na horizontal.
    let kernel = SeparableKernel::new(vec![1.0, 2.0, 3.0], vec![1.0]).unwrap();
    let mut image = Image::<L8>::new(5, 3).unwrap();
    image[(2, 1)] = L8::new(1);
    let out: Image<LF32> =
        correlate_separable(image.view(), &kernel, BorderMode::Replicate).unwrap();
    let row: Vec<f32> = out.row(1).iter().map(|p| p.luma()).collect();
    assert_eq!(row, [0.0, 3.0, 2.0, 1.0, 0.0]);
    assert!(out.row(0).iter().chain(out.row(2)).all(|p| p.luma() == 0.0));
}

#[test]
fn channels_are_filtered_independently() {
    let image = noise::<Rgb8>(9, 7, 3);
    let kernel = SeparableKernel::new(vec![1.0, -2.0, 4.0], vec![2.0, 1.0, 0.0]).unwrap();
    let fast: Image<RgbF32> =
        correlate_separable(image.view(), &kernel, BorderMode::Reflect101).unwrap();
    let slow: Image<RgbF32> = correlate2d(
        image.view(),
        &kernel.to_kernel().unwrap(),
        BorderMode::Reflect101,
    )
    .unwrap();
    assert_images_eq!(fast, slow);
}

#[test]
fn large_images_take_the_parallel_path_with_the_same_result() {
    let image = noise::<L8>(400, 300, 11);
    let kernel = SeparableKernel::new(
        vec![1.0, 4.0, 6.0, 4.0, 1.0],
        vec![-1.0, -2.0, 0.0, 2.0, 1.0],
    )
    .unwrap();
    for border in [BorderMode::Reflect101, BorderMode::Constant(L8::new(77))] {
        let fast: Image<LF32> = correlate_separable(image.view(), &kernel, border).unwrap();
        let slow: Image<LF32> =
            correlate2d(image.view(), &kernel.to_kernel().unwrap(), border).unwrap();
        assert_images_eq!(fast, slow);
    }
}

#[test]
fn integer_output_rounds_and_saturates() {
    let image = Image::filled(3, 3, L8::new(200)).unwrap();
    let scale = |weight| SeparableKernel::new(vec![weight], vec![1.0]).unwrap();
    let apply = |weight| {
        let out: Image<L8> =
            correlate_separable(image.view(), &scale(weight), BorderMode::Replicate).unwrap();
        out.as_pixels()[0].luma()
    };
    assert_eq!(apply(2.0), 255);
    assert_eq!(apply(-1.0), 0);
    assert_eq!(apply(0.0125), 3, "2,5 arredonda para longe de zero");
}

#[test]
fn sixteen_bit_images_keep_their_range() {
    let image = Image::filled(4, 4, L16::new(60_000)).unwrap();
    let kernel = SeparableKernel::new(vec![0.25, 0.5, 0.25], vec![0.25, 0.5, 0.25]).unwrap();
    let out: Image<L16> =
        correlate_separable(image.view(), &kernel, BorderMode::Replicate).unwrap();
    assert_images_eq!(out, image);
}

#[test]
fn a_region_is_filtered_like_a_copy_of_it() {
    let image = noise::<L8>(16, 12, 5);
    let region = image.roi(Rect::new(3, 2, 9, 7)).unwrap();
    let kernel = SeparableKernel::new(vec![1.0, 2.0, 1.0], vec![1.0, 1.0, 1.0]).unwrap();
    let from_view: Image<LF32> = correlate_separable(region, &kernel, BorderMode::Reflect).unwrap();
    let copy = region.to_image().unwrap();
    let from_copy: Image<LF32> =
        correlate_separable(copy.view(), &kernel, BorderMode::Reflect).unwrap();
    assert_images_eq!(from_view, from_copy);
}

#[test]
fn a_dirty_scratch_from_the_pool_does_not_change_the_result() {
    let pool = BufferPool::unbounded();
    let image = noise::<Rgb8>(20, 10, 9);
    let kernel = SeparableKernel::new(vec![0.25, 0.5, 0.25], vec![0.25, 0.5, 0.25]).unwrap();
    let expected: Image<Rgb8> =
        correlate_separable(image.view(), &kernel, BorderMode::Reflect101).unwrap();

    let (width, height) = scratch_dimensions(image.view());
    assert_eq!((width, height), (60, 10));
    pool.acquire::<LF32>(width, height)
        .unwrap()
        .as_pixels_mut()
        .fill(LF32::new(f32::NAN));
    for _ in 0..2 {
        let mut scratch = pool.acquire::<LF32>(width, height).unwrap();
        let out: Image<Rgb8> = correlate_separable_with(
            image.view(),
            &kernel,
            BorderMode::Reflect101,
            scratch.view_mut(),
        )
        .unwrap();
        assert_images_eq!(out, expected);
    }
}

#[test]
fn wrong_scratch_and_wrong_channels_are_errors() {
    let image = Image::<Rgb8>::new(4, 4).unwrap();
    let kernel = SeparableKernel::new(vec![1.0], vec![1.0]).unwrap();
    let mut small = Image::<LF32>::new(4, 4).unwrap();
    assert!(matches!(
        correlate_separable_with::<Rgb8, Rgb8>(
            image.view(),
            &kernel,
            BorderMode::Replicate,
            small.view_mut()
        ),
        Err(Error::ShapeMismatch {
            expected: (12, 4),
            actual: (4, 4)
        })
    ));
    assert!(matches!(
        correlate_separable::<Rgb8, L8>(image.view(), &kernel, BorderMode::Replicate),
        Err(Error::ChannelMismatch { .. })
    ));
}

proptest! {
    #[test]
    fn matches_the_2d_correlation_exactly_with_integer_weights(
        image in small_image::<L8>(),
        row in integer_weights(),
        column in integer_weights(),
        border in any_border(),
    ) {
        let kernel = SeparableKernel::new(row, column).unwrap();
        let fast: Image<LF32> = correlate_separable(image.view(), &kernel, border).unwrap();
        let slow: Image<LF32> =
            correlate2d(image.view(), &kernel.to_kernel().unwrap(), border).unwrap();
        assert_images_eq!(fast, slow);
    }

    #[test]
    fn stays_within_one_level_of_the_2d_correlation_for_a_blur(
        image in small_image::<L8>(),
        row in blur_weights(),
        column in blur_weights(),
        border in any_border(),
    ) {
        let kernel = SeparableKernel::new(row, column).unwrap();
        let fast: Image<L8> = correlate_separable(image.view(), &kernel, border).unwrap();
        let slow: Image<L8> =
            correlate2d(image.view(), &kernel.to_kernel().unwrap(), border).unwrap();
        assert_images_eq!(fast, slow, tolerance = 1.0);
    }
}
