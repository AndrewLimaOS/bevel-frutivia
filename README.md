# Bevel Frutivia

**Classic desktops, faithfully recreated — without touching your system files.**

Bevel Frutivia recreates the desktop, taskbar, Start menu, windows, login screens, sounds, icons and classic programs of the Windows 3.1, 95, 98, 2000, XP, Vista and 7 eras on modern Windows and Linux, plus its own Frutiger Aero glass flavor for [Frutivia](https://github.com/AndrewLimaOS/frutivia).

It never modifies system files and never injects into other programs. Everything it draws is its own window.

## Status

Work in progress. There is no public release yet — development happens on the `bevel-frutivia` branch, and a release will only be published when the project is complete. Hosts have not yet been proven on real Windows hardware; treat current builds as previews.

## The idea

- **Generic flavors are faithful by era.** Windows and Linux builds aim to match the original era as closely as possible: same layout, same icons, same sounds, same window frames.
- **The Frutivia flavor is its own thing.** Aqua glass, bubbles and the Frutivia identity, instead of a copy of any Windows era.
- **Your ISO, your assets.** Faithful icons, sounds, wallpapers and cursors are extracted locally, byte for byte, from an installation ISO *you* provide. The ISO is opened read-only, its SHA-256 is checked before and after, and nothing is uploaded anywhere. No Microsoft assets are embedded in the public package. Without an ISO, the program still runs in a reduced mode with original artwork — and says so.
- **Login screens by era, honestly.** The era login screens are recreated as surfaces of the program. On Windows there is no password field: Windows itself asks for your password, never Bevel Frutivia.

## Use the best ISOs — the tested editions

For perfect fidelity, each era's asset pack must be extracted from **the best official edition of that era — the editions this project was tested against**:

- **Windows 3.11 for Workgroups**
- **Windows 95 OSR 2.5**
- **Windows 98 Second Edition**
- **Windows 2000 Professional SP4**
- **Windows XP Professional SP3** (x86)
- **Windows Vista Ultimate SP2 x64**
- **Windows 7 Ultimate SP1 x64**

These are the tested editions: the extractor's file lists were measured on them, and as soon as a pack is extracted every surface of the era uses its files (taskbar, Start menu, desktop, windows, Control Panel, tray/clock/Wi-Fi, login screens, games, Internet Explorer, gadgets, themes, sounds, cursors, icons — Vista/7 Aero glass included), with no restart. Other editions may still build a pack, but it can be partial: files that edition does not carry are named and those surfaces stay in the reduced mode. You provide your own ISO; nothing Microsoft-owned is distributed here.

## Platforms

- **Windows 10/11** — classic desktop shell over your current system, no system files changed.
- **Linux** — the same core with a native Linux host (X11/Wayland), packaged per distribution family, including a Cinnamon applet. The Linux binary targets glibc 2.31+, so it runs on Debian 12, Ubuntu 22.04 and newer.
- **Frutivia** — the glass flavor ships as part of the Frutivia system, replacing the old experimental approach.

## What's inside

- Desktop, taskbar, Start menu and window frames per era, including Aero glass composition for Vista/7
- Classic Control Panel, era-faithful Internet Explorer surfaces, Alt-Tab and gadgets
- Recreated classic games and screensavers — including Spider Solitaire, Chess Titans and Purble Place — rebuilt from scratch, without Microsoft binaries or artwork
- Era login screens with account pictures extracted from your ISO
- Themes with wallpaper, sounds and cursors, applied only to the program's own surfaces

## Credits and license

Bevel Frutivia started as a fork of [Bevel95](https://github.com/madkmedia/Bevel95) by madkmedia and grew into its own project: Linux support, era login screens, ISO-extracted faithful assets and the Frutivia flavor. Full history is preserved in this repository.

Licensed under the **GPL-3.0**, like the original. To support the original Bevel95, see https://patreon.com/madkmedia. Windows is a trademark of Microsoft; this project is not affiliated with or endorsed by Microsoft.

By Andrew Lima.

---

# Bevel Frutivia (português)

**Desktops clássicos, recriados com fidelidade — sem tocar nos arquivos do seu sistema.**

O Bevel Frutivia recria o desktop, a barra de tarefas, o menu Iniciar, as janelas, as telas de login, os sons, os ícones e os programas clássicos das eras Windows 3.1, 95, 98, 2000, XP, Vista e 7 no Windows e no Linux atuais, além do sabor próprio de vidro Frutiger Aero para o [Frutivia](https://github.com/AndrewLimaOS/frutivia).

Ele nunca modifica arquivos do sistema e nunca injeta código em outros programas. Tudo o que ele desenha é janela dele.

## Estado

Em desenvolvimento. Ainda não há release pública — o trabalho acontece na branch `bevel-frutivia`, e a release só sai quando o projeto estiver completo. Os hosts ainda não foram provados em Windows real; trate as builds atuais como prévias.

## A ideia

- **Sabores genéricos fiéis à era.** As versões Windows e Linux buscam igualar a era original o máximo possível: mesmo layout, mesmos ícones, mesmos sons, mesmas molduras.
- **O sabor Frutivia é próprio.** Vidro aqua, bolhas e identidade Frutivia, em vez de cópia de qualquer era do Windows.
- **Sua ISO, seus assets.** Ícones, sons, papéis de parede e cursores fiéis são extraídos localmente, byte a byte, de uma ISO de instalação *sua*. A ISO é aberta somente-leitura, o SHA-256 é conferido antes e depois, e nada é enviado para lugar nenhum. Nenhum asset da Microsoft vai embutido no pacote público. Sem ISO, o programa roda em modo reduzido com arte original — e avisa isso.
- **Login por era, com honestidade.** As telas de login das eras são recriadas como superfícies do programa. No Windows não há campo de senha: quem pede sua senha é o Windows, nunca o Bevel Frutivia.

## Use as melhores ISOs — as edições testadas

Para fidelidade perfeita, o pacote de cada era tem que ser extraído da **melhor edição oficial daquela era — as edições contra as quais este projeto foi testado**:

- **Windows 3.11 for Workgroups**
- **Windows 95 OSR 2.5**
- **Windows 98 Second Edition**
- **Windows 2000 Professional SP4**
- **Windows XP Professional SP3** (x86)
- **Windows Vista Ultimate SP2 x64**
- **Windows 7 Ultimate SP1 x64**

Essas são as edições testadas: as listas de arquivos do extrator foram medidas nelas, e assim que um pacote é extraído todas as superfícies da era passam a usar os arquivos dele (barra de tarefas, menu Iniciar, desktop, janelas, Painel de Controle, bandeja/relógio/Wi-Fi, telas de login, jogos, Internet Explorer, gadgets, temas, sons, cursores, ícones — incluindo o vidro Aero do Vista/7), sem reiniciar. Outras edições podem montar um pacote, mas ele pode ser parcial: os arquivos que aquela edição não tem são nomeados e essas superfícies ficam no modo reduzido. A ISO é sua; nada da Microsoft é distribuído aqui.

## Plataformas

- **Windows 10/11** — shell clássico sobre o sistema atual, sem alterar arquivos do sistema.
- **Linux** — o mesmo núcleo com host Linux nativo (X11/Wayland), empacotado por família de distro, incluindo applet do Cinnamon. O binário Linux mira glibc 2.31+, rodando em Debian 12, Ubuntu 22.04 e mais novos.
- **Frutivia** — o sabor de vidro vai como parte do sistema Frutivia, substituindo a abordagem experimental antiga.

## O que tem dentro

- Desktop, barra de tarefas, menu Iniciar e molduras de janela por era, incluindo composição de vidro Aero no Vista/7
- Painel de Controle clássico, superfícies fiéis do Internet Explorer por era, Alt-Tab e gadgets
- Jogos clássicos e protetores de tela recriados — incluindo Spider Solitaire, Chess Titans e Purble Place — reconstruídos do zero, sem binários nem arte da Microsoft
- Telas de login por era com fotos de conta extraídas da sua ISO
- Temas com papel de parede, sons e cursores, aplicados só nas superfícies do programa

## Créditos e licença

O Bevel Frutivia começou como fork do [Bevel95](https://github.com/madkmedia/Bevel95), de madkmedia, e virou projeto próprio: suporte a Linux, login por era, assets fiéis extraídos da ISO e o sabor Frutivia. O histórico completo está preservado neste repositório.

Licenciado sob a **GPL-3.0**, como o original. Para apoiar o Bevel95 original, veja https://patreon.com/madkmedia. Windows é marca da Microsoft; este projeto não é afiliado nem endossado pela Microsoft.

Por Andrew Lima.

