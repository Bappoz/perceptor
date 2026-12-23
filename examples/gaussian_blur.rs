//! Suavização gaussiana: como função pura e como plugin do pipeline.
//!
//! ```text
//! cargo run --example gaussian_blur
//! ```

use perceptor::core::BorderMode;
use perceptor::imgproc::blur::gaussian_blur;
use perceptor::pipeline::testing::TestPipeline;
use perceptor::prelude::*;

/// Fundo em 100 com um pixel de ruído a cada 7.
fn speckled() -> Result<Image<L8>> {
    Image::from_fn(21, 21, |x, y| {
        L8::new(if (x + 3 * y) % 7 == 0 { 200 } else { 100 })
    })
}

/// Diferença entre o pixel mais claro e o mais escuro.
fn spread(image: &Image<L8>) -> u8 {
    let values = || image.pixels().map(|p| p.luma());
    values().max().unwrap_or(0) - values().min().unwrap_or(0)
}

fn main() -> Result<()> {
    let image = speckled()?;

    // Função pura: lado 5, desvio padrão 1,2 pixel.
    let smooth = gaussian_blur(image.view(), 5, 1.2, BorderMode::Reflect101)?;
    println!("antes: {}, depois: {}", spread(&image), spread(&smooth));
    assert!(spread(&smooth) < spread(&image) / 4);

    // Plugin: suaviza todo frame em `Stage::PreProcess`, com o kernel 3×3
    // clássico; `GaussianBlurPlugin::new(5, 1.2)?` escolhe outro.
    let mut pipeline = TestPipeline::with_plugin(GaussianBlurPlugin::default());
    let frame = pipeline.spawn(image);
    pipeline.tick()?;
    println!("no pipeline: {}", spread(pipeline.image::<L8>(frame)));
    Ok(())
}
