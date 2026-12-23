// Confere o módulo gerado pelo lado do JavaScript: nomes exportados, tamanho
// da saída e erro como exceção. Uso: node smoke.mjs <pasta do módulo>
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';

const folder = resolve(process.argv[2]);
const wasm = await import(pathToFileURL(`${folder}/perceptor_wasm.js`));
wasm.initSync({module: readFileSync(`${folder}/perceptor_wasm_bg.wasm`)});

// Metade esquerda preta, metade direita branca.
const [width, height] = [32, 16];
const input = new Uint8Array(width * height * 4).fill(255);
for (let i = 0; i < input.length; i += 4) {
  if ((i / 4) % width < width / 2) {
    input.fill(0, i, i + 3);
  }
}

const calls = {
  grayscale: [],
  gaussianBlur: [2],
  sobel: [],
  canny: [1.4, 40, 110],
  adaptiveThreshold: [11, 5],
  clahe: [3, 4],
  colorPop: [22, 18, 90],
};
for (const [name, args] of Object.entries(calls)) {
  const output = wasm[name](input, width, height, ...args);
  assert.equal(output.length, input.length, name);
  assert.equal(output[3], 255, `${name}: saída opaca`);
}

const edges = wasm.canny(input, width, height, 1.4, 40, 110);
const row = Array.from({length: width}, (_, x) => edges[(8 * width + x) * 4]);
assert.equal(row.filter((v) => v === 255).length, 1, 'uma borda de um pixel');

assert.throws(() => wasm.canny(input, width, height, 1.4, 110, 40), /low/);
assert.throws(() => wasm.grayscale(input, width + 1, height), Error);
console.log(`${Object.keys(calls).length} filtros conferidos`);
