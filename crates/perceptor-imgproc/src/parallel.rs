//! Divisão de uma imagem em faixas de linhas entre as threads do rayon.

use perceptor_core::{ImageViewMut, Pixel};
use rayon::prelude::*;

use crate::grayscale::PARALLEL_THRESHOLD;

/// Pixels por faixa no caminho paralelo: grande o bastante para o custo de
/// agendar a tarefa não aparecer, pequeno o bastante para repartir o trabalho.
const PIXELS_PER_STRIP: usize = 32 * 1024;

/// Chama `f(y0, faixa)` para faixas que cobrem a imagem, em paralelo se ela for
/// grande. `f` não pode depender da divisão: o resultado tem que ser o mesmo.
pub(crate) fn for_each_strip<P: Pixel>(
    output: &mut ImageViewMut<'_, P>,
    f: impl Fn(usize, ImageViewMut<'_, P>) + Sync,
) {
    let (width, height) = output.dimensions();
    if width * height < PARALLEL_THRESHOLD {
        f(0, output.reborrow());
        return;
    }
    output
        .par_strips_mut((PIXELS_PER_STRIP / width).max(1))
        .for_each(|(y0, strip)| f(y0, strip));
}
