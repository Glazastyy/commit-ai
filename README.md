# commit-ai

Pequeno programa em Rust que sugere o assunto de um commit a partir do diff preparado no Git. A inferência roda localmente por meio do [llamafile da Mozilla AI](https://github.com/mozilla-ai/llamafile).

## Requisitos

- Rust e Cargo para compilar.
- Git e `curl` (para consultar releases no GitHub).
- Um executável llamafile com modelo integrado. O [guia oficial](https://github.com/mozilla-ai/llamafile/blob/main/docs/quickstart.md) oferece o Qwen3.5 0.8B como opção pequena e pronta para uso. O arquivo do modelo é baixado separadamente e não faz parte deste repositório.

O modelo de exemplo da Mozilla tem aproximadamente 1,77 GB. Para baixá-lo:

```sh
curl -L -o Qwen3.5-0.8B-Q8_0.llamafile https://huggingface.co/mozilla-ai/llamafile_0.10/resolve/main/Qwen3.5-0.8B-Q8_0.llamafile
chmod +x Qwen3.5-0.8B-Q8_0.llamafile
```

## Instalação

```sh
cargo install --path .
cd /caminho/para/seu-repositorio
commit-ai setup
```

O setup pergunta pelo caminho do modelo, idioma dos commits (`pt-BR`, `en` etc.) e repositório `OWNER/REPO` para consultar releases. O padrão é `Glazastyy/commit-ai`, que corresponde ao remoto deste projeto. Também instala `prepare-commit-msg` no diretório de hooks ativo. Se esse hook já existir, a instalação falha sem sobrescrevê-lo. Para instalar em vários repositórios, execute `setup` em cada um. A configuração fica em `~/.config/commit-ai/config` (ou em `$XDG_CONFIG_HOME/commit-ai/config`), compartilhada entre eles. Mantenha o binário e o modelo nos caminhos usados durante a instalação.

O setup também aceita opções para uso sem perguntas:

```sh
commit-ai setup --llamafile /caminho/para/modelo.llamafile --language pt-BR --github-repo usuario/commit-ai
```

## Uso

```sh
git add arquivo.txt
git commit
```

O hook preenche apenas mensagens vazias de commits comuns. Mensagens passadas com `-m`, templates preenchidos, merges, squashes e amends permanecem como estão. Você pode revisar e editar a sugestão no editor do Git antes de confirmar o commit. Em caso de falha do modelo, o hook informa o erro e deixa a mensagem para preenchimento manual.

Para apenas visualizar uma sugestão, sem instalar o hook:

```sh
commit-ai generate
```

Para alterar as preferências depois:

```sh
commit-ai config show
commit-ai config set language pt-BR
commit-ai config set model /caminho/para/outro-modelo.llamafile
commit-ai config set github-repo usuario/commit-ai
commit-ai update check
```

`update check` consulta o release estável mais recente no GitHub e informa se existe uma versão mais nova. Ele não substitui o executável automaticamente. O repositório configurado deve publicar releases com tags como `v0.2.0`. Sem release publicado, o comando informa o erro.

O diff enviado ao modelo fica limitado a 48 KiB, a saída a 8 KiB, e a inferência a 120 segundos. Essas restrições impedem que um commit fique preso indefinidamente ou consuma memória sem limite. Nenhum diff é enviado para um serviço remoto pelo programa.

## Verificações

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```
