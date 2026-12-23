//! Detector de bordas de Canny: linhas de um pixel, com continuidade.
//!
//! # Etapas
//!
//! 1. **Gradiente**: Sobel 3×3 em X e Y, com borda replicada.
//! 2. **Supressão de não-máximos**: um pixel só fica se a magnitude dele for a
//!    maior entre os dois vizinhos na direção do gradiente, arredondada para
//!    0°, 45°, 90° ou 135°. É o que afina a borda para um pixel.
//! 3. **Histerese**: magnitude acima de `high` é borda; entre `low` e `high`,
//!    só se estiver ligada a uma borda por vizinhos (8 direções).
//!
//! O blur que costuma vir antes não está incluído: aplique
//! [`gaussian_blur`](crate::blur::gaussian_blur) na entrada.
//!
//! # Magnitude
//!
//! É a norma euclidiana `√(dx² + dy²)`, na escala do Sobel 3×3: um degrau de
//! `d` níveis dá `4·d`. Os limiares estão nessa escala, e a comparação é
//! estrita (`>`). Com a mesma entrada, o resultado é o do `Canny` do `OpenCV`
//! com `L2gradient = true`.
//!
//! # Paralelismo
//!
//! As etapas 1 e 2 dividem a imagem em faixas quando ela é grande. A histerese
//! roda em uma thread. O resultado não depende da divisão: o conjunto de
//! pixels alcançados é o mesmo em qualquer ordem de visita.

use perceptor_core::{BorderMode, Error, Image, ImageView, Result, L8, LF32};

use crate::parallel::for_each_strip;
use crate::separable::{correlate_separable, SeparableKernel};

/// Pixel de borda na saída.
const EDGE: L8 = L8::new(255);
/// Candidato: passou de `low` e é máximo local, ainda sem ligação com uma borda.
const WEAK: L8 = L8::new(1);
/// `tan(22,5°)`: separa a direção horizontal das diagonais.
const TAN_22_5: f32 = 0.414_213_57;
/// `tan(67,5°)`: separa as diagonais da vertical.
const TAN_67_5: f32 = 2.414_213_7;

/// Bordas de uma imagem em escala de cinza: `255` na borda, `0` fora dela.
///
/// ```
/// use perceptor_core::{Image, L8};
/// use perceptor_imgproc::canny::canny;
///
/// // Um degrau vertical vira uma linha de um pixel.
/// let image = Image::from_fn(6, 4, |x, _| L8::new(if x < 3 { 20 } else { 200 }))?;
/// let edges = canny(image.view(), 100.0, 300.0)?;
/// let row: Vec<u8> = edges.row(1).iter().map(|p| p.luma()).collect();
/// assert_eq!(row, [0, 0, 255, 0, 0, 0]);
/// # Ok::<(), perceptor_core::Error>(())
/// ```
///
/// # Errors
/// - [`Error::InvalidParameter`] se os limiares não forem finitos, `low` for
///   negativo ou `low > high`.
/// - [`Error::Allocation`] se a saída ou os buffers não puderem ser alocados.
pub fn canny(input: ImageView<'_, L8>, low: f32, high: f32) -> Result<Image<L8>> {
    check_thresholds(low, high)?;
    let (difference, smooth) = (vec![-1.0, 0.0, 1.0], vec![1.0, 2.0, 1.0]);
    let sobel_x = SeparableKernel::new(difference.clone(), smooth.clone())?;
    let sobel_y = SeparableKernel::new(smooth, difference)?;
    let dx: Image<LF32> = correlate_separable(input, &sobel_x, BorderMode::Replicate)?;
    let dy: Image<LF32> = correlate_separable(input, &sobel_y, BorderMode::Replicate)?;
    canny_from_gradients(dx.view(), dy.view(), low, high)
}

/// Como [`canny`], a partir de gradientes já calculados.
///
/// `dx` cresce para a direita e `dy` para baixo. Os limiares ficam na escala
/// desses gradientes.
///
/// # Errors
/// Os de [`canny`], e [`Error::ShapeMismatch`] se `dx` e `dy` tiverem
/// dimensões diferentes.
pub fn canny_from_gradients(
    dx: ImageView<'_, LF32>,
    dy: ImageView<'_, LF32>,
    low: f32,
    high: f32,
) -> Result<Image<L8>> {
    check_thresholds(low, high)?;
    if dx.dimensions() != dy.dimensions() {
        return Err(Error::ShapeMismatch {
            expected: dx.dimensions(),
            actual: dy.dimensions(),
        });
    }
    let magnitude = squared_magnitude(dx, dy)?;
    // As magnitudes estão ao quadrado, então os limiares também.
    let mut labels = local_maxima(dx, dy, magnitude.view(), low * low, high * high)?;
    link_weak_edges(&mut labels);
    without_frame(labels.view())
}

fn check_thresholds(low: f32, high: f32) -> Result<()> {
    if !(low.is_finite() && high.is_finite() && low >= 0.0) {
        return Err(Error::InvalidParameter {
            name: "low",
            reason: "os limiares precisam ser finitos e não negativos",
        });
    }
    if low > high {
        return Err(Error::InvalidParameter {
            name: "low",
            reason: "o limiar baixo não pode passar do alto",
        });
    }
    Ok(())
}

/// `dx² + dy²`, com uma moldura de zeros de um pixel.
///
/// Sem a raiz, o valor é exato para gradientes inteiros de `u8`. A moldura
/// dispensa conferir limites ao olhar os vizinhos.
fn squared_magnitude(dx: ImageView<'_, LF32>, dy: ImageView<'_, LF32>) -> Result<Image<LF32>> {
    let (width, height) = dx.dimensions();
    let mut output = Image::<LF32>::new(width + 2, height + 2)?;
    for_each_strip(&mut output.view_mut(), |y0, mut strip| {
        for (y, out) in (y0..).zip(strip.rows_mut()) {
            if y == 0 || y > height {
                continue;
            }
            let gradients = dx.row(y - 1).iter().zip(dy.row(y - 1));
            for (out, (gx, gy)) in out[1..=width].iter_mut().zip(gradients) {
                let (gx, gy) = (gx.luma(), gy.luma());
                *out = LF32::new(gx * gx + gy * gy);
            }
        }
    });
    Ok(output)
}

/// Marca com [`EDGE`] ou [`WEAK`] os máximos locais acima dos limiares. A
/// saída tem a mesma moldura de `magnitude`.
fn local_maxima(
    dx: ImageView<'_, LF32>,
    dy: ImageView<'_, LF32>,
    magnitude: ImageView<'_, LF32>,
    low: f32,
    high: f32,
) -> Result<Image<L8>> {
    let (width, height) = dx.dimensions();
    let mut output = Image::<L8>::new(width + 2, height + 2)?;
    for_each_strip(&mut output.view_mut(), |y0, mut strip| {
        for (y, out) in (y0..).zip(strip.rows_mut()) {
            if y == 0 || y > height {
                continue;
            }
            // Três colunas de cada linha, com o pixel no centro.
            let above = magnitude.row(y - 1).windows(3);
            let here = magnitude.row(y).windows(3);
            let below = magnitude.row(y + 1).windows(3);
            let gradients = dx.row(y - 1).iter().zip(dy.row(y - 1));
            let neighbors = above.zip(here).zip(below);

            for ((out, ((above, here), below)), (gx, gy)) in
                out[1..=width].iter_mut().zip(neighbors).zip(gradients)
            {
                let center = here[1].luma();
                if center <= low || center.is_nan() {
                    continue;
                }
                let (gx, gy) = (gx.luma(), gy.luma());
                // Em um platô de dois pixels, a assimetria `>` / `>=` escolhe
                // o primeiro; sem ela sairiam os dois ou nenhum.
                let is_maximum = if gy.abs() < gx.abs() * TAN_22_5 {
                    center > here[0].luma() && center >= here[2].luma()
                } else if gy.abs() > gx.abs() * TAN_67_5 {
                    center > above[1].luma() && center >= below[1].luma()
                } else if (gx < 0.0) == (gy < 0.0) {
                    center > above[0].luma() && center > below[2].luma()
                } else {
                    center > above[2].luma() && center > below[0].luma()
                };
                if is_maximum {
                    *out = if center > high { EDGE } else { WEAK };
                }
            }
        }
    });
    Ok(output)
}

/// Histerese: promove a [`EDGE`] os [`WEAK`] alcançáveis a partir de um.
///
/// A moldura nunca é `WEAK`, então a busca não sai da imagem.
fn link_weak_edges(labels: &mut Image<L8>) {
    let stride = labels.width();
    let labels = labels.as_pixels_mut();
    let mut pending: Vec<usize> = (0..labels.len()).filter(|&i| labels[i] == EDGE).collect();
    while let Some(center) = pending.pop() {
        let (above, below) = (center - stride, center + stride);
        for neighbor in [
            above - 1,
            above,
            above + 1,
            center - 1,
            center + 1,
            below - 1,
            below,
            below + 1,
        ] {
            if labels[neighbor] == WEAK {
                labels[neighbor] = EDGE;
                pending.push(neighbor);
            }
        }
    }
}

/// Tira a moldura e apaga os candidatos que não foram ligados.
fn without_frame(labels: ImageView<'_, L8>) -> Result<Image<L8>> {
    let mut output = Image::<L8>::new(labels.width() - 2, labels.height() - 2)?;
    for_each_strip(&mut output.view_mut(), |y0, mut strip| {
        for (y, out) in (y0..).zip(strip.rows_mut()) {
            for (out, &label) in out.iter_mut().zip(&labels.row(y + 1)[1..]) {
                *out = if label == EDGE { EDGE } else { L8::new(0) };
            }
        }
    });
    Ok(output)
}
