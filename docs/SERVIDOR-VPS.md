# Servidor ScreenFlow legado na VPS (C# 1.8.5)

Esta implantação adiciona à VPS o servidor antigo `screenflow-servidor`, sem remover nem substituir o `screenflow-coordinator` Rust que pode estar instalado separadamente.

## O que esse servidor faz

- Recebe uma cópia da transmissão do host e retransmite para os viewers do mesmo servidor.
- Encaminha vídeo, câmera e áudio sem decodificar/transcodificar os codecs.
- Faz o gerenciamento de transmissões, espectadores, sala, presença, voz, chat e canais.
- Mantém o estado persistente em `/var/lib/screenflow-servidor`.
- Exige uma senha compartilhada pelos clientes do servidor.

O relay antigo não é o Coordinator. Eles usam protocolos e portas diferentes.

## Portas

| Serviço | Protocolo | Porta |
|---|---|---:|
| Controle e handshake | TCP | 47810 |
| Mídia (áudio/vídeo) | UDP | 47811 |
| Sala, presença, chat e voz | UDP | 47812 |

Mantenha também o Coordinator, se estiver usando:
- TCP 47820
- UDP 47821

## Instalação na VPS Ubuntu

O instalador compila uma publicação Linux x64 self-contained a partir do código C# desta branch. Se o SDK .NET 10 ainda não estiver disponível, ele instala o SDK em `/opt/dotnet-sdk` apenas para compilar. O processo de execução fica como serviço systemd e não depende do SDK instalado.

No clone existente da VPS, sem trocar a branch que está sendo usada pelo Rust:

```bash
cd /opt/ScreenFlow
git fetch origin feat/legacy-vps-relay
git worktree add --detach /opt/ScreenFlow-LegacyRelay FETCH_HEAD
sudo bash /opt/ScreenFlow-LegacyRelay/deploy/linux/install-server.sh
```

O instalador:
- compila `src/ScreenFlow.Server/ScreenFlow.Server.csproj` como `linux-x64`, single-file e self-contained;
- instala o binário em `/opt/screenflow-servidor`;
- cria `screenflow-servidor.service` e habilita inicialização automática;
- gera uma senha aleatória na primeira instalação;
- guarda a senha em `/etc/screenflow-servidor.env`, com permissão `0600`;
- acrescenta as três regras ao UFW se ele já estiver ativo, sem alterar a regra SSH;
- aplica limites iniciais de 4 transmissões, 20 espectadores por transmissão e 64 participantes na sala.

A senha é mostrada uma única vez durante a primeira instalação. Guarde-a. Não publique o conteúdo do arquivo de ambiente.

Para conferir:

```bash
systemctl status screenflow-servidor --no-pager
ss -lntup | grep -E '47810|47811|47812'
journalctl -u screenflow-servidor -n 60 --no-pager
ufw status numbered
```

Para consultar a senha localmente (não cole a saída em chats):

```bash
sudo grep '^SCREENFLOW_SENHA=' /etc/screenflow-servidor.env
```

Para mudar nome, senha ou porta, edite `/etc/screenflow-servidor.env` como root e reinicie:

```bash
sudoedit /etc/screenflow-servidor.env
sudo systemctl restart screenflow-servidor
```

A porta base padrão é 47810. O servidor usa sempre TCP N e UDP N+1/N+2.

## Firewall da Hostinger

Além do UFW, adicione no firewall de rede da Hostinger:
- Aceitar TCP 47810
- Aceitar UDP 47811
- Aceitar UDP 47812

Não remova as regras já criadas para TCP 47820 e UDP 47821 do Coordinator.

## Configurar o aplicativo C# 1.8.5

Em cada computador:
1. Abra **Configurações → Servidor**.
2. Selecione **Entrar em um servidor**.
3. Endereço: `189.12.83.71:47810`.
4. Use a senha gerada na instalação.
5. Salve as configurações e aguarde o estado de conexão com o servidor.

Quem transmite também precisa estar conectado a esse mesmo servidor. Na tela **Transmissão**, deixe ativado **Transmitir também pelo servidor**. O app já possui o fluxo de publicação pelo servidor: o host envia uma cópia ao relay e os viewers do servidor assistem pela sala. A senha do servidor é usada no lugar do PIN individual da transmissão para quem assiste pelo relay.

Quem estiver fora desse servidor não verá a transmissão pelo relay. Todos os participantes precisam usar o mesmo endereço e a mesma senha.

## Capacidade e tráfego

O servidor repassa mídia. Para cada transmissão, recebe um fluxo e envia uma cópia para cada espectador. Exemplo ilustrativo: uma transmissão de 8 Mbit/s com 5 espectadores gera aproximadamente 8 Mbit/s de entrada e 40 Mbit/s de saída, sem contar overhead, chat, retransmissões e outras transmissões.

A VPS tem recursos limitados; por isso a configuração inicial limita 4 transmissões simultâneas e 20 espectadores por transmissão. Ajuste isso depois de medir CPU, memória, perda de pacotes e tráfego. Não assuma que 4K/165 FPS com muitos espectadores caberá no plano da VPS.

## Relação com o Coordinator Rust

O Coordinator Rust continua em `47820/tcp` e `47821/udp`, e o relay legado em `47810/tcp`, `47811/udp`, `47812/udp`. São serviços independentes. O cliente C# 1.8.5 usa o servidor legado; ele não fala o protocolo do Coordinator Rust.

O Coordinator não encaminha mídia e não é necessário para o relay legado funcionar. A migração para Rust pode continuar separada.
