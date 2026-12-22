//! Filtro separável contra a correlação 2D de referência, por tamanho de kernel.
//!
//! ```text
//! just bench -p perceptor-imgproc --bench separable
//! ```

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use perceptor_core::{BorderMode, Image, L8};
use perceptor_imgproc::convolve::correlate2d;
use perceptor_imgproc::separable::{correlate_separable, SeparableKernel};
use perceptor_testkit::patterns::noise;

const SIZE: (usize, usize) = (640, 480);
const SIDES: [u8; 4] = [3, 5, 9, 15];

fn separable(c: &mut Criterion) {
    let image = noise::<L8>(SIZE.0, SIZE.1, 7);
    let mut group = c.benchmark_group("separable");
    group.sample_size(20);
    group.throughput(Throughput::Elements((SIZE.0 * SIZE.1) as u64));
    for side in SIDES {
        let weights = vec![1.0 / f32::from(side); usize::from(side)];
        let kernel = SeparableKernel::new(weights.clone(), weights).unwrap();
        let full = kernel.to_kernel().unwrap();
        group.bench_with_input(BenchmarkId::new("two_passes", side), &image, |b, image| {
            b.iter(|| -> Image<L8> {
                correlate_separable(black_box(image.view()), &kernel, BorderMode::Reflect101)
                    .unwrap()
            });
        });
        group.bench_with_input(BenchmarkId::new("correlate2d", side), &image, |b, image| {
            b.iter(|| -> Image<L8> {
                correlate2d(black_box(image.view()), &full, BorderMode::Reflect101).unwrap()
            });
        });
    }
    group.finish();
}

criterion_group!(benches, separable);
criterion_main!(benches);
