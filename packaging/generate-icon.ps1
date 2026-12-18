$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$assetDir = Join-Path $PSScriptRoot '../docs/assets'
$icoSizes = @(16, 24, 32, 48, 64, 128, 256)
$webIcoSizes = @(16, 32, 48)
$allSizes = @(16, 24, 32, 48, 64, 128, 180, 192, 256, 512)
$images = @{}
foreach ($size in $allSizes) {
    $bitmap = [Drawing.Bitmap]::new($size, $size, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $canvas = [Drawing.Graphics]::FromImage($bitmap)
    $canvas.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $canvas.ScaleTransform($size / 256.0, $size / 256.0)

    $background = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#f8a9b9'))
    $pillBrush = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#52313d'))
    $playBrush = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#f8a9b9'))
    $playPen = [Drawing.Pen]::new([Drawing.ColorTranslator]::FromHtml('#f8a9b9'), 4)
    $playPen.LineJoin = [Drawing.Drawing2D.LineJoin]::Round

    $tile = [Drawing.Drawing2D.GraphicsPath]::new()
    $tile.AddArc(12, 12, 114, 114, 180, 90)
    $tile.AddArc(130, 12, 114, 114, 270, 90)
    $tile.AddArc(130, 130, 114, 114, 0, 90)
    $tile.AddArc(12, 130, 114, 114, 90, 90)
    $tile.CloseFigure()
    $canvas.FillPath($background, $tile)

    $pill = [Drawing.Drawing2D.GraphicsPath]::new()
    $pill.AddArc(68, 44, 44, 44, 180, 90)
    $pill.AddArc(144, 44, 44, 44, 270, 90)
    $pill.AddArc(144, 72, 44, 44, 0, 90)
    $pill.AddArc(68, 72, 44, 44, 90, 90)
    $pill.CloseFigure()
    $canvas.FillPath($pillBrush, $pill)

    $triangle = [Drawing.Point[]]@(
        [Drawing.Point]::new(117, 64),
        [Drawing.Point]::new(147, 80),
        [Drawing.Point]::new(117, 96)
    )
    $canvas.FillPolygon($playBrush, $triangle)
    $canvas.DrawPolygon($playPen, $triangle)

    $arrow = [Drawing.Pen]::new([Drawing.ColorTranslator]::FromHtml('#392831'), 15)
    $tray = [Drawing.Pen]::new([Drawing.ColorTranslator]::FromHtml('#392831'), 14)
    foreach ($pen in @($arrow, $tray)) {
        $pen.StartCap = [Drawing.Drawing2D.LineCap]::Round
        $pen.EndCap = [Drawing.Drawing2D.LineCap]::Round
        $pen.LineJoin = [Drawing.Drawing2D.LineJoin]::Round
    }
    $canvas.DrawLine($arrow, 128, 128, 128, 170)
    $canvas.DrawLines($arrow, [Drawing.Point[]]@([Drawing.Point]::new(102, 146), [Drawing.Point]::new(128, 171), [Drawing.Point]::new(154, 146)))

    $base = [Drawing.Drawing2D.GraphicsPath]::new()
    $base.AddLine(68, 172, 68, 188)
    $base.AddArc(68, 174, 28, 28, 180, -90)
    $base.AddLine(82, 202, 174, 202)
    $base.AddArc(160, 174, 28, 28, 90, -90)
    $base.AddLine(188, 188, 188, 172)
    $canvas.DrawPath($tray, $base)

    $stream = [IO.MemoryStream]::new()
    $bitmap.Save($stream, [Drawing.Imaging.ImageFormat]::Png)
    $images[$size] = $stream.ToArray()
    foreach ($resource in @($stream, $base, $tray, $arrow, $pill, $tile, $playPen, $playBrush, $pillBrush, $background, $canvas, $bitmap)) { $resource.Dispose() }
}

function Write-Ico([string]$outPath, [int[]]$sizes) {
    $stream = [IO.File]::Create($outPath)
    $writer = [IO.BinaryWriter]::new($stream)
    try {
        $writer.Write([uint16]0)
        $writer.Write([uint16]1)
        $writer.Write([uint16]$sizes.Count)
        $offset = 6 + $sizes.Count * 16
        foreach ($size in $sizes) {
            $dimension = if ($size -eq 256) { 0 } else { $size }
            $writer.Write([byte]$dimension)
            $writer.Write([byte]$dimension)
            $writer.Write([uint16]0)
            $writer.Write([uint16]1)
            $writer.Write([uint16]32)
            $writer.Write([uint32]$images[$size].Length)
            $writer.Write([uint32]$offset)
            $offset += $images[$size].Length
        }
        foreach ($size in $sizes) { $writer.Write([byte[]]$images[$size]) }
    } finally {
        $writer.Dispose()
    }
}

[IO.File]::WriteAllBytes((Join-Path $assetDir 'icon.png'), $images[256])
[IO.File]::WriteAllBytes((Join-Path $assetDir 'favicon-16x16.png'), $images[16])
[IO.File]::WriteAllBytes((Join-Path $assetDir 'favicon-32x32.png'), $images[32])
[IO.File]::WriteAllBytes((Join-Path $assetDir 'apple-touch-icon.png'), $images[180])
[IO.File]::WriteAllBytes((Join-Path $assetDir 'icon-192.png'), $images[192])
[IO.File]::WriteAllBytes((Join-Path $assetDir 'icon-512.png'), $images[512])
Write-Ico (Join-Path $assetDir 'icon.ico') $icoSizes
Write-Ico (Join-Path $assetDir 'favicon.ico') $webIcoSizes
