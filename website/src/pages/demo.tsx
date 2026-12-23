import type {ReactNode} from 'react';
import BrowserOnly from '@docusaurus/BrowserOnly';
import Link from '@docusaurus/Link';
import Heading from '@theme/Heading';
import Layout from '@theme/Layout';

import styles from './demo.module.css';

export default function DemoPage(): ReactNode {
  return (
    <Layout
      title="Demonstração"
      description="Os filtros do Perceptor rodando no navegador, em imagens suas ou na câmera.">
      <main className={`container ${styles.page}`}>
        <Heading as="h1">Teste os filtros no navegador</Heading>
        <p className={styles.lead}>
          O mesmo código Rust da biblioteca, compilado para WebAssembly. Arraste a divisão sobre a imagem para
          comparar.
        </p>
        <BrowserOnly fallback={<p>Carregando…</p>}>
          {() => {
            const Demo = require('@site/src/components/Demo').default;
            return <Demo />;
          }}
        </BrowserOnly>
        <p className={styles.credits}>
          Fotos em CC0: café, de Rachel Michetti, e gata, de Stefan van der Walt, do conjunto do{' '}
          <Link href="https://scikit-image.org/docs/stable/api/skimage.data.html">scikit-image</Link>. Para usar os
          filtros na sua página, veja <Link to="/docs/guias/webassembly">WebAssembly</Link>.
        </p>
      </main>
    </Layout>
  );
}
