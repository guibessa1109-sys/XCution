# Identidade visual — XCution

- `logo.svg` — logo vetorial (X crimson em losango translúcido, anel central).
- `icon-512.png` — ícone 512×512 gerado por `scripts/make_icons.py`.
- Ícones Android em `android/res/mipmap-*/ic_launcher.png` (mdpi 48 → xxxhdpi 192).

## Paleta

- Fundo: `#0A0A0C`
- Crimson: `#FF2E4D`
- Crimson claro: `#FF6B81`
- Crimson escuro (seleção): `#4A0E1C`
- Texto: `#F2F2F5`
- Texto secundário: `#9A9AA8`

## Conceito

O "X" são dois traços cruzados em crimson (um mais escuro, outro mais claro) dentro de um losango fino translúcido, com um anel/mira no centro — "execução" (X) + foco/precisão (anel) + contenção local (losango). O mesmo desenho é reproduzido em código no app (`src/icons.rs::paint_logo`).

## Regenerar

```bash
python3 scripts/make_icons.py
```
