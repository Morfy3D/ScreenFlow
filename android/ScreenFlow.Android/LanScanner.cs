using System.Collections.Concurrent;
using System.Net;
using System.Net.NetworkInformation;
using System.Net.Sockets;
using ScreenFlow.Core;
using ScreenFlow.Core.Protocol;

namespace ScreenFlow.Android;

/// <summary>Um PC achado na rede: pelo anúncio da transmissão (com nome e detalhes) ou só pela porta de controle aberta.</summary>
public sealed record LanHost(string Address, int Port, string Name, string Detail, bool PinRequired, string? Stream, bool Announced);

/// <summary>
/// Procura PCs com o ScreenFlow transmitindo na mesma rede: escuta o anúncio que o PC manda a cada segundo (UDP 47802) e, como
/// alguns roteadores bloqueiam broadcast no Wi-Fi, também testa a porta de controle (TCP 47801) de cada endereço da sub-rede.
/// </summary>
public sealed class LanScanner : IDisposable
{
    private readonly ConcurrentDictionary<string, (LanHost Host, DateTime Seen)> _hosts = new();
    private readonly CancellationTokenSource _stop = new();
    public event Action? Changed;

    public IReadOnlyList<LanHost> Hosts
    {
        get
        {
            var cutoff = DateTime.UtcNow.AddSeconds(-20);
            return [.. _hosts.Values.Where(h => h.Seen > cutoff).Select(h => h.Host).OrderByDescending(h => h.Announced).ThenBy(h => h.Name)];
        }
    }

    public string? LocalAddress { get; private set; }

    public void Start()
    {
        _ = Task.Run(ListenAsync);
        _ = Task.Run(ScanAsync);
    }

    public void Rescan() => _ = Task.Run(ScanAsync);

    private async Task ListenAsync()
    {
        try
        {
            using var socket = new UdpClient { ExclusiveAddressUse = false, EnableBroadcast = true };
            socket.Client.SetSocketOption(SocketOptionLevel.Socket, SocketOptionName.ReuseAddress, true);
            socket.Client.Bind(new IPEndPoint(IPAddress.Any, AppInfo.DefaultDiscoveryPort));
            while (!_stop.IsCancellationRequested)
            {
                var received = await socket.ReceiveAsync(_stop.Token);
                if (!DiscoveryAnnouncement.TryParse(received.Buffer, out var a) || a is null || a.MembersOnly) continue;
                // O endereço de onde o anúncio veio é o que o celular alcança (o anunciado pode ser o do Radmin).
                var address = received.RemoteEndPoint.Address.ToString();
                var what = a.Mode switch { Core.Media.StreamMode.Camera => "Câmera", Core.Media.StreamMode.AudioOnly => "Só áudio", _ => "Tela" };
                var detail = $"{what} · {a.Viewers} assistindo" + (a.Via is { Length: > 0 } via ? $" · servidor {via}" : "");
                Put(new LanHost(address, a.ControlPort, a.HostName, detail, a.PinRequired, a.Stream, true));
            }
        }
        catch (OperationCanceledException) { }
        catch (Exception) { /* sem descoberta por broadcast: a varredura continua */ }
    }

    private async Task ScanAsync()
    {
        var local = NetworkInterface.GetAllNetworkInterfaces()
            .Where(n => n.OperationalStatus == OperationalStatus.Up && n.NetworkInterfaceType != NetworkInterfaceType.Loopback)
            .SelectMany(n => n.GetIPProperties().UnicastAddresses)
            .Select(u => u.Address)
            .FirstOrDefault(a => a.AddressFamily == AddressFamily.InterNetwork && IsPrivate(a));
        if (local is null) { LocalAddress = null; Changed?.Invoke(); return; }
        LocalAddress = local.ToString();
        Changed?.Invoke();
        var b = local.GetAddressBytes();
        using var gate = new SemaphoreSlim(48);
        var tasks = Enumerable.Range(1, 254).Where(i => i != b[3]).Select(async i =>
        {
            var target = new IPAddress([b[0], b[1], b[2], (byte)i]);
            await gate.WaitAsync(_stop.Token);
            try
            {
                using var client = new TcpClient();
                using var timeout = CancellationTokenSource.CreateLinkedTokenSource(_stop.Token);
                timeout.CancelAfter(600);
                await client.ConnectAsync(target, AppInfo.DefaultControlPort, timeout.Token);
                var key = target.ToString();
                if (!_hosts.TryGetValue(key, out var known) || !known.Host.Announced)
                    Put(new LanHost(key, AppInfo.DefaultControlPort, $"PC {key}", "ScreenFlow transmitindo (achado pela porta 47801)", false, null, false));
            }
            catch { }
            finally { gate.Release(); }
        });
        try { await Task.WhenAll(tasks); } catch { }
    }

    private void Put(LanHost host)
    {
        var isNew = !_hosts.TryGetValue(host.Address, out var old) || old.Host != host;
        _hosts[host.Address] = (host, DateTime.UtcNow);
        if (isNew) Changed?.Invoke();
    }

    private static bool IsPrivate(IPAddress a)
    {
        var b = a.GetAddressBytes();
        return b[0] == 10 || (b[0] == 172 && b[1] >= 16 && b[1] <= 31) || (b[0] == 192 && b[1] == 168);
    }

    public void Dispose() => _stop.Cancel();
}
