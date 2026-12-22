//! Filtro separável: duas passadas 1D no lugar de um kernel 2D.
//!
//! ```text
//! cargo run --example separable
//! ```

use perceptor::core::{BorderMode, BufferPool, Result};
use perceptor::imgproc::convolve::correlate2d;
use perceptor::imgproc::separable::{
    correlate_separable, correlate_separable_with, scratch_dimensions, SeparableKernel,
};
use perceptor::prelude::*;

fn main() -> Result<()> {
    let image = Image::from_fn(64, 48, |x, y| {
        L8::new(if (x / 8 + y / 8) % 2 == 0 { 40 } else { 220 })
    })?;

    // Sobel horizontal: diferença ao longo da linha, suavização na coluna.
    let sobel_x = SeparableKernel::new(vec![-1.0, 0.0, 1.0], vec![1.0, 2.0, 1.0])?;
    let dx: Image<LF32> = correlate_separable(image.view(), &sobel_x, BorderMode::Reflect101)?;

    // O mesmo filtro com o kernel 3×3 completo dá o mesmo resultado.
    let full = sobel_x.to_kernel()?;
    let reference: Image<LF32> = correlate2d(image.view(), &full, BorderMode::Reflect101)?;
    assert_eq!(dx.as_pixels(), reference.as_pixels());

    // Em uma sequência de frames, o buffer intermediário vem de um pool: só o
    // primeiro frame aloca.
    let pool = BufferPool::unbounded();
    let blur = SeparableKernel::new(vec![0.25, 0.5, 0.25], vec![0.25, 0.5, 0.25])?;
    let (width, height) = scratch_dimensions(image.view());
    let mut frame = image;
    for _ in 0..3 {
        let mut scratch = pool.acquire::<LF32>(width, height)?;
        frame = correlate_separable_with(
            frame.view(),
            &blur,
            BorderMode::Reflect101,
            scratch.view_mut(),
        )?;
    }

    println!("gradiente em (7, 4): {}", dx[(7, 4)].luma());
    println!("borda suavizada: {:?}", &frame.row(4)[5..11]);
    Ok(())
}
