# ScreenFlow no celular (Android)

Aplicativo nativo Android (.NET 10) com painel mobile, temas completos, player com controles sobre o vídeo e visualizador das transmissões do ScreenFlow Desktop.

## Estado desta versão

**Versão em desenvolvimento: 0.3.0.** Esta versão melhora a experiência de assistir e a identidade visual mobile. Ela não anuncia como pronta a infraestrutura de rede e captura que ainda exige implementações Android próprias.

### Recursos funcionais no APK

- **Assistir transmissões do PC:** vídeo H.264/HEVC pelo MediaCodec, áudio Opus pelo AudioTrack e sessão ViewerSession compartilhada com o desktop.
- **Descoberta LAN automática:** recebe anúncios UDP 47802 e procura computadores que aceitam conexões na porta TCP 47801.
- **Conexão direta:** IP/hostname, porta e PIN, com persistência dos últimos dados usados.
- **Identidade do host:** impressão digital e chave pública conhecidas são persistidas no Android. Mudanças de identidade pedem confirmação.
- **Player sobre o vídeo:** painel inferior com estado da transmissão, volume local, seletor de qualidade, controles de mídia e barra de posição quando o host publica uma sessão de mídia que permite busca.
- **Qualidade remota:** usa as opções anunciadas pelo host. A qualidade é escolhida pelo computador transmissor e pode afetar todos os espectadores da mesma transmissão.
- **Controles de mídia do host:** play/pause, voltar/avançar 10 segundos e busca aparecem apenas quando o host oferece esses controles e a sessão de mídia permite a operação. Isso controla a mídia do computador (por exemplo, um vídeo do navegador), não pausa o transporte ao vivo do ScreenFlow.
- **Volume local:** altera o volume do áudio reproduzido neste celular, sem mudar o volume dos demais espectadores.
- **Temas oficiais:** as dez cores do desktop (Menta, Ciano, Azul, Violeta, Roxo, Rosa, Vermelho, Laranja, Amarelo e Verde), com modo claro e escuro. A logo e os destaques acompanham a cor selecionada.
- **Painel mobile:** navegação entre Início, Conexões, Mídia e Ajustes.
- **Consulta USB:** lista dispositivos USB conectados para diagnóstico inicial de compatibilidade com capturadoras.

### Limites do player ao vivo

A barra de posição só aparece quando o PC transmite uma sessão de mídia remota que informa duração, intervalo de busca e permissões. Uma transmissão de tela ao vivo não tem histórico/DVR no protocolo atual, então não existe como arrastar a posição para o passado. O controle de volume local e a escolha de qualidade continuam disponíveis conforme as permissões do host.

## Conectar ao PC

1. Coloque o celular e o PC na mesma rede local ou garanta uma rota IP entre eles.
2. Inicie uma transmissão no ScreenFlow Desktop.
3. Abra **Conexões** no celular. O app procura anúncios e também verifica a porta 47801 nos endereços locais.
4. Toque em **Assistir**. Quando o PC exigir PIN, informe o PIN exibido pelo desktop.
5. Caso a busca automática não encontre o PC, use **Conexão direta** e informe IP/hostname, porta e PIN.

O app também pode usar uma rota fornecida por Radmin VPN, Tailscale ou outra VPN Android instalada separadamente, desde que o aparelho realmente consiga alcançar o IP do desktop. O APK não instala nem administra esses clientes VPN.

## O que ainda não está implementado no Android

Estes módulos continuam pendentes e não devem ser confundidos com os recursos do player:

- **ScreenFlow Network nativo (SF-NET):** falta o cliente Android do protocolo, sinalização/ICE e integração com VpnService. A rede privada atual do Windows usa ScreenFlow.NetworkService e Wintun. O APK ainda não entra nessa rede por convite.
- **Transmitir a tela do celular para o PC:** falta a implementação host mobile com consentimento MediaProjection, captura, encoder H.264/HEVC, áudio opcional e envio pelo protocolo ScreenFlow.
- **Câmera do celular como fonte de transmissão:** falta integração de câmera/captura no host mobile.
- **HDMI de entrada:** o cabo HDMI comum não é entrada de vídeo em celulares. É necessária uma capturadora HDMI para USB UVC compatível com OTG; este APK ainda não contém captura/decodificação UVC. A listagem USB é apenas diagnóstico.
- **HDMI/USB-C de saída:** depende de suporte físico do aparelho, como DisplayPort Alt Mode. O app não pode habilitar essa função em aparelhos sem o hardware.
- **Chat, canais, voz, arquivos, figurinhas, enquetes, chamadas e administração da rede:** ainda não existem no cliente Android.
- **Controle remoto do PC e AV1:** não estão implementados no APK.

scrcpy é uma ferramenta executada no computador para espelhar/controlar o Android via USB ou TCP/IP. Não é um serviço que o APK do ScreenFlow possa usar como cliente no próprio celular. Documentação: https://github.com/Genymobile/scrcpy

## Arquitetura

O app referencia ScreenFlow.Core e compila/linka o mesmo ViewerSession usado pelo cliente desktop. As implementações específicas de plataforma ficam em Platform/:

- VideoDecoder.cs: decodificação Android por MediaCodec e renderização direta na SurfaceView.
- AudioPlayer.cs: decodificação Opus com Concentus e saída pelo AudioTrack.
- LanScanner.cs: descoberta por anúncio UDP e teste de porta TCP na sub-rede.
- MainActivity.cs: interface, player overlay, controles remotos, temas e conexão direta.

A interface não cria um túnel de rede por conta própria. Para a rede privada nativa funcionar no Android será necessário um VpnService e uma implementação Android interoperável com o protocolo e as regras de segurança do ScreenFlow Network.

## Compilação e teste

O workflow Android (../.github/workflows/android.yml) executa:

1. Instalação do workload Android do .NET 10.
2. Publicação do APK Release.
3. Instalação e abertura em emulador Android API 34.
4. Captura da tela e coleta de logcat para identificar encerramentos inesperados.

O smoke test no emulador confirma que o processo continua aberto; **não substitui teste em celular físico, teste de rede real, teste de controles do host nem teste de HDMI/UVC ou P2P**.

Para compilar localmente, com .NET 10, Java 17 e workload Android instalados:

    dotnet workload install android
    dotnet publish android/ScreenFlow.Android/ScreenFlow.Android.csproj -c Release -f net10.0-android -o out

O APK gerado pelo CI é assinado com a chave de debug do runner. Como a chave pode mudar entre execuções, a atualização manual pode exigir desinstalar o APK anterior antes de instalar o novo. Não é uma assinatura de distribuição final.
