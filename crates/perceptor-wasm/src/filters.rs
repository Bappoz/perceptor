//! Os filtros da demo: `Rgba8` na entrada e na saída, como um `<canvas>`.
//!
//! O alfa da entrada é descartado e a saída é sempre opaca.

use perceptor_core::{BorderMode, Hsv8, Image, ImageView, Result, Rgba8, L8};
use perceptor_imgproc::adaptive::{self, AdaptiveMethod};
use perceptor_imgproc::blur;
use perceptor_imgproc::canny;
use perceptor_imgproc::channels::{add_alpha, drop_alpha};
use perceptor_imgproc::clahe;
use perceptor_imgproc::grayscale::convert_to_gray;
use perceptor_imgproc::hsv::rgb_to_hsv;
use perceptor_imgproc::range::in_range;
use perceptor_imgproc::sobel::apply_sobel;

/// Níveis de matiz em [`Hsv8`]: graus divididos por 2.
const HUE_LEVELS: u16 = 180;
/// Abaixo deste valor a cor é quase preta e o matiz não significa nada.
const MIN_VALUE: u8 = 40;

fn gray(input: ImageView<'_, Rgba8>) -> Result<Image<L8>> {
    convert_to_gray(drop_alpha(input)?.view())
}

fn opaque(image: &Image<L8>) -> Result<Image<Rgba8>> {
    Image::from_fn(image.width(), image.height(), |x, y| {
        let level = image.row(y)[x].luma();
        Rgba8::new(level, level, level, 255)
    })
}

/// Menor lado ímpar que cobre três desvios padrão para cada lado.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // `sigma` pequeno e positivo
fn side_for(sigma: f64) -> usize {
    2 * (3.0 * sigma.clamp(0.0, 50.0)).ceil() as usize + 1
}

/// Escala de cinza BT.601.
///
/// # Errors
/// Falha de alocação.
pub fn grayscale(input: ImageView<'_, Rgba8>) -> Result<Image<Rgba8>> {
    opaque(&gray(input)?)
}

/// Suavização gaussiana em cor.
///
/// # Errors
/// `sigma` não positivo, ou falha de alocação.
pub fn gaussian_blur(input: ImageView<'_, Rgba8>, sigma: f64) -> Result<Image<Rgba8>> {
    let rgb = drop_alpha(input)?;
    let smooth = blur::gaussian_blur(rgb.view(), side_for(sigma), sigma, BorderMode::Reflect101)?;
    add_alpha(smooth.view(), 255)
}

/// Magnitude do Sobel 3×3.
///
/// # Errors
/// Falha de alocação.
pub fn sobel(input: ImageView<'_, Rgba8>) -> Result<Image<Rgba8>> {
    opaque(&apply_sobel(gray(input)?.view())?)
}

/// Bordas de Canny depois de uma suavização de desvio `sigma`.
///
/// # Errors
/// `sigma` ou limiares inválidos, ou falha de alocação.
pub fn canny(input: ImageView<'_, Rgba8>, sigma: f64, low: f32, high: f32) -> Result<Image<Rgba8>> {
    let gray = gray(input)?;
    let smooth = blur::gaussian_blur(gray.view(), side_for(sigma), sigma, BorderMode::Reflect101)?;
    opaque(&canny::canny(smooth.view(), low, high)?)
}

/// Limiarização pela média gaussiana da vizinhança.
///
/// # Errors
/// `block` par ou menor que 3, ou falha de alocação.
pub fn adaptive_threshold(
    input: ImageView<'_, Rgba8>,
    block: usize,
    offset: i32,
) -> Result<Image<Rgba8>> {
    let gray = gray(input)?;
    opaque(&adaptive::adaptive_threshold(
        gray.view(),
        255,
        AdaptiveMethod::Gaussian,
        block,
        offset,
    )?)
}

/// Contraste local (CLAHE) sobre a escala de cinza.
///
/// # Errors
/// `clip_limit` não positivo, mais blocos que pixels, ou falha de alocação.
pub fn clahe(input: ImageView<'_, Rgba8>, clip_limit: f64, tiles: usize) -> Result<Image<Rgba8>> {
    let gray = gray(input)?;
    opaque(&clahe::clahe(gray.view(), clip_limit, (tiles, tiles))?)
}

/// Mantém a cor dos pixels com matiz perto de `hue` (graus) e deixa o resto em
/// cinza. `tolerance` é a meia largura da faixa, em graus.
///
/// # Errors
/// Falha de alocação.
pub fn color_pop(
    input: ImageView<'_, Rgba8>,
    hue: u16,
    tolerance: u8,
    min_saturation: u8,
) -> Result<Image<Rgba8>> {
    let rgb = drop_alpha(input)?;
    let gray = convert_to_gray(rgb.view())?;
    // O matiz de 8 bits conta de 2 em 2 graus, em um círculo de 180 níveis.
    let half = u16::from(tolerance) / 2;
    let center = hue % 360 / 2;
    let (lower, upper) = if 2 * half >= HUE_LEVELS - 1 {
        (0, HUE_LEVELS - 1)
    } else {
        // `lower > upper` é a faixa que atravessa o vermelho.
        (
            (center + HUE_LEVELS - half) % HUE_LEVELS,
            (center + half) % HUE_LEVELS,
        )
    };
    let level = |hue| u8::try_from(hue).unwrap_or(u8::MAX);
    let mask = in_range(
        rgb_to_hsv(rgb.view())?.view(),
        Hsv8::new(level(lower), min_saturation, MIN_VALUE),
        Hsv8::new(level(upper), 255, 255),
    )?;
    Image::from_fn(rgb.width(), rgb.height(), |x, y| {
        if mask.row(y)[x].luma() == 255 {
            let color = rgb.row(y)[x];
            Rgba8::new(color.r(), color.g(), color.b(), 255)
        } else {
            let level = gray.row(y)[x].luma();
            Rgba8::new(level, level, level, 255)
        }
    })
}
