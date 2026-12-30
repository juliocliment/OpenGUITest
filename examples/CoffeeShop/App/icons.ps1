# Draws the icons of the applications of the example, CoffeeShop.ico and Roastery.ico, next to this file: what each one has at the top of its window, over its colour.
# build.ps1 puts them in the programs. It is only needed to change them.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

function New-Picture([string]$which, [int]$side) {
    $bmp = [System.Drawing.Bitmap]::new($side, $side, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'
    $g.ScaleTransform($side / 256, $side / 256)
    $back = if ($which -eq 'CoffeeShop') { [System.Drawing.Color]::FromArgb(191, 107, 44) } else { [System.Drawing.Color]::FromArgb(46, 125, 107) }
    $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $p.AddArc(4, 4, 96, 96, 180, 90); $p.AddArc(156, 4, 96, 96, 270, 90); $p.AddArc(156, 156, 96, 96, 0, 90); $p.AddArc(4, 156, 96, 96, 90, 90)
    $p.CloseFigure()
    $g.FillPath([System.Drawing.SolidBrush]::new($back), $p)
    if ($which -eq 'CoffeeShop') {
        # As Look.Draw.
        $u = 10.5; $x = 52; $y = 40
        $pen = [System.Drawing.Pen]::new([System.Drawing.Color]::White, 1.4 * $u)
        $g.FillPie([System.Drawing.Brushes]::White, [float]($x + $u), [float]($y - 1.5 * $u), [float](10 * $u), [float](15 * $u), 0, 180)
        $g.DrawArc($pen, [float]($x + 9 * $u), [float]($y + 6.6 * $u), [float](4.5 * $u), [float](4 * $u), -90, 180)
        $g.FillRectangle([System.Drawing.Brushes]::White, [float]$x, [float]($y + 14.2 * $u), [float](13 * $u), [float](1.3 * $u))
        foreach ($i in 0..2) { $g.DrawArc($pen, [float]($x + (2.2 + 2.6 * $i) * $u), [float]($y + 0.6 * $u), [float](2.6 * $u), [float](3.6 * $u), 110, 140) }
    } else {
        # As draw, in Roastery.java.
        $g.FillEllipse([System.Drawing.Brushes]::White, 68, 30, 120, 196)
        $g.DrawBezier([System.Drawing.Pen]::new($back, 16), 128, 34, 84, 104, 172, 152, 128, 222)
    }
    $g.Dispose()
    $bmp
}

foreach ($which in 'CoffeeShop', 'Roastery') {
    $parts = foreach ($side in 16, 20, 24, 32, 48, 64, 256) {
        $bmp = New-Picture $which $side
        $m = [IO.MemoryStream]::new()
        if ($side -eq 256) { $bmp.Save($m, [System.Drawing.Imaging.ImageFormat]::Png) } else {
            # A picture without a header of file, twice as high because of its mask, that is empty: the colours have their own transparency.
            $w = [IO.BinaryWriter]::new($m)
            $w.Write(40); $w.Write($side); $w.Write(2 * $side); $w.Write([int16]1); $w.Write([int16]32); 1..6 | ForEach-Object { $w.Write(0) }
            foreach ($y in ($side - 1)..0) { foreach ($x in 0..($side - 1)) { $w.Write($bmp.GetPixel($x, $y).ToArgb()) } }
            $w.Write([byte[]]::new([math]::Ceiling($side / 32) * 4 * $side))
        }
        $bmp.Dispose()
        [pscustomobject]@{ Side = $side; Data = $m.ToArray() }
    }
    $m = [IO.MemoryStream]::new(); $w = [IO.BinaryWriter]::new($m)
    $w.Write([int16]0); $w.Write([int16]1); $w.Write([int16]$parts.Count)
    $at = 6 + 16 * $parts.Count
    foreach ($p in $parts) {
        $w.Write([byte]($p.Side % 256)); $w.Write([byte]($p.Side % 256)); $w.Write([int16]0); $w.Write([int16]1); $w.Write([int16]32); $w.Write([int]$p.Data.Length); $w.Write([int]$at)
        $at += $p.Data.Length
    }
    foreach ($p in $parts) { $w.Write([byte[]]$p.Data) }
    [IO.File]::WriteAllBytes("$PSScriptRoot\$which.ico", $m.ToArray())
}
