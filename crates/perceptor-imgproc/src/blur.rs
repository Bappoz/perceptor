//! Suavização gaussiana.
//!
//! O kernel gaussiano `G(i) ∝ exp(−i² / 2σ²)` é separável, então o blur usa as
//! duas passadas de [`separable`](crate::separable). Há duas formas de montar
//! o kernel:
//!
//! - [`gaussian_kernel`]: amostra a curva para um `σ` dado, como o
//!   `getGaussianKernel` do `OpenCV` com `sigma > 0`;
//! - [`binomial_kernel`]: uma linha do triângulo de Pascal, a aproximação
//!   clássica com pesos exatos em binário. Com lado 3 é o conhecido
//!   `[1, 2, 1] / 4`, cujo produto externo é `1/16 · [[1,2,1],[2,4,2],[1,2,1]]`.
//!
//! Os pesos somam 1, então regiões uniformes ficam como estão.

use perceptor_core::{BorderMode, Error, Image, ImageView, Pixel, Result};

use crate::convert::Sample;
use crate::separable::{correlate_separable, SeparableKernel};

/// Maior lado de [`binomial_kernel`]: até aqui os pesos cabem exatos em `f32`.
const MAX_BINOMIAL_SIDE: usize = 25;

fn check_side(side: usize) -> Result<()> {
    if side.is_multiple_of(2) {
        return Err(Error::InvalidParameter {
            name: "side",
            reason: "o lado do kernel precisa ser ímpar",
        });
    }
    Ok(())
}

/// Kernel gaussiano `side × side` de desvio padrão `sigma`, em pixels.
///
/// Para a cauda cortada ser desprezível, use `side ≥ 6 · sigma + 1`.
///
/// ```
/// use perceptor_imgproc::blur::gaussian_kernel;
///
/// let kernel = gaussian_kernel(5, 1.0)?;
/// assert!((kernel.row()[2] - 0.402_62).abs() < 1e-5);
/// # Ok::<(), perceptor_core::Error>(())
/// ```
///
/// # Errors
/// [`Error::InvalidParameter`] se `side` for par ou zero, ou se `sigma` não
/// for positivo e finito.
pub fn gaussian_kernel(side: usize, sigma: f64) -> Result<SeparableKernel> {
    check_side(side)?;
    if !(sigma.is_finite() && sigma > 0.0) {
        return Err(Error::InvalidParameter {
            name: "sigma",
            reason: "precisa ser positivo e finito",
        });
    }
    // Lados de kernel são pequenos: a conversão para `f64` é exata.
    #[allow(clippy::cast_precision_loss)]
    let curve: Vec<f64> = (0..side)
        .map(|i| (i as f64 - (side / 2) as f64) / sigma)
        .map(|t| (-0.5 * t * t).exp())
        .collect();
    let total: f64 = curve.iter().sum();
    #[allow(clippy::cast_possible_truncation)] // `f64` → `f32`, com arredondamento
    let weights: Vec<f32> = curve.iter().map(|g| (g / total) as f32).collect();
    SeparableKernel::new(weights.clone(), weights)
}

/// Kernel binomial `side × side`: coeficientes de `(a + b)^(side − 1)`
/// divididos por `2^(side − 1)`. Aproxima uma gaussiana de
/// `σ = √(side − 1) / 2`.
///
/// ```
/// use perceptor_imgproc::blur::binomial_kernel;
///
/// assert_eq!(binomial_kernel(3)?.row(), [0.25, 0.5, 0.25]);
/// # Ok::<(), perceptor_core::Error>(())
/// ```
///
/// # Errors
/// [`Error::InvalidParameter`] se `side` for par, zero ou maior que 25.
pub fn binomial_kernel(side: usize) -> Result<SeparableKernel> {
    check_side(side)?;
    if side > MAX_BINOMIAL_SIDE {
        return Err(Error::InvalidParameter {
            name: "side",
            reason: "o kernel binomial vai até o lado 25",
        });
    }
    let mut weights = vec![1.0f32];
    for _ in 1..side {
        // Uma linha de Pascal a partir da anterior, já dividida por 2.
        let mut next = vec![0.0; weights.len() + 1];
        for (i, weight) in weights.iter().enumerate() {
            next[i] += weight / 2.0;
            next[i + 1] += weight / 2.0;
        }
        weights = next;
    }
    SeparableKernel::new(weights.clone(), weights)
}

/// Suaviza com uma gaussiana `side × side` de desvio padrão `sigma`, no mesmo
/// formato da entrada.
///
/// Para outro formato de saída, um kernel [binomial](binomial_kernel) ou um
/// buffer reaproveitado, chame [`correlate_separable`] ou
/// [`correlate_separable_with`](crate::separable::correlate_separable_with).
///
/// ```
/// use perceptor_core::{BorderMode, Image, Rgb8};
/// use perceptor_imgproc::blur::gaussian_blur;
///
/// let image = Image::filled(8, 8, Rgb8::new(10, 20, 30))?;
/// let smooth = gaussian_blur(image.view(), 5, 1.2, BorderMode::Reflect101)?;
/// assert_eq!(smooth.as_pixels(), image.as_pixels());
/// # Ok::<(), perceptor_core::Error>(())
/// ```
///
/// # Errors
/// Os de [`gaussian_kernel`], e [`Error::Allocation`] se a saída ou o buffer
/// intermediário não puderem ser alocados.
pub fn gaussian_blur<P>(
    input: ImageView<'_, P>,
    side: usize,
    sigma: f64,
    border: BorderMode<P>,
) -> Result<Image<P>>
where
    P: Pixel,
    P::Subpixel: Sample,
{
    correlate_separable(input, &gaussian_kernel(side, sigma)?, border)
}
