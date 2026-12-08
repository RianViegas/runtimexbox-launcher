# Gera recursos\icone.ico (16, 32, 48 e 256 px) a partir de uma imagem sua (recursos\icone-origem.jpg).
# O fundo branco ligado as bordas vira transparente e a arte e recortada e centralizada num quadrado.
# A imagem e o .ico ficam fora do repositorio (.gitignore): o logo e marca de terceiros.
param(
    [string]$Origem = (Join-Path $PSScriptRoot '..\recursos\icone-origem.jpg'),
    [string]$Destino = (Join-Path $PSScriptRoot '..\recursos\icone.ico')
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Collections.Generic; using System.Drawing; using System.Drawing.Imaging; using System.IO;
public static class GeradorIcone {
    static bool Claro(byte[] p, int i) { return p[i] > 238 && p[i + 1] > 238 && p[i + 2] > 238; }
    public static Bitmap SemFundo(Image origem) {
        var bmp = new Bitmap(origem.Width, origem.Height, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp)) g.DrawImage(origem, 0, 0, origem.Width, origem.Height);
        int w = bmp.Width, h = bmp.Height;
        var d = bmp.LockBits(new Rectangle(0, 0, w, h), ImageLockMode.ReadWrite, PixelFormat.Format32bppArgb);
        var px = new byte[d.Stride * h];
        System.Runtime.InteropServices.Marshal.Copy(d.Scan0, px, 0, px.Length);
        var visto = new bool[w * h]; var fila = new Queue<int>();
        for (int x = 0; x < w; x++) { fila.Enqueue(x); fila.Enqueue((h - 1) * w + x); }
        for (int y = 0; y < h; y++) { fila.Enqueue(y * w); fila.Enqueue(y * w + w - 1); }
        while (fila.Count > 0) {
            int k = fila.Dequeue(); if (visto[k]) continue; visto[k] = true;
            int x = k % w, y = k / w, i = y * d.Stride + x * 4;
            if (!Claro(px, i)) continue;
            px[i + 3] = 0;
            if (x > 0) fila.Enqueue(k - 1); if (x < w - 1) fila.Enqueue(k + 1);
            if (y > 0) fila.Enqueue(k - w); if (y < h - 1) fila.Enqueue(k + w);
        }
        int x0 = w, y0 = h, x1 = 0, y1 = 0;
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) if (px[y * d.Stride + x * 4 + 3] != 0) {
            if (x < x0) x0 = x; if (y < y0) y0 = y; if (x > x1) x1 = x; if (y > y1) y1 = y; }
        System.Runtime.InteropServices.Marshal.Copy(px, 0, d.Scan0, px.Length);
        bmp.UnlockBits(d);
        int lado = Math.Max(x1 - x0, y1 - y0) + 1;
        var quad = new Bitmap(lado, lado, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(quad)) {
            g.Clear(Color.Transparent);
            g.DrawImage(bmp, new Rectangle((lado - (x1 - x0 + 1)) / 2, (lado - (y1 - y0 + 1)) / 2, x1 - x0 + 1, y1 - y0 + 1),
                new Rectangle(x0, y0, x1 - x0 + 1, y1 - y0 + 1), GraphicsUnit.Pixel);
        }
        bmp.Dispose();
        return quad;
    }
    public static byte[] Png(Bitmap quad, int n) {
        using (var b = new Bitmap(n, n, PixelFormat.Format32bppArgb)) {
            using (var g = Graphics.FromImage(b)) {
                g.InterpolationMode = System.Drawing.Drawing2D.InterpolationMode.HighQualityBicubic;
                g.PixelOffsetMode = System.Drawing.Drawing2D.PixelOffsetMode.HighQuality;
                g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.HighQuality;
                g.Clear(Color.Transparent);
                g.DrawImage(quad, 0, 0, n, n);
            }
            using (var ms = new MemoryStream()) { b.Save(ms, ImageFormat.Png); return ms.ToArray(); }
        }
    }
    public static void Ico(string destino, int[] tamanhos, List<byte[]> pngs) {
        using (var f = new BinaryWriter(File.Create(destino))) {
            f.Write((short)0); f.Write((short)1); f.Write((short)tamanhos.Length);
            int ofs = 6 + 16 * tamanhos.Length;
            for (int i = 0; i < tamanhos.Length; i++) {
                int n = tamanhos[i];
                f.Write((byte)(n >= 256 ? 0 : n)); f.Write((byte)(n >= 256 ? 0 : n)); f.Write((byte)0); f.Write((byte)0);
                f.Write((short)1); f.Write((short)32); f.Write(pngs[i].Length); f.Write(ofs); ofs += pngs[i].Length;
            }
            foreach (var p in pngs) f.Write(p);
        }
    }
}
'@
$img = [System.Drawing.Image]::FromFile((Resolve-Path $Origem).ProviderPath)
$quad = [GeradorIcone]::SemFundo($img)
$tamanhos = [int[]](16, 32, 48, 256)
$pngs = New-Object 'System.Collections.Generic.List[byte[]]'
foreach ($n in $tamanhos) { $pngs.Add([GeradorIcone]::Png($quad, $n)) }
[GeradorIcone]::Ico([IO.Path]::GetFullPath($Destino), $tamanhos, $pngs)
$quad.Dispose(); $img.Dispose()
"icone gerado: $([IO.Path]::GetFullPath($Destino)) ($((Get-Item $Destino).Length) bytes)"


