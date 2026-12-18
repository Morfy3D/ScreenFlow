using System.Globalization;
using ScreenFlow.Core.Media;
using System.Net;
using ScreenFlow.Core.Room;
using ScreenFlow.Core.Security;
using ScreenFlow.Infrastructure.Room;
using ScreenFlow.Infrastructure.Session;

// Quem assiste da 1.8.5 (o ViewerSession de verdade, sem janela: quadros pela CPU, som só no medidor) contra um host que
// o teste em Rust abriu. Uso: ScreenFlow.Interop viewer <porta> <pin>. Escreve uma linha por fato ("state …", "identity …",
// "frame …", "stats …", "audio …") e sai com 0 quando viu vídeo, estatísticas e som, ou com 1 depois de 40 s.
CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;
var output = new object();
void Say(string line)
{
    lock (output) Console.WriteLine(line);
}
if (args.Length >= 3 && args[0] == "room") return await RoomAsync(int.Parse(args[1]), args[2], args.Length > 3 ? args[3] : null);
if (args.Length < 3 || args[0] != "viewer")
{
    Console.Error.WriteLine("uso: ScreenFlow.Interop viewer <porta> <pin> | room <porta da sala em Rust> <id em Rust> [convite]");
    return 2;
}
var port = int.Parse(args[1]);
var pin = args[2];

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

// A sala da rede da 1.8.5 contra a sala em Rust (127.0.0.1): entra pelo IP, vê a outra, conversa (com o convite, tudo
// lacrado com a chave da sala privada), avisa que está digitando, reage, recebe a reação, exclui a própria mensagem e
// sai. Linhas: "self", "peer <id> <nome>", "sent <id>", "chat <id> <texto>", "reacted", "reaction <emoji> <quantos>",
// "deleted", "ok".
async Task<int> RoomAsync(int rustPort, string rustId, string? inviteCode)
{
    var self = Guid.NewGuid();
    using var signer = SpaceSigner.Create();
    await using var room = new NetworkRoom(self, 0, new RoomLocalState("Sala C#")) { BroadcastTargets = () => [], SigningKey = signer.PublicKeyText };
    room.ControlSigner = signer;
    if (inviteCode is not null)
    {
        if (!RoomInvite.TryParse(inviteCode, out var invite)) { Say("convite inválido"); return 3; }
        room.UsePrivateRoom(invite);
    }
    var rust = Guid.Parse(rustId);
    var heard = new TaskCompletionSource<RoomChatMessage>(TaskCreationOptions.RunContinuationsAsynchronously);
    var reacted = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
    room.MessageReceived += message =>
    {
        if (message.AuthorId != rust) return;
        Say($"chat {message.AuthorId:N} {message.AuthorName}|{message.Text}");
        heard.TrySetResult(message);
    };
    RoomChatMessage? mine = null;
    room.ReactionsChanged += (author, id) =>
    {
        if (mine is null || author != self || id != mine.MessageId) return;
        foreach (var (emoji, count, _) in room.Reactions.For(author, id, self)) Say($"reaction {emoji} {count}");
        reacted.TrySetResult(true);
    };
    room.Start();
    if (room.Error is { } error) { Say($"erro {error}"); return 4; }
    Say($"self {self:N}");
    room.AddManualPeer(IPAddress.Loopback, rustPort);
    var deadline = DateTime.UtcNow + TimeSpan.FromSeconds(30);
    while (DateTime.UtcNow < deadline && !room.Peers.Any(p => p.Id == rust)) await Task.Delay(50);
    if (room.Peers.FirstOrDefault(p => p.Id == rust) is not { } peer) { Say("timeout peer"); return 1; }
    Say($"peer {peer.Id:N} {peer.Presence.Name}|{peer.Presence.Version}");
    room.SetActivity(ChatActivity.Typing, "jogos");
    await Task.Delay(300);
    var sent = room.SendChat("olá do C#", channel: "jogos");
    mine = sent;
    Say($"sent {sent?.MessageId}");
    if (await Task.WhenAny(heard.Task, Task.Delay(30000)) != heard.Task) { Say("timeout chat"); return 1; }
    var theirs = await heard.Task;
    if (room.ToggleReaction(rust, theirs.MessageId, 5) is { } refused) { Say($"erro reação {refused}"); return 5; }
    Say("reacted");
    if (await Task.WhenAny(reacted.Task, Task.Delay(30000)) != reacted.Task) { Say("timeout reaction"); return 1; }
    if (room.DeleteMessage(self, sent!.MessageId) is { } notDeleted) { Say($"erro exclusão {notDeleted}"); return 5; }
    Say("deleted");
    // As exclusões se repetem (700 ms): espera elas saírem antes de fechar.
    await Task.Delay(1600);
    Say("ok");
    return 0;
}

sealed class MemoryKeys : IHostKeyStore
{
    private readonly Dictionary<string, byte[]> _keys = new();
    public byte[]? Find(string key) => _keys.GetValueOrDefault(key);
    public void Pin(string key, byte[] publicKey) => _keys[key] = publicKey;
}
