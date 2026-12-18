#!/usr/bin/env bash
set -Eeuo pipefail

# Compila (se necessário) e instala o relay legado do ScreenFlow como serviço systemd.
# O serviço usa TCP N e UDP N+1/N+2. Não altera o Coordinator Rust.

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
INSTALL_DIR="/opt/screenflow-servidor"
SERVICE_NAME="screenflow-servidor"
SERVICE_FILE="/etc/systemd/system/${SERVICE_NAME}.service"
ENV_FILE="/etc/screenflow-servidor.env"
BUILD_DIR="/tmp/screenflow-servidor-build"
DOTNET_DIR="/opt/dotnet-sdk"

BASE_PORT=47810
PORT_SPECIFIED=0
MAX_STREAMS=4
MAX_VIEWERS=20
MAX_MEMBERS=64
SERVER_NAME="ScreenFlow VPS"
NAME_SPECIFIED=0

log() { printf '\n[ScreenFlow Relay] %s\n' "$*"; }
die() { printf '\nERRO: %s\n' "$*" >&2; exit 1; }
need_root() { [[ "${EUID}" -eq 0 ]] || die "Execute como root: sudo bash deploy/linux/install-server.sh"; }

usage() {
  cat <<'HELP'
Instalador do relay legado do ScreenFlow (Linux).

Uso:
  sudo bash deploy/linux/install-server.sh [opções]

Opções:
  --nome NOME              Nome mostrado no aplicativo (padrão: ScreenFlow VPS)
  --porta N                TCP N, UDP N+1 e UDP N+2 (padrão: 47810)
  --max-transmissoes N     Transmissões simultâneas (padrão: 4)
  --max-assistindo N       Pessoas assistindo por transmissão (padrão: 20)
  --max-pessoas N          Participantes na sala (padrão: 64)
  --ajuda                  Mostra esta ajuda

A senha é gerada aleatoriamente na primeira instalação e guardada em /etc/screenflow-servidor.env.
O arquivo é root-only. Não cole o conteúdo dele em chats, issues ou logs públicos.
HELP
}

while (($#)); do
  case "$1" in
    --nome)
      (($# >= 2)) || die "Faltou o valor de --nome."
      SERVER_NAME="$2"; NAME_SPECIFIED=1; shift 2 ;;
    --porta)
      (($# >= 2)) || die "Faltou o valor de --porta."
      BASE_PORT="$2"; PORT_SPECIFIED=1; shift 2 ;;
    --max-transmissoes)
      (($# >= 2)) || die "Faltou o valor de --max-transmissoes."
      MAX_STREAMS="$2"; shift 2 ;;
    --max-assistindo)
      (($# >= 2)) || die "Faltou o valor de --max-assistindo."
      MAX_VIEWERS="$2"; shift 2 ;;
    --max-pessoas)
      (($# >= 2)) || die "Faltou o valor de --max-pessoas."
      MAX_MEMBERS="$2"; shift 2 ;;
    --ajuda|--help|-h) usage; exit 0 ;;
    *) die "Opção desconhecida: $1 (use --ajuda)." ;;
  esac
done

need_root
for command_name in curl openssl systemctl install ss; do
  command -v "$command_name" >/dev/null 2>&1 || die "Comando obrigatório não encontrado: $command_name"
done

[[ "$BASE_PORT" =~ ^[0-9]+$ ]] && (( BASE_PORT >= 1024 && BASE_PORT <= 65533 )) || die "A porta base precisa estar entre 1024 e 65533."
[[ "$MAX_STREAMS" =~ ^[0-9]+$ ]] && (( MAX_STREAMS >= 1 && MAX_STREAMS <= 64 )) || die "--max-transmissoes deve ficar entre 1 e 64."
[[ "$MAX_VIEWERS" =~ ^[0-9]+$ ]] && (( MAX_VIEWERS >= 1 && MAX_VIEWERS <= 256 )) || die "--max-assistindo deve ficar entre 1 e 256."
[[ "$MAX_MEMBERS" =~ ^[0-9]+$ ]] && (( MAX_MEMBERS >= 2 && MAX_MEMBERS <= 256 )) || die "--max-pessoas deve ficar entre 2 e 256."
[[ -n "$SERVER_NAME" && "${#SERVER_NAME}" -le 64 ]] || die "O nome precisa ter entre 1 e 64 caracteres."

# Publicação single-file/self-contained: o servidor não precisa de .NET Runtime instalado para executar.
PUBLISHED_BINARY="$SCRIPT_DIR/screenflow-servidor"
if [[ ! -x "$PUBLISHED_BINARY" ]]; then
  SERVER_PROJECT="$REPO_ROOT/src/ScreenFlow.Server/ScreenFlow.Server.csproj"
  [[ -f "$SERVER_PROJECT" ]] || die "Não encontrei o binário publicado nem o projeto C# em $SERVER_PROJECT."

  DOTNET_CMD="$(command -v dotnet || true)"
  HAS_NET10=0
  if [[ -n "$DOTNET_CMD" ]] && "$DOTNET_CMD" --list-sdks 2>/dev/null | grep -Eq '^10\.'; then
    HAS_NET10=1
  fi

  if (( HAS_NET10 == 0 )); then
    if [[ -r /etc/os-release ]] && . /etc/os-release && [[ "${ID:-}" == "ubuntu" ]] && command -v apt-get >/dev/null 2>&1; then
      log "Instalando o .NET 10 SDK pelo repositório oficial do Ubuntu."
      if apt-get update && apt-get install -y dotnet-sdk-10.0; then
        DOTNET_CMD="$(command -v dotnet || true)"
      fi
    fi
    if [[ -z "$DOTNET_CMD" ]] || ! "$DOTNET_CMD" --list-sdks 2>/dev/null | grep -Eq '^10\\.'; then
      log "Instalando o .NET 10 SDK em $DOTNET_DIR pelo instalador oficial como alternativa."
      install -d -m 0755 "$DOTNET_DIR"
      curl -fsSL https://dot.net/v1/dotnet-install.sh -o /tmp/dotnet-install-screenflow.sh
      bash /tmp/dotnet-install-screenflow.sh --channel 10.0 --architecture x64 --install-dir "$DOTNET_DIR"
      export DOTNET_ROOT="$DOTNET_DIR"
      export PATH="$DOTNET_DIR:$PATH"
      DOTNET_CMD="$DOTNET_DIR/dotnet"
    fi
  fi

  [[ -x "$DOTNET_CMD" ]] || die "Não consegui localizar o SDK .NET 10."
  log "Publicando screenflow-servidor para Linux x64 (single-file, self-contained)."
  rm -rf "$BUILD_DIR"
  install -d -m 0755 "$BUILD_DIR"
  "$DOTNET_CMD" publish "$SERVER_PROJECT" \
    --configuration Release \
    --runtime linux-x64 \
    --self-contained true \
    -p:PublishSingleFile=true \
    -p:IncludeNativeLibrariesForSelfExtract=true \
    --output "$BUILD_DIR"
  PUBLISHED_BINARY="$BUILD_DIR/screenflow-servidor"
fi

[[ -x "$PUBLISHED_BINARY" ]] || die "O binário screenflow-servidor não foi gerado."
"$PUBLISHED_BINARY" --versao >/dev/null || die "O binário não passou na verificação --versao."

log "Instalando o executável e a unidade systemd."
install -d -o root -g root -m 0755 "$INSTALL_DIR"
install -o root -g root -m 0755 "$PUBLISHED_BINARY" "$INSTALL_DIR/screenflow-servidor"

# Altera somente as chaves solicitadas e preserva a senha já criada.
write_env_value() {
  local key="$1" value="$2" escaped="$2" temporary
  escaped="${escaped//\\/\\\\}"
  escaped="${escaped//\"/\\\"}"
  temporary="$(mktemp)"
  grep -v "^$key=" "$ENV_FILE" > "$temporary" || true
  printf '%s="%s"\n' "$key" "$escaped" >> "$temporary"
  cat "$temporary" > "$ENV_FILE"
  rm -f "$temporary"
}

if [[ ! -f "$ENV_FILE" ]]; then
  PASSWORD="$(openssl rand -hex 24)"
  umask 077
  : > "$ENV_FILE"
  write_env_value SCREENFLOW_NOME "$SERVER_NAME"
  write_env_value SCREENFLOW_SENHA "$PASSWORD"
  write_env_value SCREENFLOW_PORTA "$BASE_PORT"
  chmod 0600 "$ENV_FILE"
  log "Senha inicial gerada. Guarde-a para configurar o ScreenFlow nos computadores."
  printf '\nSENHA INICIAL DO SERVIDOR: %s\n\n' "$PASSWORD"
  unset PASSWORD
else
  grep -q '^SCREENFLOW_SENHA=.' "$ENV_FILE" || die "$ENV_FILE existe sem SCREENFLOW_SENHA. Edite-o e defina uma senha antes de continuar."
  if (( NAME_SPECIFIED == 1 )); then write_env_value SCREENFLOW_NOME "$SERVER_NAME"; fi
  if (( PORT_SPECIFIED == 1 )); then
    write_env_value SCREENFLOW_PORTA "$BASE_PORT"
  else
    CONFIGURED_PORT="$(sed -n 's/^SCREENFLOW_PORTA=//p' "$ENV_FILE" | head -n 1 | tr -d ' "\r')"
    if [[ -n "$CONFIGURED_PORT" ]]; then BASE_PORT="$CONFIGURED_PORT"; else write_env_value SCREENFLOW_PORTA "$BASE_PORT"; fi
  fi
  log "Mantendo a senha já existente em $ENV_FILE."
fi
[[ "$BASE_PORT" =~ ^[0-9]+$ ]] && (( BASE_PORT >= 1024 && BASE_PORT <= 65533 )) || die "A porta configurada em $ENV_FILE precisa estar entre 1024 e 65533."
chown root:root "$ENV_FILE"
chmod 0600 "$ENV_FILE"

TEMPLATE="$SCRIPT_DIR/screenflow-servidor.service"
if [[ ! -f "$TEMPLATE" ]]; then
  # Quando executado a partir de uma pasta de publicação, o arquivo já deve ter sido copiado pelo csproj.
  die "Não encontrei a unidade systemd em $TEMPLATE."
fi
install -o root -g root -m 0644 "$TEMPLATE" "$SERVICE_FILE"
# Os limites são argumentos explícitos para o servidor antigo. Não alteram o relay Coordinator.
sed -i "s|^ExecStart=.*|ExecStart=$INSTALL_DIR/screenflow-servidor --max-transmissoes $MAX_STREAMS --max-assistindo $MAX_VIEWERS --max-pessoas $MAX_MEMBERS|" "$SERVICE_FILE"

systemctl daemon-reload
systemctl enable "$SERVICE_NAME"
systemctl restart "$SERVICE_NAME" 2>/dev/null || systemctl start "$SERVICE_NAME"

# UFW: só acrescenta regras; não ativa firewall inativo e não altera SSH.
if command -v ufw >/dev/null 2>&1 && ufw status 2>/dev/null | grep -q '^Status: active'; then
  ufw allow "$BASE_PORT/tcp" >/dev/null
  ufw allow "$((BASE_PORT + 1))/udp" >/dev/null
  ufw allow "$((BASE_PORT + 2))/udp" >/dev/null
fi

# Firewalld, se for o firewall ativo nesta instalação.
if command -v firewall-cmd >/dev/null 2>&1 && systemctl is-active --quiet firewalld; then
  firewall-cmd --permanent --add-port="$BASE_PORT/tcp" >/dev/null
  firewall-cmd --permanent --add-port="$((BASE_PORT + 1))/udp" >/dev/null
  firewall-cmd --permanent --add-port="$((BASE_PORT + 2))/udp" >/dev/null
  firewall-cmd --reload >/dev/null
fi

log "Validando o serviço e as portas locais."
systemctl is-active --quiet "$SERVICE_NAME" || {
  systemctl --no-pager --full status "$SERVICE_NAME" || true
  journalctl -u "$SERVICE_NAME" -n 60 --no-pager || true
  die "O servidor legado não iniciou. Veja os logs acima."
}

ss -lntup | grep -E ":($BASE_PORT|$((BASE_PORT + 1))|$((BASE_PORT + 2)))([[:space:]]|$)" || true

printf '\nServidor legado instalado e ativo.\n'
printf 'Endereço para o app: 189.12.83.71:%s\n' "$BASE_PORT"
printf 'Firewall externo Hostinger: liberar TCP %s, UDP %s e UDP %s.\n' "$BASE_PORT" "$((BASE_PORT + 1))" "$((BASE_PORT + 2))"
printf 'Status: systemctl status %s --no-pager\n' "$SERVICE_NAME"
printf 'Logs: journalctl -u %s -f\n' "$SERVICE_NAME"
printf 'Senha guardada em: %s (não compartilhe o conteúdo).\n' "$ENV_FILE"
