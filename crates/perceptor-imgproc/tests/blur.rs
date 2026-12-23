//! Kernels gaussiano e binomial, e o blur montado com eles.

// Os pesos binomiais são exatos em binário.
#![allow(clippy::float_cmp)]

use perceptor_core::{BorderMode, Error, Image, L8, LF32};
use perceptor_imgproc::blur::{binomial_kernel, gaussian_blur, gaussian_kernel};
use perceptor_imgproc::separable::correlate_separable;
use perceptor_testkit::assert_images_eq;
use perceptor_testkit::strategies::small_image;
use proptest::prelude::*;

#[test]
fn the_three_by_three_binomial_kernel_is_the_classic_one() {
    let sixteenths: Vec<f32> = binomial_kernel(3)
        .unwrap()
        .to_kernel()
        .unwrap()
        .weights()
        .iter()
        .map(|w| w * 16.0)
        .collect();
    assert_eq!(sixteenths, [1.0, 2.0, 1.0, 2.0, 4.0, 2.0, 1.0, 2.0, 1.0]);
}

#[test]
fn binomial_weights_are_exact_up_to_the_largest_side() {
    let kernel = binomial_kernel(25).unwrap();
    assert_eq!(kernel.row().iter().sum::<f32>(), 1.0);
    // C(24, 12) = 2 704 156.
    assert_eq!(kernel.row()[12] * 16_777_216.0, 2_704_156.0);
    assert_eq!(binomial_kernel(1).unwrap().row(), [1.0]);
}

#[test]
fn invalid_sides_and_sigmas_are_rejected() {
    let invalid = |result: Result<_, Error>, expected: &str| match result {
        Err(Error::InvalidParameter { name, .. }) => assert_eq!(name, expected),
        other => panic!("esperava InvalidParameter, veio {other:?}"),
    };
    invalid(gaussian_kernel(0, 1.0), "side");
    invalid(gaussian_kernel(4, 1.0), "side");
    invalid(binomial_kernel(6), "side");
    invalid(binomial_kernel(27), "side");
    for sigma in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        invalid(gaussian_kernel(3, sigma), "sigma");
    }
}

#[test]
fn gaussian_weights_match_opencv() {
    // cv2.getGaussianKernel(5, 1.0), OpenCV 5.1.0.
    let expected = [0.054_488_68, 0.244_201_34, 0.402_619_95];
    let kernel = gaussian_kernel(5, 1.0).unwrap();
    for (i, want) in expected.into_iter().enumerate() {
        assert!((kernel.row()[i] - want).abs() < 1e-7);
        assert_eq!(kernel.row()[i], kernel.row()[4 - i]);
    }
}

#[test]
fn a_tiny_sigma_is_the_identity() {
    // A cauda inteira vai a zero por underflow, sem dividir por zero.
    let kernel = gaussian_kernel(5, 1e-3).unwrap();
    assert_eq!(kernel.row(), [0.0, 0.0, 1.0, 0.0, 0.0]);
}

#[test]
fn the_blur_matches_opencv() {
    // cv2.GaussianBlur(im.astype(float32), (5, 5), 1.2, BORDER_REFLECT_101),
    // OpenCV 5.1.0.
    #[rustfmt::skip]
    let input: [[u8; 6]; 5] = [
        [0, 37, 148, 77, 80, 157],
        [91, 141, 9, 207, 223, 57],
        [182, 245, 126, 81, 110, 213],
        [17, 93, 243, 211, 253, 113],
        [108, 197, 104, 85, 140, 13],
    ];
    #[rustfmt::skip]
    let expected: [[f32; 6]; 5] = [
        [98.761, 101.779, 110.082, 125.126, 135.688, 139.655],
        [111.123, 113.832, 121.009, 133.987, 143.241, 146.75],
        [133.335, 135.658, 140.186, 146.319, 150.661, 152.333],
        [134.174, 140.804, 153.361, 158.635, 156.866, 153.989],
        [131.386, 139.936, 155.822, 159.965, 154.939, 149.876],
    ];
    let image = Image::from_fn(6, 5, |x, y| L8::new(input[y][x])).unwrap();
    let kernel = gaussian_kernel(5, 1.2).unwrap();
    let out: Image<LF32> =
        correlate_separable(image.view(), &kernel, BorderMode::Reflect101).unwrap();
    let want = Image::from_fn(6, 5, |x, y| LF32::new(expected[y][x])).unwrap();
    assert_images_eq!(out, want, tolerance = 1e-3);
}

proptest! {
    #[test]
    fn a_uniform_image_is_unchanged(level: u8, n in 0usize..6, sigma in 0.2f64..6.0) {
        let image = Image::filled(9, 7, L8::new(level)).unwrap();
        let out = gaussian_blur(image.view(), 2 * n + 1, sigma, BorderMode::Reflect).unwrap();
        assert_images_eq!(out, image);
    }

    #[test]
    fn the_result_stays_between_the_extremes(image in small_image::<L8>(), sigma in 0.2f64..4.0) {
        let range = |image: &Image<L8>| {
            let values = image.pixels().map(|p| p.luma());
            (values.clone().min().unwrap(), values.max().unwrap())
        };
        let out = gaussian_blur(image.view(), 5, sigma, BorderMode::Replicate).unwrap();
        let ((low, high), (out_low, out_high)) = (range(&image), range(&out));
        prop_assert!(low <= out_low && out_high <= high);
    }
}
