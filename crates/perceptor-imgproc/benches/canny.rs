//! Detector de Canny por tamanho de imagem.
//!
//! ```text
//! just bench -p perceptor-imgproc --bench canny
//! ```

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use perceptor_core::{BorderMode, L8};
use perceptor_imgproc::blur::gaussian_blur;
use perceptor_imgproc::canny::canny;
use perceptor_testkit::patterns::noise;

const SIZES: [(usize, usize); 2] = [(640, 480), (1920, 1080)];

fn canny_edges(c: &mut Criterion) {
    let mut group = c.benchmark_group("canny");
    group.sample_size(30);
    for (width, height) in SIZES {
        // Ruído suavizado: muitas bordas curtas, o caso ruim da histerese.
        let grain = noise::<L8>(width, height, 7);
        let image = gaussian_blur(grain.view(), 7, 1.5, BorderMode::Reflect101).unwrap();
        group.throughput(Throughput::Elements((width * height) as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(format!("{width}x{height}")),
            &image,
            |b, image| b.iter(|| canny(black_box(image.view()), 40.0, 90.0)),
        );
    }
    group.finish();
}

criterion_group!(benches, canny_edges);
criterion_main!(benches);
