using System.Text.Json.Nodes;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.Windows.AppLifecycle;

namespace Voffice;

/// <summary>The program. It has no XAML files: the library says what the screens have, and the nodes make them.</summary>
sealed partial class App : Application, IXamlMetadataProvider
{
    readonly Microsoft.UI.Xaml.XamlTypeInfo.XamlControlsXamlMetaDataProvider types = new();
    public IXamlType GetXamlType(Type type) => types.GetXamlType(type);
    public IXamlType GetXamlType(string fullName) => types.GetXamlType(fullName);
    public XmlnsDefinition[] GetXmlnsDefinitions() => types.GetXmlnsDefinitions();

    public static DispatcherQueue Queue { get; private set; } = null!;
    static string[] files = [];

    [STAThread]
    static int Main(string[] args)
    {
        // The options without a window are in voffice-cli.exe, which can write to a console.
        files = [.. args.Where(a => !a.StartsWith('-')).Select(Native.Long)];
        AppDomain.CurrentDomain.UnhandledException += (_, e) => Log.Write(e.ExceptionObject);
        WinRT.ComWrappersSupport.InitializeComWrappers();
        Native.SetCurrentProcessExplicitAppUserModelID("in.visheshraghuvanshi.Voffice");
        var one = AppInstance.FindOrRegisterForKey(Environment.GetEnvironmentVariable("VOFFICE_HOME") ?? "Voffice");
        if (!one.IsCurrent)
        {
            // The program runs already, so it opens these files too. It gets the words of the command line only, and it is in
            // another folder, so a short name needs its whole path first.
            if (args.Any(a => !a.StartsWith('-') && !Path.IsPathFullyQualified(a)) && Environment.ProcessPath is { } me)
            {
                global::System.Diagnostics.Process.Start(me, files);
                return 0;
            }
            Send(one, AppInstance.GetCurrent().GetActivatedEventArgs());
            return 0;
        }
        one.Activated += (_, e) =>
        {
            var l = Files(e);
            Queue.TryEnqueue(() =>
            {
                Core.Open(l);
                Link.Pump();
            });
        };
        Start(p =>
        {
            Queue = DispatcherQueue.GetForCurrentThread();
            SynchronizationContext.SetSynchronizationContext(new DispatcherQueueSynchronizationContext(Queue));
            var app = new App();
        });
        return 0;
    }

    static void Send(AppInstance to, AppActivationArguments what)
    {
        // The call must not wait on this thread, because it is a thread for windows.
        using var done = new ManualResetEvent(false);
        Task.Run(async () =>
        {
            await to.RedirectActivationToAsync(what);
            done.Set();
        });
        done.WaitOne(10_000);
    }

    /// <summary>The files in a command line that another start of the program sends.</summary>
    static string[] Files(AppActivationArguments e)
    {
        if (e.Data is not global::Windows.ApplicationModel.Activation.ILaunchActivatedEventArgs l) return [];
        return [.. Words(l.Arguments).Skip(1).Where(a => !a.StartsWith('-') && File.Exists(a)).Select(Native.Long)];
    }

    static IEnumerable<string> Words(string line)
    {
        var word = new global::System.Text.StringBuilder();
        var quoted = false;
        foreach (var c in line)
        {
            if (c == '"') quoted = !quoted;
            else if (c == ' ' && !quoted)
            {
                if (word.Length > 0) yield return word.ToString();
                word.Clear();
            }
            else word.Append(c);
        }
        if (word.Length > 0) yield return word.ToString();
    }

    App()
    {
        // One fault in a control must not take the work of the person away.
        UnhandledException += (_, e) =>
        {
            Log.Write(e.Exception);
            e.Handled = true;
        };
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        try
        {
            Begin();
        }
        catch (Exception e)
        {
            // Without this the program ends with a number and no words.
            Log.Write(e);
            Exit();
        }
    }

    void Begin()
    {
        Resources.MergedDictionaries.Add(new XamlControlsResources());
        Look.Start(this);
        DispatcherShutdownMode = DispatcherShutdownMode.OnExplicitShutdown;
        Look.Theme(Answers.SystemDark, Answers.SystemContrast);
        var with = new JsonObject
        {
            ["languages"] = new JsonArray([.. global::Windows.System.UserProfile.GlobalizationPreferences.Languages.Select(l => (JsonNode)l)]),
            ["name"] = Environment.UserName,
            ["dark"] = Answers.SystemDark,
            ["contrast"] = Answers.SystemContrast,
            ["files"] = new JsonArray([.. files.Select(f => (JsonNode)f)]),
        };
        Link.Start(Queue, with);
        Answers.Watch(Queue);
    }

    public static void Quit()
    {
        if (WindowNode.Open.Count == 0) Current.Exit();
        else Queue.TryEnqueue(() =>
        {
            foreach (var w in WindowNode.Open.ToArray()) w.Send("close");
        });
    }
}
