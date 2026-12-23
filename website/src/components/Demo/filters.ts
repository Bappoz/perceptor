/** Um parâmetro ajustável, na ordem em que a função do módulo o recebe. */
export type Param = {
  label: string;
  min: number;
  max: number;
  step: number;
  initial: number;
  unit?: string;
  kind?: 'hue';
};

export type Filter = {
  /** Nome da função exportada por `perceptor-wasm`. */
  id: string;
  label: string;
  text: string;
  guide: string;
  params: Param[];
};

export const filters: Filter[] = [
  {
    id: 'canny',
    label: 'Bordas',
    text: 'Canny: linhas de um pixel onde a imagem muda de repente.',
    guide: '/docs/guias/canny',
    params: [
      {label: 'Suavização', min: 0.6, max: 4, step: 0.1, initial: 1.4, unit: 'px'},
      {label: 'Limiar baixo', min: 0, max: 200, step: 5, initial: 40},
      {label: 'Limiar alto', min: 0, max: 400, step: 5, initial: 110},
    ],
  },
  {
    id: 'colorPop',
    label: 'Uma cor só',
    text: 'Mantém os pixels de um matiz e passa o resto para cinza.',
    guide: '/docs/guias/faixa-de-cor',
    params: [
      {label: 'Matiz', min: 0, max: 359, step: 1, initial: 6, unit: '°', kind: 'hue'},
      {label: 'Tolerância', min: 4, max: 90, step: 2, initial: 8, unit: '°'},
      {label: 'Saturação mínima', min: 0, max: 255, step: 5, initial: 170},
    ],
  },
  {
    id: 'adaptiveThreshold',
    label: 'Texto na sombra',
    text: 'Limiar adaptativo: preto ou branco conforme o brilho da vizinhança.',
    guide: '/docs/guias/limiarizacao',
    params: [
      {label: 'Vizinhança', min: 3, max: 61, step: 2, initial: 21, unit: 'px'},
      {label: 'Margem', min: 0, max: 30, step: 1, initial: 9},
    ],
  },
  {
    id: 'clahe',
    label: 'Contraste local',
    text: 'CLAHE: puxa os detalhes de cada região sem estourar as outras.',
    guide: '/docs/guias/histograma',
    params: [
      {label: 'Intensidade', min: 1, max: 10, step: 0.5, initial: 3},
      {label: 'Blocos por lado', min: 1, max: 16, step: 1, initial: 8},
    ],
  },
  {
    id: 'gaussianBlur',
    label: 'Desfoque',
    text: 'Suavização gaussiana, em duas passadas de uma dimensão.',
    guide: '/docs/guias/suavizacao-gaussiana',
    params: [{label: 'Desvio padrão', min: 0.4, max: 12, step: 0.2, initial: 3, unit: 'px'}],
  },
  {
    id: 'sobel',
    label: 'Gradiente',
    text: 'Sobel: quanto mais claro, mais a imagem muda naquele ponto.',
    guide: '/docs/guias/filtro-separavel',
    params: [],
  },
  {
    id: 'grayscale',
    label: 'Cinza',
    text: 'Luminância BT.601, em ponto fixo.',
    guide: '/docs/guias/cor-e-canais',
    params: [],
  },
];

export const samples = [
  {id: 'cafe', label: 'Café'},
  {id: 'gata', label: 'Gata'},
  {id: 'pagina', label: 'Página'},
] as const;
