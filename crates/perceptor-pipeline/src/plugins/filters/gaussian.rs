//! Suavização gaussiana no pré-processamento, para reduzir ruído.
//!
//! # Comportamento ECS
//! O [`GaussianBlurPlugin`] registra [`gaussian_blur_system`] em
//! `Stage::PreProcess`. Cada frame em `Rgb8` ou `L8` tem os pixels trocados
//! pela versão suavizada, no mesmo formato, e recebe [`GaussianTag`]. Frames em
//! outros formatos são ignorados.

use bevy_ecs::prelude::*;
use perceptor_core::{BorderMode, BufferPool, Image, Pixel, Result, Rgb8, L8, LF32};
use perceptor_imgproc::blur::{binomial_kernel, gaussian_kernel};
use perceptor_imgproc::separable::{correlate_separable_with, scratch_dimensions, SeparableKernel};
use tracing::trace;

use crate::errors::PipelineErrors;
use crate::frame::Frame;
use crate::{pipeline::PipelineBuilder, plugin::Plugin, schedule::Stage};

/// Componente marcador: o frame já foi suavizado.
#[derive(Component, Debug, Default)]
pub struct GaussianTag;

/// Kernel do blur e buffers reaproveitados entre frames.
#[derive(Resource)]
pub struct GaussianBlur {
    kernel: SeparableKernel,
    pool: BufferPool,
}

/// Plugin que suaviza cada frame em [`Stage::PreProcess`], antes dos demais
/// filtros.
///
/// `Default` usa o kernel 3×3 `1/16 · [[1,2,1],[2,4,2],[1,2,1]]`. As bordas são
/// espelhadas ([`BorderMode::Reflect101`]).
#[derive(Debug, Clone)]
pub struct GaussianBlurPlugin {
    kernel: SeparableKernel,
}

impl GaussianBlurPlugin {
    /// Blur `side × side` com o desvio padrão `sigma`, em pixels.
    ///
    /// # Errors
    /// Os de [`gaussian_kernel`]: `side` par ou zero, `sigma` não positivo.
    pub fn new(side: usize, sigma: f64) -> Result<Self> {
        Ok(Self {
            kernel: gaussian_kernel(side, sigma)?,
        })
    }
}

impl Default for GaussianBlurPlugin {
    fn default() -> Self {
        Self {
            kernel: binomial_kernel(3).expect("3 é um lado válido"),
        }
    }
}

impl Plugin for GaussianBlurPlugin {
    fn name(&self) -> &'static str {
        "GaussianBlurPlugin"
    }

    fn build(&self, builder: &mut PipelineBuilder) {
        builder.world_mut().insert_resource(GaussianBlur {
            kernel: self.kernel.clone(),
            pool: BufferPool::unbounded(),
        });
        builder.add_system(Stage::PreProcess, gaussian_blur_system);
    }
}

impl GaussianBlur {
    fn apply<P: Pixel<Subpixel = u8>>(&self, image: &Image<P>) -> Result<Image<P>> {
        let (width, height) = scratch_dimensions(image.view());
        let mut scratch = self.pool.acquire::<LF32>(width, height)?;
        correlate_separable_with(
            image.view(),
            &self.kernel,
            BorderMode::Reflect101,
            scratch.view_mut(),
        )
    }
}

/// Sistema ECS: suaviza frames `Rgb8` e `L8` ainda sem [`GaussianTag`].
///
/// Exige o recurso [`GaussianBlur`], inserido pelo [`GaussianBlurPlugin`].
/// Falhas do kernel são reportadas em [`PipelineErrors`] como erro do frame.
pub fn gaussian_blur_system(
    mut query: Query<(Entity, &mut Frame), Without<GaussianTag>>,
    blur: Res<GaussianBlur>,
    mut commands: Commands,
    mut errors: ResMut<PipelineErrors>,
) {
    for (entity, mut frame) in &mut query {
        let smooth = if let Ok(rgb) = frame.as_image::<Rgb8>() {
            blur.apply(rgb).map(Into::into)
        } else if let Ok(gray) = frame.as_image::<L8>() {
            blur.apply(gray).map(Into::into)
        } else {
            continue;
        };
        trace!(entity = ?entity, index = frame.meta.index, "gaussian_blur_system");
        match smooth {
            Ok(data) => {
                frame.data = data;
                commands.entity(entity).insert(GaussianTag);
            }
            Err(e) => errors.report_frame("gaussian_blur_system", entity, e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::filters::sobel::SobelMap;
    use crate::plugins::filters::FiltersPlugin;
    use crate::testing::TestPipeline;
    use perceptor_testkit::patterns::noise;

    fn variance(image: &Image<L8>) -> f64 {
        let values: Vec<f64> = image.pixels().map(|p| f64::from(p.luma())).collect();
        let count = f64::from(u32::try_from(values.len()).unwrap());
        let mean = values.iter().sum::<f64>() / count;
        values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / count
    }

    #[test]
    fn a_uniform_frame_is_unchanged_and_tagged() {
        let mut test = TestPipeline::with_plugin(GaussianBlurPlugin::default());
        let image = Image::filled(5, 4, Rgb8::new(10, 130, 250)).unwrap();
        let frame = test.spawn(image.clone());

        test.tick().unwrap();

        test.assert_has::<GaussianTag>(frame);
        assert_eq!(test.image::<Rgb8>(frame).as_pixels(), image.as_pixels());
    }

    #[test]
    fn noise_variance_drops_as_the_weights_predict() {
        let mut test = TestPipeline::with_plugin(GaussianBlurPlugin::default());
        let noisy = noise::<L8>(128, 128, 5);
        let frame = test.spawn(noisy.clone());

        test.tick().unwrap();

        // Ruído independente: a variância cai pela soma dos quadrados dos
        // pesos, (6/16)² ≈ 0,14.
        let ratio = variance(test.image::<L8>(frame)) / variance(&noisy);
        assert!((0.12..0.16).contains(&ratio), "{ratio}");
    }

    #[test]
    fn a_tagged_frame_is_blurred_only_once() {
        let mut test = TestPipeline::with_plugin(GaussianBlurPlugin::default());
        let frame = test.spawn(noise::<L8>(16, 16, 1));
        test.tick().unwrap();
        let once = test.image::<L8>(frame).clone();
        test.tick().unwrap();
        assert_eq!(test.image::<L8>(frame).as_pixels(), once.as_pixels());
    }

    #[test]
    fn other_formats_are_ignored() {
        let mut test = TestPipeline::with_plugin(GaussianBlurPlugin::default());
        let frame = test.spawn(Image::<LF32>::new(2, 2).unwrap());
        test.tick().unwrap();
        test.assert_lacks::<GaussianTag>(frame);
        assert!(test.errors().is_empty());
    }

    #[test]
    fn invalid_parameters_are_errors() {
        assert!(GaussianBlurPlugin::new(4, 1.0).is_err());
        assert!(GaussianBlurPlugin::new(3, 0.0).is_err());
        assert!(GaussianBlurPlugin::new(5, 1.4).is_ok());
    }

    /// Média da magnitude do Sobel longe do degrau central: só ruído.
    fn edge_noise(blur: bool) -> f64 {
        let grain = noise::<L8>(64, 64, 9);
        let image = Image::from_fn(64, 64, |x, y| {
            let base = if x < 32 { 60 } else { 180 };
            let level = base + grain[(x, y)].luma() / 8;
            Rgb8::new(level, level, level)
        })
        .unwrap();

        let mut builder = crate::Pipeline::builder();
        if blur {
            builder = builder.add_plugin(GaussianBlurPlugin::default());
        }
        builder = builder.add_plugin(FiltersPlugin::all());
        let mut test = TestPipeline::from_builder(builder);
        let frame = test.spawn(image);
        test.tick().unwrap();

        let map = &test.component::<SobelMap>(frame).unwrap().magnitude;
        assert!(map[(32, 32)].luma() > 200, "o degrau continua visível");
        let flat = (2..62).flat_map(|y| (4..28).map(move |x| (x, y)));
        let sum: f64 = flat.map(|at| f64::from(map[at].luma())).sum();
        sum / f64::from(60 * 24)
    }

    #[test]
    fn blur_then_grayscale_then_sobel_gives_cleaner_edges() {
        let (raw, smooth) = (edge_noise(false), edge_noise(true));
        assert!(smooth < raw * 0.6, "{smooth} contra {raw}");
    }
}
