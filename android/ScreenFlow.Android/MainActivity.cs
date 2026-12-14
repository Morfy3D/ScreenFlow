using Android.App;
using Android.Content;
using Android.Content.PM;
using Android.OS;
using Android.Views;
using Android.Widget;
using ScreenFlow.Core.Media;
using ScreenFlow.Core.Security;
using ScreenFlow.Core.Settings;
using ScreenFlow.Core.Protocol;
using ScreenFlow.Infrastructure.Media;
using ScreenFlow.Infrastructure.Session;

namespace ScreenFlow.Android;

[Activity(Name = "com.morfy3d.screenflow.MainActivity", Label = "ScreenFlow", MainLauncher = true, Exported = true, Icon = "@mipmap/ic_launcher", Theme = "@android:style/Theme.DeviceDefault.NoActionBar",
    ConfigurationChanges = ConfigChanges.Orientation | ConfigChanges.ScreenSize | ConfigChanges.ScreenLayout | ConfigChanges.Keyboard | ConfigChanges.KeyboardHidden)]
public sealed class MainActivity : Activity, ISurfaceHolderCallback
{
    private const string Prefs = "screenflow";
    private const int DefaultPort = 47801;
    private readonly AndroidUpdater _updater = new();

    private sealed record ThemeOption(string Id, string Name, string Bg, string Surface, string Card, string Text, string Muted, string Accent, string Accent2, string Success, string Warning);
    private static readonly IReadOnlyList<ColorTheme> Themes = ColorThemes.All;

    private ThemeOption T => MakeTheme(ColorThemes.Resolve(_themeId), _darkTheme);
    private bool _darkTheme = true;
    private static string Hex(uint argb) => $"#{argb & 0x00FFFFFF:X6}";
    private ThemeOption MakeTheme(ColorTheme theme, bool dark)
    {
        var palette = ColorThemes.Palette(theme, dark);
        string Solid(string key, string fallback)
        {
            if (theme.Id == "menta") return fallback;
            return palette.Solids.TryGetValue(key, out var value) ? Hex(value) : fallback;
        }
        var accent = theme.Accent;
        if (theme.Id == "menta" && !dark) accent = 0xFF1FD99A;
        var accent2 = palette.Gradients.TryGetValue("AccentGradient", out var stops) && stops.Length > 1
            ? Hex(stops[1]) : "#22D3EE";
        return new ThemeOption(theme.Id, theme.Name,
            Solid("Background", dark ? "#090E1C" : "#E8EDF5"),
            Solid("Surface", dark ? "#101932" : "#FFFFFF"),
            Solid("SurfaceRaised", dark ? "#16213F" : "#F0F3F9"),
            Solid("Text", dark ? "#F2F6FF" : "#0D1426"),
            Solid("TextMuted", dark ? "#A9B4CF" : "#435069"),
            Hex(accent), accent2,
            dark ? "#2EE6A6" : "#0FA872",
            dark ? "#FFB547" : "#D98A00");
    }

    private FrameLayout _root = null!, _content = null!, _player = null!;
    private LinearLayout _shell = null!, _bottomNav = null!;
    private TextView _overlay = null!;
    private ImageView? _brandLogo;
    private TextView? _brandTitle, _brandSubtitle;
    private LinearLayout? _playerBar, _playerTimelineRow;
    private TextView? _playerMediaTitle, _playerMediaSubtitle, _playerPosition, _playerDuration;
    private Button? _playPauseButton, _skipBackButton, _skipForwardButton, _previousButton, _nextButton, _qualityButton, _muteButton;
    private SeekBar? _mediaSeekBar, _volumeSeekBar;
    private bool _syncingMediaSeek;
    private float _lastNonZeroVolume = 1f;
    private long _seekRequestId;
    private Handler? _playerHandler;
    private Action? _playerTick;
    private TextView? _lanStatus;
    private LinearLayout? _lanHostList;
    private EditText? _ip, _port, _pin, _name;
    private ViewerSession? _session;
    private LanScanner? _scanner;
    private global::Android.Net.Wifi.WifiManager.MulticastLock? _multicast;
    private string? _streamId;
    private string _page = "home", _themeId = "menta";
    private TextView? _installedVersionLabel, _updateStatusLabel, _updateProgressLabel;
    private ProgressBar? _updateProgressBar;
    private Button? _updateCheckButton, _updateInstallButton;
    private AndroidUpdateInfo? _availableUpdate;
    private string? _downloadedUpdatePath;
    private bool _updateBusy;
    private global::Android.Graphics.Color C(string value) => global::Android.Graphics.Color.ParseColor(value);
    private global::Android.Graphics.Color Bg => ThemeColor("Background", T.Bg);
    private global::Android.Graphics.Color Surface => ThemeColor("Surface", T.Surface);
    private global::Android.Graphics.Color CardColor => ThemeColor("SurfaceRaised", T.Card);
    private global::Android.Graphics.Color Fg => ThemeColor("Text", T.Text);
    private global::Android.Graphics.Color Muted => ThemeColor("TextMuted", T.Muted);
    private global::Android.Graphics.Color Accent => C(T.Accent);
    private global::Android.Graphics.Color Accent2 => C(T.Accent2);
    private global::Android.Graphics.Color Success => C(T.Success);
    private global::Android.Graphics.Color Warning => C(T.Warning);

    private global::Android.Graphics.Color ThemeColor(string key, string fallback)
    {
        var theme = ColorThemes.Resolve(_themeId);
        if (theme.Id != "menta")
        {
            var palette = ColorThemes.Palette(theme, _darkTheme);
            if (palette.Solids.TryGetValue(key, out var argb))
                return global::Android.Graphics.Color.Argb((int)(argb >> 24), (int)((argb >> 16) & 255), (int)((argb >> 8) & 255), (int)(argb & 255));
        }
        return C(fallback);
    }

    protected override void OnCreate(Bundle? savedInstanceState)
    {
        base.OnCreate(savedInstanceState);
        var prefs = GetSharedPreferences(Prefs, global::Android.Content.FileCreationMode.Private)!;
        var legacyTheme = prefs.GetString("theme", null);
        _darkTheme = prefs.GetString("themeMode", legacyTheme == "light" ? "light" : "dark") != "light";
        _themeId = prefs.GetString("colorTheme", legacyTheme switch
        {
            "ocean" => "ciano",
            "violet" => "violeta",
            "screenflow" or "light" or null => "menta",
            _ => legacyTheme
        }) ?? "menta";
        if (!Themes.Any(x => x.Id == _themeId)) _themeId = "menta";

        _root = new FrameLayout(this);
        _shell = new LinearLayout(this) { Orientation = Orientation.Vertical };
        _shell.SetBackgroundColor(Bg);
        _shell.AddView(BuildHeader(), new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MatchParent, ViewGroup.LayoutParams.WrapContent));
        _content = new FrameLayout(this);
        _shell.AddView(_content, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MatchParent, 0, 1));
        _bottomNav = new LinearLayout(this) { Orientation = Orientation.Horizontal };
        _bottomNav.SetPadding(Dp(8), Dp(7), Dp(8), Dp(11));
        _bottomNav.SetBackgroundColor(Surface);
        _shell.AddView(_bottomNav, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MatchParent, ViewGroup.LayoutParams.WrapContent));
        _root.AddView(_shell, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MatchParent, ViewGroup.LayoutParams.MatchParent));

        _player = new FrameLayout(this) { Visibility = ViewStates.Gone };
        _player.SetBackgroundColor(global::Android.Graphics.Color.Black);
        var surface = new SurfaceView(this) { Clickable = true };
        surface.Holder!.AddCallback(this);
        surface.Click += (_, _) =>
        {
            if (_playerBar is not null)
                _playerBar.Visibility = _playerBar.Visibility == ViewStates.Visible ? ViewStates.Gone : ViewStates.Visible;
        };
        _player.AddView(surface, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MatchParent, ViewGroup.LayoutParams.MatchParent));
        _overlay = Label("Conectando…", 12, global::Android.Graphics.Color.White, true);
        _overlay.SetShadowLayer(4, 0, 0, global::Android.Graphics.Color.Black);
        _overlay.SetPadding(Dp(12), Dp(8), Dp(12), Dp(8));
        _player.AddView(_overlay, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.WrapContent, ViewGroup.LayoutParams.WrapContent, GravityFlags.Top | GravityFlags.Left));
        var close = SmallButton("✕");
        close.Click += (_, _) => StopWatching();
        var closeParams = new FrameLayout.LayoutParams(ViewGroup.LayoutParams.WrapContent, ViewGroup.LayoutParams.WrapContent, GravityFlags.Top | GravityFlags.Right);
        closeParams.SetMargins(0, Dp(5), Dp(7), 0);
        _player.AddView(close, closeParams);
        _playerBar = BuildPlayerControls();
        var barParams = new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MatchParent, ViewGroup.LayoutParams.WrapContent, GravityFlags.Bottom);
        barParams.SetMargins(Dp(8), 0, Dp(8), Dp(8));
        _player.AddView(_playerBar, barParams);
        _root.AddView(_player, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MatchParent, ViewGroup.LayoutParams.MatchParent));
        SetContentView(_root);

        ApplyWindowTheme();
        ShowPage("home");
        StartScanner();
    }

    private LinearLayout BuildHeader()
    {
        var header = new LinearLayout(this) { Orientation = Orientation.Horizontal };
        header.SetGravity(GravityFlags.CenterVertical);
        header.SetPadding(Dp(17), Dp(13), Dp(17), Dp(12));
        _brandLogo = new ImageView(this);
        _brandLogo.SetImageResource(Resource.Mipmap.ic_launcher);
        _brandLogo.SetScaleType(ImageView.ScaleType.FitCenter);
        header.AddView(_brandLogo, new LinearLayout.LayoutParams(Dp(43), Dp(43)) { RightMargin = Dp(10) });
        var brand = new LinearLayout(this) { Orientation = Orientation.Vertical };
        _brandTitle = Label("SCREENFLOW", 18, Fg, true);
        _brandTitle.LetterSpacing = .08f;
        _brandSubtitle = Label("REMOTE • STREAM • CONNECT", 9, Muted, true);
        brand.AddView(_brandTitle);
        brand.AddView(_brandSubtitle);
        header.AddView(brand, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WrapContent, 1));
        var theme = SmallButton("◐ Aparência");
        theme.Click += (_, _) => ShowPage("themes");
        header.AddView(theme);
        return header;
    }

        private void ApplyWindowTheme()
    {
        Window!.SetStatusBarColor(Bg);
        Window.SetNavigationBarColor(Bg);
        Window.DecorView!.SystemUiVisibility = _darkTheme
            ? StatusBarVisibility.Visible
            : (StatusBarVisibility)View.SystemUiFlagLightStatusBar;
        _shell?.SetBackgroundColor(Bg);
        _bottomNav?.SetBackgroundColor(Surface);
        _brandLogo?.SetColorFilter(Accent, global::Android.Graphics.PorterDuff.Mode.SrcIn);
        _brandTitle?.SetTextColor(Fg);
        _brandSubtitle?.SetTextColor(Muted);
    }

        private void ShowPage(string page)
    {
        _page = page;
        _lanStatus = null; _lanHostList = null; _ip = null; _port = null; _pin = null; _name = null;
        _content.RemoveAllViews();
        _bottomNav.RemoveAllViews();
        Nav("⌂", "Início", "home");
        Nav("⌁", "Conexões", "connections");
        Nav("▣", "Mídia", "media");
        Nav("⚙", "Ajustes", "settings");

        var scroll = new ScrollView(this) { FillViewport = true };
        var body = new LinearLayout(this) { Orientation = Orientation.Vertical };
        body.SetPadding(Dp(18), Dp(12), Dp(18), Dp(24));
        scroll.AddView(body);
        _content.AddView(scroll, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MatchParent, ViewGroup.LayoutParams.MatchParent));

        switch (page)
        {
            case "home": BuildHome(body); break;
            case "connections": BuildConnections(body); break;
            case "media": BuildMedia(body); break;
            case "themes": BuildThemes(body); break;
            case "settings": BuildSettings(body); break;
        }
    }

    private void Nav(string glyph, string label, string page)
    {
        var item = new LinearLayout(this) { Orientation = Orientation.Vertical };
        item.SetGravity(GravityFlags.Center);
        item.SetPadding(Dp(4), Dp(4), Dp(4), Dp(3));
        var selected = _page == page;
        item.AddView(Label(glyph, 20, selected ? Accent : Muted, true));
        item.AddView(Label(label, 10, selected ? Fg : Muted, selected));
        item.Click += (_, _) => ShowPage(page);
        _bottomNav.AddView(item, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WrapContent, 1));
    }

    private void BuildHome(LinearLayout body)
    {
        Title(body, "Sua central ScreenFlow", "Acesse seus PCs, transmissões e conexões.");
        var hero = Card(body);
        hero.AddView(Label("TUDO CONECTADO. DO SEU JEITO.", 11, Accent, true));
        hero.AddView(Label("Seu ScreenFlow no bolso.", 22, Fg, true), Top(8));
        hero.AddView(Label("Assista a transmissões do PC pela rede local ou por um endereço alcançável. Personalize a aparência com a paleta oficial.", 13, Muted), Top(7));
        var action = PrimaryButton("Encontrar computadores");
        action.Click += (_, _) => ShowPage("connections");
        hero.AddView(action, Top(13));

        Section(body, "Conectividade", "Estado detectado neste aparelho");
        var network = Card(body);
        network.AddView(Label(_scanner?.LocalAddress is { } ip ? $"Rede local · {ip}" : "Aguardando endereço de rede", 14, Fg, true));
        network.AddView(Label("A busca automática procura os anúncios ScreenFlow UDP 47802 e verifica a porta TCP 47801.", 12, Muted), Top(5));
        var refresh = SmallButton("Atualizar busca");
        refresh.Click += (_, _) => _scanner?.Rescan();
        network.AddView(refresh, Top(9));

        Section(body, "Acesso rápido", "Seus módulos");
        Shortcut(body, "Conexões e rede", "LAN, IP manual, VPN externa e ScreenFlow Network.", "⌁", () => ShowPage("connections"));
        Shortcut(body, "Mídia e HDMI", "Captura externa, USB-C e transmissão mobile.", "▣", () => ShowPage("media"));
        Shortcut(body, "Temas", $"Tema atual: {T.Name}.", "✦", () => ShowPage("themes"));

        Section(body, "Status de recursos", "Disponibilidade real neste APK");
        var status = Card(body);
        Status(status, "Assistir transmissão do PC", "Disponível", Success);
        Status(status, "Descoberta LAN / IP manual", "Disponível", Success);
        Status(status, "Temas e preferências", "Disponível", Success);
        Status(status, "Rede privada SF-NET no Android", "Pendente", Warning);
        Status(status, "Transmitir tela do celular", "Pendente", Warning);
        Status(status, "Captura HDMI UVC", "Pendente", Warning);
    }

    private void BuildConnections(LinearLayout body)
    {
        Title(body, "Conexões", "Escolha um caminho de rede. O app só confirma conexão depois de estabelecer uma sessão real.");
        Section(body, "1 · Rede local", "Descoberta automática no Wi-Fi ou Ethernet compartilhada");
        var lan = Card(body);
        _lanStatus = Label("Procurando computadores ScreenFlow…", 13, Muted);
        lan.AddView(_lanStatus);
        var rescan = SmallButton("Buscar novamente");
        rescan.Click += (_, _) => _scanner?.Rescan();
        lan.AddView(rescan, Top(8));
        _lanHostList = new LinearLayout(this) { Orientation = Orientation.Vertical };
        lan.AddView(_lanHostList, Top(8));
        RenderHosts();

        Section(body, "2 · Conexão direta", "Use IP ou hostname alcançável pelo celular");
        var direct = Card(body);
        var prefs = GetSharedPreferences(Prefs, global::Android.Content.FileCreationMode.Private)!;
        _ip = Field(direct, "IP ou hostname do PC", prefs.GetString("host", ""), global::Android.Text.InputTypes.ClassText);
        _port = Field(direct, "Porta de controle", prefs.GetString("port", DefaultPort.ToString()), global::Android.Text.InputTypes.ClassNumber);
        _pin = Field(direct, "PIN (quando solicitado)", "", global::Android.Text.InputTypes.ClassNumber);
        _name = Field(direct, "Nome exibido", prefs.GetString("name", Build.Model ?? "Celular"), global::Android.Text.InputTypes.ClassText);
        var watch = PrimaryButton("Assistir transmissão");
        watch.Click += (_, _) => Connect(_ip.Text?.Trim() ?? "", int.TryParse(_port.Text, out var p) ? p : DefaultPort, _pin.Text);
        direct.AddView(watch, Top(11));

        Section(body, "3 · Radmin VPN / Tailscale", "VPN externa conectada no Android");
        var vpn = Card(body);
        vpn.AddView(Label("Compatível como caminho IP", 14, Fg, true));
        vpn.AddView(Label("Conecte a VPN pelo aplicativo oficial dela e informe aqui o IP virtual do PC. O ScreenFlow usa a rota existente, mas não instala nem administra essas VPNs.", 12, Muted), Top(6));

        Section(body, "4 · ScreenFlow Network", "Rede privada nativa do ScreenFlow");
        var privateNet = Card(body);
        privateNet.AddView(Label("Cliente Android SF-NET ainda não disponível", 14, Warning, true));
        privateNet.AddView(Label("No Windows, a rede privada depende do serviço ScreenFlow.NetworkService, Wintun e do túnel SF-NET. O APK ainda não tem o cliente equivalente com Android VpnService, descoberta P2P e transporte compatível.", 12, Muted), Top(6));
        privateNet.AddView(Label("Não adianta só abrir o convite: o Android ainda não consegue entrar nessa rede de verdade. Se já houver uma rota IP externa instalada no celular, use a conexão direta acima.", 12, Muted), Top(6));
        Status(privateNet, "ICE / STUN / TURN mobile", "Não integrado", Warning);
        Status(privateNet, "Túnel virtual / VpnService", "Não integrado", Warning);
    }

    private void BuildMedia(LinearLayout body)
    {
        Title(body, "Mídia e dispositivos", "HDMI, USB-C, captura e compartilhamento de tela.");
        Section(body, "HDMI de entrada", "Receber vídeo de console, câmera ou computador");
        var hdmiIn = Card(body);
        hdmiIn.AddView(Label("Capturadora HDMI → USB UVC", 14, Fg, true));
        hdmiIn.AddView(Label("O celular normalmente não recebe vídeo HDMI por um cabo comum. É necessária uma capturadora USB UVC compatível com OTG. Esta versão ainda não tem o driver/decodificador UVC.", 12, Muted), Top(6));
        hdmiIn.AddView(Label(UsbSummary(), 12, Accent), Top(9));
        var usbRefresh = SmallButton("Verificar USB");
        usbRefresh.Click += (_, _) => { if (hdmiIn.ChildCount > 3 && hdmiIn.GetChildAt(3) is TextView text) text.Text = UsbSummary(); };
        hdmiIn.AddView(usbRefresh, Top(8));

        Section(body, "HDMI / USB-C de saída", "Espelhar o celular em TV ou monitor");
        var hdmiOut = Card(body);
        hdmiOut.AddView(Label("Depende do suporte físico do celular", 14, Fg, true));
        hdmiOut.AddView(Label("O aparelho precisa suportar DisplayPort Alt Mode ou uma solução de vídeo USB compatível. Alguns USB-C só carregam e transferem dados. O Android pode espelhar a tela pelo sistema quando o hardware permite.", 12, Muted), Top(6));

        Section(body, "Transmitir a tela do celular", "Enviar a tela Android para o ScreenFlow Desktop");
        var share = Card(body);
        share.AddView(Label("MediaProjection + encoder + protocolo ScreenFlow", 14, Fg, true));
        share.AddView(Label("Ainda falta implementar o serviço de captura, o encoder H.264/HEVC e a sessão host compatível com o protocolo do PC. O Android exige consentimento do sistema para cada sessão de captura.", 12, Muted), Top(6));
        var unavailable = SmallButton("Transmissão mobile ainda não disponível");
        unavailable.Enabled = false;
        share.AddView(unavailable, Top(9));

        Section(body, "USB / ADB / scrcpy", "Espelhamento do Android controlado pelo computador");
        var scrcpy = Card(body);
        scrcpy.AddView(Label("scrcpy roda no computador", 14, Fg, true));
        scrcpy.AddView(Label("A ferramenta espelha e controla o Android pelo PC via USB ou TCP/IP. Não é um modo do APK para conectar o celular ao ScreenFlow e não substitui a rede P2P.", 12, Muted), Top(6));
        var docs = SmallButton("Abrir documentação scrcpy");
        docs.Click += (_, _) => OpenUrl("https://github.com/Genymobile/scrcpy");
        scrcpy.AddView(docs, Top(8));

        Section(body, "Assistir ao PC", "Funcionalidade mobile disponível");
        var viewer = Card(body);
        viewer.AddView(Label("Viewer ScreenFlow", 14, Fg, true));
        viewer.AddView(Label("Vídeo H.264/HEVC pelo MediaCodec, áudio Opus e autenticação do host compartilhados com o desktop.", 12, Muted), Top(6));
        var go = PrimaryButton("Escolher PC para assistir");
        go.Click += (_, _) => ShowPage("connections");
        viewer.AddView(go, Top(9));
    }

    private void BuildThemes(LinearLayout body)
    {
        Title(body, "Aparência", "As mesmas 10 cores e modos claro/escuro do ScreenFlow para PC.");
        Section(body, "Modo de exibição", "O modo muda fundos, superfícies e contraste.");
        var mode = Card(body);
        var modeRow = new LinearLayout(this) { Orientation = Orientation.Horizontal };
        var dark = PrimaryButton(_darkTheme ? "✓ Escuro" : "Escuro");
        var light = PrimaryButton(!_darkTheme ? "✓ Claro" : "Claro");
        dark.Click += (_, _) => SetDarkMode(true);
        light.Click += (_, _) => SetDarkMode(false);
        modeRow.AddView(dark, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WrapContent, 1) { RightMargin = Dp(6) });
        modeRow.AddView(light, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WrapContent, 1) { LeftMargin = Dp(6) });
        mode.AddView(modeRow);

        Section(body, "Cor de destaque", "A logo, os botões, os indicadores e os degradês acompanham a cor escolhida.");
        foreach (var theme in Themes)
        {
            var option = MakeTheme(theme, _darkTheme);
            var card = Card(body);
            var row = new LinearLayout(this) { Orientation = Orientation.Horizontal };
            row.SetGravity(GravityFlags.CenterVertical);
            var preview = new LinearLayout(this) { Orientation = Orientation.Horizontal };
            preview.SetGravity(GravityFlags.CenterVertical);
            preview.SetPadding(Dp(7), Dp(7), Dp(7), Dp(7));
            preview.Background = Rounded(C(option.Bg), 10);
            preview.AddView(new View(this) { Background = Rounded(C(option.Accent), 7) }, new LinearLayout.LayoutParams(Dp(17), Dp(29)) { RightMargin = Dp(4) });
            preview.AddView(new View(this) { Background = Rounded(C(option.Accent2), 7) }, new LinearLayout.LayoutParams(Dp(17), Dp(29)) { RightMargin = Dp(4) });
            preview.AddView(new View(this) { Background = Rounded(C(option.Surface), 7) }, new LinearLayout.LayoutParams(Dp(17), Dp(29)));
            row.AddView(preview, new LinearLayout.LayoutParams(Dp(84), Dp(43)) { RightMargin = Dp(10) });
            var labels = new LinearLayout(this) { Orientation = Orientation.Vertical };
            labels.AddView(Label(theme.Name, 14, Fg, true));
            labels.AddView(Label(theme.Id == "menta" ? "Padrão ScreenFlow" : $"Cor {theme.Name.ToLowerInvariant()}", 10, Muted));
            row.AddView(labels, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WrapContent, 1));
            var apply = SmallButton(_themeId == theme.Id ? "Ativo" : "Aplicar", primary: _themeId != theme.Id);
            apply.Click += (_, _) => SetTheme(theme.Id);
            row.AddView(apply);
            card.AddView(row);
        }
        var note = Card(body);
        note.AddView(Label("A seleção fica salva no aparelho. A logo do aplicativo recebe o tom ativo, sem precisar trocar o arquivo do ícone.", 12, Muted));
    }

        private void BuildSettings(LinearLayout body)
    {
        Title(body, "Ajustes", "Preferências locais do aplicativo.");
        var prefs = GetSharedPreferences(Prefs, global::Android.Content.FileCreationMode.Private)!;
        var profile = Card(body);
        profile.AddView(Label("Perfil do dispositivo", 14, Fg, true));
        _name = Field(profile, "Nome exibido para outros dispositivos", prefs.GetString("name", Build.Model ?? "Celular"), global::Android.Text.InputTypes.ClassText);
        var save = PrimaryButton("Salvar nome");
        save.Click += (_, _) =>
        {
            prefs.Edit()!.PutString("name", _name.Text?.Trim() ?? "Celular")!.Apply();
            Toast.MakeText(this, "Nome salvo neste aparelho.", ToastLength.Short)!.Show();
        };
        profile.AddView(save, Top(9));

        Section(body, "Aparência", "Tema ativo");
        var appearance = Card(body);
        appearance.AddView(Label(T.Name, 14, Fg, true));
        var themes = SmallButton("Alterar tema");
        themes.Click += (_, _) => ShowPage("themes");
        appearance.AddView(themes, Top(8));

        Section(body, "Atualizações", "Baixe e instale a versão oficial diretamente pelo aplicativo.");
        var updates = Card(body);
        var installed = InstalledAppVersion();
        _installedVersionLabel = Label($"Versão instalada: {installed.Name} (código {installed.Code})", 12, Muted);
        updates.AddView(_installedVersionLabel);
        _updateStatusLabel = Label("Consulte o GitHub para verificar se existe uma versão mais recente.", 12, Fg);
        updates.AddView(_updateStatusLabel, Top(8));
        _updateProgressBar = new ProgressBar(this, null, global::Android.Resource.Attribute.ProgressBarStyleHorizontal)
        {
            Indeterminate = false,
            Max = 100,
            Progress = 0,
            Visibility = ViewStates.Gone
        };
        updates.AddView(_updateProgressBar, Top(7));
        _updateProgressLabel = Label("", 10, Muted);
        updates.AddView(_updateProgressLabel, Top(3));
        _updateCheckButton = PrimaryButton("Verificar atualizações");
        _updateCheckButton.Click += async (_, _) => await CheckForUpdatesAsync();
        updates.AddView(_updateCheckButton, Top(10));
        _updateInstallButton = SmallButton("Baixar e instalar", primary: true);
        _updateInstallButton.Visibility = ViewStates.Gone;
        _updateInstallButton.Click += async (_, _) => await DownloadAndInstallUpdateAsync();
        updates.AddView(_updateInstallButton, Top(8));
        updates.AddView(Label("A instalação é feita pelo instalador oficial do Android e exige sua confirmação. O aplicativo não desinstala a si mesmo; a atualização substitui a versão anterior e preserva os dados.", 11, Muted), Top(9));

        Section(body, "Sobre o ScreenFlow", "Aplicativo Android");
        var about = Card(body);
        about.AddView(Label("ScreenFlow Mobile", 14, Fg, true));
        about.AddView(Label("Esta versão assiste às transmissões do PC e descobre computadores na rede local. Transmissão da tela do celular, rede privada SF-NET/VpnService e captura HDMI UVC ainda exigem implementação nativa.", 12, Muted), Top(6));
        var repository = SmallButton("Abrir repositório");
        repository.Click += (_, _) => OpenUrl("https://github.com/Morfy3D/ScreenFlow");
        about.AddView(repository, Top(8));
    }

    private (long Code, string Name) InstalledAppVersion()
    {
        var info = PackageManager!.GetPackageInfo(PackageName!, PackageInfoFlags.MetaData)!;
        return (GetPackageVersionCode(info), info.VersionName ?? "desconhecida");
    }

    private static long GetPackageVersionCode(PackageInfo info)
    {
        return Build.VERSION.SdkInt >= BuildVersionCodes.P
            ? info.LongVersionCode
            : info.VersionCode;
    }

    private async Task CheckForUpdatesAsync()
    {
        if (_updateBusy || _updateStatusLabel is null) return;
        _updateBusy = true;
        _availableUpdate = null;
        _updateInstallButton!.Visibility = ViewStates.Gone;
        _updateCheckButton!.Enabled = false;
        _updateStatusLabel.Text = "Consultando a última release do GitHub…";
        _updateProgressBar!.Visibility = ViewStates.Gone;
        _updateProgressLabel!.Text = "";
        try
        {
            var update = await _updater.CheckLatestAsync();
            var installed = InstalledAppVersion();
            if (update.VersionCode <= installed.Code)
            {
                _updateStatusLabel.Text = $"Você já está atualizado. Versão instalada: {installed.Name}.";
                Toast.MakeText(this, "O ScreenFlow já está na versão mais recente.", ToastLength.Short)!.Show();
                return;
            }

            _availableUpdate = update;
            _updateStatusLabel.Text = $"Nova versão disponível: {update.VersionName} (código {update.VersionCode}).\nAPK: {update.ApkSize / 1024.0 / 1024.0:0.0} MB.";
            _updateInstallButton.Text = "Baixar e instalar " + update.VersionName;
            _updateInstallButton.Visibility = ViewStates.Visible;
            Toast.MakeText(this, "Há uma atualização disponível.", ToastLength.Short)!.Show();
        }
        catch (Exception exception)
        {
            _updateStatusLabel.Text = "Não foi possível verificar atualizações: " + exception.Message;
        }
        finally
        {
            _updateBusy = false;
            _updateCheckButton.Enabled = true;
        }
    }

    private async Task DownloadAndInstallUpdateAsync()
    {
        if (_updateBusy || _availableUpdate is null || _updateStatusLabel is null) return;
        _updateBusy = true;
        _updateInstallButton!.Enabled = false;
        _updateCheckButton!.Enabled = false;
        try
        {
            var update = _availableUpdate;
            var path = _downloadedUpdatePath;
            if (string.IsNullOrWhiteSpace(path) || !File.Exists(path))
            {
                _updateStatusLabel.Text = "Baixando APK oficial do GitHub…";
                _updateProgressBar!.Visibility = ViewStates.Visible;
                _updateProgressBar.Indeterminate = false;
                _updateProgressBar.Progress = 0;
                var destination = Path.Combine(CacheDir!.AbsolutePath, "ScreenFlow-Android-update.apk");
                var progress = new Progress<UpdateDownloadProgress>(value =>
                {
                    if (_updateProgressBar is null || _updateProgressLabel is null) return;
                    var percent = value.TotalBytes > 0 ? (int)Math.Clamp(value.ReceivedBytes * 100 / value.TotalBytes, 0, 100) : 0;
                    _updateProgressBar.Progress = percent;
                    _updateProgressLabel.Text = $"{value.ReceivedBytes / 1024.0 / 1024.0:0.0} / {value.TotalBytes / 1024.0 / 1024.0:0.0} MB";
                });
                path = await _updater.DownloadApkAsync(update, destination, progress);
                _downloadedUpdatePath = path;
            }

            _updateStatusLabel.Text = "Validando identidade e versão do APK…";
            var archive = PackageManager!.GetPackageArchiveInfo(path, PackageInfoFlags.MetaData);
            if (archive is null || !string.Equals(archive.PackageName, PackageName, StringComparison.Ordinal))
                throw new InvalidDataException("O APK baixado não pertence ao aplicativo ScreenFlow.");
            var archiveVersionCode = GetPackageVersionCode(archive);
            if (archiveVersionCode != update.VersionCode || !string.Equals(archive.VersionName, update.VersionName, StringComparison.Ordinal))
                throw new InvalidDataException("A versão interna do APK não corresponde aos metadados publicados.");

            var installed = InstalledAppVersion();
            if (archiveVersionCode <= installed.Code)
            {
                _updateStatusLabel.Text = "O APK publicado não é mais recente que a versão instalada.";
                return;
            }

            if (Build.VERSION.SdkInt >= BuildVersionCodes.O && !PackageManager.CanRequestPackageInstalls())
            {
                _updateStatusLabel.Text = "Permita que o ScreenFlow instale atualizações. Depois volte aqui e toque em Instalar atualização.";
                var settings = new Intent(global::Android.Provider.Settings.ActionManageUnknownAppSources,
                    global::Android.Net.Uri.Parse("package:" + PackageName));
                StartActivity(settings);
                _updateInstallButton.Text = "Instalar atualização";
                return;
            }

            BeginPackageInstall(path);
            _updateStatusLabel.Text = "APK validado. Confirme a atualização na janela do Android.";
            _updateProgressLabel!.Text = "O aplicativo será atualizado por cima da versão atual; seus dados serão mantidos.";
        }
        catch (Exception exception)
        {
            _updateStatusLabel.Text = "Falha ao preparar a atualização: " + exception.Message;
            _updateProgressLabel!.Text = "Nenhum aplicativo foi removido.";
        }
        finally
        {
            _updateBusy = false;
            _updateInstallButton.Enabled = true;
            _updateCheckButton.Enabled = true;
        }
    }

    private void BeginPackageInstall(string apkPath)
    {
        var installer = PackageManager!.PackageInstaller!;
        var parameters = new PackageInstaller.SessionParams(PackageInstallMode.FullInstall);
        parameters.SetAppPackageName(PackageName);
        parameters.SetSize(new FileInfo(apkPath).Length);
        var sessionId = installer.CreateSession(parameters);

        using (var session = installer.OpenSession(sessionId))
        using (var input = File.OpenRead(apkPath))
        using (var output = session.OpenWrite("base.apk", 0, input.Length))
        {
            input.CopyTo(output);
            session.Fsync(output);
        }

        var callback = new Intent(this, typeof(AndroidInstallStatusReceiver));
        var flags = PendingIntentFlags.UpdateCurrent;
        if (Build.VERSION.SdkInt >= BuildVersionCodes.S) flags |= PendingIntentFlags.Mutable;
        using var statusIntent = PendingIntent.GetBroadcast(this, sessionId, callback, flags);
        using var commitSession = installer.OpenSession(sessionId);
        commitSession.Commit(statusIntent.IntentSender);
    }


    private void Shortcut(LinearLayout parent, string title, string description, string glyph, Action action)
    {
        var card = Card(parent);
        var row = new LinearLayout(this) { Orientation = Orientation.Horizontal };
        row.SetGravity(GravityFlags.CenterVertical);
        row.AddView(Label(glyph, 22, Accent, true), new LinearLayout.LayoutParams(Dp(40), ViewGroup.LayoutParams.WrapContent));
        var texts = new LinearLayout(this) { Orientation = Orientation.Vertical };
        texts.AddView(Label(title, 14, Fg, true));
        texts.AddView(Label(description, 11, Muted), Top(3));
        row.AddView(texts, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WrapContent, 1));
        var open = SmallButton("Abrir");
        open.Click += (_, _) => action();
        row.AddView(open);
        card.AddView(row);
    }

    private void Title(LinearLayout body, string title, string subtitle)
    {
        body.AddView(Label(title, 24, Fg, true));
        body.AddView(Label(subtitle, 12, Muted), Top(5));
    }

    private void Section(LinearLayout body, string title, string subtitle)
    {
        body.AddView(Label(title, 16, Fg, true), Top(18));
        body.AddView(Label(subtitle, 11, Muted), Top(2));
    }

    private LinearLayout Card(LinearLayout parent)
    {
        var card = new LinearLayout(this) { Orientation = Orientation.Vertical };
        card.SetPadding(Dp(14), Dp(13), Dp(14), Dp(13));
        card.Background = Rounded(CardColor, 15);
        parent.AddView(card, Top(9));
        return card;
    }

    private void Status(LinearLayout parent, string label, string value, global::Android.Graphics.Color color)
    {
        var row = new LinearLayout(this) { Orientation = Orientation.Horizontal };
        row.SetGravity(GravityFlags.CenterVertical);
        row.AddView(Label(label, 11, Fg), new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WrapContent, 1));
        row.AddView(Label(value, 11, color, true));
        parent.AddView(row, Top(7));
    }

    private void StartScanner()
    {
        try
        {
            var wifi = ApplicationContext!.GetSystemService(WifiService) as global::Android.Net.Wifi.WifiManager;
            _multicast = wifi?.CreateMulticastLock("screenflow");
            _multicast?.SetReferenceCounted(false);
            _multicast?.Acquire();
        }
        catch { }
        _scanner = new LanScanner();
        _scanner.Changed += () => RunOnUiThread(RenderHosts);
        _scanner.Start();
        var timer = new Handler(Looper.MainLooper!);
        void Tick() { if (!IsFinishing && !IsDestroyed) RenderHosts(); timer.PostDelayed(Tick, 3000); }
        timer.PostDelayed(Tick, 3000);
    }

    private void RenderHosts()
    {
        if (_lanHostList is null || _lanStatus is null || _scanner is null) return;
        var hosts = _scanner.Hosts;
        _lanHostList.RemoveAllViews();
        _lanStatus.Text = _scanner.LocalAddress is null ? "Conecte o celular ao Wi-Fi da mesma rede do PC."
            : hosts.Count == 0 ? $"Procurando em {_scanner.LocalAddress}… Inicie uma transmissão no PC."
            : $"{hosts.Count} computador(es) encontrado(s).";
        foreach (var host in hosts)
        {
            var row = new LinearLayout(this) { Orientation = Orientation.Horizontal };
            row.SetGravity(GravityFlags.CenterVertical);
            row.SetPadding(Dp(10), Dp(10), Dp(7), Dp(10));
            row.Background = Rounded(Surface, 12);
            row.AddView(new View(this) { Background = Rounded(host.Announced ? Success : Muted, 6) },
                new LinearLayout.LayoutParams(Dp(9), Dp(9)) { RightMargin = Dp(8) });
            var texts = new LinearLayout(this) { Orientation = Orientation.Vertical };
            texts.AddView(Label(host.Name, 12, Fg, true));
            texts.AddView(Label($"{host.Address}:{host.Port}{(host.PinRequired ? " · PIN" : "")}", 10, Muted));
            row.AddView(texts, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WrapContent, 1));
            var watch = SmallButton("Assistir", primary: true);
            watch.Click += (_, _) =>
            {
                _streamId = host.Stream;
                if (host.PinRequired)
                    _ = Ask("PIN do PC", $"{host.Name} pede o PIN que aparece na transmissão.", true)
                        .ContinueWith(t => { if (t.Result is { Length: > 0 } pin) RunOnUiThread(() => Connect(host.Address, host.Port, pin)); });
                else Connect(host.Address, host.Port, null);
            };
            row.AddView(watch);
            _lanHostList.AddView(row, Top(7));
        }
    }

    private string UsbSummary()
    {
        try
        {
            var usb = GetSystemService(UsbService) as global::Android.Hardware.Usb.UsbManager;
            var devices = usb?.DeviceList?.Values;
            if (devices is null || !devices.Any()) return "Nenhum dispositivo USB conectado detectado. Uma capturadora UVC exige OTG.";
            return "USB detectado: " + string.Join(" · ", devices.Select(d => $"VID {d.VendorId:X4} / PID {d.ProductId:X4}")) + ". Captura UVC não integrada.";
        }
        catch (Exception e) { return $"Não foi possível consultar USB: {e.Message}"; }
    }

    private void Connect(string host, int port, string? pin)
    {
        if (host.Length == 0) { Toast.MakeText(this, "Informe o IP ou hostname do PC.", ToastLength.Short)!.Show(); return; }
        if (port is <= 0 or >= 65536) port = DefaultPort;
        var prefs = GetSharedPreferences(Prefs, global::Android.Content.FileCreationMode.Private)!;
        var name = string.IsNullOrWhiteSpace(_name?.Text) ? prefs.GetString("name", Build.Model ?? "Celular") : _name?.Text?.Trim();
        prefs.Edit()!.PutString("host", host)!.PutString("port", port.ToString())!.PutString("name", name)!.Apply();
        var size = Resources!.DisplayMetrics!;
        var initialVolume = Math.Clamp(prefs.GetInt("viewerVolume", 100), 0, 100) / 100f;
        var options = new ViewerOptions(host, port, string.IsNullOrWhiteSpace(name) ? "Celular" : name!, string.IsNullOrWhiteSpace(pin) ? null : pin.Trim(),
            initialVolume, VideoDecoder.Supported(), Math.Max(size.WidthPixels, size.HeightPixels), Math.Min(size.WidthPixels, size.HeightPixels), 60, StreamId: _streamId);
        var session = new ViewerSession(options)
        {
            PinProvider = _ => Ask("PIN do PC", "O computador pediu um PIN.", true),
            HostIdentityProvider = check => Confirm(check),
            HostKeys = new PrefsHostKeys(GetSharedPreferences("hostkeys", global::Android.Content.FileCreationMode.Private)!),
        };
        session.StateChanged += (state, message) => RunOnUiThread(() =>
        {
            _overlay.Text = $"{state}: {message}";
            UpdatePlayerUi();
            if (state is ConnectionState.Error or ConnectionState.Closed) StopWatching();
        });
        session.StatisticsUpdated += stats => RunOnUiThread(() =>
        {
            _overlay.Text = $"{stats.Fps:0} fps · {stats.LatencyMs:0} ms";
            UpdatePlayerUi();
        });
        session.RemoteChanged += () => RunOnUiThread(UpdatePlayerUi);
        session.ConfigChanged += _ => RunOnUiThread(UpdatePlayerUi);
        _session = session;
        _lastNonZeroVolume = initialVolume > 0 ? initialVolume : 1f;
        RequestedOrientation = ScreenOrientation.SensorLandscape;
        Window!.AddFlags(WindowManagerFlags.KeepScreenOn | WindowManagerFlags.Fullscreen);
        _shell.Visibility = ViewStates.Gone;
        _player.Visibility = ViewStates.Visible;
        if (_playerBar is not null) _playerBar.Visibility = ViewStates.Visible;
        UpdatePlayerUi();
        StartPlayerRefresh();
        session.Start();
    }

    private LinearLayout BuildPlayerControls()
    {
        var panel = new LinearLayout(this) { Orientation = Orientation.Vertical };
        panel.SetPadding(Dp(12), Dp(9), Dp(12), Dp(8));
        var bg = new global::Android.Graphics.Drawables.GradientDrawable();
        bg.SetColor(global::Android.Graphics.Color.Argb(236, 10, 15, 29));
        bg.SetCornerRadius(Dp(16));
        bg.SetStroke(Dp(1), global::Android.Graphics.Color.Argb(90, 255, 255, 255));
        panel.Background = bg;

        var heading = new LinearLayout(this) { Orientation = Orientation.Horizontal };
        heading.SetGravity(GravityFlags.CenterVertical);
        var info = new LinearLayout(this) { Orientation = Orientation.Vertical };
        _playerMediaTitle = Label("AO VIVO · ScreenFlow", 13, global::Android.Graphics.Color.White, true);
        _playerMediaSubtitle = Label("Aguardando dados da transmissão…", 10, global::Android.Graphics.Color.Rgb(175, 187, 205));
        info.AddView(_playerMediaTitle);
        info.AddView(_playerMediaSubtitle, Top(2));
        heading.AddView(info, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WrapContent, 1));
        _qualityButton = SmallButton("Qualidade");
        _qualityButton.Click += (_, _) => ShowQualityPicker();
        heading.AddView(_qualityButton);
        panel.AddView(heading);

        _playerTimelineRow = new LinearLayout(this) { Orientation = Orientation.Horizontal };
        _playerTimelineRow.SetGravity(GravityFlags.CenterVertical);
        _playerPosition = Label("00:00", 10, global::Android.Graphics.Color.White, true);
        _playerDuration = Label("LIVE", 10, global::Android.Graphics.Color.White, true);
        _playerTimelineRow.AddView(_playerPosition, new LinearLayout.LayoutParams(Dp(42), ViewGroup.LayoutParams.WrapContent));
        _mediaSeekBar = new SeekBar(this) { Max = 1000, Progress = 0 };
        _mediaSeekBar.ProgressChanged += (_, e) =>
        {
            if (e.FromUser && _playerPosition is not null && _session?.Media is { } media)
            {
                var end = media.SeekEndSeconds > media.SeekStartSeconds ? media.SeekEndSeconds : media.DurationSeconds;
                var start = media.SeekStartSeconds;
                _playerPosition.Text = FormatTime(start + (end - start) * e.Progress / 1000.0);
            }
        };
        _mediaSeekBar.StopTrackingTouch += (_, _) => CommitMediaSeek();
        _playerTimelineRow.AddView(_mediaSeekBar, new LinearLayout.LayoutParams(0, Dp(34), 1));
        _playerTimelineRow.AddView(_playerDuration, new LinearLayout.LayoutParams(Dp(48), ViewGroup.LayoutParams.WrapContent) { LeftMargin = Dp(4) });
        panel.AddView(_playerTimelineRow, Top(4));

        var controls = new LinearLayout(this) { Orientation = Orientation.Horizontal };
        controls.SetGravity(GravityFlags.CenterVertical);
        _skipBackButton = SmallButton("−10");
        _skipBackButton.Click += (_, _) => SendMediaCommand(MediaCommandMessage.SkipBy, delta: -10);
        _previousButton = SmallButton("⏮");
        _previousButton.Click += (_, _) => SendMediaCommand(MediaCommandMessage.Previous);
        _playPauseButton = SmallButton("▶", primary: true);
        _playPauseButton.Click += (_, _) => SendMediaCommand(MediaCommandMessage.PlayPause);
        _nextButton = SmallButton("⏭");
        _nextButton.Click += (_, _) => SendMediaCommand(MediaCommandMessage.Next);
        _skipForwardButton = SmallButton("+10");
        _skipForwardButton.Click += (_, _) => SendMediaCommand(MediaCommandMessage.SkipBy, delta: 10);
        controls.AddView(_skipBackButton);
        controls.AddView(_previousButton, new LinearLayout.LayoutParams(Dp(39), ViewGroup.LayoutParams.WrapContent) { LeftMargin = Dp(3) });
        controls.AddView(_playPauseButton, new LinearLayout.LayoutParams(Dp(48), ViewGroup.LayoutParams.WrapContent) { LeftMargin = Dp(3), RightMargin = Dp(3) });
        controls.AddView(_nextButton, new LinearLayout.LayoutParams(Dp(39), ViewGroup.LayoutParams.WrapContent) { RightMargin = Dp(3) });
        controls.AddView(_skipForwardButton);

        var volumeIcon = Label("🔊", 16, global::Android.Graphics.Color.White, true);
        controls.AddView(volumeIcon, new LinearLayout.LayoutParams(Dp(25), ViewGroup.LayoutParams.WrapContent) { LeftMargin = Dp(9) });
        _volumeSeekBar = new SeekBar(this) { Max = 100, Progress = 100 };
        _volumeSeekBar.ProgressChanged += (_, e) =>
        {
            if (!e.FromUser || _session is null) return;
            var volume = e.Progress / 100f;
            _session.Volume = volume;
            if (volume > 0) _lastNonZeroVolume = volume;
            GetSharedPreferences(Prefs, global::Android.Content.FileCreationMode.Private)!.Edit()!.PutInt("viewerVolume", e.Progress)!.Apply();
        };
        controls.AddView(_volumeSeekBar, new LinearLayout.LayoutParams(0, Dp(34), 1));
        _muteButton = SmallButton("🔊");
        _muteButton.Click += (_, _) =>
        {
            if (_session is null) return;
            var next = _session.Volume > 0 ? 0f : _lastNonZeroVolume;
            if (_session.Volume > 0) _lastNonZeroVolume = _session.Volume;
            _session.Volume = next;
            if (_volumeSeekBar is not null) _volumeSeekBar.Progress = (int)Math.Round(next * 100);
            GetSharedPreferences(Prefs, global::Android.Content.FileCreationMode.Private)!.Edit()!.PutInt("viewerVolume", (int)Math.Round(next * 100))!.Apply();
        };
        controls.AddView(_muteButton, new LinearLayout.LayoutParams(Dp(40), ViewGroup.LayoutParams.WrapContent) { LeftMargin = Dp(3) });
        var hide = SmallButton("⤢");
        hide.Click += (_, _) =>
        {
            if (_playerBar is not null) _playerBar.Visibility = ViewStates.Gone;
            Toast.MakeText(this, "Toque no vídeo para mostrar os controles.", ToastLength.Short)!.Show();
        };
        controls.AddView(hide, new LinearLayout.LayoutParams(Dp(43), ViewGroup.LayoutParams.WrapContent) { LeftMargin = Dp(4) });
        panel.AddView(controls, Top(5));
        return panel;
    }

    private void StartPlayerRefresh()
    {
        _playerHandler ??= new Handler(Looper.MainLooper!);
        _playerTick ??= () =>
        {
            if (_session is null || _player.Visibility != ViewStates.Visible) return;
            UpdatePlayerUi();
            _playerHandler?.PostDelayed(_playerTick, 500);
        };
        _playerHandler.PostDelayed(_playerTick, 250);
    }

    private void StopPlayerRefresh()
    {
        if (_playerHandler is not null && _playerTick is not null) _playerHandler.RemoveCallbacks(_playerTick);
    }

    private void UpdatePlayerUi()
    {
        var session = _session;
        if (session is null || _playerMediaTitle is null) return;
        var media = session.Media;
        var state = session.RemoteState;
        var config = session.Config;
        var hasMedia = media.Available;
        _playerMediaTitle.Text = hasMedia
            ? (string.IsNullOrWhiteSpace(media.Title) ? media.AppName : media.Title)
            : $"AO VIVO · {session.HostName}";
        _playerMediaSubtitle!.Text = hasMedia
            ? $"{media.AppName}{(string.IsNullOrWhiteSpace(media.Artist) ? "" : " · " + media.Artist)}"
            : config is null ? "Transmissão do computador" : $"{config.Width}×{config.Height} · {config.Fps} FPS · {config.Codec}";
        var canControlMedia = session.RemoteAvailable && state.CanControlMedia && hasMedia;
        var canSeek = canControlMedia && media.CanSeek && session.HostConfirmsSeek && media.DurationSeconds > 0;
        _playerTimelineRow!.Visibility = canSeek ? ViewStates.Visible : ViewStates.Gone;
        _skipBackButton!.Enabled = canControlMedia && media.CanSeek && session.HostConfirmsSeek;
        _skipForwardButton!.Enabled = _skipBackButton.Enabled;
        _previousButton!.Enabled = canControlMedia && media.CanPrevious;
        _nextButton!.Enabled = canControlMedia && media.CanNext;
        _playPauseButton!.Enabled = canControlMedia && media.CanPlayPause;
        _playPauseButton.Text = media.Playing ? "Ⅱ" : "▶";
        _qualityButton!.Enabled = session.RemoteAvailable && state.CanChangeQuality;
        var quality = config is not null ? $"{config.Width}×{config.Height} · {config.Fps} FPS" : state.Resolution.Length > 0 ? $"{state.Resolution} · {state.Fps} FPS" : "Qualidade";
        _qualityButton.Text = quality;
        if (_volumeSeekBar is not null && !_volumeSeekBar.Pressed)
            _volumeSeekBar.Progress = (int)Math.Round(session.Volume * 100);
        if (_muteButton is not null) _muteButton.Text = session.Volume <= 0.001f ? "🔇" : "🔊";
        if (canSeek && _mediaSeekBar is not null && !_mediaSeekBar.Pressed)
        {
            var start = media.SeekStartSeconds;
            var end = media.SeekEndSeconds > start ? media.SeekEndSeconds : media.DurationSeconds;
            var pos = Math.Clamp(session.MediaPosition, start, end);
            _syncingMediaSeek = true;
            _mediaSeekBar.Progress = end > start ? (int)Math.Round((pos - start) / (end - start) * 1000) : 0;
            _syncingMediaSeek = false;
            _playerPosition!.Text = FormatTime(pos);
            _playerDuration!.Text = FormatTime(end);
        }
    }

    private static string FormatTime(double seconds)
    {
        var time = TimeSpan.FromSeconds(Math.Max(0, double.IsFinite(seconds) ? seconds : 0));
        return time.TotalHours >= 1 ? $"{(int)time.TotalHours}:{time.Minutes:00}:{time.Seconds:00}" : $"{(int)time.TotalMinutes:00}:{time.Seconds:00}";
    }

    private void CommitMediaSeek()
    {
        if (_session is not { } session || _mediaSeekBar is null) return;
        var media = session.Media;
        if (!session.RemoteAvailable || !session.RemoteState.CanControlMedia || !media.CanSeek || !session.HostConfirmsSeek) return;
        var start = media.SeekStartSeconds;
        var end = media.SeekEndSeconds > start ? media.SeekEndSeconds : media.DurationSeconds;
        if (end <= start) return;
        var position = start + (end - start) * _mediaSeekBar.Progress / 1000.0;
        SendMediaCommand(MediaCommandMessage.Seek, position: position);
    }

    private async void SendMediaCommand(string command, double position = 0, double delta = 0)
    {
        var session = _session;
        if (session is null) return;
        var ok = await session.SendMediaCommandAsync(command, position, Interlocked.Increment(ref _seekRequestId), delta);
        RunOnUiThread(() =>
        {
            if (!ok) Toast.MakeText(this, "O host não permite esse controle de mídia.", ToastLength.Short)!.Show();
            UpdatePlayerUi();
        });
    }

    private void ShowQualityPicker()
    {
        var session = _session;
        if (session is null || !session.RemoteAvailable || !session.RemoteState.CanChangeQuality)
        {
            Toast.MakeText(this, "O host não liberou a alteração de qualidade.", ToastLength.Short)!.Show();
            return;
        }
        var state = session.RemoteState;
        var options = state.CameraQualities.Length > 0
            ? state.CameraQualities
            : state.Resolutions.SelectMany(resolution => state.FrameRates.Select(fps => new RemoteQuality(resolution, fps))).ToArray();
        options = options.DistinctBy(q => (q.Resolution, q.Fps)).ToArray();
        if (options.Length == 0)
        {
            Toast.MakeText(this, "O host não informou outras qualidades disponíveis.", ToastLength.Short)!.Show();
            return;
        }
        var labels = options.Select(q => $"{q.Resolution} · {q.Fps} FPS").ToArray();
        var builder = new AlertDialog.Builder(this);
        builder.SetTitle("Qualidade da transmissão");
        builder.SetMessage("A mudança de qualidade vale para todos que estão assistindo a esta transmissão.");
        builder.SetItems(labels, (dialog, e) => { _ = ApplyQualityAsync(options[e.Which], false); });
        builder.SetNeutralButton("Automática", (_, _) =>
        {
            var current = options.FirstOrDefault(q => q.Resolution == state.Resolution && q.Fps == state.Fps) ?? options[0];
            _ = ApplyQualityAsync(current, true);
        });
        builder.SetNegativeButton("Fechar", (_, _) => { });
        builder.Show();
    }

    private async Task ApplyQualityAsync(RemoteQuality quality, bool adaptive)
    {
        var session = _session;
        if (session is null) return;
        var ok = await session.RequestQualityAsync(quality.Resolution, quality.Fps, adaptive);
        RunOnUiThread(() =>
        {
            Toast.MakeText(this, ok ? "Pedido de qualidade enviado." : "O host recusou a alteração de qualidade.", ToastLength.Short)!.Show();
            UpdatePlayerUi();
        });
    }

    private void StopWatching()
    {
        StopPlayerRefresh();
        var session = _session;
        _session = null;
        if (session is not null) _ = session.DisposeAsync().AsTask();
        RequestedOrientation = ScreenOrientation.Unspecified;
        Window!.ClearFlags(WindowManagerFlags.KeepScreenOn | WindowManagerFlags.Fullscreen);
        _player.Visibility = ViewStates.Gone;
        _shell.Visibility = ViewStates.Visible;
        ShowPage("connections");
    }

    private void SetTheme(string id)
    {
        if (!Themes.Any(x => x.Id == id)) return;
        _themeId = id;
        GetSharedPreferences(Prefs, global::Android.Content.FileCreationMode.Private)!.Edit()!
            .PutString("colorTheme", id)!.PutString("themeMode", _darkTheme ? "dark" : "light")!.Apply();
        ApplyWindowTheme();
        ShowPage("themes");
        Toast.MakeText(this, $"Cor {T.Name} aplicada.", ToastLength.Short)!.Show();
    }

    private void SetDarkMode(bool dark)
    {
        _darkTheme = dark;
        GetSharedPreferences(Prefs, global::Android.Content.FileCreationMode.Private)!.Edit()!
            .PutString("colorTheme", _themeId)!.PutString("themeMode", dark ? "dark" : "light")!.Apply();
        ApplyWindowTheme();
        ShowPage("themes");
    }

    private void OpenUrl(string url)
    {
        try { StartActivity(new Intent(Intent.ActionView, global::Android.Net.Uri.Parse(url))); }
        catch { Toast.MakeText(this, "Não foi possível abrir o link.", ToastLength.Short)!.Show(); }
    }

        private Task<bool> Confirm(HostIdentityCheck check)
    {
        if (check.Decision is HostTrustDecision.Match or HostTrustDecision.New) return Task.FromResult(true);
        var result = new TaskCompletionSource<bool>();
        RunOnUiThread(() => new AlertDialog.Builder(this).SetTitle("Identidade do PC")!
            .SetMessage($"{check.HostName} ({check.Address})\nImpressão digital: {check.Fingerprint ?? "não informada"}\nAnterior: {check.PreviousFingerprint ?? "—"}\n\nA chave mudou. Conectar mesmo assim?")!
            .SetPositiveButton("Conectar", (_, _) => result.TrySetResult(true))!
            .SetNegativeButton("Cancelar", (_, _) => result.TrySetResult(false))!
            .SetOnCancelListener(new CancelListener(() => result.TrySetResult(false)))!.Show());
        return result.Task;
    }

    private Task<string?> Ask(string title, string message, bool numeric)
    {
        var result = new TaskCompletionSource<string?>();
        RunOnUiThread(() =>
        {
            var input = new EditText(this) { InputType = numeric ? global::Android.Text.InputTypes.ClassNumber : global::Android.Text.InputTypes.ClassText };
            new AlertDialog.Builder(this).SetTitle(title)!.SetMessage(message)!.SetView(input)!
                .SetPositiveButton("OK", (_, _) => result.TrySetResult(input.Text))!
                .SetNegativeButton("Cancelar", (_, _) => result.TrySetResult(null))!
                .SetOnCancelListener(new CancelListener(() => result.TrySetResult(null)))!.Show();
        });
        return result.Task;
    }

    private int Dp(int value) => (int)(value * Resources!.DisplayMetrics!.Density + .5f);
    private global::Android.Graphics.Drawables.GradientDrawable Rounded(global::Android.Graphics.Color color, int radius)
    {
        var d = new global::Android.Graphics.Drawables.GradientDrawable();
        d.SetColor(color); d.SetCornerRadius(Dp(radius)); return d;
    }
    private TextView Label(string text, float size, global::Android.Graphics.Color color, bool bold = false)
    {
        var label = new TextView(this) { Text = text, TextSize = size };
        label.SetTextColor(color);
        if (bold) label.SetTypeface(null, global::Android.Graphics.TypefaceStyle.Bold);
        return label;
    }
    private Button SmallButton(string text, bool primary = false)
    {
        var b = new Button(this) { Text = text, TextSize = 12, Background = primary ? Gradient() : Rounded(Surface, 11) };
        b.SetAllCaps(false); b.SetTextColor(primary ? global::Android.Graphics.Color.White : Accent);
        b.SetPadding(Dp(9), Dp(3), Dp(9), Dp(3)); b.SetMinimumHeight(Dp(37)); return b;
    }
    private Button PrimaryButton(string text)
    {
        var b = new Button(this) { Text = text, TextSize = 15, Background = Gradient() };
        b.SetAllCaps(false); b.SetTextColor(global::Android.Graphics.Color.White); b.SetPadding(Dp(12), Dp(8), Dp(12), Dp(8)); return b;
    }
    private global::Android.Graphics.Drawables.GradientDrawable Gradient()
    {
        var d = new global::Android.Graphics.Drawables.GradientDrawable(global::Android.Graphics.Drawables.GradientDrawable.Orientation.LeftRight!, [Accent.ToArgb(), Accent2.ToArgb()]);
        d.SetCornerRadius(Dp(13)); return d;
    }
    private EditText Field(LinearLayout parent, string hint, string? value, global::Android.Text.InputTypes type)
    {
        var e = new EditText(this) { Hint = hint, Text = value, InputType = type, Background = Rounded(Surface, 11) };
        e.SetSingleLine(true); e.SetTextColor(Fg); e.SetHintTextColor(Muted); e.SetPadding(Dp(12), Dp(9), Dp(12), Dp(9));
        parent.AddView(e, Top(8)); return e;
    }
    private LinearLayout.LayoutParams Top(int dp) => new(ViewGroup.LayoutParams.MatchParent, ViewGroup.LayoutParams.WrapContent) { TopMargin = Dp(dp) };

    public override void OnBackPressed()
    {
        if (_session is not null) StopWatching();
        else if (_page != "home") ShowPage("home");
        else base.OnBackPressed();
    }
    protected override void OnResume()
    {
        base.OnResume();
        if (_page == "settings" && _downloadedUpdatePath is not null && File.Exists(_downloadedUpdatePath)
            && Build.VERSION.SdkInt >= BuildVersionCodes.O && PackageManager!.CanRequestPackageInstalls())
        {
            if (_updateStatusLabel is not null) _updateStatusLabel.Text = "Permissão concedida. O APK já está baixado e pronto para instalar.";
            if (_updateInstallButton is not null) _updateInstallButton.Text = "Instalar atualização";
        }
    }

    protected override void OnDestroy()
    {
        StopPlayerRefresh();
        _scanner?.Dispose();
        try { _multicast?.Release(); } catch { }
        if (_session is not null) _ = _session.DisposeAsync().AsTask();
        base.OnDestroy();
    }
    public void SurfaceCreated(ISurfaceHolder holder) => VideoOutput.Surface = holder.Surface;
    public void SurfaceChanged(ISurfaceHolder holder, global::Android.Graphics.Format format, int width, int height) { }
    public void SurfaceDestroyed(ISurfaceHolder holder) => VideoOutput.Surface = null;

    private sealed class PrefsHostKeys(global::Android.Content.ISharedPreferences prefs) : IHostKeyStore
    {
        public byte[]? Find(string key) => prefs.GetString(key, null) is { Length: > 0 } value ? Convert.FromBase64String(value) : null;
        public void Pin(string key, byte[] publicKey) => prefs.Edit()!.PutString(key, Convert.ToBase64String(publicKey))!.Apply();
    }
    private sealed class CancelListener(Action action) : Java.Lang.Object, global::Android.Content.IDialogInterfaceOnCancelListener
    {
        public void OnCancel(global::Android.Content.IDialogInterface? dialog) => action();
    }
}