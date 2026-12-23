// Roda os filtros fora da thread da página. O módulo é gerado por `just wasm-build`.
import init, * as perceptor from '../wasm/perceptor_wasm.js';

const ready = init().then(
  () => self.postMessage({type: 'ready'}),
  (error) => self.postMessage({type: 'failed', message: String(error?.message ?? error)}),
);

self.onmessage = async ({data: job}) => {
  await ready;
  const {id, filter, args, width, height, buffer} = job;
  try {
    const start = performance.now();
    const pixels = perceptor[filter](new Uint8Array(buffer), width, height, ...args);
    const elapsed = performance.now() - start;
    self.postMessage({type: 'done', id, width, height, elapsed, buffer: pixels.buffer}, [pixels.buffer]);
  } catch (error) {
    self.postMessage({type: 'error', id, message: String(error?.message ?? error)});
  }
};
