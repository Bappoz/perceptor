# Fonte canônica dos comandos do projeto. `just --list` mostra as receitas.

set shell := ["bash", "-euo", "pipefail", "-c"]

# Lista as receitas disponíveis
default:
    @just --list

# Formata todo o workspace
fmt:
    cargo fmt --all

# Verifica formatação sem alterar arquivos
fmt-check:
    cargo fmt --all -- --check

# Clippy pedantic com warnings tratados como erro
lint:
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo clippy -p perceptor-core --all-targets --no-default-features -- -D warnings
    cargo clippy -p perceptor-pipeline --all-targets --no-default-features -- -D warnings

# Testes unitários, de integração e doctests
test *args:
    cargo test --workspace {{ args }}
    cargo test -q -p perceptor-core --no-default-features {{ args }}
    cargo test -q -p perceptor-core --all-features {{ args }}
    cargo test -q -p perceptor-pipeline --no-default-features {{ args }}
    cargo test -q -p perceptor-pipeline --features ctrlc {{ args }}

# Rustdoc com links quebrados e docs faltantes tratados como erro
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps

# Build de release do workspace
build:
    cargo build --workspace --release

# Testes sob Miri (requer `rustup +nightly component add miri`)
miri *args:
    # Stacked Borrows (modelo padrão, mais estrito) sobre o core sem rayon.
    cargo +nightly miri test -p perceptor-core --no-default-features {{ args }}
    # Com rayon, Tree Borrows: o crossbeam-epoch (dependência do rayon) viola
    # Stacked Borrows internamente, fora do código deste repositório. O pool
    # global do rayon nunca é encerrado, daí o `ignore-leaks`.
    MIRIFLAGS="-Zmiri-tree-borrows -Zmiri-ignore-leaks" cargo +nightly miri test -p perceptor-core {{ args }}

# Fuzzing (requer cargo-fuzz e nightly): `just fuzz image_ctor 60`; alvos em fuzz/fuzz_targets/
fuzz target seconds="60":
    cd fuzz && cargo +nightly fuzz run {{target}} -- -max_total_time={{seconds}}

# Testes de core e imgproc dentro do WebAssembly (requer wasmtime e o alvo wasm32-wasip1)
wasm-test *args:
    CARGO_TARGET_WASM32_WASIP1_RUNNER="wasmtime run --dir={{justfile_directory()}}" \
        cargo test --release --target wasm32-wasip1 -p perceptor-core -p perceptor-imgproc --tests {{ args }}

# Módulo WebAssembly da demo em website/static/wasm (requer wasm-bindgen-cli 0.2.130 e node)
wasm-build:
    RUSTFLAGS="-C target-feature=+simd128" cargo build --release --target wasm32-unknown-unknown -p perceptor-wasm
    wasm-bindgen --target web --out-dir website/static/wasm target/wasm32-unknown-unknown/release/perceptor_wasm.wasm
    node crates/perceptor-wasm/tests/smoke.mjs website/static/wasm

# Benchmarks criterion
bench *args:
    cargo bench --workspace {{ args }}

# Cobertura de testes (requer cargo-llvm-cov); `just cov --html` gera relatório navegável
cov *args:
    cargo llvm-cov --workspace {{ args }}

# Licenças, advisories e fontes das dependências (requer cargo-deny)
deny:
    cargo deny check

# Gates na ordem: format → lint → test → doc → build
ci: fmt-check lint test doc build

# Instala as dependências do site de documentação
docs-install:
    pnpm --dir website install --frozen-lockfile

# Site de documentação em modo de desenvolvimento
docs-dev:
    pnpm --dir website start

# Build de produção do site (falha em link quebrado) + typecheck
docs-build:
    pnpm --dir website typecheck
    pnpm --dir website build
