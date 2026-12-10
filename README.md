# EduCalc

Aplicativo desktop para lançar notas e frequência e calcular médias, recuperação e
situação final (aprovado / recuperação / reprovado) por disciplina e período.

![Diário de classe](docs/screenshot.png)

## Stack

| Camada | Tecnologia |
|---|---|
| Janela / executável | [Tauri 2](https://tauri.app) (instalador de ~5–10 MB, usa o WebView do sistema) |
| Interface | React 19 + TypeScript + Tailwind CSS 4 + Vite |
| Regras e cálculo | Rust, crate `edu-core` (sem UI nem banco, 100% testado em unidade) |
| Dados | SQLite local (`rusqlite`, embutido no executável) |

### Por que assim

- **O cálculo fica isolado em `crates/edu-core`.** É a parte que não pode errar,
  então tem testes próprios e não depende de tela nem de banco. Se um dia o
  produto virar web, esse crate compila para WASM ou roda num servidor.
- **As regras são configuração, não código.** Nota máxima, média de aprovação,
  frequência mínima, arredondamento e política de recuperação são editáveis na
  tela *Regras de avaliação*. Quando o cliente definir as regras dele, a maior
  parte vai se resolver ajustando valores.
- **Os tipos TypeScript são gerados do Rust** (`ts-rs`), então a interface
  não sai de sincronia com o backend.

## Estrutura

```
crates/edu-core/      Regras e cálculo (Rust puro)
  src/rules.rs        GradingRules: escala, média, frequência, arredondamento, recuperação
  src/grading.rs      evaluate(): média ponderada, frequência e situação
  src/model.rs        Tipos trocados com a interface (Subject, Gradebook, ...)
src-tauri/            App desktop
  src/db.rs           SQLite: migrações, consultas e validação
  src/commands.rs     Comandos expostos à interface (invoke)
src/                  Interface React
  bindings/           Tipos gerados do Rust (não edite à mão)
  lib/api.ts          Chamadas tipadas aos comandos
  components/         Telas e componentes
```

## Rodando

Pré-requisitos: [Node 22+](https://nodejs.org), [Rust](https://rustup.rs) e as
[dependências de sistema do Tauri](https://tauri.app/start/prerequisites/)
(no Windows: Microsoft C++ Build Tools e WebView2, que já vem no Windows 10/11).

```bash
npm install
```

```bash
npm run tauri dev
```

Abre o app com recarga automática da interface.

### Comandos úteis

| Comando | O que faz |
|---|---|
| `npm run tauri dev` | Roda o app em modo desenvolvimento |
| `npm run tauri build` | Gera o instalador para o seu sistema em `target/release/bundle/` |
| `cargo test --workspace` | Testes do cálculo e do banco (também regenera `src/bindings`) |
| `npm run bindings` | Regenera só os tipos TypeScript depois de mudar uma struct em Rust |
| `npm run typecheck` | Checagem de tipos do frontend |

O banco fica na pasta de dados do usuário (`%APPDATA%\app.educalc.desktop\educalc.db`
no Windows, `~/.local/share/app.educalc.desktop/` no Linux,
`~/Library/Application Support/app.educalc.desktop/` no macOS).

## Gerando os instaladores

Compilar para Windows a partir do Linux/macOS não é prático, então quem gera os
instaladores é o GitHub Actions (`.github/workflows/release.yml`), em máquinas
Windows, macOS e Linux:

```bash
git tag v0.1.0 && git push origin v0.1.0
```

Isso cria um rascunho de release com `.msi`/`.exe`, `.dmg`, `.deb` e `.AppImage`.
Também dá para disparar manualmente na aba *Actions*.

> A versão aparece em três lugares: `Cargo.toml`, `package.json` e
> `src-tauri/tauri.conf.json`. Mantenha os três iguais.
>
> Sem assinatura de código, o Windows mostra o aviso do SmartScreen na
> instalação. Para distribuir a clientes, vale comprar um certificado.

O ícone sai de `app-icon.svg`. Para regerar: `npx tauri icon app-icon.svg -o src-tauri/icons`.

## Regras de cálculo (padrão)

1. **Faltas acima do limite** (carga horária × (1 − frequência mínima)) → *Reprovado (faltas)*.
   Vale mesmo com notas pendentes, porque a carga horária cadastrada é a prevista.
2. **Alguma nota não lançada** → *Em andamento* (mostra a média parcial em cinza).
3. **Média ponderada ≥ média de aprovação** → *Aprovado*.
4. Abaixo disso, com recuperação habilitada:
   - média < mínimo para recuperação → *Reprovado*;
   - senão *Recuperação* até a nota ser lançada; então a média final
     (`(média + rec) ÷ 2` ou `rec substitui se maior`) decide.

A média é arredondada (configurável) **antes** de ser comparada com os limites.

Padrões: notas de 0 a 10, média 6, frequência 75%, recuperação a partir de 4
com aprovação a partir de 5, uma casa decimal.

## Em aberto (depende do cliente)

- Quem usa: um professor, uma escola, o aluno? (define se continua desktop ou vira web)
- Regras reais de média, recuperação e arredondamento da instituição
- Divisão por bimestre/trimestre com média anual
- Regras diferentes por disciplina (hoje as regras são globais)
- Exportar boletim/diário (PDF, Excel) e importar alunos de planilha
- Backup dos dados
