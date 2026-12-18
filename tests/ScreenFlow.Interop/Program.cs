using System.Globalization;
using ScreenFlow.Core.Media;
using ScreenFlow.Core.Security;
using ScreenFlow.Infrastructure.Session;

// Quem assiste da 1.8.5 (o ViewerSession de verdade, sem janela: quadros pela CPU, som só no medidor) contra um host que
// o teste em Rust abriu. Uso: ScreenFlow.Interop viewer <porta> <pin>. Escreve uma linha por fato ("state …", "identity …",
// "frame …", "stats …", "audio …") e sai com 0 quando viu vídeo, estatísticas e som, ou com 1 depois de 40 s.
CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;
if (args.Length < 3 || args[0] != "viewer")
{
    Console.Error.WriteLine("uso: ScreenFlow.Interop viewer <porta> <pin>");
    return 2;
}
var port = int.Parse(args[1]);
var pin = args[2];
var output = new object();
void Say(string line)
{
    lock (output) Console.WriteLine(line);
}

var options = new ViewerOptions("127.0.0.1", port, "Viewer C#", null, 1f, [VideoCodec.H264], 1920, 1080, 60, AudioOutput: false);
var frames = 0;
var statsSeen = false;
var pinAsks = 0;
var keys = new MemoryKeys();
await using var session = new ViewerSession(options)
{
    PinProvider = again =>
    {
        Interlocked.Increment(ref pinAsks);
        Say($"pin {(again ? 1 : 0)}");
        return Task.FromResult<string?>(pin);
    },
    HostIdentityProvider = check =>
    {
        Say($"identity {check.Decision} {check.Fingerprint ?? "-"}");
        return Task.FromResult(true);
    },
    HostKeys = keys,
};
session.StateChanged += (state, text) => Say($"state {state} {text}");
session.FrameReady += frame =>
{
    if (Interlocked.Increment(ref frames) != 5) return;
    var at = frame.Height / 2 * frame.Stride + frame.Width / 2 * 4;
    Say($"frame {frame.Width} {frame.Height} {frame.Pixels[at + 2]} {frame.Pixels[at + 1]} {frame.Pixels[at]}");
};
session.StatisticsUpdated += stats =>
{
    if (stats.Fps <= 0 || statsSeen) return;
    statsSeen = true;
    Say($"stats {stats.Codec} {stats.Width} {stats.Height}");
};
session.Start();

var deadline = DateTime.UtcNow + TimeSpan.FromSeconds(40);
while (DateTime.UtcNow < deadline)
{
    var updates = session.AudioMeter?.Updates ?? 0;
    if (Volatile.Read(ref frames) >= 5 && statsSeen && updates >= 10)
    {
        Say($"audio {updates} {session.AudioMeter!.Level:R}");
        Say($"fingerprint {session.HostFingerprint ?? "-"}");
        Say("ok");
        return 0;
    }
    await Task.Delay(50);
}
Say($"timeout frames={frames} stats={statsSeen} audio={session.AudioMeter?.Updates ?? 0} state={session.State}");
return 1;

sealed class MemoryKeys : IHostKeyStore
{
    private readonly Dictionary<string, byte[]> _keys = new();
    public byte[]? Find(string key) => _keys.GetValueOrDefault(key);
    public void Pin(string key, byte[] publicKey) => _keys[key] = publicKey;
}
