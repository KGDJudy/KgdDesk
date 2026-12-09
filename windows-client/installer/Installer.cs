using System;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Diagnostics;

class KgdDeskInstaller
{
    static void Main()
    {
        try
        {
            Console.WriteLine("== KgdDesk Setup ==");
            string installDir = Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "KgdDesk");
            Console.WriteLine("installDir: " + installDir);
            Directory.CreateDirectory(installDir);

            var asm = Assembly.GetExecutingAssembly();
            string[] names = asm.GetManifestResourceNames();
            Console.WriteLine("resources: " + string.Join(",", names));
            var stream = asm.GetManifestResourceStream("payload.zip");
            if (stream == null)
            {
                Console.WriteLine("ERROR: embedded payload missing");
                return;
            }
            int count = 0;
            using (var zip = new ZipArchive(stream, ZipArchiveMode.Read))
            {
                foreach (var entry in zip.Entries)
                {
                    string dest = Path.Combine(installDir, entry.FullName);
                    if (string.IsNullOrEmpty(entry.Name))
                    {
                        Directory.CreateDirectory(dest);
                        continue;
                    }
                    string dir = Path.GetDirectoryName(dest);
                    if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
                    entry.ExtractToFile(dest, true);
                    count++;
                }
            }
            Console.WriteLine("Extracted files: " + count);

            string exePath = Path.Combine(installDir, "KgdDesk.exe");
            try
            {
                object shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));
                dynamic ws = shell;
                string desktop = Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
                dynamic lnk = ws.CreateShortcut(Path.Combine(desktop, "KgdDesk.lnk"));
                lnk.TargetPath = exePath;
                lnk.WorkingDirectory = installDir;
                lnk.IconLocation = exePath;
                lnk.Save();
                string sm = Environment.GetFolderPath(Environment.SpecialFolder.CommonPrograms);
                dynamic lnk2 = ws.CreateShortcut(Path.Combine(sm, "KgdDesk.lnk"));
                lnk2.TargetPath = exePath;
                lnk2.WorkingDirectory = installDir;
                lnk2.Save();
                Console.WriteLine("Shortcuts created.");
            }
            catch (Exception e)
            {
                Console.WriteLine("WARN: shortcut creation failed: " + e.Message);
            }

            try
            {
                Process.Start(new ProcessStartInfo(exePath)
                {
                    WorkingDirectory = installDir,
                    UseShellExecute = true
                });
                Console.WriteLine("KgdDesk launched.");
            }
            catch (Exception e)
            {
                Console.WriteLine("WARN: launch failed: " + e.Message);
            }
            System.Threading.Thread.Sleep(1500);
        }
        catch (Exception e)
        {
            Console.WriteLine("FATAL: " + e.GetType().Name + " - " + e.Message);
            Console.WriteLine("stack: " + e.StackTrace);
        }
    }
}
