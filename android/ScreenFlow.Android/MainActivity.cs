using Android.App;
using Android.Content;
using Android.Content.PM;
using Android.OS;
using Android.Views;
using Android.Widget;
using ScreenFlow.Core.Media;
using ScreenFlow.Core.Security;
using ScreenFlow.Infrastructure.Media;
using ScreenFlow.Infrastructure.Session;

namespace ScreenFlow.Android;

[Activity(Name = "com.morfy3d.screenflow.MainActivity", Label = "ScreenFlow", MainLauncher = true, Exported = true, Icon = "@mipmap/ic_launcher", Theme = "@android:style/Theme.DeviceDefault.NoActionBar",
    ConfigurationChanges = ConfigChanges.Orientation | ConfigChanges.ScreenSize | ConfigChanges.ScreenLayout | ConfigChanges.Keyboard | ConfigChanges.KeyboardHidden)]
public sealed class MainActivity : Activity, ISurfaceHolderCallback
{
    private const string Prefs = "screenflow";
    private const int DefaultPort = 47801;

    private sealed record ThemeOption(string Id, string Name, string Bg, string Surface, string Card, string Text, string Muted, string Accent, string Accent2, string Success, string Warning);
    private static readonly ThemeOption[] Themes =
    [
        new("screenflow", "ScreenFlow", "#071525", "#0D2033", "#102A40", "#F4F9FF", "#A9BFD3", "#22E0D0", "#8B6CFF", "#43D9A3", "#F3B85C"),
        new("ocean", "Ocean", "#071A27", "#0B2B3B", "#10394B", "#F0FAFF", "#9FC2D2", "#36C6E8", "#3D8BFF", "#4ED4B0", "#F4BF62"),
        new("violet", "Violet", "#100D23", "#1B1635", "#26204A", "#F7F3FF", "#B8AED7", "#B49BFF", "#8B6CFF", "#62D8BC", "#F3B86A"),
        new("light", "Claro", "#F2F5FA", "#FFFFFF", "#E8EEF6", "#17243A", "#65758B", "#087F91", "#6550C8", "#168A65", "#A66A12")
    ];

    private FrameLayout _root = null!, _content = null!, _player = null!;
    private LinearLayout _shell = null!, _bottomNav = null!;
    private TextView _overlay = null!;
    private TextView? _lanStatus;
    private LinearLayout? _lanHostList;
    private EditText? _ip, _port, _pin, _name;
    private ViewerSession? _session;
    private LanScanner? _scanner;
    private global::Android.Net.Wifi.WifiManager.MulticastLock? _multicast;
    private string? _streamId;
    private string _page = "home", _themeId = "screenflow";
    private ThemeOption T => Themes.First(x => x.Id == _themeId);
    private global::Android.Graphics.Color C(string value) => global::Android.Graphics.Color.ParseColor(value);
    private global::Android.Graphics.Color Bg => C(T.Bg);
    private global::Android.Graphics.Color Surface => C(T.Surface);
    private global::Android.Graphics.Color CardColor => C(T.Card);
    private global::Android.Graphics.Color Fg => C(T.Text);
    private global::Android.Graphics.Color Muted => C(T.Muted);
    private global::Android.Graphics.Color Accent => C(T.Accent);
    private global::Android.Graphics.Color Accent2 => C(T.Accent2);
    private global::Android.Graphics.Color Success => C(T.Success);
    private global::Android.Graphics.Color Warning => C(T.Warning);

    protected override void OnCreate(Bundle? savedInstanceState)
    {
        base.OnCreate(savedInstanceState);
        var prefs = GetSharedPreferences(Prefs, global::Android.Content.FileCreationMode.Private)!;
        _themeId = prefs.GetString("theme", "screenflow") ?? "screenflow";
        if (!Themes.Any(x => x.Id == _themeId)) _themeId = "screenflow";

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
        var surface = new SurfaceView(this);
        surface.Holder!.AddCallback(this);
        _player.AddView(surface, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MatchParent, ViewGroup.LayoutParams.MatchParent));
        _overlay = Label("Conectando…", 12, global::Android.Graphics.Color.White);
        _overlay.SetShadowLayer(4, 0, 0, global::Android.Graphics.Color.Black);
        _overlay.SetPadding(Dp(12), Dp(8), Dp(12), Dp(8));
        _player.AddView(_overlay, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.WrapContent, ViewGroup.LayoutParams.WrapContent, GravityFlags.Top | GravityFlags.Left));
        var close = SmallButton("Fechar");
        close.Click += (_, _) => StopWatching();
        _player.AddView(close, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.WrapContent, ViewGroup.LayoutParams.WrapContent, GravityFlags.Top | GravityFlags.Right));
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
        header.SetPadding(Dp(17), Dp(15), Dp(17), Dp(12));
        var logo = new ImageView(this);
        logo.SetImageResource(Resource.Mipmap.ic_launcher);
        logo.SetScaleType(ImageView.ScaleType.FitCenter);
        header.AddView(logo, new LinearLayout.LayoutParams(Dp(43), Dp(43)) { RightMargin = Dp(10) });
        var brand = new LinearLayout(this) { Orientation = Orientation.Vertical };
        var title = Label("SCREENFLOW", 18, Fg, true);
        title.LetterSpacing = .08f;
        brand.AddView(title);
        brand.AddView(Label("REMOTE • STREAM • CONNECT", 9, Muted, true));
        header.AddView(brand, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WrapContent, 1));
        var theme = SmallButton("◐ Tema");
        theme.Click += (_, _) => ShowPage("themes");
        header.AddView(theme);
        return header;
    }

    private void ApplyWindowTheme()
    {
        Window!.SetStatusBarColor(Bg);
        Window.SetNavigationBarColor(Bg);
        Window.DecorView!.SystemUiVisibility = _themeId == "light"
            ? (StatusBarVisibility)View.SystemUiFlagLightStatusBar : StatusBarVisibility.Visible;
        _shell?.SetBackgroundColor(Bg);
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
        Title(body, "Temas", "Escolha as cores do ScreenFlow no celular.");
        foreach (var theme in Themes)
        {
            var card = Card(body);
            var row = new LinearLayout(this) { Orientation = Orientation.Horizontal };
            row.SetGravity(GravityFlags.CenterVertical);
            var preview = new LinearLayout(this) { Orientation = Orientation.Horizontal };
            preview.SetPadding(Dp(7), Dp(7), Dp(7), Dp(7));
            preview.Background = Rounded(C(theme.Bg), 10);
            preview.AddView(new View(this) { Background = Rounded(C(theme.Accent), 7) }, new LinearLayout.LayoutParams(Dp(17), Dp(29)) { RightMargin = Dp(4) });
            preview.AddView(new View(this) { Background = Rounded(C(theme.Accent2), 7) }, new LinearLayout.LayoutParams(Dp(17), Dp(29)) { RightMargin = Dp(4) });
            preview.AddView(new View(this) { Background = Rounded(C(theme.Surface), 7) }, new LinearLayout.LayoutParams(Dp(17), Dp(29)));
            row.AddView(preview, new LinearLayout.LayoutParams(Dp(84), Dp(43)) { RightMargin = Dp(10) });
            var labels = new LinearLayout(this) { Orientation = Orientation.Vertical };
            labels.AddView(Label(theme.Name, 14, Fg, true));
            labels.AddView(Label(theme.Id == "screenflow" ? "Paleta oficial" : theme.Id == "light" ? "Tema claro" : "Tema escuro", 10, Muted));
            row.AddView(labels, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WrapContent, 1));
            var apply = SmallButton(_themeId == theme.Id ? "Ativo" : "Aplicar", primary: _themeId != theme.Id);
            apply.Click += (_, _) => SetTheme(theme.Id);
            row.AddView(apply);
            card.AddView(row);
        }
        var note = Card(body);
        note.AddView(Label("A escolha fica salva no aparelho e é reaplicada quando o aplicativo abre novamente.", 12, Muted));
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

        Section(body, "Sobre o ScreenFlow", "Aplicativo Android");
        var about = Card(body);
        about.AddView(Label("ScreenFlow Mobile", 14, Fg, true));
        about.AddView(Label("Esta versão assiste às transmissões do PC e descobre computadores na rede local. Transmissão da tela do celular, rede privada SF-NET/VpnService e captura HDMI UVC ainda exigem implementação nativa.", 12, Muted), Top(6));
        var repository = SmallButton("Abrir repositório");
        repository.Click += (_, _) => OpenUrl("https://github.com/Morfy3D/ScreenFlow");
        about.AddView(repository, Top(8));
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
        var options = new ViewerOptions(host, port, string.IsNullOrWhiteSpace(name) ? "Celular" : name!, string.IsNullOrWhiteSpace(pin) ? null : pin.Trim(),
            1f, VideoDecoder.Supported(), Math.Max(size.WidthPixels, size.HeightPixels), Math.Min(size.WidthPixels, size.HeightPixels), 60, StreamId: _streamId);
        var session = new ViewerSession(options)
        {
            PinProvider = _ => Ask("PIN do PC", "O computador pediu um PIN.", true),
            HostIdentityProvider = check => Confirm(check),
            HostKeys = new PrefsHostKeys(GetSharedPreferences("hostkeys", global::Android.Content.FileCreationMode.Private)!),
        };
        session.StateChanged += (state, message) => RunOnUiThread(() =>
        {
            _overlay.Text = $"{state}: {message}";
            if (state is ConnectionState.Error or ConnectionState.Closed) StopWatching();
        });
        session.StatisticsUpdated += stats => RunOnUiThread(() => _overlay.Text = $"{stats.Fps:0} fps · {stats.LatencyMs:0} ms");
        _session = session;
        RequestedOrientation = ScreenOrientation.SensorLandscape;
        Window!.AddFlags(WindowManagerFlags.KeepScreenOn | WindowManagerFlags.Fullscreen);
        _shell.Visibility = ViewStates.Gone;
        _player.Visibility = ViewStates.Visible;
        session.Start();
    }

    private void StopWatching()
    {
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
        GetSharedPreferences(Prefs, global::Android.Content.FileCreationMode.Private)!.Edit()!.PutString("theme", id)!.Apply();
        ApplyWindowTheme();
        ShowPage("themes");
        Toast.MakeText(this, $"Tema {T.Name} aplicado.", ToastLength.Short)!.Show();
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
    protected override void OnDestroy()
    {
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