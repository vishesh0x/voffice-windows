using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml.Media;

namespace Voffice;

/// <summary>Turns the loop of the library, and gives its changes to the nodes.</summary>
static class Link
{
    static readonly Dictionary<ulong, Node> nodes = [];
    static DispatcherQueue queue = null!;
    static DispatcherQueueTimer timer = null!;
    static int waits;
    static bool busy, again, moving;

    /// <summary>The changes come from the library now, so the controls must not tell them back.</summary>
    public static int Quiet;
    /// <summary>The control that has the focus for the library.</summary>
    public static Node? Wants;

    public static Node? Find(ulong id) => nodes.GetValueOrDefault(id);
    public static IEnumerable<Node> All => nodes.Values;

    public static void Start(DispatcherQueue q, JsonNode with)
    {
        queue = q;
        timer = q.CreateTimer();
        timer.IsRepeating = false;
        timer.Tick += (_, _) => Pump();
        Core.Start(Answers.Now, Soon, with);
        Pump();
    }

    /// <summary>Turns the loop a moment later. Any thread can call it.</summary>
    public static void Soon()
    {
        if (Interlocked.Exchange(ref waits, 1) == 0)
        {
            queue.TryEnqueue(DispatcherQueuePriority.High, () =>
            {
                Interlocked.Exchange(ref waits, 0);
                Pump();
            });
        }
    }

    static void Tick(object? _, object e) => Pump(true);

    public static void Pump(bool tick = false)
    {
        if (busy)
        {
            again = true;
            return;
        }
        busy = true;
        try
        {
            var turns = 0;
            do
            {
                again = false;
                var t0 = Environment.TickCount64;
                var changes = Core.Pump(tick, out var wake, out var moves);
                var t1 = Environment.TickCount64;
                tick = false;
                if (changes is not null) Apply(changes);
                if (Environment.TickCount64 - t0 > 100) Log.Trace($"slow: {t1 - t0} ms in the library, {Environment.TickCount64 - t1} ms in the screens");
                if (moves != moving)
                {
                    moving = moves;
                    if (moves) CompositionTarget.Rendering += Tick;
                    else CompositionTarget.Rendering -= Tick;
                }
                timer.Stop();
                if (wake == 0) again = true;
                else if (wake > 0)
                {
                    timer.Interval = TimeSpan.FromMilliseconds(wake);
                    timer.Start();
                }
            }
            while (again && ++turns < 20);
            if (again) Soon();
        }
        finally
        {
            busy = false;
        }
    }

    /// <summary>An event of a control. True: the library used it.</summary>
    public static bool Send(Node n, string name, JsonNode? v = null)
    {
        if (Quiet > 0) return false;
        var t0 = Environment.TickCount64;
        var used = Core.Event(n.Id, name, v);
        if (Environment.TickCount64 - t0 > 100) Log.Trace($"slow: {Environment.TickCount64 - t0} ms for {name}");
        if (name is not ("move" or "size")) Log.Trace($"{n.Class} {n.Id} {name} {v?.ToJsonString()} {used}");
        Pump();
        return used;
    }

    static void Apply(byte[] changes)
    {
        Quiet++;
        try
        {
            using var d = JsonDocument.Parse(changes);
            foreach (var c in d.RootElement.EnumerateArray())
            {
                try
                {
                    One(c);
                }
                catch (Exception e)
                {
                    Log.Write($"{c.ToString()[..Math.Min(200, c.ToString().Length)]}\n{e}");
                }
            }
        }
        finally
        {
            Quiet--;
        }
    }

    static void One(JsonElement c)
    {
        switch (c[0].GetString())
        {
            case "n":
                {
                    var id = c[1].GetUInt64();
                    nodes[id] = Kinds.Make(id, c[2].GetString()!, c[3]);
                    break;
                }
            case "k":
                Find(c[1].GetUInt64())?.SetKids([.. c[2].EnumerateArray().Select(k => (Slot: k[0].GetString()!, It: Find(k[1].GetUInt64()))).Where(k => k.It is not null).Select(k => (k.Slot, k.It!))]);
                break;
            case "p":
                Find(c[1].GetUInt64())?.SetProps(c[2]);
                break;
            case "c":
                {
                    var l = c[1];
                    Answers.Call(l[0].GetString()!, l[1], l.GetArrayLength() > 2 ? l[2].GetUInt64() : 0);
                    break;
                }
            case "x":
                if (nodes.Remove(c[1].GetUInt64(), out var gone)) gone.Gone();
                break;
            case "d":
                foreach (var id in c[1].EnumerateArray()) Find(id.GetUInt64())?.Redraw();
                break;
        }
    }
}
