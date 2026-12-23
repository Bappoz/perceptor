# Perceptor

[![CI](https://github.com/Bappoz/perceptor/actions/workflows/ci.yml/badge.svg)](https://github.com/Bappoz/perceptor/actions/workflows/ci.yml)
[![Docs](https://github.com/Bappoz/perceptor/actions/workflows/docs.yml/badge.svg)](https://bappoz.github.io/perceptor/)

Computer vision in Rust: pure, optimizable kernels orchestrated by an ECS pipeline.

**[Try the filters in your browser](https://bappoz.github.io/perceptor/demo)**, on your own images or webcam. Everything runs locally, in WebAssembly.

- **Pure kernels** — every algorithm is a function over image buffers, with no ECS, I/O or global state, so it can be tested, benchmarked and optimized in isolation.
- **ECS pipeline** — frames are entities, transformations are systems, intermediate results are components. Built on `bevy_ecs`.
- **Memory safety first** — `unsafe` is confined to isolated modules; `perceptor-core` forbids it.

> Status: early development (0.1). The API changes between pull requests.

## Quick start

```toml
[dependencies]
perceptor = { git = "https://github.com/Bappoz/perceptor" }
anyhow = "1"
```

```rust
use perceptor::pipeline::plugins::{filters::FiltersPlugin, io::IoPlugin};
use perceptor::prelude::*;

fn main() -> anyhow::Result<()> {
    let mut pipeline = Pipeline::builder()
        .add_plugin(IoPlugin {
            input_path: "input.png".into(),
            output_path: "output.png".into(),
            ..Default::default()
        })
        .add_plugin(FiltersPlugin {
            enable_grayscale: true,
            enable_sobel: false,
        })
        .build()?;

    pipeline.run()?;
    Ok(())
}
```

Runnable versions live in [`examples/`](examples):

```bash
cargo run --example grayscale -- input.png output.png
cargo run --example custom_plugin
```

## What works today

| Area | Available |
|---|---|
| Pipeline | `Pipeline`, `PipelineBuilder`, six ordered stages, `Plugin` trait |
| I/O | read one image from disk, write PNG/JPEG (`read_frame`, `write_frame`, `IoPlugin`) |
| Color | BT.601/BT.709 grayscale, RGB ↔ BGR ↔ RGBA, RGB ↔ HSV/HSL (8-bit and f32), YUV (I420, NV12, YUYV) → RGB, alpha, channel split/merge |
| Point ops | global threshold (5 types), Otsu, adaptive threshold (mean, Gaussian), LUT (gamma, gain/offset, invert; 8 and 16 bit), per-channel histogram with mask, equalization, CLAHE, depth conversion (`u8`/`u16`/`f32`) and normalization (min-max, mean/std), color-range mask (`in_range`, hue wrap), saturated arithmetic and bitwise logic with mask (`add`, `sub`, `absdiff`, `add_weighted`, `bitwise_*`) |
| Filters | generic 2D correlation/convolution with any odd kernel and `BorderMode` (scalar reference), separable two-pass filter with a reusable scratch buffer, Gaussian blur (`GaussianBlurPlugin`), 3×3 Sobel magnitude, Canny edge detector (matches OpenCV) |
| WebAssembly | the kernels in the browser through `perceptor-wasm`; [live demo](https://bappoz.github.io/perceptor/demo) with your own images or webcam |
| Errors | typed `perceptor_core::Error` across kernels and I/O |

Everything else — own image type, SIMD, camera capture, ML inference, GPU — is planned as one issue per increment in the [roadmap](ROADMAP.md).

## Workspace

| Crate | Role |
|---|---|
| `perceptor` | facade re-exporting the layers and the prelude |
| `perceptor-core` | fundamental types (`Error`, `Pixel` formats, `Image<P>`, zero-copy views) |
| `perceptor-imgproc` | image processing kernels as pure functions |
| `perceptor-pipeline` | ECS pipeline, stages, plugins and systems |

## Development

Requires Rust 1.95+ and [`just`](https://github.com/casey/just).

```bash
just ci          # fmt-check, clippy -D warnings, tests, rustdoc, release build
just docs-dev    # documentation site (requires pnpm)
```

Documentation (Portuguese): <https://bappoz.github.io/perceptor/> · sources in [`website/`](website).
Contribution workflow: [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT.
