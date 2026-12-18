$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$assetDir = Join-Path $PSScriptRoot '../docs/assets'
$sizes = @(16, 24, 32, 48, 64, 128, 256)
$images = @{}
foreach ($size in $sizes) {
    $bitmap = [Drawing.Bitmap]::new($size, $size, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $canvas = [Drawing.Graphics]::FromImage($bitmap)
    $canvas.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $canvas.ScaleTransform($size / 256.0, $size / 256.0)
    $background = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#302448'))
    $tile = [Drawing.Drawing2D.GraphicsPath]::new()
    $tile.AddArc(12, 12, 114, 114, 180, 90)
    $tile.AddArc(130, 12, 114, 114, 270, 90)
    $tile.AddArc(130, 130, 114, 114, 0, 90)
    $tile.AddArc(12, 130, 114, 114, 90, 90)
    $tile.CloseFigure()
    $canvas.FillPath($background, $tile)
    $arrow = [Drawing.Pen]::new([Drawing.ColorTranslator]::FromHtml('#d6c1ff'), 16)
    $tray = [Drawing.Pen]::new([Drawing.ColorTranslator]::FromHtml('#a98bf2'), 14)
    foreach ($pen in @($arrow, $tray)) {
        $pen.StartCap = [Drawing.Drawing2D.LineCap]::Round
        $pen.EndCap = [Drawing.Drawing2D.LineCap]::Round
        $pen.LineJoin = [Drawing.Drawing2D.LineJoin]::Round
    }
    $canvas.DrawLine($arrow, 128, 60, 128, 151)
    $canvas.DrawLines($arrow, [Drawing.Point[]]@([Drawing.Point]::new(95,121), [Drawing.Point]::new(128,155), [Drawing.Point]::new(161,121)))
    $base = [Drawing.Drawing2D.GraphicsPath]::new()
    $base.AddLine(70, 160, 70, 178)
    $base.AddArc(70, 162, 32, 32, 180, -90)
    $base.AddLine(86, 194, 170, 194)
    $base.AddArc(154, 162, 32, 32, 90, -90)
    $base.AddLine(186, 178, 186, 160)
    $canvas.DrawPath($tray, $base)
    $stream = [IO.MemoryStream]::new()
    $bitmap.Save($stream, [Drawing.Imaging.ImageFormat]::Png)
    $images[$size] = $stream.ToArray()
    foreach ($resource in @($stream, $base, $tray, $arrow, $tile, $background, $canvas, $bitmap)) { $resource.Dispose() }
}
[IO.File]::WriteAllBytes((Join-Path $assetDir 'icon.png'), $images[256])
$stream = [IO.File]::Create((Join-Path $assetDir 'icon.ico'))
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
