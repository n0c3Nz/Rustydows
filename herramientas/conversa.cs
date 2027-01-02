// Simula una conversación con la barra sin micro y sin tocar nada del PC. Lo llama conversa.ps1, que explica cómo se usa.
// Con --ventana es una de las dos ventanas de mentira (Cuaderno o Pizarra, según cómo se llame el .exe).
using System; using System.Collections.Generic; using System.Diagnostics; using System.Drawing; using System.Drawing.Imaging; using System.IO;
using System.Runtime.InteropServices; using System.Text; using System.Threading; using System.Windows.Forms;

class Ventana : Form {
    public Ventana(Rectangle donde) {
        Text = Path.GetFileNameWithoutExtension(Application.ExecutablePath);
        StartPosition = FormStartPosition.Manual; Bounds = donde;
        BackColor = Text[0] == 'P' ? Color.SteelBlue : Color.DarkOliveGreen;
        if (Text[0] == 'C') Pagina("Inicio");
    }
    // Algo que señalar y pulsar: tres páginas, una dentro de otra
    void Pagina(string cual) {
        Controls.Clear(); int x = 20;
        var v = cual == "Ajustes" ? new[] { "Volver", "Sonido", "Letra" } : cual == "Sonido" ? new[] { "Volver", "Silenciar avisos" } : cual == "Letra" ? new[] { "Volver", "Letra grande" } : new[] { "Nueva nota", "Guardar", "Ajustes" };
        foreach (var t in v) { var b = new Button { Text = t, Bounds = new Rectangle(x, 20, 130, 36), BackColor = Color.White }; var q = t; b.Click += delegate { if (q == "Volver") Pagina(cual == "Ajustes" ? "Inicio" : "Ajustes"); else if (q == "Ajustes" || q == "Sonido" || q == "Letra") Pagina(q); }; Controls.Add(b); x += 150; }
    }
    protected override bool ShowWithoutActivation { get { return true; } }
    // Sin foco: que nunca se lo quite a quien esté usando el PC
    protected override CreateParams CreateParams { get { var c = base.CreateParams; c.ExStyle |= 0x08040000; return c; } }
}

static class Conversa {
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int L, T, R, B; }
    delegate bool Cada(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(Cada e, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, Cada e, IntPtr l);
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
    // Como si la persona pulsara ese botón del Cuaderno; a la barra se le dice dónde por un fichero
    static void Pulsa(string cual, string donde) {
        EnumWindows((h, l) => {
            var s = new StringBuilder(99); GetWindowTextW(h, s, 99); if (s.ToString() != "Cuaderno") return true;
            EnumChildWindows(h, (c, z) => {
                var t = new StringBuilder(99); GetWindowTextW(c, t, 99); Rect r;
                if (t.ToString() == cual && GetWindowRect(c, out r)) { Di("la persona pulsa " + cual); File.WriteAllText(donde, (r.L + r.R) / 2 + "," + (r.T + r.B) / 2); Thread.Sleep(90); PostMessageW(c, 0xF5, IntPtr.Zero, IntPtr.Zero); return false; }
                return true;
            }, IntPtr.Zero);
            return true;
        }, IntPtr.Zero);
    }
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr c);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);

    static readonly Stopwatch reloj = Stopwatch.StartNew();
    static readonly object turno = new object();
    static void Di(string s) { lock (turno) Console.WriteLine("{0,6:0.00} {1}", reloj.Elapsed.TotalSeconds, s); }

    static string Ventanas() {
        var o = "";
        EnumWindows((h, l) => {
            if (!IsWindowVisible(h)) return true;
            var s = new StringBuilder(99); GetWindowTextW(h, s, 99); var t = s.ToString();
            if (t == "Pizarra" || t == "Cuaderno") { Rect r; GetWindowRect(h, out r); o += t + "[" + r.L + "," + r.T + " " + (r.R - r.L) + "x" + (r.B - r.T) + "] "; }
            return true;
        }, IntPtr.Zero);
        return o;
    }

    // Fotos solo de la ventana de la barra de prueba, nunca de lo que haya detrás
    static void Fotos(Process p, string dir) {
        Directory.CreateDirectory(dir);
        foreach (var f in Directory.GetFiles(dir, "*.png")) File.Delete(f);
        var barra = IntPtr.Zero;
        // Lo que señala la guía, que ocupa la pantalla entera: una foto de vez en cuando, solo de esa capa
        var guia = new Thread(() => { try { for (int n = 0; !p.HasExited; n++) { EnumWindows((h, l) => {
            uint q; GetWindowThreadProcessId(h, out q); Rect b;
            if (q != p.Id || !IsWindowVisible(h) || !GetWindowRect(h, out b) || b.B - b.T < 1000) return true;
            using (var m = new Bitmap(b.R - b.L, b.B - b.T)) { using (var g = Graphics.FromImage(m)) { var dc = g.GetHdc(); PrintWindow(h, dc, 2); g.ReleaseHdc(dc); } m.Save(Path.Combine(dir, "guia-" + n + "-" + h + ".png")); }
            return true; }, IntPtr.Zero); Thread.Sleep(1500); } } catch { } });
        guia.IsBackground = true; guia.Start();
        while (!p.HasExited) {
            Rect r;
            if (barra == IntPtr.Zero) {
                int ancho = 600;
                EnumWindows((h, l) => {
                    uint q; GetWindowThreadProcessId(h, out q); Rect b;
                    if (q == p.Id && IsWindowVisible(h) && GetWindowRect(h, out b) && b.R - b.L > ancho && b.B - b.T < 1000) { ancho = b.R - b.L; barra = h; }
                    return true;
                }, IntPtr.Zero);
                Thread.Sleep(100); continue;
            }
            if (!GetWindowRect(barra, out r)) { barra = IntPtr.Zero; continue; }
            int w = r.R - r.L, alto = r.B - r.T;
            using (var b = new Bitmap(w, alto)) using (var g = Graphics.FromImage(b)) {
                var dc = g.GetHdc(); PrintWindow(barra, dc, 2); g.ReleaseHdc(dc);
                int cw = Math.Min(760, w), ch = Math.Min(330, alto);
                using (var o = b.Clone(new Rectangle((w - cw) / 2, alto - ch, cw, ch), PixelFormat.Format24bppRgb)) o.Save(Path.Combine(dir, ((int)reloj.ElapsedMilliseconds).ToString("00000") + ".png"));
            }
            Thread.Sleep(45);
        }
    }

    // Un zumbido tan largo como la frase: la barra dibuja con él la onda del micro
    static void Zumbido(string a, string frase) {
        int ms = 600;
        foreach (var x in frase.Split(' ')) ms += x.StartsWith("|") ? (x.Length > 1 ? int.Parse(x.Substring(1)) : 700) : 280;
        int n = ms * 16; var r = new Random(1);
        using (var f = new BinaryWriter(File.Create(a))) {
            f.Write(Encoding.ASCII.GetBytes("RIFF")); f.Write(36 + n * 2); f.Write(Encoding.ASCII.GetBytes("WAVEfmt ")); f.Write(16); f.Write((short)1); f.Write((short)1);
            f.Write(16000); f.Write(32000); f.Write((short)2); f.Write((short)16); f.Write(Encoding.ASCII.GetBytes("data")); f.Write(n * 2);
            for (int q = 0; q < n; q++) f.Write((short)(6000 * Math.Sin(q * 0.08) * (0.6 + 0.4 * Math.Sin(q * 0.002)) + r.Next(-900, 900)));
        }
    }

    [STAThread] static int Main(string[] a) {
        SetProcessDpiAwarenessContext((IntPtr)(-4));
        // La segunda pantalla si la hay: así no estorba en la principal
        var pantalla = Screen.PrimaryScreen; foreach (var s in Screen.AllScreens) if (!s.Primary) pantalla = s;
        var area = pantalla.WorkingArea;
        if (a.Length == 0) { Application.Run(new Ventana(new Rectangle(area.X + area.Width / 5, area.Y + area.Height / 5, 700, 500))); return 0; }

        // barra.exe, carpeta de trabajo, carpeta en la que Claude Code ya confía, segundos, frase, fotos sí o no
        Console.OutputEncoding = Encoding.UTF8;
        string barra = a[0], dir = a[1], confia = a[2], segs = a[3], frase = a[4]; bool fotos = a[5] == "si";
        string casa = Environment.GetEnvironmentVariable("USERPROFILE"), cuaderno = Path.Combine(dir, "Cuaderno.exe"), pizarra = Path.Combine(dir, "Pizarra.exe"), wav = Path.Combine(dir, "voz.wav");
        File.WriteAllText(Path.Combine(dir, "raton.txt"), (area.X + area.Width / 2) + "," + (area.Y + area.Height / 2));
        Zumbido(wav, frase);

        var i = new ProcessStartInfo(barra, "--junto --segundos " + segs) { UseShellExecute = false, CreateNoWindow = true, RedirectStandardError = true, StandardErrorEncoding = Encoding.UTF8 };
        var e = i.EnvironmentVariables;
        e["USERPROFILE"] = dir;                                     // ajustes de mentira
        e["RUSTY_CASA"] = casa;                                     // la sesión de Claude Code sí es la de verdad
        e["RUSTY_SECO"] = "1"; e["RUSTY_MANOS"] = "1";              // lo delicado solo se apunta; mira y pulsa solo en RUSTY_APPS
        e["RUSTY_APPS"] = "Pizarra|" + pizarra + ";Cuaderno|" + cuaderno + ";Terminal|" + cuaderno;
        e["RUSTY_QUIETO"] = "1"; e["RUSTY_LATERAL"] = "1"; e["RUSTY_RATON"] = Path.Combine(dir, "raton.txt"); e["RUSTY_CLIC"] = Path.Combine(dir, "clic.txt");
        // Cada prueba en su subcarpeta (vale la confianza de la de arriba): dos a la vez se pisarian los archivos
        string sola = Path.Combine(confia, "prueba-" + Path.GetFileName(dir.TrimEnd('\\'))); Directory.CreateDirectory(sola);
        e["RUSTY_CARPETA"] = sola; e["RUSTY_DICHO"] = frase; e["RUSTY_VOZ"] = string.Join(";", Array.ConvertAll(frase.Split(';'), _ => wav));

        var foco = GetForegroundWindow(); int cambios = 0, mios = 0;
        using (var p = Process.Start(i)) {
            p.ErrorDataReceived += (s, x) => {
                if (x.Data == null) return;
                foreach (var k in new[] { "directo", "claude", "charla", "EN SECO", "oreja", "laya", "[" }) if (x.Data.StartsWith(k)) { Di(x.Data.Length > 330 ? x.Data.Substring(0, 330) : x.Data); return; }
                if (x.Data.Contains("panicked")) Di(x.Data);
            };
            p.BeginErrorReadLine();
            // RUSTY_PULSA=12:Ajustes;20:Sonido
            var pulsa = Environment.GetEnvironmentVariable("RUSTY_PULSA");
            if (!string.IsNullOrEmpty(pulsa)) { var t = new Thread(() => { foreach (var x in pulsa.Split(';')) { var d = x.Split(':'); while (reloj.Elapsed.TotalSeconds < double.Parse(d[0], System.Globalization.CultureInfo.InvariantCulture)) Thread.Sleep(50); Pulsa(d[1], Path.Combine(dir, "clic.txt")); } }); t.IsBackground = true; t.Start(); }
            if (fotos) { var t = new Thread(() => { try { Fotos(p, Path.Combine(dir, "fotos")); } catch (Exception z) { Di("fotos: " + z.Message); } }); t.IsBackground = true; t.Start(); }
            var antes = "";
            while (!p.HasExited) {
                var v = Ventanas(); if (v != antes) { Di("   VENTANAS " + v); antes = v; }
                var f = GetForegroundWindow();
                if (f != foco) { cambios++; uint q; GetWindowThreadProcessId(f, out q); if (q == p.Id) mios++; }
                Thread.Sleep(20);
            }
        }
        // Solo las ventanas de mentira de esta carpeta
        foreach (var n in new[] { "Pizarra", "Cuaderno" }) foreach (var q in Process.GetProcessesByName(n)) try { if (q.MainModule.FileName.StartsWith(dir, StringComparison.OrdinalIgnoreCase)) q.Kill(); } catch { }
        Console.WriteLine("foco cambiado: " + cambios + ", por la barra de prueba: " + mios);
        foreach (var x in new[] { "errores.txt", "oido.txt" }) { var f = Path.Combine(dir, "Rustydows", x); if (File.Exists(f)) Console.WriteLine("-- " + x + "\n" + File.ReadAllText(f)); }
        return 0;
    }
}
