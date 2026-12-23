//! Kernels do perceptor no navegador, por `wasm-bindgen`.
//!
//! Cada função recebe os bytes RGBA de um `ImageData`, com a largura e a
//! altura, e devolve os bytes RGBA do resultado, nas mesmas dimensões:
//!
//! ```js
//! import init, {canny} from './perceptor_wasm.js';
//! await init();
//! const {data, width, height} = context.getImageData(0, 0, w, h);
//! const edges = canny(data, width, height, 1.4, 40, 100);
//! ```
//!
//! Um parâmetro inválido vira uma exceção `Error` com a mensagem do Rust. A
//! lógica está em [`filters`], que não depende do JavaScript.
//!
//! O alvo `wasm32-unknown-unknown` não tem threads: tudo roda na que chamou.
//! Em uma página, chame de um *web worker* para não travar a interface.

pub mod filters;

use perceptor_core::{Image, ImageView, Result, Rgba8};
use wasm_bindgen::prelude::*;

fn run(
    rgba: &[u8],
    width: usize,
    height: usize,
    filter: impl FnOnce(ImageView<'_, Rgba8>) -> Result<Image<Rgba8>>,
) -> std::result::Result<Vec<u8>, JsError> {
    let input = Image::<Rgba8>::from_subpixels(width, height, rgba)?;
    Ok(filter(input.view())?.as_bytes().to_vec())
}

/// Escala de cinza BT.601.
///
/// # Errors
/// Quantidade de bytes diferente de `width · height · 4`.
#[wasm_bindgen]
pub fn grayscale(
    rgba: &[u8],
    width: usize,
    height: usize,
) -> std::result::Result<Vec<u8>, JsError> {
    run(rgba, width, height, filters::grayscale)
}

/// Suavização gaussiana com desvio padrão `sigma`, em pixels.
///
/// # Errors
/// Dimensões erradas ou `sigma` não positivo.
#[wasm_bindgen(js_name = gaussianBlur)]
pub fn gaussian_blur(
    rgba: &[u8],
    width: usize,
    height: usize,
    sigma: f64,
) -> std::result::Result<Vec<u8>, JsError> {
    run(rgba, width, height, |v| filters::gaussian_blur(v, sigma))
}

/// Magnitude do gradiente (Sobel 3×3).
///
/// # Errors
/// Dimensões erradas.
#[wasm_bindgen]
pub fn sobel(rgba: &[u8], width: usize, height: usize) -> std::result::Result<Vec<u8>, JsError> {
    run(rgba, width, height, filters::sobel)
}

/// Bordas de Canny, com suavização de desvio `sigma` antes.
///
/// # Errors
/// Dimensões erradas, `sigma` não positivo ou `low > high`.
#[wasm_bindgen]
pub fn canny(
    rgba: &[u8],
    width: usize,
    height: usize,
    sigma: f64,
    low: f32,
    high: f32,
) -> std::result::Result<Vec<u8>, JsError> {
    run(rgba, width, height, |v| filters::canny(v, sigma, low, high))
}

/// Preto e branco pelo brilho da vizinhança `block × block`.
///
/// # Errors
/// Dimensões erradas, ou `block` par ou menor que 3.
#[wasm_bindgen(js_name = adaptiveThreshold)]
pub fn adaptive_threshold(
    rgba: &[u8],
    width: usize,
    height: usize,
    block: usize,
    offset: i32,
) -> std::result::Result<Vec<u8>, JsError> {
    run(rgba, width, height, |v| {
        filters::adaptive_threshold(v, block, offset)
    })
}

/// Contraste local (CLAHE) em uma grade `tiles × tiles`.
///
/// # Errors
/// Dimensões erradas, `clip_limit` não positivo ou mais blocos que pixels.
#[wasm_bindgen]
pub fn clahe(
    rgba: &[u8],
    width: usize,
    height: usize,
    clip_limit: f64,
    tiles: usize,
) -> std::result::Result<Vec<u8>, JsError> {
    run(rgba, width, height, |v| {
        filters::clahe(v, clip_limit, tiles)
    })
}

/// Mantém só uma cor: matiz `hue` em graus, com `tolerance` para cada lado.
///
/// # Errors
/// Dimensões erradas.
#[wasm_bindgen(js_name = colorPop)]
pub fn color_pop(
    rgba: &[u8],
    width: usize,
    height: usize,
    hue: u16,
    tolerance: u8,
    min_saturation: u8,
) -> std::result::Result<Vec<u8>, JsError> {
    run(rgba, width, height, |v| {
        filters::color_pop(v, hue, tolerance, min_saturation)
    })
}
