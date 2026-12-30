<#
Draws the icons of the programs: icon.ico in studio\, in runner\ and in mcp\, and studio\icon.png, for its window.
  .\tools\icons\icons.ps1
And others that are not used, without the O around, in tools\icons\alternative\. All of them go also, big, to images\.
#>
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$root = Split-Path (Split-Path $PSScriptRoot)

function New-Rounded([float]$x, [float]$y, [float]$width, [float]$height, [float]$radius) {
    $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $d = 2 * $radius
    $p.AddArc($x, $y, $d, $d, 180, 90); $p.AddArc($x + $width - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $width - $d, $y + $height - $d, $d, $d, 0, 90); $p.AddArc($x, $y + $height - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    $p
}

# The letters: G and U are between $a and $b, and all of them go from $top to $end.
function Add-Curve($p, $x0, $y0, $x1, $y1, $x2, $y2) {
    $p.AddBezier($x0, $y0, ($x0 + 2 * $x1) / 3, ($y0 + 2 * $y1) / 3, ($x2 + 2 * $x1) / 3, ($y2 + 2 * $y1) / 3, $x2, $y2)
}
function New-G([float]$a, [float]$b, [float]$top, [float]$end) {
    $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $m = ($b - $a) / 2; $middle = ($top + $end) / 2 + 6
    Add-Curve $p $b ($top + 0.8 * $m) $b $top ($a + $m) $top
    Add-Curve $p ($a + $m) $top $a $top $a ($top + $m)
    Add-Curve $p $a ($end - $m) $a $end ($a + $m) $end
    Add-Curve $p ($a + $m) $end $b $end $b ($end - $m)
    $p.AddLine($b, $middle, $a + 1.15 * $m, $middle)
    $p
}
function New-U([float]$a, [float]$b, [float]$top, [float]$end) {
    $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $m = ($b - $a) / 2
    $p.AddLine($a, $top, $a, $end - $m)
    Add-Curve $p $a ($end - $m) $a $end ($a + $m) $end
    Add-Curve $p ($a + $m) $end $b $end $b ($end - $m)
    $p.AddLine($b, $end - $m, $b, $top)
    $p
}
function New-I([float]$x, [float]$top, [float]$end) {
    $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $p.AddLine($x, $top, $x, $end)
    $p
}

# The O of Open around what each one does: red, as the button to record, with a window and a pencil for the editor; green, with a play,
# for the runner; blue, with a plug, for what joins the agents with the editor. The sizes are over 256; the small ones go without letters and with the O filled.
# $alone: without the O, the window and the play are as big as the icon, and have letters in all the sizes.
function New-Drawing([string]$which, [int]$side, [bool]$alone) {
    $bmp = [System.Drawing.Bitmap]::new($side, $side, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'
    $g.ScaleTransform($side / 256, $side / 256)
    $brush = { param($h) [System.Drawing.SolidBrush]::new([System.Drawing.ColorTranslator]::FromHtml($h)) }
    $draw = { param($path, $with, $width)
        $pen = [System.Drawing.Pen]::new($with, $width); $pen.LineJoin = 'Round'; $pen.StartCap = 'Round'; $pen.EndCap = 'Round'
        $g.DrawPath($pen, $path)
    }
    $shape = { param($points)
        $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
        $p.AddPolygon([System.Drawing.PointF[]]@($points | ForEach-Object { [System.Drawing.PointF]::new($_[0], $_[1]) }))
        $p
    }
    $ring = { param($with, $radius, $width) $g.DrawEllipse([System.Drawing.Pen]::new($with, $width), 128 - $radius, 128 - $radius, 2 * $radius, 2 * $radius) }
    $ink, $white, $body, $bar = '#1E1735', '#FFFFFF', '#5AA2FF', '#DCEBFF' | ForEach-Object { & $brush $_ }
    $color = & $brush @{ studio = '#F23B3B'; runner = '#3DDC84'; mcp = '#2E9BFF' }[$which]
    $small = -not $alone -and $side -le 24
    $tiny = $alone -and $side -eq 16
    # At 16, the letters are drawn point by point.
    $dots = { param($x, $y, $rows)
        foreach ($row in 0..($rows.Count - 1)) { foreach ($c in 0..($rows[$row].Length - 1)) { if ($rows[$row][$c] -eq 'X') { $g.FillRectangle($ink, 16 * ($x + $c), 16 * ($y + $row), 16, 16) } } }
    }
    if ($alone) { } elseif ($small) { $g.FillEllipse($ink, 1, 1, 254, 254); & $ring $color 99 30 } else { & $ring $ink 103 44; & $ring $color 103 22 }
    if ($which -eq 'studio') {
        if ($small) {
            $g.FillPath($ink, (New-Rounded 48 56 160 144 30))
            $inside = New-Rounded 64 72 128 112 16
            $g.FillPath($body, $inside)
            $g.SetClip($inside); $g.FillRectangle($bar, 64, 72, 128, 32); $g.FillRectangle($ink, 64, 104, 128, 16); $g.ResetClip()
        } elseif ($tiny) {
            $g.FillPath($ink, (New-Rounded 0 16 256 224 40))
            $inside = New-Rounded 16 32 224 192 24
            $g.FillPath($body, $inside)
            $g.SetClip($inside); $g.FillRectangle($bar, 0, 0, 256, 80); $g.FillRectangle($ink, 0, 80, 256, 16); $g.ResetClip()
            & $dots 2 7 @('XXXX.X..X.X', 'X....X..X.X', 'X.XX.X..X.X', 'X..X.X..X.X', 'XXXX.XXXX.X')
        } else {
            if (-not $alone) { $g.TranslateTransform(41, 37); $g.ScaleTransform(0.68, 0.68) }
            $g.FillPath($ink, (New-Rounded 8 32 240 208 44))
            $inside = New-Rounded 22 46 212 180 30
            $g.FillPath($body, $inside)
            $g.SetClip($inside); $g.FillRectangle($bar, 0, 0, 256, 86); $g.FillRectangle($ink, 0, 86, 256, 12); $g.ResetClip()
            foreach ($i in 0..2) { $g.FillEllipse($ink, 42.5 + 26 * $i, 60.5, 15, 15) }
            & $draw (New-G 48 98 122 202) $ink 22
            & $draw (New-U 130 170 122 202) $ink 22
            & $draw (New-I 204 122 202) $ink 22
            $g.TranslateTransform(226, 24); $g.RotateTransform(52); $g.ScaleTransform(0.86, 0.86)
            $wood = & $shape @(@(-20, 62), @(0, 98), @(20, 62))
            $g.FillPath((& $brush '#FFC531'), (& $shape @(@(-20, 0), @(-20, 62), @(20, 62), @(20, 0))))
            $g.FillPath((& $brush '#FFF1D6'), $wood)
            & $draw (& $shape @(@(-20, 0), @(-20, 62), @(0, 98), @(20, 62), @(20, 0))) $ink 12
            & $draw $wood $ink 12
        }
    } elseif ($which -eq 'mcp') {
        # The prongs, the cable and the body, first with their edge.
        if ($small) {
            $parts = (New-Rounded 88 58 24 70 8), (New-Rounded 144 58 24 70 8), (New-Rounded 116 160 24 48 8), (New-Rounded 70 104 116 76 26)
            foreach ($p in $parts) { & $draw $p $ink 28 }
            foreach ($p in $parts) { $g.FillPath($white, $p) }
        } else {
            $g.TranslateTransform(39, 37); $g.ScaleTransform(0.695, 0.695)
            $parts = (New-Rounded 68 14 30 84 12), (New-Rounded 158 14 30 84 12), (New-Rounded 112 200 32 52 10)
            $body_ = New-Rounded 26 76 204 142 46
            foreach ($p in $parts + $body_) { & $draw $p $ink 28 }
            foreach ($p in $parts) { $g.FillPath($bar, $p) }
            $g.FillPath($white, $body_)
            $g.TranslateTransform(2, -15)
            & $draw (New-G 48 98 122 202) $ink 22
            & $draw (New-U 130 170 122 202) $ink 22
            & $draw (New-I 204 122 202) $ink 22
        }
    } elseif ($small) {
        $play = & $shape @(@(84, 72), @(84, 184), @(196, 128))
        $g.FillPath($ink, $play); & $draw $play $ink 44
        $g.FillPath($white, $play); & $draw $play $white 10
    } else {
        # The letters are smaller towards the end, as the play.
        if (-not $alone) { $g.TranslateTransform(62, 31); $g.ScaleTransform(0.76, 0.76) }
        $fill = if ($alone) { $color } else { $white }
        $play = & $shape @(@(34, 38), @(34, 218), @(214, 128))
        $g.FillPath($ink, $play); & $draw $play $ink 44
        $g.FillPath($fill, $play); & $draw $play $fill 18
        if ($tiny) { & $dots 2 5 @('XXXX', 'X......X.X', 'X.XX.X.X.X', 'X..X.X.X.X', 'X..X.XXX', 'XXXX') } else {
            $g.TranslateTransform(8, 14); $g.ScaleTransform(0.89, 0.89)
            & $draw (New-G 38 84 70 186) $ink 22
            & $draw (New-U 114 146 93 163) $ink 19
            & $draw (New-I 176 110 146) $ink 18
        }
    }
    $g.Dispose()
    $m = [System.IO.MemoryStream]::new()
    if ($side -ge 128) {
        $bmp.Save($m, [System.Drawing.Imaging.ImageFormat]::Png)
    } else {
        # The small ones, in the usual format: some programs do not read them as PNG.
        $w = [System.IO.BinaryWriter]::new($m)
        $w.Write([uint32]40); $w.Write([int32]$side); $w.Write([int32](2 * $side)); $w.Write([uint16]1); $w.Write([uint16]32)
        foreach ($n in 1..6) { $w.Write([uint32]0) }
        foreach ($row in ($side - 1)..0) { foreach ($x in 0..($side - 1)) { $w.Write([int32]$bmp.GetPixel($x, $row).ToArgb()) } }
        # The mask is not needed: the transparency is there already.
        $w.Write([byte[]]::new([math]::Ceiling($side / 32) * 4 * $side))
    }
    $bmp.Dispose()
    , $m.ToArray()
}

New-Item -ItemType Directory -Force "$root\tools\icons\alternative", "$root\images" | Out-Null
# The last one has no other form.
foreach ($alone in $false, $true) { foreach ($which in @('studio', 'runner', 'mcp' | Where-Object { -not $alone -or $_ -ne 'mcp' })) {
    $sides = 16, 20, 24, 32, 40, 48, 64, 128, 256
    $drawings = $sides | ForEach-Object { , (New-Drawing $which $_ $alone) }
    $m = [System.IO.MemoryStream]::new()
    $w = [System.IO.BinaryWriter]::new($m)
    $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sides.Count)
    $at = 6 + 16 * $sides.Count
    foreach ($i in 0..($sides.Count - 1)) {
        $w.Write([byte]($sides[$i] % 256)); $w.Write([byte]($sides[$i] % 256)); $w.Write([uint16]0)
        $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$drawings[$i].Length); $w.Write([uint32]$at)
        $at += $drawings[$i].Length
    }
    $drawings | ForEach-Object { $w.Write([byte[]]$_) }
    $file = if ($alone) { "$root\tools\icons\alternative\$which" } else { "$root\$which\icon" }
    [System.IO.File]::WriteAllBytes("$file.ico", $m.ToArray())
    if ($which -eq 'studio' -and -not $alone) { [System.IO.File]::WriteAllBytes("$file.png", $drawings[-1]) }
    [System.IO.File]::WriteAllBytes("$root\images\$which$(if ($alone) { '-alternative' }).png", (New-Drawing $which 1024 $alone))
} }
