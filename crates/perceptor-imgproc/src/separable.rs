//! Filtro linear **separável**: uma passada nas linhas e outra nas colunas.
//!
//! Um kernel `K` é separável quando é o produto externo de dois vetores,
//! `K(i, j) = coluna(j) · linha(i)`. Caixa, gaussiana e Sobel são assim. Nesse
//! caso a correlação 2D pode ser feita em duas passadas 1D:
//!
//! ```text
//! meio(x, y)  = Σ linha(i)  · entrada(x + i − cx, y)
//! saída(x, y) = Σ coluna(j) · meio(x, y + j − cy)
//! ```
//!
//! O custo por pixel cai de `largura · altura` do kernel para
//! `largura + altura`.
//!
//! # Precisão
//!
//! O resultado é o de [`correlate2d`](crate::convolve::correlate2d) com
//! [`SeparableKernel::to_kernel`], mas a conta é feita em `f32`, não em `f64`.
//! Com pesos inteiros pequenos sobre `u8` o resultado é idêntico; com pesos
//! quaisquer, uma saída de 8 bits pode ficar a um nível de distância.
//!
//! # Buffer intermediário
//!
//! A primeira passada grava `meio` em um buffer `f32`. [`correlate_separable`]
//! aloca esse buffer a cada chamada; [`correlate_separable_with`] recebe um de
//! fora, por exemplo de um [`BufferPool`](perceptor_core::BufferPool), com as
//! dimensões dadas por [`scratch_dimensions`].

use perceptor_core::{BorderMode, Error, Image, ImageView, ImageViewMut, Pixel, Result, LF32};

use crate::convert::{check_channels, Sample};
use crate::convolve::Kernel;
use crate::parallel::for_each_strip;

/// Kernel separável: pesos da linha (horizontal) e da coluna (vertical), de
/// tamanhos ímpares e ancorados no centro.
#[derive(Debug, Clone, PartialEq)]
pub struct SeparableKernel {
    row: Vec<f32>,
    column: Vec<f32>,
}

impl SeparableKernel {
    /// Cria o kernel `coluna · linha`.
    ///
    /// ```
    /// use perceptor_imgproc::separable::SeparableKernel;
    ///
    /// // Sobel horizontal: diferença nas linhas, suavização nas colunas.
    /// let sobel_x = SeparableKernel::new(vec![-1.0, 0.0, 1.0], vec![1.0, 2.0, 1.0])?;
    /// assert_eq!(sobel_x.to_kernel()?.weights()[3..6], [-2.0, 0.0, 2.0]);
    /// # Ok::<(), perceptor_core::Error>(())
    /// ```
    ///
    /// # Errors
    /// [`Error::InvalidParameter`] se um dos vetores tiver tamanho par ou zero
    /// ou algum peso não finito.
    pub fn new(row: Vec<f32>, column: Vec<f32>) -> Result<Self> {
        for (name, weights) in [("row", &row), ("column", &column)] {
            if weights.len().is_multiple_of(2) {
                return Err(Error::InvalidParameter {
                    name,
                    reason: "a quantidade de pesos precisa ser ímpar",
                });
            }
            if !weights.iter().all(|w| w.is_finite()) {
                return Err(Error::InvalidParameter {
                    name,
                    reason: "os pesos precisam ser finitos",
                });
            }
        }
        Ok(Self { row, column })
    }

    /// Pesos aplicados na horizontal.
    #[must_use]
    pub fn row(&self) -> &[f32] {
        &self.row
    }

    /// Pesos aplicados na vertical.
    #[must_use]
    pub fn column(&self) -> &[f32] {
        &self.column
    }

    /// O kernel 2D equivalente: o produto externo dos dois vetores.
    ///
    /// # Errors
    /// [`Error::InvalidParameter`] se um produto de pesos não couber em `f32`.
    pub fn to_kernel(&self) -> Result<Kernel> {
        let weights = self
            .column
            .iter()
            .flat_map(|c| self.row.iter().map(move |r| c * r))
            .collect();
        Kernel::new(self.row.len(), self.column.len(), weights)
    }
}

/// `(largura, altura)` do buffer que [`correlate_separable_with`] precisa: um
/// `f32` por canal de cada pixel da entrada.
#[must_use]
pub fn scratch_dimensions<P: Pixel>(input: ImageView<'_, P>) -> (usize, usize) {
    (input.width() * P::CHANNELS, input.height())
}

/// Correlação 2D com um kernel separável.
///
/// Mesma convenção de [`correlate2d`](crate::convolve::correlate2d): o kernel
/// não é girado, a saída inteira arredonda e satura, a saída `f32` guarda o
/// sinal. Imagens grandes são divididas em faixas entre as threads do rayon,
/// com resultado idêntico.
///
/// ```
/// use perceptor_core::{BorderMode, Image, L8};
/// use perceptor_imgproc::separable::{correlate_separable, SeparableKernel};
///
/// let blur = SeparableKernel::new(vec![0.25, 0.5, 0.25], vec![0.25, 0.5, 0.25])?;
/// let mut image = Image::<L8>::new(3, 3)?;
/// image[(1, 1)] = L8::new(160);
/// let out: Image<L8> = correlate_separable(image.view(), &blur, BorderMode::Reflect101)?;
/// assert_eq!(out[(1, 1)], L8::new(40));
/// # Ok::<(), perceptor_core::Error>(())
/// ```
///
/// # Errors
/// - [`Error::ChannelMismatch`] se a saída tiver outro número de canais.
/// - [`Error::Allocation`] se a saída ou o buffer não puderem ser alocados.
pub fn correlate_separable<P, Q>(
    input: ImageView<'_, P>,
    kernel: &SeparableKernel,
    border: BorderMode<P>,
) -> Result<Image<Q>>
where
    P: Pixel,
    Q: Pixel,
    P::Subpixel: Sample,
    Q::Subpixel: Sample,
{
    check_channels::<P, Q>()?;
    let (width, height) = scratch_dimensions(input);
    let mut scratch = Image::<LF32>::new(width, height)?;
    correlate_separable_with(input, kernel, border, scratch.view_mut())
}

/// Como [`correlate_separable`], com o buffer intermediário de quem chama.
///
/// O conteúdo anterior de `scratch` não importa.
///
/// # Errors
/// Os mesmos de [`correlate_separable`], e [`Error::ShapeMismatch`] se
/// `scratch` não tiver as dimensões de [`scratch_dimensions`].
pub fn correlate_separable_with<P, Q>(
    input: ImageView<'_, P>,
    kernel: &SeparableKernel,
    border: BorderMode<P>,
    mut scratch: ImageViewMut<'_, LF32>,
) -> Result<Image<Q>>
where
    P: Pixel,
    Q: Pixel,
    P::Subpixel: Sample,
    Q::Subpixel: Sample,
{
    check_channels::<P, Q>()?;
    let expected = scratch_dimensions(input);
    if scratch.dimensions() != expected {
        return Err(Error::ShapeMismatch {
            expected,
            actual: scratch.dimensions(),
        });
    }
    let mut output = Image::<Q>::new(input.width(), input.height())?;

    filter_rows(input, &kernel.row, border, &mut scratch);
    filter_columns(
        scratch.as_view(),
        &kernel.column,
        border,
        &kernel.row,
        &mut output,
    );
    Ok(output)
}

/// `acc[i] += weight · values[i]`.
fn accumulate(acc: &mut [f32], values: impl Iterator<Item = f32>, weight: f32) {
    for (sum, value) in acc.iter_mut().zip(values) {
        *sum += weight * value;
    }
}

fn filter_rows<P>(
    input: ImageView<'_, P>,
    weights: &[f32],
    border: BorderMode<P>,
    middle: &mut ImageViewMut<'_, LF32>,
) where
    P: Pixel,
    P::Subpixel: Sample,
{
    let pad = weights.len() / 2;
    for_each_strip(middle, |y0, mut strip| {
        let mut pixels = Vec::with_capacity(input.width() + 2 * pad);
        let mut samples: Vec<f32> = Vec::with_capacity((input.width() + 2 * pad) * P::CHANNELS);
        let mut acc = vec![0.0f32; input.width() * P::CHANNELS];
        for (y, out) in (y0..).zip(strip.rows_mut()) {
            // `y` cabe em `isize`: é limitado pelo tamanho de um buffer.
            let y = isize::try_from(y).unwrap_or(isize::MAX);
            input.padded_row(y, pad, border, &mut pixels);
            samples.clear();
            samples.extend(
                pixels
                    .iter()
                    .flat_map(|p| p.channels().iter().map(|v| v.to_f32())),
            );
            acc.fill(0.0);
            for (i, &weight) in weights.iter().enumerate() {
                accumulate(&mut acc, samples[i * P::CHANNELS..].iter().copied(), weight);
            }
            for (slot, &sum) in out.iter_mut().zip(&acc) {
                *slot = LF32::new(sum);
            }
        }
    });
}

fn filter_columns<P, Q>(
    middle: ImageView<'_, LF32>,
    weights: &[f32],
    border: BorderMode<P>,
    row_weights: &[f32],
    output: &mut Image<Q>,
) where
    P: Pixel,
    Q: Pixel,
    P::Subpixel: Sample,
    Q::Subpixel: Sample,
{
    let pad = isize::try_from(weights.len() / 2).unwrap_or(isize::MAX);
    // Com borda constante, uma linha de fora é constante também depois da
    // primeira passada: vale a constante vezes a soma dos pesos.
    let outside: Vec<f32> = match border {
        BorderMode::Constant(value) => {
            let total: f32 = row_weights.iter().sum();
            value
                .channels()
                .iter()
                .map(|v| v.to_f32() * total)
                .collect()
        }
        _ => Vec::new(),
    };

    for_each_strip(&mut output.view_mut(), |y0, mut strip| {
        let mut acc = vec![0.0f32; middle.width()];
        for (y, out) in (y0..).zip(strip.rows_mut()) {
            let y = isize::try_from(y).unwrap_or(isize::MAX);
            acc.fill(0.0);
            for (j, &weight) in (0isize..).zip(weights) {
                match border.map_index(y + j - pad, middle.height()) {
                    Some(row) => {
                        accumulate(&mut acc, middle.row(row).iter().map(|p| p.luma()), weight);
                    }
                    None => accumulate(&mut acc, outside.iter().copied().cycle(), weight),
                }
            }
            for (pixel, sums) in out.iter_mut().zip(acc.chunks_exact(Q::CHANNELS)) {
                for (slot, &sum) in pixel.channels_mut().iter_mut().zip(sums) {
                    *slot = Q::Subpixel::from_f32(sum);
                }
            }
        }
    });
}
