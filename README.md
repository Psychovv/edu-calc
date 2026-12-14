# EduCalc

Aplicativo desktop para acompanhar notas, frequência e situação dos alunos por
turma. Importa o boletim (PDF) e o mapão (Excel) exportados da SED-SP e mostra,
aluno por aluno, as matérias no vermelho, a frequência e o que precisa ser
conferido antes do relatório final. Também dá para lançar notas à mão.

![Diário de classe](docs/screenshot.png)

## Stack

| Camada | Tecnologia |
|---|---|
| Janela / executável | [Tauri 2](https://tauri.app) (instalador de ~5–10 MB, usa o WebView do sistema) |
| Interface | React 19 + TypeScript + Tailwind CSS 4 + Vite |
| Regras e cálculo | Rust, crate `edu-core` (sem UI nem banco, 100% testado em unidade) |
| Importação SED | Rust, crate `edu-import` (`pdf-extract` para o boletim, `calamine` para o mapão) |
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
  src/summary.rs      Resumo do aluno: matérias no vermelho, em risco, frequência
  src/model.rs        Tipos trocados com a interface (Subject, ClassPanel, ...)
crates/edu-import/    Leitura dos arquivos da SED (sem banco)
  src/boletim.rs      Boletim Escolar do Aluno (PDF, um aluno por página)
  src/mapao.rs        Mapão de notas (xlsx)
  src/attendance.rs   Estima as aulas dadas a partir de faltas + % de frequência
src-tauri/            App desktop
  src/db.rs           SQLite: migrações, consultas e validação
  src/import.rs       Grava boletim/mapão no banco (reimportar atualiza, não duplica)
  src/panel.rs        Painel da turma e avisos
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
instaladores é o GitHub Actions (`.github/workflows/release.yml`), numa máquina
Windows:

```bash
git tag v0.1.0 && git push origin v0.1.0
```

Isso cria um rascunho de release com o instalador `.exe` e o `.msi`.
Também dá para disparar manualmente na aba *Actions*.

> A versão aparece em três lugares: `Cargo.toml`, `package.json` e
> `src-tauri/tauri.conf.json`. Mantenha os três iguais.
>
> Sem assinatura de código, o Windows mostra o aviso do SmartScreen na
> instalação. Para distribuir a clientes, vale comprar um certificado.

O ícone sai de `app-icon.svg`. Para regerar: `npx tauri icon app-icon.svg -o src-tauri/icons`.

## Importando da SED

Botão **Importar** na barra lateral, e selecione um ou mais arquivos:

- **Boletim Escolar do Aluno (PDF):** traz nota, faltas, % de frequência e
  compensações de cada bimestre. Cria a turma, as disciplinas, os 4 bimestres e
  os alunos (identificados pelo RA).
- **Mapão (xlsx):** traz as notas e faltas de um bimestre, as **aulas dadas** de
  cada disciplina, a **situação** (Ativo, Transferido, Remanejado...) e a
  **frequência anual oficial** do aluno.

Pode importar de novo quantas vezes quiser. Os dados são atualizados, sem
duplicar nada. Um "-" no arquivo nunca apaga uma nota já lançada. Se o mesmo
aluno aparece duas vezes no mapão (matrícula antiga e nova), vale a linha ativa.

**Frequência.** O boletim não informa quantas aulas foram dadas, então o app
estima o número a partir dos pares (faltas, %) dos alunos da turma. No painel,
esses valores aparecem com **≈**. Quando o mapão é importado, as aulas dadas
daquele bimestre e a frequência anual passam a ser os números oficiais.

Para o conselho de classe basta importar os 4 mapões da turma (1º ao 4º
bimestre), todos de uma vez e em qualquer ordem: situação, nº de chamada e
frequência anual vêm sempre do bimestre mais recente.

**Painel da turma.** Uma linha por aluno (pelo nº de chamada, com busca por nome ou nº) com o 5º conceito
de cada disciplina, a quantidade de matérias no vermelho, a frequência total e a
decisão do conselho. Notas abaixo de 5 em vermelho, a partir de 5 em azul.
Clique no aluno para abrir o boletim: M, F e AC de cada bimestre, soma (até 20
pontos), 5º conceito (soma ÷ 4), faltas e frequência por bimestre e os botões
**Promovido / Retido**. Dá para passar de aluno em aluno com ‹ › ou as setas do
teclado. Abaixo da tabela, **Desempenho por disciplina**: média da turma e
quantos alunos estão no vermelho em cada matéria.

Impressão (no Windows, "Microsoft Print to PDF" salva em PDF): *Imprimir / salvar
PDF* no boletim aberto; *Imprimir turma* para a tabela da turma e o desempenho
por disciplina; *Imprimir boletins* para todos os boletins, um por página. A caixa *Conferir antes do relatório final*
tem a opção de mostrar na lista os transferidos/remanejados (em cinza, fora dos
totais e do conselho) e lista matrículas duplicadas, alunos sem nenhuma nota
(entraram depois na turma), frequências estimadas, notas pendentes e alunos ainda
sem decisão do conselho.

> **Privacidade:** os arquivos da SED têm dados de menores (nome, RA, notas).
> Eles ficam só no banco local. Não faça commit deles nem de capturas de tela
> com nomes reais. Os testes usam apenas dados fictícios.

## Regras de cálculo (padrão)

Os padrões seguem o que a escola usa:

- notas de 0 a 10, uma casa decimal;
- **média anual = (1º + 2º + 3º + 4º bimestre) ÷ 4**;
- **vermelho = média anual abaixo de 5**;
- frequência mínima de **75% no total de aulas** do aluno (não por disciplina);
- sem recuperação.

Situação de cada disciplina:

1. **Alguma nota não lançada** → *Em andamento* (mostra a média parcial; abaixo
   de 5 conta como *em risco*).
2. **Média ≥ média de aprovação** → *Aprovado*, senão *Reprovado (nota)*.
3. Com recuperação habilitada nas regras, abaixo da média vai para
   *Recuperação* (ou *Reprovado* se ficar abaixo do mínimo), e a média final
   (`(média + rec) ÷ 2` ou `rec substitui se maior`) decide.
4. Com a frequência configurada **por disciplina**, faltas acima de
   carga horária × (1 − frequência mínima) dão *Reprovado (faltas)*.

A média é arredondada (configurável) **antes** de ser comparada com os limites.
Tudo isso é editável na tela *Regras de avaliação*.

## Em aberto (depende do cliente)

- Formato do relatório final / exportação (PDF, Excel?)
- Arredondamento da média igual ao da SED (hoje 4,75 vira 4,8, ou seja, vermelho)
- Uso do Conselho Final (CF) do boletim, que hoje só é lido
- Backup dos dados
