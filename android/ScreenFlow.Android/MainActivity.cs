using Android.App;
using Android.Content.PM;
using Android.OS;
using Android.Views;
using Android.Widget;
using ScreenFlow.Core.Media;
using ScreenFlow.Core.Security;
using ScreenFlow.Infrastructure.Media;
using ScreenFlow.Infrastructure.Session;

namespace ScreenFlow.Android;

/// <summary>
/// Tela única: endereço do PC, porta, PIN e nome; "Assistir" abre a transmissão em tela cheia (deitado). O vídeo vai do
/// MediaCodec direto para a SurfaceView. Voltar fecha a transmissão.
/// </summary>
[Activity(Name = "com.morfy3d.screenflow.MainActivity", Label = "ScreenFlow", MainLauncher = true, Exported = true, Icon = "@mipmap/ic_launcher", Theme = "@android:style/Theme.DeviceDefault.NoActionBar",
    ConfigurationChanges = ConfigChanges.Orientation | ConfigChanges.ScreenSize | ConfigChanges.ScreenLayout | ConfigChanges.Keyboard | ConfigChanges.KeyboardHidden)]
public sealed class MainActivity : Activity, ISurfaceHolderCallback
{
    private const string Prefs = "screenflow";
    private static readonly global::Android.Graphics.Color Bg = global::Android.Graphics.Color.ParseColor("#090E1C");
    private static readonly global::Android.Graphics.Color Surface = global::Android.Graphics.Color.ParseColor("#16213F");
    private static readonly global::Android.Graphics.Color Text = global::Android.Graphics.Color.ParseColor("#EAF0FF");
    private static readonly global::Android.Graphics.Color Muted = global::Android.Graphics.Color.ParseColor("#8C9BC0");
    private static readonly global::Android.Graphics.Color Mint = global::Android.Graphics.Color.ParseColor("#2EE6A6");
    private static readonly global::Android.Graphics.Color Cyan = global::Android.Graphics.Color.ParseColor("#22D3EE");
    private static readonly global::Android.Graphics.Color Violet = global::Android.Graphics.Color.ParseColor("#8B6CFF");
    private static readonly global::Android.Graphics.Color Amber = global::Android.Graphics.Color.ParseColor("#FFB547");

    private LinearLayout _form = null!;
    private ScrollView _home = null!;
    private LinearLayout _list = null!;
    private LinearLayout _manual = null!;
    private FrameLayout _player = null!;
    private EditText _host = null!, _port = null!, _pin = null!, _name = null!;
    private TextView _status = null!, _overlay = null!, _scanText = null!;
    private ViewerSession? _session;
    private LanScanner? _scanner;
    private global::Android.Net.Wifi.WifiManager.MulticastLock? _multicast;
    private string? _streamId;

    protected override void OnCreate(Bundle? savedInstanceState)
    {
        base.OnCreate(savedInstanceState);
        Window!.SetStatusBarColor(Bg);
        Window.SetNavigationBarColor(Bg);
        var prefs = GetSharedPreferences(Prefs, global::Android.Content.FileCreationMode.Private)!;
        var root = new FrameLayout(this);
        root.SetBackgroundColor(Bg);

        _form = new LinearLayout(this) { Orientation = Orientation.Vertical };
        _form.SetPadding(Dp(20), Dp(28), Dp(20), Dp(28));
        var title = Label("ScreenFlow", 30, Text, bold: true);
        title.Paint!.SetShader(new global::Android.Graphics.LinearGradient(0, 0, Dp(190), 0, Cyan, Violet, global::Android.Graphics.Shader.TileMode.Clamp!));
        _form.AddView(title);
        _form.AddView(Label("Assista às transmissões dos PCs da sua rede", 14, Muted));

        var header = new LinearLayout(this) { Orientation = Orientation.Horizontal };
        header.SetGravity(GravityFlags.CenterVertical);
        header.SetPadding(0, Dp(24), 0, Dp(8));
        var section = Label("Na sua rede", 18, Text, bold: true);
        header.AddView(section, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WrapContent, 1));
        var refresh = SmallButton("Buscar de novo");
        refresh.Click += (_, _) => { _scanner?.Rescan(); _scanText.Text = "Procurando…"; };
        header.AddView(refresh);
        _form.AddView(header);
        _scanText = Label("Procurando PCs com o ScreenFlow…", 13, Muted);
        _form.AddView(_scanText);
        _list = new LinearLayout(this) { Orientation = Orientation.Vertical };
        _list.SetPadding(0, Dp(8), 0, 0);
        _form.AddView(_list);

        // Conectar por IP: escondido até a pessoa pedir (fallback para quando a busca não acha).
        var toggle = Label("Conectar por IP ▾", 15, Cyan, bold: true);
        toggle.SetPadding(0, Dp(24), 0, Dp(8));
        _form.AddView(toggle);
        _manual = new LinearLayout(this) { Orientation = Orientation.Vertical, Visibility = ViewStates.Gone };
        _form.AddView(_manual);
        toggle.Click += (_, _) => _manual.Visibility = _manual.Visibility == ViewStates.Visible ? ViewStates.Gone : ViewStates.Visible;
        _host = Field(_manual, "IP do PC (ex.: 192.168.0.10)", prefs.GetString("host", ""), global::Android.Text.InputTypes.ClassText);
        _port = Field(_manual, "Porta", prefs.GetString("port", "47801"), global::Android.Text.InputTypes.ClassNumber);
        _pin = Field(_manual, "PIN (se o PC pedir)", "", global::Android.Text.InputTypes.ClassNumber);
        var watch = MainButton("Assistir");
        watch.Click += (_, _) => { _streamId = null; Connect(_host.Text?.Trim() ?? "", int.TryParse(_port.Text, out var p) ? p : 47801, _pin.Text); };
        _manual.AddView(watch);

        var nameTitle = Label("Seu nome", 13, Muted);
        nameTitle.SetPadding(0, Dp(24), 0, 0);
        _form.AddView(nameTitle);
        _name = Field(_form, "Como os outros veem você", prefs.GetString("name", Build.Model ?? "Celular"), global::Android.Text.InputTypes.ClassText);
        _status = Label("", 13, Amber);
        _status.SetPadding(0, Dp(12), 0, 0);
        _form.AddView(_status);

        _home = new ScrollView(this);
        _home.AddView(_form);

        _player = new FrameLayout(this) { Visibility = ViewStates.Gone };
        _player.SetBackgroundColor(global::Android.Graphics.Color.Black);
        var surface = new SurfaceView(this);
        surface.Holder!.AddCallback(this);
        _player.AddView(surface, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MatchParent, ViewGroup.LayoutParams.MatchParent, GravityFlags.Center));
        _overlay = new TextView(this) { TextSize = 12 };
        _overlay.SetTextColor(global::Android.Graphics.Color.White);
        _overlay.SetShadowLayer(4, 0, 0, global::Android.Graphics.Color.Black);
        _overlay.SetPadding(Dp(12), Dp(8), Dp(12), Dp(8));
        _player.AddView(_overlay, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.WrapContent, ViewGroup.LayoutParams.WrapContent, GravityFlags.Top | GravityFlags.Left));

        root.AddView(_home);
        root.AddView(_player);
        SetContentView(root);
        StartScanner();
    }

    private void StartScanner()
    {
        try
        {
            // Sem esta trava, muitos celulares jogam fora o broadcast do Wi-Fi (o anúncio do PC).
            var wifi = ApplicationContext!.GetSystemService(WifiService) as global::Android.Net.Wifi.WifiManager;
            _multicast = wifi?.CreateMulticastLock("screenflow");
            _multicast?.SetReferenceCounted(false);
            _multicast?.Acquire();
        }
        catch { }
        _scanner = new LanScanner();
        _scanner.Changed += () => RunOnUiThread(RenderHosts);
        _scanner.Start();
        var timer = new global::Android.OS.Handler(Looper.MainLooper!);
        void Tick() { RenderHosts(); timer.PostDelayed(Tick, 3000); }
        timer.PostDelayed(Tick, 3000);
    }

    private void RenderHosts()
    {
        if (_scanner is null) return;
        var hosts = _scanner.Hosts;
        _list.RemoveAllViews();
        _scanText.Text = _scanner.LocalAddress is null
            ? "Conecte o celular ao Wi-Fi da mesma rede do PC."
            : hosts.Count == 0 ? $"Procurando na rede {_scanner.LocalAddress}… Comece uma transmissão no PC." : $"{hosts.Count} encontrado(s) na rede";
        foreach (var host in hosts)
        {
            var card = new LinearLayout(this) { Orientation = Orientation.Horizontal };
            card.SetGravity(GravityFlags.CenterVertical);
            card.SetPadding(Dp(16), Dp(14), Dp(12), Dp(14));
            card.Background = Rounded(Surface, 16);
            var dot = new View(this) { Background = Rounded(host.Announced ? Mint : Muted, 6) };
            card.AddView(dot, new LinearLayout.LayoutParams(Dp(10), Dp(10)) { RightMargin = Dp(12) });
            var texts = new LinearLayout(this) { Orientation = Orientation.Vertical };
            texts.AddView(Label(host.Name, 16, Text, bold: true));
            texts.AddView(Label($"{host.Detail}{(host.PinRequired ? " · 🔒 PIN" : "")}\n{host.Address}", 12, Muted));
            card.AddView(texts, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WrapContent, 1));
            var go = SmallButton("Assistir", primary: true);
            go.Click += (_, _) =>
            {
                _streamId = host.Stream;
                if (host.PinRequired)
                    _ = Ask("PIN do PC", $"{host.Name} pede um PIN (aparece na tela de transmissão do PC).", numeric: true)
                        .ContinueWith(t => { if (t.Result is { Length: > 0 } pin) RunOnUiThread(() => Connect(host.Address, host.Port, pin)); });
                else Connect(host.Address, host.Port, null);
            };
            card.AddView(go);
            _list.AddView(card, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MatchParent, ViewGroup.LayoutParams.WrapContent) { BottomMargin = Dp(10) });
        }
    }

    private int Dp(int value) => (int)(value * Resources!.DisplayMetrics!.Density + 0.5f);

    private static global::Android.Graphics.Drawables.GradientDrawable Rounded(global::Android.Graphics.Color color, int radiusDp)
    {
        var d = new global::Android.Graphics.Drawables.GradientDrawable();
        d.SetColor(color);
        d.SetCornerRadius(radiusDp * global::Android.Content.Res.Resources.System!.DisplayMetrics!.Density);
        return d;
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
        var button = new Button(this) { Text = text, TextSize = 13, Background = primary ? Gradient() : Rounded(Surface, 12) };
        button.SetAllCaps(false);
        button.SetTextColor(primary ? global::Android.Graphics.Color.White : Cyan);
        button.SetPadding(Dp(16), Dp(6), Dp(16), Dp(6));
        button.SetMinHeight(0);
        button.SetMinimumHeight(Dp(38));
        return button;
    }

    private Button MainButton(string text)
    {
        var button = new Button(this) { Text = text, TextSize = 16, Background = Gradient() };
        button.SetAllCaps(false);
        button.SetTextColor(global::Android.Graphics.Color.White);
        return button;
    }

    private global::Android.Graphics.Drawables.GradientDrawable Gradient()
    {
        var d = new global::Android.Graphics.Drawables.GradientDrawable(global::Android.Graphics.Drawables.GradientDrawable.Orientation.LeftRight!, [Cyan.ToArgb(), Violet.ToArgb()]);
        d.SetCornerRadius(Dp(12));
        return d;
    }

    private EditText Field(LinearLayout parent, string hint, string? value, global::Android.Text.InputTypes type)
    {
        var field = new EditText(this) { Hint = hint, Text = value, InputType = type, Background = Rounded(Surface, 12) };
        field.SetSingleLine(true);
        field.SetTextColor(Text);
        field.SetHintTextColor(Muted);
        field.SetPadding(Dp(14), Dp(12), Dp(14), Dp(12));
        parent.AddView(field, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MatchParent, ViewGroup.LayoutParams.WrapContent) { TopMargin = Dp(8), BottomMargin = Dp(4) });
        return field;
    }

    private void Connect(string host, int port, string? pin)
    {
        if (host.Length == 0) { _status.Text = "Digite o IP do PC."; return; }
        if (port is <= 0 or >= 65536) port = 47801;
        GetSharedPreferences(Prefs, global::Android.Content.FileCreationMode.Private)!.Edit()!
            .PutString("host", host)!.PutString("port", port.ToString())!.PutString("name", _name.Text)!.Apply();

        var size = Resources!.DisplayMetrics!;
        var options = new ViewerOptions(host, port, string.IsNullOrWhiteSpace(_name.Text) ? "Celular" : _name.Text!.Trim(),
            string.IsNullOrWhiteSpace(pin) ? null : pin.Trim(), 1f, VideoDecoder.Supported(),
            Math.Max(size.WidthPixels, size.HeightPixels), Math.Min(size.WidthPixels, size.HeightPixels), 60, StreamId: _streamId);
        var session = new ViewerSession(options)
        {
            PinProvider = _ => Ask("PIN do PC", "O PC pediu um PIN.", numeric: true),
            HostIdentityProvider = check => Confirm(check),
            HostKeys = new PrefsHostKeys(GetSharedPreferences("hostkeys", global::Android.Content.FileCreationMode.Private)!),
        };
        session.StateChanged += (state, message) => RunOnUiThread(() =>
        {
            _overlay.Text = $"{state}: {message}";
            _status.Text = message;
            if (state is ConnectionState.Error or ConnectionState.Closed) ShowForm();
        });
        session.StatisticsUpdated += stats => RunOnUiThread(() => _overlay.Text = $"{stats.Fps:0} fps · {stats.LatencyMs:0} ms");
        _session = session;
        RequestedOrientation = ScreenOrientation.SensorLandscape;
        Window!.AddFlags(WindowManagerFlags.KeepScreenOn | WindowManagerFlags.Fullscreen);
        _home.Visibility = ViewStates.Gone;
        _player.Visibility = ViewStates.Visible;
        session.Start();
    }

    private void ShowForm()
    {
        var session = _session;
        _session = null;
        if (session is not null) _ = session.DisposeAsync().AsTask();
        RequestedOrientation = ScreenOrientation.Unspecified;
        Window!.ClearFlags(WindowManagerFlags.KeepScreenOn | WindowManagerFlags.Fullscreen);
        _player.Visibility = ViewStates.Gone;
        _home.Visibility = ViewStates.Visible;
    }

    public override void OnBackPressed()
    {
        if (_session is not null) ShowForm();
        else base.OnBackPressed();
    }

    protected override void OnDestroy()
    {
        _scanner?.Dispose();
        try { _multicast?.Release(); } catch { }
        if (_session is not null) _ = _session.DisposeAsync().AsTask();
        base.OnDestroy();
    }

    /// <summary>Mesma regra do PC: host conhecido entra; chave diferente ou host antigo só com a confirmação da pessoa.</summary>
    private Task<bool> Confirm(HostIdentityCheck check)
    {
        if (check.Decision is HostTrustDecision.Match or HostTrustDecision.New) return Task.FromResult(true);
        var result = new TaskCompletionSource<bool>();
        RunOnUiThread(() => new AlertDialog.Builder(this)
            .SetTitle("Identidade do PC")!
            .SetMessage($"{check.HostName} ({check.Address})\nImpressão digital: {check.Fingerprint ?? "não informada"}\nAnterior: {check.PreviousFingerprint ?? "—"}\n\nConectar mesmo assim?")!
            .SetPositiveButton("Conectar", (_, _) => result.TrySetResult(true))!
            .SetNegativeButton("Cancelar", (_, _) => result.TrySetResult(false))!
            .SetOnCancelListener(new CancelListener(() => result.TrySetResult(false)))!
            .Show());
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
                .SetOnCancelListener(new CancelListener(() => result.TrySetResult(null)))!
                .Show();
        });
        return result.Task;
    }

    public void SurfaceCreated(ISurfaceHolder holder) => VideoOutput.Surface = holder.Surface;
    public void SurfaceChanged(ISurfaceHolder holder, global::Android.Graphics.Format format, int width, int height) { }
    public void SurfaceDestroyed(ISurfaceHolder holder) => VideoOutput.Surface = null;

    /// <summary>Chaves dos PCs já vistos (como no PC): uma chave que muda depois exige confirmação.</summary>
    private sealed class PrefsHostKeys(global::Android.Content.ISharedPreferences prefs) : IHostKeyStore
    {
        public byte[]? Find(string key) => prefs.GetString(key, null) is { Length: > 0 } text ? Convert.FromBase64String(text) : null;
        public void Pin(string key, byte[] publicKey) => prefs.Edit()!.PutString(key, Convert.ToBase64String(publicKey))!.Apply();
    }

    private sealed class CancelListener(Action action) : Java.Lang.Object, global::Android.Content.IDialogInterfaceOnCancelListener
    {
        public void OnCancel(global::Android.Content.IDialogInterface? dialog) => action();
    }
}
