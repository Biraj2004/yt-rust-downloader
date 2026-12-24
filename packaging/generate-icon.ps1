$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$assetDir = Join-Path $PSScriptRoot '../docs/assets'
$pkgAssetDir = Join-Path $PSScriptRoot 'assets'
New-Item -ItemType Directory -Path $pkgAssetDir -Force | Out-Null

$icoSizes = @(16, 20, 24, 32, 40, 48, 64, 96, 128, 256)
$webIcoSizes = @(16, 32, 48)
$allSizes = @(16, 20, 24, 32, 40, 48, 64, 70, 96, 128, 150, 180, 192, 256, 512)
$pngBytes = @{}
$dibBytes = @{}

function New-AppIconBitmap([int]$size, [float]$paddingRatio = 0.0) {
    $bitmap = [Drawing.Bitmap]::new($size, $size, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $canvas = [Drawing.Graphics]::FromImage($bitmap)
    $canvas.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $canvas.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality

    if ($paddingRatio -gt 0.0) {
        $pad = $size * $paddingRatio
        $inner = $size - ($pad * 2.0)
        $canvas.TranslateTransform($pad, $pad)
        $canvas.ScaleTransform($inner / 256.0, $inner / 256.0)
    } else {
        $canvas.ScaleTransform($size / 256.0, $size / 256.0)
    }

    $background = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#f8a9b9'))
    $pillBrush  = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#52313d'))
    $playBrush  = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#f8a9b9'))
    $playPen    = [Drawing.Pen]::new([Drawing.ColorTranslator]::FromHtml('#f8a9b9'), 4)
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
    $tray  = [Drawing.Pen]::new([Drawing.ColorTranslator]::FromHtml('#392831'), 14)
    foreach ($pen in @($arrow, $tray)) {
        $pen.StartCap = [Drawing.Drawing2D.LineCap]::Round
        $pen.EndCap   = [Drawing.Drawing2D.LineCap]::Round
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

    foreach ($resource in @($base, $tray, $arrow, $pill, $tile, $playPen, $playBrush, $pillBrush, $background, $canvas)) {
        $resource.Dispose()
    }
    return $bitmap
}

# Encodes a 32-bpp ARGB Bitmap as a classic uncompressed ICO DIB (BITMAPINFOHEADER + bottom-up BGRA + 1-bpp AND mask).
# Required on Windows for frames < 256px so Shell, Windows Search, SearchHost, and Win32 ExtractIcon render reliably.
function ConvertTo-IcoDibBytes([Drawing.Bitmap]$bitmap) {
    $w = $bitmap.Width
    $h = $bitmap.Height
    $rect = [Drawing.Rectangle]::new(0, 0, $w, $h)
    $data = $bitmap.LockBits($rect, [Drawing.Imaging.ImageLockMode]::ReadOnly, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    try {
        $rawPixels = New-Object byte[] ($w * $h * 4)
        for ($y = 0; $y -lt $h; $y++) {
            $srcPtr = [IntPtr]($data.Scan0.ToInt64() + ($y * $data.Stride))
            [Runtime.InteropServices.Marshal]::Copy($srcPtr, $rawPixels, ($y * $w * 4), ($w * 4))
        }
    } finally {
        $bitmap.UnlockBits($data)
    }

    $maskStride = [int]([Math]::Ceiling($w / 32.0) * 4)
    $xorSize    = $w * $h * 4
    $andSize    = $maskStride * $h

    $ms = [IO.MemoryStream]::new()
    $bw = [IO.BinaryWriter]::new($ms)
    try {
        # BITMAPINFOHEADER (40 bytes)
        $bw.Write([uint32]40)                 # biSize
        $bw.Write([int32]$w)                  # biWidth
        $bw.Write([int32]($h * 2))            # biHeight (XOR + AND)
        $bw.Write([uint16]1)                  # biPlanes
        $bw.Write([uint16]32)                 # biBitCount
        $bw.Write([uint32]0)                  # biCompression (BI_RGB)
        $bw.Write([uint32]($xorSize + $andSize)) # biSizeImage
        $bw.Write([int32]0)                   # biXPelsPerMeter
        $bw.Write([int32]0)                   # biYPelsPerMeter
        $bw.Write([uint32]0)                  # biClrUsed
        $bw.Write([uint32]0)                  # biClrImportant

        # Bottom-up 32-bit BGRA XOR bitmap
        for ($y = ($h - 1); $y -ge 0; $y--) {
            $rowStart = $y * $w * 4
            $bw.Write($rawPixels, $rowStart, ($w * 4))
        }

        # Bottom-up 1-bpp AND transparency mask (1 = transparent pixel for legacy renderers)
        for ($y = ($h - 1); $y -ge 0; $y--) {
            $maskRow = New-Object byte[] $maskStride
            for ($x = 0; $x -lt $w; $x++) {
                $alpha = $rawPixels[($y * $w * 4) + ($x * 4) + 3]
                if ($alpha -lt 128) {
                    $byteIdx = [int][Math]::Floor($x / 8)
                    $bitIdx  = 7 - ($x % 8)
                    $maskRow[$byteIdx] = $maskRow[$byteIdx] -bor (1 -shl $bitIdx)
                }
            }
            $bw.Write($maskRow)
        }
        return $ms.ToArray()
    } finally {
        $bw.Dispose()
    }
}

foreach ($size in $allSizes) {
    $bmp = New-AppIconBitmap $size 0.0
    try {
        $stream = [IO.MemoryStream]::new()
        try {
            $bmp.Save($stream, [Drawing.Imaging.ImageFormat]::Png)
            $pngBytes[$size] = $stream.ToArray()
        } finally {
            $stream.Dispose()
        }
        if ($size -lt 256 -and (($icoSizes -contains $size) -or ($webIcoSizes -contains $size))) {
            $dibBytes[$size] = ConvertTo-IcoDibBytes $bmp
        }
    } finally {
        $bmp.Dispose()
    }
}

function Write-Ico([string]$outPath, [int[]]$sizes) {
    $frames = [System.Collections.Generic.List[byte[]]]::new()
    foreach ($size in $sizes) {
        [byte[]]$buf = if ($size -lt 256) { $dibBytes[$size] } else { $pngBytes[$size] }
        $frames.Add($buf)
    }
    $stream = [IO.File]::Create($outPath)
    $writer = [IO.BinaryWriter]::new($stream)
    try {
        $writer.Write([uint16]0)
        $writer.Write([uint16]1)
        $writer.Write([uint16]$sizes.Count)
        $offset = 6 + $sizes.Count * 16
        for ($i = 0; $i -lt $sizes.Count; $i++) {
            $size = $sizes[$i]
            $frame = $frames[$i]
            $dimension = if ($size -eq 256) { 0 } else { $size }
            $writer.Write([byte]$dimension)
            $writer.Write([byte]$dimension)
            $writer.Write([byte]0)   # ColorCount
            $writer.Write([byte]0)   # Reserved
            $writer.Write([uint16]1) # Planes
            $writer.Write([uint16]32)
            $writer.Write([uint32]$frame.Length)
            $writer.Write([uint32]$offset)
            $offset += $frame.Length
        }
        foreach ($frame in $frames) { $writer.Write($frame) }
    } finally {
        $writer.Dispose()
    }
}

# Export Start/Search VisualElementsManifest PNG tiles with comfortable margin around the badge
foreach ($tileSize in @(70, 150)) {
    $tileBmp = New-AppIconBitmap $tileSize 0.14
    try {
        $tileBmp.Save((Join-Path $pkgAssetDir "tile_${tileSize}x${tileSize}.png"), [Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $tileBmp.Dispose()
    }
}

[IO.File]::WriteAllBytes((Join-Path $assetDir 'icon.png'), $pngBytes[256])
[IO.File]::WriteAllBytes((Join-Path $assetDir 'favicon-16x16.png'), $pngBytes[16])
[IO.File]::WriteAllBytes((Join-Path $assetDir 'favicon-32x32.png'), $pngBytes[32])
[IO.File]::WriteAllBytes((Join-Path $assetDir 'apple-touch-icon.png'), $pngBytes[180])
[IO.File]::WriteAllBytes((Join-Path $assetDir 'icon-192.png'), $pngBytes[192])
[IO.File]::WriteAllBytes((Join-Path $assetDir 'icon-512.png'), $pngBytes[512])
Write-Ico (Join-Path $assetDir 'icon.ico') $icoSizes
Write-Ico (Join-Path $assetDir 'favicon.ico') $webIcoSizes
Write-Host ("Generated icon.ico ($((Get-Item (Join-Path $assetDir 'icon.ico')).Length) bytes, $($icoSizes.Count) frames; 16-128px DIB + 256px PNG)")
