import {type ChangeEvent, type CSSProperties, type ReactNode, useCallback, useEffect, useId, useRef, useState} from 'react';
import Link from '@docusaurus/Link';
import useBaseUrl from '@docusaurus/useBaseUrl';
import clsx from 'clsx';

import {type Filter, type Param, filters, samples} from './filters';
import styles from './styles.module.css';

/** Lado maior de uma imagem enviada: acima disto ela é reduzida. */
const MAX_SIDE = 1280;

type Source = {kind: 'sample'; id: string} | {kind: 'file'; name: string} | {kind: 'camera'};
type Status = {elapsed?: number; error?: string};

const initialArgs = () =>
  Object.fromEntries(filters.map(({id, params}) => [id, params.map(({initial}) => initial)]));

function Slider({param, value, onChange}: {param: Param; value: number; onChange: (value: number) => void}): ReactNode {
  const id = useId();
  const shown = value.toLocaleString('pt-BR');
  const text = param.unit === '°' ? `${shown}°` : [shown, param.unit].filter(Boolean).join(' ');
  return (
    <div className={styles.param}>
      <span>
        <label htmlFor={id}>{param.label}</label>
        <span aria-hidden="true">{text}</span>
      </span>
      <input
        id={id}
        type="range"
        className={clsx(param.kind === 'hue' && styles.hue)}
        min={param.min}
        max={param.max}
        step={param.step}
        value={value}
        aria-valuetext={text}
        onChange={(event) => onChange(event.target.valueAsNumber)}
      />
    </div>
  );
}

export default function Demo(): ReactNode {
  const base = useBaseUrl('/demo/');
  const [filter, setFilter] = useState<Filter>(filters[0]);
  const [args, setArgs] = useState(initialArgs);
  const [source, setSource] = useState<Source>({kind: 'sample', id: samples[0].id});
  const [size, setSize] = useState({width: 600, height: 400});
  const [split, setSplit] = useState(50);
  const [ready, setReady] = useState(false);
  const [status, setStatus] = useState<Status>({});

  const before = useRef<HTMLCanvasElement>(null);
  const after = useRef<HTMLCanvasElement>(null);
  const video = useRef<HTMLVideoElement>(null);
  const worker = useRef<Worker | null>(null);
  // Um trabalho por vez: enquanto o filtro roda, só o pedido mais novo espera.
  const running = useRef(false);
  const waiting = useRef(false);
  const request = useRef({filter: filters[0].id, args: [] as number[]});

  const process = useCallback(() => {
    const canvas = before.current;
    if (!canvas || !worker.current) {
      return;
    }
    if (running.current) {
      waiting.current = true;
      return;
    }
    const context = canvas.getContext('2d', {willReadFrequently: true});
    if (!context) {
      return;
    }
    running.current = true;
    const {width, height} = canvas;
    const {buffer} = context.getImageData(0, 0, width, height).data;
    worker.current.postMessage({id: 0, ...request.current, width, height, buffer}, [buffer]);
  }, []);

  /** Põe a imagem no quadro de entrada, no tamanho dela ou reduzida. */
  const draw = useCallback(
    (image: CanvasImageSource, width: number, height: number, mirrored = false) => {
      const canvas = before.current;
      if (!canvas || !width || !height) {
        return;
      }
      const scale = Math.min(1, MAX_SIDE / Math.max(width, height));
      const w = Math.max(1, Math.round(width * scale));
      const h = Math.max(1, Math.round(height * scale));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
        setSize({width: w, height: h});
      }
      const context = canvas.getContext('2d', {willReadFrequently: true});
      if (!context) {
        return;
      }
      context.setTransform(mirrored ? -1 : 1, 0, 0, 1, mirrored ? w : 0, 0);
      context.drawImage(image, 0, 0, w, h);
      context.setTransform(1, 0, 0, 1, 0, 0);
      process();
    },
    [process],
  );

  useEffect(() => {
    const current = new Worker(`${base}worker.js`, {type: 'module'});
    worker.current = current;
    current.onerror = () => setStatus({error: 'O módulo WebAssembly não carregou neste navegador.'});
    current.onmessage = ({data}) => {
      if (data.type === 'ready') {
        setReady(true);
        return;
      }
      if (data.type === 'failed') {
        setStatus({error: `O módulo WebAssembly não carregou: ${data.message}`});
        return;
      }
      running.current = false;
      if (data.type === 'error') {
        setStatus({error: data.message});
      } else if (after.current) {
        after.current.width = data.width;
        after.current.height = data.height;
        const pixels = new ImageData(new Uint8ClampedArray(data.buffer), data.width, data.height);
        after.current.getContext('2d')?.putImageData(pixels, 0, 0);
        setStatus({elapsed: data.elapsed});
      }
      if (waiting.current) {
        waiting.current = false;
        process();
      }
    };
    return () => {
      current.terminate();
      worker.current = null;
      running.current = false;
    };
  }, [base, process]);

  useEffect(() => {
    request.current = {filter: filter.id, args: args[filter.id]};
    process();
  }, [filter, args, process]);

  useEffect(() => {
    if (source.kind !== 'sample') {
      return undefined;
    }
    let cancelled = false;
    const image = new Image();
    image.onload = () => !cancelled && draw(image, image.naturalWidth, image.naturalHeight);
    image.src = `${base}${source.id}.webp`;
    return () => {
      cancelled = true;
    };
  }, [source, base, draw]);

  useEffect(() => {
    if (source.kind !== 'camera') {
      return undefined;
    }
    let cancelled = false;
    let frame = 0;
    let stream: MediaStream | undefined;
    const element = video.current;

    const tick = () => {
      // Com o filtro ocupado, o quadro é pulado em vez de entrar em fila.
      if (element && !running.current && element.readyState >= element.HAVE_CURRENT_DATA) {
        draw(element, element.videoWidth, element.videoHeight, true);
      }
      frame = requestAnimationFrame(tick);
    };
    const start = async () => {
      try {
        const media = await navigator.mediaDevices.getUserMedia({
          video: {width: {ideal: 640}, height: {ideal: 480}, facingMode: 'user'},
        });
        if (cancelled || !element) {
          media.getTracks().forEach((track) => track.stop());
          return;
        }
        stream = media;
        element.srcObject = media;
        await element.play();
        tick();
      } catch {
        if (!cancelled) {
          setSource({kind: 'sample', id: samples[0].id});
          setStatus({error: 'Sem acesso à câmera. Confira a permissão do navegador ou envie uma imagem.'});
        }
      }
    };
    void start();
    return () => {
      cancelled = true;
      cancelAnimationFrame(frame);
      stream?.getTracks().forEach((track) => track.stop());
      if (element) {
        element.srcObject = null;
      }
    };
  }, [source, draw]);

  const openFile = async (event: ChangeEvent<HTMLInputElement>) => {
    const input = event.target;
    const file = input.files?.[0];
    if (!file) {
      return;
    }
    try {
      const bitmap = await createImageBitmap(file);
      setSource({kind: 'file', name: file.name});
      draw(bitmap, bitmap.width, bitmap.height);
    } catch {
      setStatus({error: 'Este arquivo não abriu como imagem.'});
    }
    input.value = '';
  };

  const save = () =>
    after.current?.toBlob((blob) => {
      if (!blob) {
        return;
      }
      const link = document.createElement('a');
      link.href = URL.createObjectURL(blob);
      link.download = `perceptor-${filter.id}.png`;
      link.click();
      URL.revokeObjectURL(link.href);
    });

  const change = (index: number, value: number) =>
    setArgs((all) => {
      const next = [...all[filter.id]];
      next[index] = value;
      // No Canny o limiar baixo não pode passar do alto: um empurra o outro.
      if (filter.id === 'canny' && next[1] > next[2]) {
        next[index === 1 ? 2 : 1] = value;
      }
      return {...all, [filter.id]: next};
    });

  const stage = {'--split': `${split}%`, '--ratio': size.width / size.height} as CSSProperties;

  return (
    <div className={styles.demo}>
      <div className={styles.viewer}>
        <div className={styles.stage} style={stage}>
          <canvas ref={before} aria-hidden="true" />
          <canvas ref={after} className={styles.after} role="img" aria-label={`Resultado do filtro ${filter.label}`} />
          <video ref={video} muted playsInline hidden />
          <span className={styles.divider} aria-hidden="true" />
          <input
            type="range"
            className={styles.split}
            min={0}
            max={100}
            value={split}
            aria-label="Divisão entre a imagem original e o resultado"
            onChange={(event) => setSplit(event.target.valueAsNumber)}
          />
        </div>
        <div className={styles.status}>
          <p role={status.error ? 'alert' : undefined} className={clsx(status.error && styles.error)}>
            {status.error ??
              (ready && status.elapsed !== undefined
                ? `${status.elapsed.toLocaleString('pt-BR', {minimumFractionDigits: 1, maximumFractionDigits: 1})} ms por quadro de ${size.width}×${size.height}, em uma thread`
                : 'Carregando o módulo WebAssembly…')}
          </p>
          <button type="button" className={styles.save} onClick={save} disabled={status.elapsed === undefined}>
            Salvar PNG
          </button>
        </div>
      </div>

      <div className={styles.panel}>
        <fieldset>
          <legend>Imagem</legend>
          <div className={styles.choices}>
            {samples.map(({id, label}) => (
              <button
                key={id}
                type="button"
                aria-pressed={source.kind === 'sample' && source.id === id}
                onClick={() => setSource({kind: 'sample', id})}>
                {label}
              </button>
            ))}
            <label className={clsx(styles.file, source.kind === 'file' && styles.active)}>
              Enviar
              <input type="file" accept="image/*" onChange={openFile} />
            </label>
            <button
              type="button"
              aria-pressed={source.kind === 'camera'}
              onClick={() =>
                setSource(source.kind === 'camera' ? {kind: 'sample', id: samples[0].id} : {kind: 'camera'})
              }>
              {source.kind === 'camera' ? 'Parar câmera' : 'Câmera'}
            </button>
          </div>
          <p className={styles.note}>Tudo roda no seu navegador. Nenhuma imagem sai do seu aparelho.</p>
        </fieldset>

        <fieldset>
          <legend>Filtro</legend>
          <div className={styles.choices}>
            {filters.map((item) => (
              <button key={item.id} type="button" aria-pressed={item === filter} onClick={() => setFilter(item)}>
                {item.label}
              </button>
            ))}
          </div>
          <p className={styles.about}>
            {filter.text} <Link to={filter.guide}>Como funciona</Link>
          </p>
        </fieldset>

        {filter.params.length > 0 && (
          <fieldset>
            <legend>Ajustes</legend>
            {filter.params.map((param, index) => (
              <Slider
                key={`${filter.id}-${param.label}`}
                param={param}
                value={args[filter.id][index]}
                onChange={(value) => change(index, value)}
              />
            ))}
          </fieldset>
        )}
      </div>
    </div>
  );
}
