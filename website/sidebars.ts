import type {SidebarsConfig} from '@docusaurus/plugin-content-docs';

const sidebars: SidebarsConfig = {
  docs: [
    'intro',
    {
      type: 'category',
      label: 'Primeiros passos',
      collapsed: false,
      items: ['primeiros-passos/instalacao', 'primeiros-passos/primeiro-pipeline'],
    },
    {
      type: 'category',
      label: 'Conceitos',
      collapsed: false,
      items: [
        'conceitos/arquitetura',
        'conceitos/modelo-de-imagem',
        'conceitos/pipeline-e-stages',
        'conceitos/plugins',
      ],
    },
    {
      type: 'category',
      label: 'Guias',
      items: ['guias/escrevendo-um-plugin', 'guias/kernels-como-sistemas', 'guias/cor-e-canais', 'guias/faixa-de-cor', 'guias/limiarizacao', 'guias/lut-e-gamma', 'guias/histograma', 'guias/profundidade-e-normalizacao', 'guias/aritmetica', 'guias/convolucao', 'guias/filtro-separavel', 'guias/suavizacao-gaussiana', 'guias/canny', 'guias/webassembly', 'guias/metricas', 'guias/condicoes-de-parada', 'guias/testes', 'guias/fuzzing'],
    },
    {
      type: 'category',
      label: 'Referência',
      link: {type: 'doc', id: 'referencia/index'},
      items: ['referencia/perceptor-core', 'referencia/perceptor-imgproc', 'referencia/perceptor-pipeline'],
    },
    'performance/index',
    {
      type: 'category',
      label: 'Projeto',
      items: ['projeto/roadmap', 'projeto/changelog'],
    },
  ],
};

export default sidebars;
