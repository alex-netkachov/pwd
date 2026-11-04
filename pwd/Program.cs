using Avalonia;
using Avalonia.ReactiveUI;
using System;

namespace pwd;

public sealed class Program
{
   [STAThread]
   public static void Main(string[] args)
   {
      BuildAvaloniaApp()
         .StartWithClassicDesktopLifetime(args);
   }

   // ReSharper disable once MemberCanBePrivate.Global
   // because it is used by a visual designer
   public static AppBuilder BuildAvaloniaApp()
   {
      return AppBuilder.Configure<App>()
         .UsePlatformDetect()
         .WithInterFont()
         .LogToTrace()
         .UseReactiveUI();
   }
}