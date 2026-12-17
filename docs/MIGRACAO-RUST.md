# Migração do ScreenFlow para Rust

Pedido do dono do projeto (16/12/2026): passar o app inteiro para Rust, com o mesmo visual e as mesmas funções. A versão em Rust chega aos PCs como uma atualização normal: o instalador novo remove o app em C# e instala o app em Rust completo. Depois disso, o código que não é Rust sai do repositório.

## Tamanho do trabalho

Medido em 16/12/2026:

| Parte | Linhas de C# |
|---|---|
| App (telas WPF, serviços da interface) | 41 382 + 7 376 de XAML |
| Core (protocolo, salas, rede privada, mídia) | 36 287 |
| Infrastructure (captura, codificação, sessões) | 15 572 |
| Platform, NetworkService, Rendezvous, Server, NetBench | ~2 200 |
| App Android | ~800 |

São cerca de 96 mil linhas, um trabalho de muitas sessões. A conversão vai por partes, e cada parte só vale quando seus testes passam.

## Regras da migração

1. **Compatível com a versão em C#.** Durante a troca, quem já atualizou precisa falar com quem não atualizou. Cada formato de rede portado tem um teste que compara byte a byte com a saída do próprio `ScreenFlow.Core` (`rust/crates/*/tests/data`).
2. **O app em C# continua sendo o publicado até o Rust ter tudo.** Ele não é apagado antes, porque os PCs instalados se atualizam por ele e não há outra versão que funcione.
3. **A troca é uma atualização.** Quando o app em Rust tiver todas as funções, sai uma versão nova pelo mesmo GitHub Releases. O atualizador do app em C# baixa o instalador novo, que desinstala o app em C# e instala o app em Rust, mantendo as configurações e a identidade do usuário. Só depois disso o código em C# é removido do repositório.
4. Nada é dado como pronto sem teste. O que só roda no Windows (captura, Wintun, codificação por GPU) é testado no CI do Windows e marcado como não testado em PC real até alguém testar.

## Fases

| Fase | O que entra | Estado |
|---|---|---|
| 1 | Formatos de rede: cabeçalho de mídia, FEC, áudio redundante, anúncio na rede | **Feito** (`screenflow-protocol`, compatível byte a byte com a 1.8.5) |
| 2 | Restante do protocolo: mensagens de controle, remontagem de frames, NACK, ritmo de envio, controle remoto | **Feito** (o `MediaSender`, que criptografa cada pacote, entra na fase 3 junto com o AES-GCM) |
| 3 | Criptografia e sessão (handshake, AES-GCM, identidade e chaves guardadas), `MediaSender` e sockets de mídia | **Feito** (`screenflow-security` e `screenflow-net`; conferido com a 1.8.5 nos dois sentidos. O IPv6 dual não foi testado: o contêiner de testes não tem IPv6. As sessões completas de quem transmite e de quem assiste, que juntam handshake, mídia e interface, entram na fase 5) |
| 4 | Salas, chat, servidores, presença, amigos, arquivos | **Pronto** (`screenflow-room` e `screenflow-server`). Pronto e conferido com a 1.8.5: limpeza de nomes e textos, status, canais, nomes de arquivos, anexos do chat (arquivo, voz, figurinha, resposta), os pacotes da sala (presença, chat, voz, arquivos da sala), a sala privada (convite, chaves, pacotes lacrados, troca de chave), o chat privado (identidade, código de segurança, mensagens e confirmações lacradas), os sinais de chamada, os pacotes do servidor (envelope, sondagem, senha, canais, lista de pares, tabela de canais) o controle do chat (digitando, apagar, enquetes, reações, palco, ping) o formato da governança dos servidores (permissões, cargos, corrente de donos, registros assinados e seus pacotes) e as utilidades do chat (menções, quem está digitando, reações, palco, nomes parecidos de amigos; as comparações de nomes usam o ICU como o Windows em pt-BR) e os links do chat com as prévias de vídeo (YouTube, Instagram, TikTok, Vimeo, Dailymotion, Streamable, Drive, Docs), as regras da governança (quem pode o quê, o cálculo do estado a partir dos registros assinados, a troca de dono, as enquetes de administração e de expulsão e quem fala no Palco) e os servidores (chave pela rede e senha do Radmin, convites SF2/SF3 e o convite achado no chat, a tabela de canais com a junção das versões, os IPs para chamar direto, a arrumação do servidor guardado e a lista de quem já passou por ele) e o estado da sala em memória (quem está na sala e por qual caminho, a entrega do chat com reenvio, o limite de mensagens por PC e o histórico da sessão), os servidores públicos (anúncio assinado, pedido de entrada e convite cifrado) e o chat guardado na pasta (os mesmos arquivos, byte a byte, e as mesmas mensagens ao abrir) e as conversas privadas (guardadas com o mesmo JSON cifrado, que abre nas duas versões; envio com fila e reenvio, confirmação, amizade, troca de chave e sinais de chamada) e as chamadas (a máquina de estados, o controlador de ligação e de sala privada com convites, aceite, recusa, remoção, troca do segredo, tempos de toque, conexão e volta, e a sinalização pelo chat privado) e a cifra da voz das chamadas (os mesmos quadros lacrados, byte a byte) e a lista de servidores guardada (o mesmo servers.json, byte a byte, com as chaves cifradas pelo protetor do Windows e as mesmas regras de leitura do .NET), os arquivos da sala (a mesma pasta de fotos e imagens, a memória e a limpeza, e os downloads com os mesmos pedidos, reenvios e desistências) e as mensagens de voz já ouvidas (o mesmo arquivo cifrado), o protocolo de transferência de arquivos (pedido, prova, resposta e os blocos cifrados, byte a byte), a lista de arquivos mandados, a de arquivos baixados e o ponto guardado de um download (os mesmos arquivos cifrados e o mesmo JSON). Também o servidor e o download de arquivos pela rede (limites de conexões, pausa, retomada, conferência do SHA-256, recusas); testados no Linux, em 127.0.0.1, entre as duas versões nos dois sentidos; ainda não no Windows nem entre dois PCs (a porta exclusiva, o espaço livre no disco, a marca de "veio da internet" e os códigos de disco cheio só existem no Windows e só foram compilados). Diferença de propósito: quando a conexão cai no meio do download, a versão em C# 1.8.5 pede de novo do começo mas grava depois do que já tinha, e o download termina com "a conferência SHA-256 não bateu" (reproduzido em 127.0.0.1 com um servidor que cai depois do primeiro bloco); a em Rust continua do bloco certo. O acesso às transmissões só para membros já estava pronto desde a fase 2. A central de notificações também está pronta e conferida com a 1.8.5: agrupamento por conversa, repetidos, atualização pelo mesmo Id, limite de 500 avisos sem apagar pedido pendente, o mesmo arquivo cifrado `notificacoes.history` (abre nas duas versões), a prévia do texto, a hora relativa e o limite de som e de pop-up. Diferença de propósito: a soma das não lidas, que no C# derruba o app com erro de estouro quando passa de 2 147 483 647 (só com contadores absurdos de um arquivo mexido), em Rust para no máximo. A hora relativa e as horas guardadas sem fuso usam o fuso do computador; isso só foi testado em UTC. A presença também está pronta e conferida com a 1.8.5: o nome da atividade ("jogando/usando", só o nome do programa), o aviso por canal (tudo, só menções, silenciado), os atalhos globais em texto, o "Ausente" automático por inatividade, a atividade escondida no Invisível e a política de som e aviso (Não perturbar deixa passar só chamada e controle remoto, sem som). A busca de GIFs e figurinhas do KLIPY também: a mesma URL de busca, a mesma leitura das respostas (anúncios e endereços de fora do KLIPY ficam de fora) e o catálogo de emojis do chat. O Rust recusa de propósito um endereço com letras fora do ASCII no nome do servidor, que o .NET aceitaria; o KLIPY não usa isso. A parte que baixa os GIFs e as miniaturas entra com a interface (fase 6). A pasta do Google Drive para o chat guardado também está pronta e conferida com a 1.8.5: acha a pasta "Meu Drive" (ou "My Drive") no disco "Google Drive" ou na pasta do usuário, com a mesma ordem de busca; a lista de discos do Windows só existe no Windows e só foi compilada, e o teste roda no Linux recriando as pastas dos cenários da versão em C#. O servidor dedicado também está pronto (`screenflow-server`, programa `screenflow-servidor`): as mesmas opções de linha de comando e variáveis, os mesmos arquivos de canais, nomes antigos de canais e `servidor.id`, a sala (presença, chat guardado, voz, canais e senha) e o repasse das transmissões (quem transmite manda uma cópia, o servidor guarda o vídeo recente para os NACKs, recupera pela paridade, pede a quem transmite só o que falta e cifra de novo para cada pessoa; espera quem transmite voltar quando a conexão cai e segue a troca de modo). Conferido com a 1.8.5 por vetores (linha de comando, canais, cache do vídeo) e rodando os 8 testes de ponta a ponta do servidor da versão em C# (`ServerEndToEndTests`, com os clientes em C#) contra o servidor em Rust, em 127.0.0.1 no Linux: todos passam. A única mudança no teste foi a conta da hora do ping, porque o servidor em Rust é outro processo, com outro relógio. Ainda não testado no Windows nem entre dois PCs. Diferenças de propósito: o servidor em Rust manda as mensagens de cada conexão por uma fila e desconecta quem para de ler por 20 s (ou deixa 1024 mensagens paradas), em vez de acumular sem limite; e a lista de redes nas boas-vindas mostra só as placas ligadas. |
| 5 | Mídia no Windows: captura de tela/áudio, codificação e decodificação (FFmpeg/GPU), câmera | Em andamento. Pronto e conferido com a 1.8.5 (`screenflow-media`): as regras da mídia sem hardware (resoluções e bitrates, escolha do codec, o controle de qualidade adaptativo, a conexão de quem assiste e o aviso de conexão ruim, o jitter, o perfil do Opus, apertar para falar, o portão de voz, a ordem dos quadros de áudio, o buffer de reprodução, a correção do volume do PC, a mistura por app, quais processos capturar para o som por app, o som escolhido para transmitir, a região e as áreas tapadas da captura, a grade e os quadros da chamada, o quadrinho da câmera, as tentativas de recriar a captura e os apps dos controles de mídia do Windows). Falta: captura, codificação, áudio do Windows, câmera e as sessões de quem transmite e de quem assiste |
| 6 | Interface com o mesmo visual (temas, páginas, janelas, overlay) | A fazer |
| 7 | Rede privada (Wintun, serviço do Windows) e a malha P2P (PR #62, pausada) | A fazer |
| 8 | Instalador e atualização que troca o app em C# pelo app em Rust | A fazer |
| 9 | Correções pedidas em 16/12/2026 (lista abaixo), já no app em Rust | A fazer |
| 10 | Remover o código em C# do repositório | Depois da fase 8 publicada |

## Correções pedidas para depois da migração

- O ScreenFlow não minimiza ao clicar em outro app na barra de tarefas (no PC de um amigo).
- A transmissão termina quando a pessoa sai da call.
- Ícones maiores no canto inferior esquerdo (nick, foto, ajustes).
- A foto aparece mesmo com a pessoa offline.
- Clicar em foto ou vídeo abre ampliado, igual ao Discord.
- GIFs ficam animados (hoje viram imagem parada).
- Prévia da transmissão na call, em vez do fundo liso.
- O app trava ao ir da tela de um servidor para as mensagens privadas.
- Tirar o controle de volume de quem transmite: o áudio chega em volume fixo e só o volume de quem assiste muda.
- O overlay da transmissão fica mais transparente e ganha um botão de minimizar sem fechar a transmissão.

## Como rodar a parte em Rust

```bash
cd rust
cargo test
```
