//! Detector de bordas de Canny em uma imagem sintética, desenhado no terminal.
//!
//! ```text
//! cargo run --example canny
//! ```

use perceptor::core::BorderMode;
use perceptor::imgproc::blur::gaussian_blur;
use perceptor::imgproc::canny::canny;
use perceptor::prelude::*;

fn main() -> Result<()> {
    // Um disco claro sobre fundo escuro, com um pouco de textura.
    let image = Image::from_fn(48, 20, |x, y| {
        let inside = x.abs_diff(24).pow(2) + (2 * y.abs_diff(10)).pow(2) < 256;
        let texture = u8::try_from((x * 5 + y * 3) % 8).unwrap_or(0);
        L8::new(if inside { 190 } else { 50 } + texture)
    })?;

    // O blur vem antes: sem ele, a textura também vira borda.
    let smooth = gaussian_blur(image.view(), 5, 1.0, BorderMode::Reflect101)?;
    let edges = canny(smooth.view(), 60.0, 150.0)?;

    for row in edges.rows() {
        let line: String = row
            .iter()
            .map(|p| if p.luma() == 255 { '#' } else { '.' })
            .collect();
        println!("{line}");
    }
    assert_eq!(edges[(24, 10)].luma(), 0, "o interior do disco é plano");
    Ok(())
}
