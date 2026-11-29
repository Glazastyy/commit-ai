# commit-ai

Pequeno programa em Rust que sugere o assunto de um commit a partir do diff preparado no Git. A inferência roda localmente por meio do [llamafile da Mozilla AI](https://github.com/mozilla-ai/llamafile).

## Requisitos

- Rust e Cargo para compilar.
- Git.
- Um executável llamafile com modelo integrado. O [guia oficial](https://github.com/mozilla-ai/llamafile/blob/main/docs/quickstart.md) oferece o Qwen3.5 0.8B como opção pequena e pronta para uso. O arquivo do modelo é baixado separadamente e não faz parte deste repositório.

## Instalação

```sh
cargo build --release
chmod +x /caminho/para/modelo.llamafile
cd /caminho/para/seu-repositorio
/home/andre/codes/commit-ai/target/release/commit-ai install --llamafile /caminho/para/modelo.llamafile
```

O comando instala `prepare-commit-msg` no diretório de hooks ativo do repositório. Se esse hook já existir, a instalação falha sem sobrescrevê-lo. Para usar em vários repositórios, execute `install` em cada um. Mantenha o binário e o modelo nos caminhos usados durante a instalação.

## Uso

```sh
git add arquivo.txt
git commit
```

O hook preenche apenas mensagens vazias de commits comuns. Mensagens passadas com `-m`, templates preenchidos, merges, squashes e amends permanecem como estão. Você pode revisar e editar a sugestão no editor do Git antes de confirmar o commit. Em caso de falha do modelo, o hook informa o erro e deixa a mensagem para preenchimento manual.

Para apenas visualizar uma sugestão, sem instalar o hook:

```sh
/home/andre/codes/commit-ai/target/release/commit-ai generate --llamafile /caminho/para/modelo.llamafile
```

O diff enviado ao modelo fica limitado a 48 KiB, a saída a 8 KiB, e a inferência a 120 segundos. Essas restrições impedem que um commit fique preso indefinidamente ou consuma memória sem limite. Nenhum diff é enviado para um serviço remoto pelo programa.

## Verificações

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```
