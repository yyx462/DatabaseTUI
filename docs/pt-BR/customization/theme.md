---
title: Tema
description: Deixe a paleta seguir o terminal ou escolha a escura ou a clara, defina o modo de cor e troque cores individuais.
---

O `[theme]` do `config.toml` escolhe uma paleta embutida e pode trocar cores individuais.
`name = "auto"`, o padrão, segue o fundo do terminal: a paleta clara num fundo claro, a escura
nos demais. `name = "dark"` ou `"light"` fixa uma. Todas as chaves estão na
[referência de configuração](../reference/config.md).

![Alternando temas](../../media/themes.gif)

```toml
[theme]
name = "auto"          # "auto", "dark" ou "light"
colors = "auto"        # "auto", "truecolor" ou "256"
# keyword = "#7aa2f7"  # qualquer cor da lista abaixo, em "#rrggbb" ou de 0 a 255
```

- **Paleta.** Com `name = "auto"`, o databasetui pergunta ao terminal a cor do fundo
  (OSC 11) uma vez, ao abrir, depois da primeira tela, e usa a paleta clara se ele for claro.
  Um terminal que não responde é lido em `COLORFGBG`, e um que nada diz fica com a paleta
  escura. A resposta chega enquanto o aplicativo já espera o protocolo de teclado, então não
  acrescenta espera. A paleta é escolhida quando o aplicativo abre: um terminal que muda de
  claro para escuro enquanto ele roda fica com a do início. A tela de primeira execução grava
  a paleta escolhida ali.
- **Modo de cor.** Com `colors = "auto"`, o databasetui usa truecolor se `COLORTERM` for
  `truecolor` ou `24bit`, ou se `TERM` terminar em `-direct`; senão, a paleta de 256 cores.
  O modo de cor lê o ambiente uma vez, na abertura, e nunca consulta o terminal. Por SSH o
  `COLORTERM` costuma não chegar, e no tmux depende da configuração
  (`set -g default-terminal "tmux-256color"` e `set -as terminal-features ",*:RGB"`);
  nesses casos use `colors = "truecolor"` se o terminal suportar, ou `"256"` para forçar
  a paleta menor.
- **Trocas.** Cada um destes nomes aceita `"#rrggbb"` ou um número de 0 a 255 (índice da
  paleta, usado como está nos dois modos): `accent`, `on_accent`, `border`,
  `border_focused`, `text`, `dim`, `keyword`, `string`, `number`, `comment`, `identifier`,
  `null`, `selection_bg`, `cursor_line_bg`, `search_bg`, `search_current_bg`,
  `placeholder_bg`, `error`, `warning`, `ok`, `production`, `tooltip_bg`. No modo 256, uma cor
  hexadecimal vira o índice mais próximo do cubo 6x6x6 ou da escala de cinzas (16 a 255).
- **Erros.** Um nome de tema desconhecido, um `colors` inválido, uma cor mal escrita ou uma
  chave desconhecida geram um aviso na barra de status e o campo fica com o padrão; o
  resto do arquivo vale.
