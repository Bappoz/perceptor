---
title: Performance
---

# Performance

Esta página registra as medições feitas a cada mudança de performance, com o método abaixo. O grosso do trabalho de otimização é do milestone M6.

## Método

1. Benchmark com `criterion` antes de qualquer mudança.
2. Perfil para localizar o gargalo.
3. Mudança isolada, mantendo a versão escalar como referência.
4. Teste de propriedade comparando a versão otimizada com a referência.
5. Benchmark depois, registrado no PR.

## Medições

Os números valem para a máquina em que foram tirados — salvo indicação, Intel Core i7-1255U (12 threads), Linux, `rustc` 1.99, `criterion` 0.8 — e servem para comparar antes e depois, não como valor absoluto. Para reproduzir:

```bash
just bench -p perceptor-imgproc --bench grayscale
```

### Escala de cinza

`convert_to_gray` (BT.601) sobre ruído uniforme `Rgb8`, tempo mediano por imagem ([#47](https://github.com/Bappoz/perceptor/issues/47)):

| Imagem | `f32` truncado, uma tarefa por linha (antes) | Q15, faixas de linhas (depois) | Ganho | Referência `f64` escalar |
|---|---|---|---|---|
| 64×64 | 46,3 µs | 3,4 µs | 13,5× | 12,5 µs |
| 640×480 | 293 µs | 163 µs | 1,8× | 993 µs |
| 1920×1080 | 1,32 ms | 0,79 ms | 1,7× | 6,69 ms |

O que os números mostram:

- Em 64×64 o ganho vem quase todo de **não** paralelizar: a versão anterior despachava 64 tarefas rayon para 4 096 pixels e ficava mais lenta que a referência escalar.
- Nas imagens grandes o ganho da aritmética inteira é menor do que a diferença para a referência sugere, porque as duas versões já usavam todos os núcleos; a comparação justa é antes × depois.
- Faixas de 8 mil e de 32 mil pixels ficaram dentro do ruído uma da outra; com 128 mil, a de 640×480 caiu para ~260 µs (poucas tarefas para repartir).

### Filtro separável

`correlate_separable` com pesos de caixa sobre ruído uniforme `L8` de 640×480, saída `L8`, tempo mediano por imagem ([#60](https://github.com/Bappoz/perceptor/issues/60)). Medido em um Intel Core Ultra X7 358H (16 threads), Linux, `rustc` 1.100:

| Kernel | `correlate2d` (referência, uma thread) | Duas passadas, uma thread | Duas passadas, 16 threads |
|---|---|---|---|
| 3×3 | 2,40 ms | 1,01 ms | 0,45 ms |
| 5×5 | 5,36 ms | 1,07 ms | 0,50 ms |
| 9×9 | 14,6 ms | 1,30 ms | 0,50 ms |
| 15×15 | 37,4 ms | 1,48 ms | 0,58 ms |

A coluna de uma thread (`RAYON_NUM_THREADS=1`) é a que isola o ganho do algoritmo: 2,4× em 3×3 e 25× em 15×15. Parte dele vem de somar em `f32` em vez de `f64`.

```bash
just bench -p perceptor-imgproc --bench separable
```

### Canny

`canny` com limiares 40 e 90 sobre ruído suavizado (`σ` 1,5), em que 28% dos pixels são borda, o caso ruim da histerese. Tempo mediano por imagem ([#66](https://github.com/Bappoz/perceptor/issues/66)), na mesma máquina do filtro separável:

| Imagem | 1 thread | 16 threads | OpenCV 5.1.0, 1 thread | OpenCV 5.1.0, 16 threads |
|---|---|---|---|---|
| 640×480 | 7,5 ms | 3,5 ms | 2,9 ms | 0,5 ms |
| 1920×1080 | 46 ms | 29 ms | 20 ms | 3,6 ms |

O OpenCV é cerca de 2,5 vezes mais rápido em uma thread e de 6 a 8 vezes com 16. Ele usa SIMD e também paraleliza a histerese; a daqui roda em uma thread só. A medição do OpenCV é por Python, em outra amostra do mesmo tipo de ruído.

```bash
just bench -p perceptor-imgproc --bench canny
```

## O que será medido

| Medida | Issue |
|---|---|
| throughput de grayscale e Sobel | [#14](https://github.com/Bappoz/perceptor/issues/14) |
| ganho de cada kernel SIMD | milestone M6 |
| alocações por frame no caminho de streaming | milestone M6 |
| comparação com `imageproc` e OpenCV | milestone M6 |
